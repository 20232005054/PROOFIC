use std::collections::{HashMap, HashSet};

use arrow::array::{Array, Float64Array, StringArray};
use polars::prelude::*;
use serde_json::{json, Value};

use super::types::{ColumnData, FillMissingConfig, ProcessingResult, ProcessingSummary};
use super::utils::{column_is_numeric, is_missing, parse_f64};

fn mode_string(values: &[Value]) -> Option<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for v in values {
        if is_missing(v) {
            continue;
        }
        let key = match v {
            Value::String(s) => s.clone(),
            _ => v.to_string(),
        };
        *counts.entry(key).or_insert(0) += 1;
    }

    counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(k, _)| k)
}

fn mode_number(values: &[Value]) -> Option<f64> {
    let mut counts: HashMap<u64, (f64, usize)> = HashMap::new();
    for v in values {
        if let Some(n) = parse_f64(v) {
            let key = n.to_bits();
            let entry = counts.entry(key).or_insert((n, 0));
            entry.1 += 1;
        }
    }

    counts
        .into_iter()
        .max_by_key(|(_, (_, c))| *c)
        .map(|(_, (n, _))| n)
}

fn ensure_arrow_count(col: &ColumnData) -> usize {
    if column_is_numeric(col) {
        let parsed: Vec<Option<f64>> = col.values.iter().map(parse_f64).collect();
        let arr = Float64Array::from(parsed);
        arr.null_count()
    } else {
        let parsed: Vec<Option<&str>> = col
            .values
            .iter()
            .map(|v| match v {
                Value::String(s) if !s.trim().is_empty() => Some(s.as_str()),
                _ => None,
            })
            .collect();
        let arr = StringArray::from(parsed);
        arr.null_count()
    }
}

fn numeric_stats_with_polars(col_name: &str, values: &[Value]) -> Result<(Option<f64>, Option<f64>), String> {
    let parsed: Vec<Option<f64>> = values.iter().map(parse_f64).collect();
    let series = Series::new(col_name, parsed);
    let casted = series
        .cast(&DataType::Float64)
        .map_err(|e| format!("cast failed for {col_name}: {e}"))?;

    Ok((casted.mean(), casted.median()))
}

pub fn process_fill_missing_impl(
    columns: Vec<ColumnData>,
    config: FillMissingConfig,
) -> Result<ProcessingResult, String> {
    let mut preview_columns = columns;
    let row_count = preview_columns
        .first()
        .map(|c| c.values.len())
        .unwrap_or(0);
    let column_count = preview_columns.len();

    let strategy = config
        .strategy
        .unwrap_or_else(|| "constant".to_string())
        .to_lowercase();
    let selected: HashSet<String> = config.columns.into_iter().collect();
    let all_columns = selected.is_empty();

    let mut warnings = Vec::new();
    let mut affected_cells = 0usize;
    let mut used_columns = 0usize;

    for col in preview_columns.iter_mut() {
        if !all_columns && !selected.contains(&col.name) {
            continue;
        }

        let missing_before = ensure_arrow_count(col);
        if missing_before == 0 {
            continue;
        }

        let replacement = match strategy.as_str() {
            "mean" => {
                if !column_is_numeric(col) {
                    warnings.push(format!("Column '{}' skipped: mean fill only supports numeric columns.", col.name));
                    continue;
                }
                let (mean, _) = numeric_stats_with_polars(&col.name, &col.values)?;
                mean.map(Value::from)
            }
            "median" => {
                if !column_is_numeric(col) {
                    warnings.push(format!("Column '{}' skipped: median fill only supports numeric columns.", col.name));
                    continue;
                }
                let (_, median) = numeric_stats_with_polars(&col.name, &col.values)?;
                median.map(Value::from)
            }
            "most_frequent" => {
                if column_is_numeric(col) {
                    mode_number(&col.values).map(Value::from)
                } else {
                    mode_string(&col.values).map(Value::from)
                }
            }
            "constant" | "value" => {
                if column_is_numeric(col) {
                    let parsed = config.value.as_ref().and_then(parse_f64);
                    parsed.map(Value::from)
                } else {
                    config.value.clone()
                }
            }
            other => {
                warnings.push(format!("Unknown fill strategy '{}', column '{}' skipped.", other, col.name));
                continue;
            }
        };

        let Some(fill_value) = replacement else {
            warnings.push(format!("Column '{}' skipped: no valid replacement value computed.", col.name));
            continue;
        };

        let mut replaced = 0usize;
        for v in col.values.iter_mut() {
            if is_missing(v) {
                *v = fill_value.clone();
                replaced += 1;
            }
        }

        if replaced > 0 {
            used_columns += 1;
            affected_cells += replaced;
        }
    }

    Ok(ProcessingResult {
        preview_columns,
        summary: ProcessingSummary {
            before_columns: Some(column_count),
            after_columns: Some(column_count),
            affected_columns: Some(used_columns),
            ..ProcessingSummary::new("fill_missing", row_count, row_count, used_columns, affected_cells)
        },
        warnings,
        diagnostics: json!({}),
    })
}
