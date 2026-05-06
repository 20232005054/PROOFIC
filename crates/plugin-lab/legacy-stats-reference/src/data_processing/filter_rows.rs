use std::collections::HashMap;

use serde_json::{json, Value};

use super::types::{ColumnData, FilterCondition, FilterRowsConfig, ProcessingResult, ProcessingSummary};
use super::utils::{is_missing, parse_f64, value_to_text};

fn strings_equal(left: &str, right: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        left == right
    } else {
        left.to_lowercase() == right.to_lowercase()
    }
}

fn string_contains(left: &str, right: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        left.contains(right)
    } else {
        left.to_lowercase().contains(&right.to_lowercase())
    }
}

fn string_starts_with(left: &str, right: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        left.starts_with(right)
    } else {
        left.to_lowercase().starts_with(&right.to_lowercase())
    }
}

fn string_ends_with(left: &str, right: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        left.ends_with(right)
    } else {
        left.to_lowercase().ends_with(&right.to_lowercase())
    }
}

fn evaluate_filter_condition(cell: &Value, condition: &FilterCondition) -> bool {
    let op = condition.operator.trim().to_lowercase();
    let case_sensitive = condition.case_sensitive.unwrap_or(false);

    match op.as_str() {
        "is_missing" => is_missing(cell),
        "not_missing" => !is_missing(cell),
        ">" | "gt" => parse_f64(cell)
            .zip(condition.value.as_ref().and_then(parse_f64))
            .map(|(left, right)| left > right)
            .unwrap_or(false),
        ">=" | "gte" => parse_f64(cell)
            .zip(condition.value.as_ref().and_then(parse_f64))
            .map(|(left, right)| left >= right)
            .unwrap_or(false),
        "<" | "lt" => parse_f64(cell)
            .zip(condition.value.as_ref().and_then(parse_f64))
            .map(|(left, right)| left < right)
            .unwrap_or(false),
        "<=" | "lte" => parse_f64(cell)
            .zip(condition.value.as_ref().and_then(parse_f64))
            .map(|(left, right)| left <= right)
            .unwrap_or(false),
        "between" => {
            let Some(left) = parse_f64(cell) else {
                return false;
            };
            let Some(a) = condition.value.as_ref().and_then(parse_f64) else {
                return false;
            };
            let Some(b) = condition.value2.as_ref().and_then(parse_f64) else {
                return false;
            };
            let lo = a.min(b);
            let hi = a.max(b);
            left >= lo && left <= hi
        }
        "=" | "==" | "eq" => {
            if is_missing(cell) {
                return condition.value.as_ref().map(is_missing).unwrap_or(false);
            }
            let left_num = parse_f64(cell);
            let right_num = condition.value.as_ref().and_then(parse_f64);
            if let (Some(left), Some(right)) = (left_num, right_num) {
                return (left - right).abs() < f64::EPSILON;
            }
            let right = condition.value.as_ref().map(value_to_text).unwrap_or_default();
            strings_equal(&value_to_text(cell), &right, case_sensitive)
        }
        "!=" | "<>" | "ne" => {
            let mut eq_condition = condition.clone();
            eq_condition.operator = "eq".to_string();
            !evaluate_filter_condition(cell, &eq_condition)
        }
        "contains" => {
            if is_missing(cell) {
                return false;
            }
            let needle = condition.value.as_ref().map(value_to_text).unwrap_or_default();
            string_contains(&value_to_text(cell), &needle, case_sensitive)
        }
        "not_contains" => {
            if is_missing(cell) {
                return false;
            }
            let needle = condition.value.as_ref().map(value_to_text).unwrap_or_default();
            !string_contains(&value_to_text(cell), &needle, case_sensitive)
        }
        "starts_with" => {
            if is_missing(cell) {
                return false;
            }
            let needle = condition.value.as_ref().map(value_to_text).unwrap_or_default();
            string_starts_with(&value_to_text(cell), &needle, case_sensitive)
        }
        "ends_with" => {
            if is_missing(cell) {
                return false;
            }
            let needle = condition.value.as_ref().map(value_to_text).unwrap_or_default();
            string_ends_with(&value_to_text(cell), &needle, case_sensitive)
        }
        _ => false,
    }
}

pub fn process_filter_rows_impl(
    columns: Vec<ColumnData>,
    config: FilterRowsConfig,
) -> Result<ProcessingResult, String> {
    let row_count = columns
        .first()
        .map(|c| c.values.len())
        .unwrap_or(0);
    let column_count = columns.len();
    let logic = match config.logic.as_deref().unwrap_or("and").trim().to_lowercase().as_str() {
        "or" => "or",
        _ => "and",
    };

    let mut warnings = Vec::new();
    let column_lookup: HashMap<String, usize> = columns
        .iter()
        .enumerate()
        .map(|(idx, col)| (col.name.clone(), idx))
        .collect();
    let mut active_conditions: Vec<(usize, FilterCondition)> = Vec::new();

    for condition in config.conditions {
        let column_name = condition.column.trim();
        if column_name.is_empty() {
            warnings.push("Filter condition skipped: column is empty.".to_string());
            continue;
        }
        let Some(&idx) = column_lookup.get(column_name) else {
            warnings.push(format!("Filter condition skipped: column '{column_name}' was not found."));
            continue;
        };
        if condition.operator.trim().is_empty() {
            warnings.push(format!("Filter condition on '{column_name}' skipped: operator is empty."));
            continue;
        }
        active_conditions.push((idx, condition));
    }

    if active_conditions.is_empty() {
        warnings.push("No valid filter conditions. Preview keeps original dataset.".to_string());
        return Ok(ProcessingResult {
            preview_columns: columns,
            summary: ProcessingSummary {
                before_columns: Some(column_count),
                after_columns: Some(column_count),
                affected_rows: Some(0),
                ..ProcessingSummary::new("filter_rows", row_count, row_count, 0, 0)
            },
            warnings,
            diagnostics: json!({
                "logic": logic,
                "conditions_used": 0,
                "removed_rows": 0
            }),
        });
    }

    let mut keep_mask = Vec::with_capacity(row_count);
    for row_idx in 0..row_count {
        let mut keep = logic == "and";
        for (col_idx, condition) in &active_conditions {
            let cell = columns
                .get(*col_idx)
                .and_then(|col| col.values.get(row_idx))
                .unwrap_or(&Value::Null);
            let matched = evaluate_filter_condition(cell, condition);
            if logic == "and" {
                if !matched {
                    keep = false;
                    break;
                }
            } else if matched {
                keep = true;
                break;
            }
        }
        keep_mask.push(keep);
    }

    let preview_columns: Vec<ColumnData> = columns
        .into_iter()
        .map(|mut col| {
            col.values = col
                .values
                .into_iter()
                .enumerate()
                .filter_map(|(idx, value)| keep_mask.get(idx).copied().unwrap_or(false).then_some(value))
                .collect();
            col
        })
        .collect();

    let after_rows = preview_columns
        .first()
        .map(|c| c.values.len())
        .unwrap_or(0);
    let removed_rows = row_count.saturating_sub(after_rows);

    Ok(ProcessingResult {
        preview_columns,
        summary: ProcessingSummary {
            before_columns: Some(column_count),
            after_columns: Some(column_count),
            affected_rows: Some(removed_rows),
            ..ProcessingSummary::new("filter_rows", row_count, after_rows, active_conditions.len(), 0)
        },
        warnings,
        diagnostics: json!({
            "logic": logic,
            "conditions_used": active_conditions.len(),
            "removed_rows": removed_rows
        }),
    })
}
