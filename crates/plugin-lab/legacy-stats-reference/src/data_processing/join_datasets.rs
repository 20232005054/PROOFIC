use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::types::{ColumnData, JoinDatasetsConfig, ProcessingResult, ProcessingSummary};
use super::utils::is_missing;

#[derive(Clone, Copy)]
enum JoinType {
    Inner,
    Left,
    Right,
    Full,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyMode {
    Columns,
    Index,
}

#[derive(Clone, Copy)]
enum DuplicateKeyStrategy {
    Allow,
    Warn,
    Error,
}

#[derive(Clone, Copy)]
enum ColumnConflictMode {
    SuffixRight,
    SuffixBoth,
    Error,
}

#[derive(Clone, Copy)]
enum MergeStatus {
    LeftOnly,
    RightOnly,
    Both,
}

impl MergeStatus {
    fn as_str(&self) -> &'static str {
        match self {
            MergeStatus::LeftOnly => "left_only",
            MergeStatus::RightOnly => "right_only",
            MergeStatus::Both => "both",
        }
    }
}

fn validate_row_lengths(columns: &[ColumnData], label: &str) -> Result<usize, String> {
    let expected = columns.first().map(|c| c.values.len()).unwrap_or(0);
    for col in columns {
        if col.values.len() != expected {
            return Err(format!(
                "join_datasets: {label} dataset column '{}' has {} rows, expected {}",
                col.name,
                col.values.len(),
                expected
            ));
        }
    }
    Ok(expected)
}

fn parse_join_type(config: &JoinDatasetsConfig) -> JoinType {
    match config.join_type.as_deref().unwrap_or("left").trim().to_lowercase().as_str() {
        "inner" => JoinType::Inner,
        "right" => JoinType::Right,
        "full" | "full_outer" | "outer" => JoinType::Full,
        _ => JoinType::Left,
    }
}

fn parse_key_mode(config: &JoinDatasetsConfig) -> KeyMode {
    match config.key_mode.as_deref().unwrap_or("columns").trim().to_lowercase().as_str() {
        "index" => KeyMode::Index,
        _ => KeyMode::Columns,
    }
}

fn parse_duplicate_strategy(config: &JoinDatasetsConfig) -> DuplicateKeyStrategy {
    match config
        .duplicate_key_strategy
        .as_deref()
        .unwrap_or("warn")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "allow" => DuplicateKeyStrategy::Allow,
        "error" => DuplicateKeyStrategy::Error,
        _ => DuplicateKeyStrategy::Warn,
    }
}

fn parse_column_conflict(config: &JoinDatasetsConfig) -> ColumnConflictMode {
    match config
        .column_conflict
        .as_deref()
        .unwrap_or("suffix_right")
        .trim()
        .to_lowercase()
        .as_str()
    {
        "suffix_both" => ColumnConflictMode::SuffixBoth,
        "error" => ColumnConflictMode::Error,
        _ => ColumnConflictMode::SuffixRight,
    }
}

fn type_group(col_type: &str) -> &'static str {
    match col_type {
        "numeric" => "numeric",
        "date" | "datetime" => "datetime",
        _ => "text",
    }
}

fn validate_key_types(
    left_columns: &[&ColumnData],
    right_columns: &[&ColumnData],
) -> Result<(), String> {
    for (left, right) in left_columns.iter().zip(right_columns.iter()) {
        let left_group = type_group(&left.col_type);
        let right_group = type_group(&right.col_type);
        if left_group != right_group {
            return Err(format!(
                "join_datasets: key type mismatch for '{}' ({}) and '{}' ({})",
                left.name, left.col_type, right.name, right.col_type
            ));
        }
    }
    Ok(())
}

fn find_columns<'a>(columns: &'a [ColumnData], names: &[String], side: &str) -> Result<Vec<&'a ColumnData>, String> {
    let mut result = Vec::with_capacity(names.len());
    for name in names {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(format!("join_datasets: {side} key name cannot be empty"));
        }
        let col = columns
            .iter()
            .find(|c| c.name == trimmed)
            .ok_or_else(|| format!("join_datasets: {side} key column '{}' was not found", trimmed))?;
        result.push(col);
    }
    Ok(result)
}

fn serialize_value(value: &Value) -> Option<String> {
    if is_missing(value) {
        None
    } else if let Value::String(s) = value {
        Some(format!("s:{s}"))
    } else {
        Some(format!("j:{value}"))
    }
}

