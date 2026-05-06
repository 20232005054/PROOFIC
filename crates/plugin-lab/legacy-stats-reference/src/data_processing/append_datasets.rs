use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::types::{AppendDatasetsConfig, ColumnData, ProcessingResult, ProcessingSummary};

fn is_numeric_like(col_type: &str) -> bool {
    col_type == "numeric"
}

fn is_date_like(col_type: &str) -> bool {
    col_type == "date" || col_type == "datetime"
}

fn merge_column_type(left: &str, right: &str) -> String {
    if left == right {
        return left.to_string();
    }
    if is_numeric_like(left) && is_numeric_like(right) {
        return "numeric".to_string();
    }
    if is_date_like(left) && is_date_like(right) {
        if left == "datetime" || right == "datetime" {
            return "datetime".to_string();
        }
        return "date".to_string();
    }
    if (left == "binary" && right == "binary") || (left == "ordinal" && right == "ordinal") {
        return left.to_string();
    }
    "nominal".to_string()
}

fn normalize_align_mode(config: &AppendDatasetsConfig) -> &str {
    match config.align_mode.as_deref().unwrap_or("by_name").trim() {
        "by_position" => "by_position",
        _ => "by_name",
    }
}

fn validate_row_lengths(columns: &[ColumnData], label: &str) -> Result<usize, String> {
    let expected = columns.first().map(|c| c.values.len()).unwrap_or(0);
    for col in columns {
        if col.values.len() != expected {
            return Err(format!(
                "append_datasets: {label} dataset column '{}' has {} rows, expected {}",
                col.name,
                col.values.len(),
                expected
            ));
        }
    }
    Ok(expected)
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

fn append_by_name(
    left_columns: &[ColumnData],
    right_columns: &[ColumnData],
    left_rows: usize,
    right_rows: usize,
) -> (Vec<ColumnData>, Vec<String>, usize, usize) {
    let mut warnings = Vec::new();
    let mut type_conflicts = 0usize;
    let mut null_fill_count = 0usize;
    let mut order = Vec::new();
    let mut lookup: HashMap<String, (Option<&ColumnData>, Option<&ColumnData>)> = HashMap::new();

    for col in left_columns {
        if !lookup.contains_key(&col.name) {
            order.push(col.name.clone());
        }
        lookup
            .entry(col.name.clone())
            .and_modify(|entry| entry.0 = Some(col))
            .or_insert((Some(col), None));
    }

    for col in right_columns {
        if !lookup.contains_key(&col.name) {
            order.push(col.name.clone());
        }
        lookup
            .entry(col.name.clone())
            .and_modify(|entry| entry.1 = Some(col))
            .or_insert((None, Some(col)));
    }

    let mut used_names = HashSet::new();
    let mut output = Vec::with_capacity(order.len());

    for name in order {
        let (left_col, right_col) = lookup.remove(&name).unwrap_or((None, None));
        let final_name = unique_name(&name, &mut used_names);
        let left_type = left_col.map(|c| c.col_type.as_str());
        let right_type = right_col.map(|c| c.col_type.as_str());
        let merged_type = match (left_type, right_type) {
            (Some(a), Some(b)) => {
                let merged = merge_column_type(a, b);
                if merged != a || merged != b {
                    type_conflicts += 1;
                    warnings.push(format!(
                        "Append column '{}' had mixed types ('{}' vs '{}'); result type promoted to '{}'.",
                        final_name, a, b, merged
                    ));
                }
                merged
            }
            (Some(a), None) => {
                null_fill_count += right_rows;
                a.to_string()
            }
            (None, Some(b)) => {
                null_fill_count += left_rows;
                b.to_string()
            }
            (None, None) => "nominal".to_string(),
        };

        let mut values = Vec::with_capacity(left_rows + right_rows);
        if let Some(col) = left_col {
            values.extend(col.values.iter().cloned());
        } else {
            values.extend((0..left_rows).map(|_| Value::Null));
        }
        if let Some(col) = right_col {
            values.extend(col.values.iter().cloned());
        } else {
            values.extend((0..right_rows).map(|_| Value::Null));
        }

        let id = left_col
            .map(|c| c.id.clone())
            .or_else(|| right_col.map(|c| c.id.clone()))
            .unwrap_or(Value::Null);

        output.push(ColumnData {
            id,
            name: final_name,
            col_type: merged_type,
            values,
        });
    }

    (output, warnings, type_conflicts, null_fill_count)
}

fn append_by_position(
    left_columns: &[ColumnData],
    right_columns: &[ColumnData],
    left_rows: usize,
    right_rows: usize,
) -> (Vec<ColumnData>, Vec<String>, usize, usize) {
    let mut warnings = Vec::new();
    let mut output = Vec::new();
    let mut used_names = HashSet::new();
    let mut type_conflicts = 0usize;
    let mut null_fill_count = 0usize;
    let max_len = left_columns.len().max(right_columns.len());

    for idx in 0..max_len {
        let left_col = left_columns.get(idx);
        let right_col = right_columns.get(idx);
        let base_name = left_col
            .map(|c| c.name.as_str())
            .or_else(|| right_col.map(|c| c.name.as_str()))
            .unwrap_or("Column");
        let final_name = unique_name(base_name, &mut used_names);

        let merged_type = match (left_col, right_col) {
            (Some(a), Some(b)) => {
                let merged = merge_column_type(&a.col_type, &b.col_type);
                if merged != a.col_type || merged != b.col_type {
                    type_conflicts += 1;
                    warnings.push(format!(
                        "Append column at position {} had mixed types ('{}' vs '{}'); result type promoted to '{}'.",
                        idx + 1,
                        a.col_type,
                        b.col_type,
                        merged
                    ));
                }
                merged
            }
            (Some(a), None) => {
                null_fill_count += right_rows;
                warnings.push(format!(
                    "Right dataset is missing column position {}; nulls were appended to '{}'.",
                    idx + 1,
                    final_name
                ));
                a.col_type.clone()
            }
            (None, Some(b)) => {
                null_fill_count += left_rows;
                warnings.push(format!(
                    "Left dataset is missing column position {}; nulls were prepended to '{}'.",
                    idx + 1,
                    final_name
                ));
                b.col_type.clone()
            }
            (None, None) => "nominal".to_string(),
        };

        let mut values = Vec::with_capacity(left_rows + right_rows);
        if let Some(col) = left_col {
            values.extend(col.values.iter().cloned());
        } else {
            values.extend((0..left_rows).map(|_| Value::Null));
        }
        if let Some(col) = right_col {
            values.extend(col.values.iter().cloned());
        } else {
            values.extend((0..right_rows).map(|_| Value::Null));
        }

        let id = left_col
            .map(|c| c.id.clone())
            .or_else(|| right_col.map(|c| c.id.clone()))
            .unwrap_or(Value::Null);

        output.push(ColumnData {
            id,
            name: final_name,
            col_type: merged_type,
            values,
        });
    }

    (output, warnings, type_conflicts, null_fill_count)
}

pub fn process_append_datasets_impl(
    left_columns: Vec<ColumnData>,
    right_columns: Vec<ColumnData>,
    config: AppendDatasetsConfig,
) -> Result<ProcessingResult, String> {
    let left_rows = validate_row_lengths(&left_columns, "left")?;
    let right_rows = validate_row_lengths(&right_columns, "right")?;
    let align_mode = normalize_align_mode(&config);

    let (preview_columns, warnings, type_conflicts, null_fill_count) = match align_mode {
        "by_position" => append_by_position(&left_columns, &right_columns, left_rows, right_rows),
        _ => append_by_name(&left_columns, &right_columns, left_rows, right_rows),
    };

    let after_rows = preview_columns.first().map(|c| c.values.len()).unwrap_or(0);
    let before_columns = left_columns.len();
    let after_columns = preview_columns.len();

    Ok(ProcessingResult {
        preview_columns,
        summary: ProcessingSummary {
            before_columns: Some(before_columns),
            after_columns: Some(after_columns),
            affected_rows: Some(right_rows),
            affected_columns: Some(after_columns),
            ..ProcessingSummary::new(
                "append_datasets",
                left_rows,
                after_rows,
                after_columns,
                null_fill_count,
            )
        },
        warnings,
        diagnostics: json!({
            "align_mode": align_mode,
            "left_rows": left_rows,
            "right_rows": right_rows,
            "appended_rows": right_rows,
            "left_columns": left_columns.len(),
            "right_columns": right_columns.len(),
            "output_columns": after_columns,
            "null_fill_count": null_fill_count,
            "type_conflict_count": type_conflicts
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
    fn append_by_name_adds_missing_columns_and_rows() {
        let left = vec![
            col("id", "numeric", vec![json!(1), json!(2)]),
            col("group", "nominal", vec![json!("A"), json!("B")]),
        ];
        let right = vec![
            col("id", "numeric", vec![json!(3)]),
            col("score", "numeric", vec![json!(99)]),
        ];

        let result = process_append_datasets_impl(
            left,
            right,
            AppendDatasetsConfig {
                align_mode: Some("by_name".to_string()),
            },
        )
        .expect("append by name should succeed");

        assert_eq!(result.preview_columns.len(), 3);
        assert_eq!(result.preview_columns[0].values.len(), 3);
        assert_eq!(result.preview_columns[1].values[2], Value::Null);
        assert_eq!(result.preview_columns[2].values[0], Value::Null);
        assert_eq!(result.summary.after_rows, 3);
    }

    #[test]
    fn append_by_position_promotes_mixed_types() {
        let left = vec![col("value", "numeric", vec![json!(1), json!(2)])];
        let right = vec![col("value", "nominal", vec![json!("x")])];

        let result = process_append_datasets_impl(
            left,
            right,
            AppendDatasetsConfig {
                align_mode: Some("by_position".to_string()),
            },
        )
        .expect("append by position should succeed");

        assert_eq!(result.preview_columns.len(), 1);
        assert_eq!(result.preview_columns[0].col_type, "nominal");
        assert_eq!(result.preview_columns[0].values.len(), 3);
        assert!(!result.warnings.is_empty());
    }
}
