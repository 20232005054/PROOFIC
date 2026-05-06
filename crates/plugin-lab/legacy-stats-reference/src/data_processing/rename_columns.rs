use std::collections::{HashMap, HashSet};

use arrow::array::StringArray;
use polars::prelude::*;
use serde_json::json;

use super::types::{ColumnData, ProcessingResult, ProcessingSummary, RenameColumnsConfig};
use super::utils::{column_is_numeric, is_missing, parse_f64};

fn dedupe_name(candidate: &str, used: &mut HashSet<String>) -> String {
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

pub fn process_rename_columns_impl(
    columns: Vec<ColumnData>,
    config: RenameColumnsConfig,
) -> Result<ProcessingResult, String> {
    let mut preview_columns = columns;
    let row_count = preview_columns
        .first()
        .map(|c| c.values.len())
        .unwrap_or(0);
    let column_count = preview_columns.len();

    let mut rename_map: HashMap<String, String> = HashMap::new();
    for pair in config.renames {
        let from = pair.from.trim();
        let to = pair.to.trim();
        if from.is_empty() || to.is_empty() {
            continue;
        }
        rename_map.insert(from.to_string(), to.to_string());
    }

    let original_names: Vec<Option<&str>> = preview_columns
        .iter()
        .map(|c| Some(c.name.as_str()))
        .collect();
    let _name_array = StringArray::from(original_names);

    let prefix = config.prefix.unwrap_or_default();
    let suffix = config.suffix.unwrap_or_default();
    let mut used_names = HashSet::new();
    let mut renamed_count = 0usize;
    let mut warnings = Vec::new();

    for col in preview_columns.iter_mut() {
        let source_name = col.name.clone();
        let mapped = rename_map.get(&source_name).cloned().unwrap_or(source_name.clone());
        let candidate = format!("{prefix}{mapped}{suffix}");
        let final_name = dedupe_name(candidate.trim(), &mut used_names);
        if final_name.is_empty() {
            warnings.push(format!("Column '{}' kept original name due to empty rename result.", source_name));
            continue;
        }
        if final_name != source_name {
            renamed_count += 1;
            col.name = final_name;
        }
    }

    let mut series_vec = Vec::with_capacity(preview_columns.len());
    for col in &preview_columns {
        if column_is_numeric(col) {
            let values: Vec<Option<f64>> = col.values.iter().map(parse_f64).collect();
            series_vec.push(Series::new(col.name.as_str(), values));
        } else {
            let values: Vec<Option<String>> = col
                .values
                .iter()
                .map(|v| {
                    if is_missing(v) {
                        None
                    } else if let serde_json::Value::String(s) = v {
                        Some(s.clone())
                    } else {
                        Some(v.to_string())
                    }
                })
                .collect();
            series_vec.push(Series::new(col.name.as_str(), values));
        }
    }
    DataFrame::new(series_vec).map_err(|e| format!("rename validation failed: {e}"))?;

    Ok(ProcessingResult {
        preview_columns,
        summary: ProcessingSummary {
            before_columns: Some(column_count),
            after_columns: Some(column_count),
            affected_columns: Some(renamed_count),
            ..ProcessingSummary::new("rename_columns", row_count, row_count, column_count, renamed_count)
        },
        warnings,
        diagnostics: json!({}),
    })
}