fn build_row_keys_for_columns(columns: &[&ColumnData], row_count: usize) -> Vec<Option<String>> {
    let mut out = Vec::with_capacity(row_count);
    for row_idx in 0..row_count {
        let mut parts = Vec::with_capacity(columns.len());
        let mut missing_any = false;
        for col in columns {
            match serialize_value(&col.values[row_idx]) {
                Some(v) => parts.push(v),
                None => {
                    missing_any = true;
                    break;
                }
            }
        }
        if missing_any {
            out.push(None);
        } else {
            out.push(Some(parts.join("|")));
        }
    }
    out
}

fn build_index_keys(row_count: usize) -> Vec<Option<String>> {
    (0..row_count).map(|idx| Some(format!("idx:{idx}"))).collect()
}

fn duplicate_key_count(keys: &[Option<String>]) -> usize {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for key in keys.iter().filter_map(|k| k.as_deref()) {
        *counts.entry(key).or_insert(0) += 1;
    }
    counts.values().filter(|&&count| count > 1).count()
}

fn push_duplicate_warnings_or_error(
    warnings: &mut Vec<String>,
    strategy: DuplicateKeyStrategy,
    left_duplicates: usize,
    right_duplicates: usize,
) -> Result<(), String> {
    let total = left_duplicates + right_duplicates;
    if total == 0 {
        return Ok(());
    }
    let message = format!(
        "Join keys contain duplicates (left: {left_duplicates}, right: {right_duplicates}); matching rows may expand into multiple output rows."
    );
    match strategy {
        DuplicateKeyStrategy::Allow => Ok(()),
        DuplicateKeyStrategy::Warn => {
            warnings.push(message);
            Ok(())
        }
        DuplicateKeyStrategy::Error => Err(format!("join_datasets: {message}")),
    }
}

fn unique_name(candidate: &str, used: &mut HashSet<String>) -> String {
    if !used.contains(candidate) {
        used.insert(candidate.to_string());
        return candidate.to_string();
    }
    let mut idx = 2usize;
    loop {
        let next = format!("{candidate}_{idx}");
        if !used.contains(&next) {
            used.insert(next.clone());
            return next;
        }
        idx += 1;
    }
}

pub fn process_join_datasets_impl(
    left_columns: Vec<ColumnData>,
    right_columns: Vec<ColumnData>,
    config: JoinDatasetsConfig,
) -> Result<ProcessingResult, String> {
    let left_rows = validate_row_lengths(&left_columns, "left")?;
    let right_rows = validate_row_lengths(&right_columns, "right")?;
    let join_type = parse_join_type(&config);
    let key_mode = parse_key_mode(&config);
    let duplicate_strategy = parse_duplicate_strategy(&config);
    let column_conflict = parse_column_conflict(&config);
    let include_indicator = config.include_join_indicator.unwrap_or(true);
    let indicator_name = config
        .indicator_column_name
        .as_deref()
        .unwrap_or("_merge")
        .trim()
        .to_string();
    let left_suffix = config.left_suffix.as_deref().unwrap_or("_left");
    let right_suffix = config.right_suffix.as_deref().unwrap_or("_right");

    let left_key_names: Vec<String>;
    let right_key_names: Vec<String>;
    let left_keys: Vec<Option<String>>;
    let right_keys: Vec<Option<String>>;
    let right_key_name_set: HashSet<String>;

    match key_mode {
        KeyMode::Columns => {
            left_key_names = config
                .left_keys
                .iter()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect();
            right_key_names = config
                .right_keys
                .iter()
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect();
            if left_key_names.is_empty() || right_key_names.is_empty() {
                return Err("join_datasets: column join requires left_keys and right_keys".to_string());
            }
            if left_key_names.len() != right_key_names.len() {
                return Err("join_datasets: left_keys and right_keys must have the same length".to_string());
            }

            let left_key_columns = find_columns(&left_columns, &left_key_names, "left")?;
            let right_key_columns = find_columns(&right_columns, &right_key_names, "right")?;
            validate_key_types(&left_key_columns, &right_key_columns)?;
            left_keys = build_row_keys_for_columns(&left_key_columns, left_rows);
            right_keys = build_row_keys_for_columns(&right_key_columns, right_rows);
            right_key_name_set = right_key_names.iter().cloned().collect();
        }
        KeyMode::Index => {
            left_key_names = vec![];
            right_key_names = vec![];
            left_keys = build_index_keys(left_rows);
            right_keys = build_index_keys(right_rows);
            right_key_name_set = HashSet::new();
        }
    }

    let left_duplicate_count = duplicate_key_count(&left_keys);
    let right_duplicate_count = duplicate_key_count(&right_keys);
    let mut warnings = Vec::new();
    push_duplicate_warnings_or_error(
        &mut warnings,
        duplicate_strategy,
        left_duplicate_count,
        right_duplicate_count,
    )?;

    let mut right_lookup: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, key) in right_keys.iter().enumerate() {
        if let Some(serialized) = key {
            right_lookup.entry(serialized.clone()).or_default().push(idx);
        }
    }

    let mut matches: Vec<(Option<usize>, Option<usize>, MergeStatus)> = Vec::new();
    let mut matched_right_rows = vec![false; right_rows];
    let mut cartesian_expansion_count = 0usize;

    for (left_idx, key) in left_keys.iter().enumerate() {
        if let Some(serialized) = key {
            if let Some(right_indices) = right_lookup.get(serialized) {
                if right_indices.len() > 1 {
                    cartesian_expansion_count += right_indices.len() - 1;
                }
                for right_idx in right_indices {
                    matched_right_rows[*right_idx] = true;
                    matches.push((Some(left_idx), Some(*right_idx), MergeStatus::Both));
                }
                continue;
            }
        }
        if matches!(join_type, JoinType::Left | JoinType::Full) {
            matches.push((Some(left_idx), None, MergeStatus::LeftOnly));
        }
    }

    if matches!(join_type, JoinType::Right | JoinType::Full) {
        for right_idx in 0..right_rows {
            if !matched_right_rows[right_idx] {
                matches.push((None, Some(right_idx), MergeStatus::RightOnly));
            }
        }
    }

    if matches!(join_type, JoinType::Right) {
        let mut right_only_matches = Vec::new();
        for right_idx in 0..right_rows {
            if !matched_right_rows[right_idx] {
                right_only_matches.push((None, Some(right_idx), MergeStatus::RightOnly));
            }
        }
        let matched_pairs: Vec<_> = matches
            .into_iter()
            .filter(|(_, right_idx, _)| right_idx.is_some())
            .collect();
        matches = matched_pairs;
        matches.extend(right_only_matches);
    }

    let left_only_count = matches
        .iter()
        .filter(|(_, _, status)| matches!(status, MergeStatus::LeftOnly))
        .count();
    let right_only_count = matches
        .iter()
        .filter(|(_, _, status)| matches!(status, MergeStatus::RightOnly))
        .count();
    let both_count = matches
        .iter()
        .filter(|(_, _, status)| matches!(status, MergeStatus::Both))
        .count();

    let mut output_columns = Vec::new();
    let mut used_names = HashSet::new();
    let left_names: HashSet<String> = left_columns.iter().map(|c| c.name.clone()).collect();
    let mut conflict_count = 0usize;

    for col in &left_columns {
        let is_conflict = right_columns.iter().any(|r| r.name == col.name && !right_key_name_set.contains(&r.name));
        let final_name = match column_conflict {
            ColumnConflictMode::SuffixBoth if is_conflict => unique_name(&format!("{}{}", col.name, left_suffix), &mut used_names),
            _ => unique_name(&col.name, &mut used_names),
        };
        if is_conflict && matches!(column_conflict, ColumnConflictMode::SuffixBoth) {
            conflict_count += 1;
        }
        let values = matches
            .iter()
            .map(|(left_idx, _, _)| left_idx.map(|idx| col.values[idx].clone()).unwrap_or(Value::Null))
            .collect();
        output_columns.push(ColumnData {
            id: col.id.clone(),
            name: final_name,
            col_type: col.col_type.clone(),
            values,
        });
    }

    for col in &right_columns {
        if key_mode == KeyMode::Columns && right_key_name_set.contains(&col.name) {
            continue;
        }
        let is_conflict = left_names.contains(&col.name);
        let final_name = if is_conflict {
            match column_conflict {
                ColumnConflictMode::SuffixRight => {
                    conflict_count += 1;
                    unique_name(&format!("{}{}", col.name, right_suffix), &mut used_names)
                }
                ColumnConflictMode::SuffixBoth => unique_name(&format!("{}{}", col.name, right_suffix), &mut used_names),
                ColumnConflictMode::Error => {
                    return Err(format!(
                        "join_datasets: conflicting output column '{}' requires a conflict strategy",
                        col.name
                    ))
                }
            }
        } else {
            unique_name(&col.name, &mut used_names)
        };

        let values = matches
            .iter()
            .map(|(_, right_idx, _)| right_idx.map(|idx| col.values[idx].clone()).unwrap_or(Value::Null))
            .collect();
        output_columns.push(ColumnData {
            id: col.id.clone(),
            name: final_name,
            col_type: col.col_type.clone(),
            values,
        });
    }

    if include_indicator {
        let column_name = unique_name(&indicator_name, &mut used_names);
        let values = matches
            .iter()
            .map(|(_, _, status)| Value::String(status.as_str().to_string()))
            .collect();
        output_columns.push(ColumnData {
            id: Value::Null,
            name: column_name,
            col_type: "nominal".to_string(),
            values,
        });
    }

    let after_rows = matches.len();
    let key_mode_label = match key_mode {
        KeyMode::Columns => "columns",
        KeyMode::Index => "index",
    };
    let join_type_label = match join_type {
        JoinType::Inner => "inner",
        JoinType::Left => "left",
        JoinType::Right => "right",
        JoinType::Full => "full",
    };

    Ok(ProcessingResult {
        preview_columns: output_columns.clone(),
        summary: ProcessingSummary {
            before_columns: Some(left_columns.len()),
            after_columns: Some(output_columns.len()),
            affected_rows: Some(after_rows),
            affected_columns: Some(output_columns.len()),
            ..ProcessingSummary::new(
                "join_datasets",
                left_rows,
                after_rows,
                if key_mode == KeyMode::Columns { left_key_names.len() } else { 0 },
                0,
            )
        },
        warnings,
        diagnostics: json!({
            "join_type": join_type_label,
            "key_mode": key_mode_label,
            "left_keys": left_key_names,
            "right_keys": right_key_names,
            "left_duplicate_key_count": left_duplicate_count,
            "right_duplicate_key_count": right_duplicate_count,
            "matched_row_count": both_count,
            "left_only_count": left_only_count,
            "right_only_count": right_only_count,
            "both_count": both_count,
            "cartesian_expansion_count": cartesian_expansion_count,
            "conflicting_columns_resolved": conflict_count,
            "include_join_indicator": include_indicator,
            "left_rows": left_rows,
            "right_rows": right_rows
        }),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    fn col(name: &str, col_type: &str, values: Vec<Value>) -> ColumnData {
        ColumnData {
            id: Value::Null,
            name: name.to_string(),
            col_type: col_type.to_string(),
            values,
        }
    }

    #[test]
    fn left_join_keeps_unmatched_rows_and_indicator() {
        let left = vec![
            col("id", "numeric", vec![json!(1), json!(2)]),
            col("group", "nominal", vec![json!("A"), json!("B")]),
        ];
        let right = vec![
            col("id", "numeric", vec![json!(1)]),
            col("score", "numeric", vec![json!(99)]),
        ];

        let result = process_join_datasets_impl(
            left,
            right,
            JoinDatasetsConfig {
                join_type: Some("left".to_string()),
                key_mode: Some("columns".to_string()),
                left_keys: vec!["id".to_string()],
                right_keys: vec!["id".to_string()],
                include_join_indicator: Some(true),
                indicator_column_name: Some("_merge".to_string()),
                duplicate_key_strategy: Some("warn".to_string()),
                column_conflict: Some("suffix_right".to_string()),
                left_suffix: None,
                right_suffix: None,
            },
        )
        .expect("left join should succeed");

        assert_eq!(result.summary.after_rows, 2);
        let merge_col = result
            .preview_columns
            .iter()
            .find(|c| c.name == "_merge")
            .expect("merge column should exist");
        assert_eq!(merge_col.values[0], json!("both"));
        assert_eq!(merge_col.values[1], json!("left_only"));
    }

    #[test]
    fn full_join_adds_right_only_rows() {
        let left = vec![col("id", "numeric", vec![json!(1)])];
        let right = vec![
            col("id", "numeric", vec![json!(1), json!(2)]),
            col("score", "numeric", vec![json!(10), json!(20)]),
        ];

        let result = process_join_datasets_impl(
            left,
            right,
            JoinDatasetsConfig {
                join_type: Some("full".to_string()),
                key_mode: Some("columns".to_string()),
                left_keys: vec!["id".to_string()],
                right_keys: vec!["id".to_string()],
                include_join_indicator: Some(true),
                indicator_column_name: Some("_merge".to_string()),
                duplicate_key_strategy: Some("warn".to_string()),
                column_conflict: Some("suffix_right".to_string()),
                left_suffix: None,
                right_suffix: None,
            },
        )
        .expect("full join should succeed");

        assert_eq!(result.summary.after_rows, 2);
        let merge_col = result
            .preview_columns
            .iter()
            .find(|c| c.name == "_merge")
            .expect("merge column should exist");
        assert_eq!(merge_col.values[1], json!("right_only"));
    }
}
