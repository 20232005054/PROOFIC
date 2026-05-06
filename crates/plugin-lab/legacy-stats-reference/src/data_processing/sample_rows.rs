use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::types::{ColumnData, ProcessingResult, ProcessingSummary, SampleRowsConfig};
use super::utils::value_to_text;

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed };
        Self { state }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }
}

fn shuffle_indices(indices: &mut [usize], rng: &mut XorShift64) {
    if indices.len() < 2 {
        return;
    }
    for i in (1..indices.len()).rev() {
        let j = (rng.next_u64() as usize) % (i + 1);
        indices.swap(i, j);
    }
}

fn sample_size_for_group(
    group_size: usize,
    unit: &str,
    count: Option<usize>,
    fraction: Option<f64>,
    allow_replacement: bool,
) -> usize {
    if group_size == 0 {
        return 0;
    }
    let requested = if unit == "fraction" {
        let frac = fraction.unwrap_or(0.1).clamp(0.0, 1.0);
        ((group_size as f64) * frac).round() as usize
    } else {
        count.unwrap_or(1)
    };
    if allow_replacement {
        requested
    } else {
        requested.min(group_size)
    }
}

fn sample_size_for_population(
    row_count: usize,
    unit: &str,
    count: Option<usize>,
    fraction: Option<f64>,
) -> usize {
    sample_size_for_group(row_count, unit, count, fraction, false)
}

fn allocate_proportional_strata(
    groups: &BTreeMap<String, Vec<usize>>,
    target_size: usize,
    total_size: usize,
    min_per_stratum: bool,
) -> BTreeMap<String, usize> {
    let mut allocations = BTreeMap::new();
    for key in groups.keys() {
        allocations.insert(key.clone(), 0);
    }
    if target_size == 0 || total_size == 0 || groups.is_empty() {
        return allocations;
    }

    let mut remaining = target_size.min(total_size);
    if min_per_stratum && remaining >= groups.len() {
        for key in groups.keys() {
            allocations.insert(key.clone(), 1);
        }
        remaining -= groups.len();
    }

    let mut quotas: Vec<(String, usize, f64)> = Vec::new();
    for (key, indices) in groups.iter() {
        let current = *allocations.get(key).unwrap_or(&0);
        let raw = (indices.len() as f64 / total_size as f64) * target_size as f64;
        let available = indices.len().saturating_sub(current);
        let base = ((raw - current as f64).max(0.0).floor() as usize).min(available);
        allocations.insert(key.clone(), current + base);
        remaining = remaining.saturating_sub(base);
        quotas.push((
            key.clone(),
            indices.len(),
            (raw - current as f64 - base as f64).max(0.0),
        ));
    }

    quotas.sort_by(|a, b| {
        b.2.partial_cmp(&a.2)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.0.cmp(&b.0))
    });

    let mut cursor = 0;
    while remaining > 0
        && quotas
            .iter()
            .any(|(key, size, _)| *allocations.get(key).unwrap_or(&0) < *size)
    {
        let (key, size, _) = &quotas[cursor % quotas.len()];
        let current = *allocations.get(key).unwrap_or(&0);
        if current < *size {
            allocations.insert(key.clone(), current + 1);
            remaining -= 1;
        }
        cursor += 1;
    }

    allocations
}

fn resolve_stratum_capacity(
    groups: &BTreeMap<String, Vec<usize>>,
    desired: &BTreeMap<String, usize>,
    strategy: &str,
    warnings: &mut Vec<String>,
) -> Result<BTreeMap<String, usize>, String> {
    let mut allocations = BTreeMap::new();
    let mut surplus = 0usize;

    for (key, indices) in groups.iter() {
        let requested = *desired.get(key).unwrap_or(&0);
        if requested > indices.len() {
            if strategy == "error" {
                return Err(format!(
                    "sample_rows: stratum '{}' requested {} rows but only has {}.",
                    key,
                    requested,
                    indices.len()
                ));
            }
            surplus = surplus.saturating_add(requested - indices.len());
            allocations.insert(key.clone(), indices.len());
            warnings.push(format!(
                "Stratum '{}' requested {} rows but only has {}; all rows were kept for that stratum.",
                key,
                requested,
                indices.len()
            ));
        } else {
            allocations.insert(key.clone(), requested);
        }
    }

    if strategy == "redistribute" && surplus > 0 {
        let mut candidates: Vec<(String, usize)> = groups
            .iter()
            .map(|(key, indices)| (key.clone(), indices.len()))
            .collect();
        candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut cursor = 0usize;
        while surplus > 0
            && candidates
                .iter()
                .any(|(key, size)| *allocations.get(key).unwrap_or(&0) < *size)
        {
            let (key, size) = &candidates[cursor % candidates.len()];
            let current = *allocations.get(key).unwrap_or(&0);
            if current < *size {
                allocations.insert(key.clone(), current + 1);
                surplus -= 1;
            }
            cursor += 1;
        }
    }

    Ok(allocations)
}

fn normalize_strata_columns(config: &SampleRowsConfig) -> Vec<String> {
    let mut out: Vec<String> = config
        .strata_columns
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if out.is_empty() {
        if let Some(single) = config.stratify_column.as_deref() {
            let trimmed = single.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

fn value_is_missing(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        Some(Value::Number(n)) => n.as_f64().map(|v| v.is_nan()).unwrap_or(false),
        _ => false,
    }
}

fn make_stratum_key(
    columns: &[&ColumnData],
    row_idx: usize,
    missing_strategy: &str,
) -> Option<String> {
    let mut parts = Vec::with_capacity(columns.len());
    for column in columns {
        let value = column.values.get(row_idx);
        if value_is_missing(value) {
            if missing_strategy == "exclude" {
                return None;
            }
            parts.push(format!("{}=(missing)", column.name));
        } else {
            parts.push(format!(
                "{}={}",
                column.name,
                value.map(value_to_text).unwrap_or_default()
            ));
        }
    }
    Some(parts.join(" | "))
}

fn take_rows(columns: Vec<ColumnData>, indices: &[usize]) -> Vec<ColumnData> {
    columns
        .into_iter()
        .map(|mut col| {
            col.values = indices
                .iter()
                .filter_map(|idx| col.values.get(*idx).cloned())
                .collect();
            col
        })
        .collect()
}

pub fn process_sample_rows_impl(
    columns: Vec<ColumnData>,
    config: SampleRowsConfig,
) -> Result<ProcessingResult, String> {
    let row_count = columns
        .first()
        .map(|c| c.values.len())
        .unwrap_or(0);
    let column_count = columns.len();
    let mode = match config.mode.as_deref().unwrap_or("random").trim().to_lowercase().as_str() {
        "stratified" => "stratified",
        _ => "random",
    };
    let unit = match config.unit.as_deref().unwrap_or("count").trim().to_lowercase().as_str() {
        "fraction" => "fraction",
        _ => "count",
    };
    let seed = config.seed.unwrap_or(0xA076_1D64_78BD_642F);
    let keep_order = config.keep_order.unwrap_or(true);
    let replace = mode == "random" && config.replace.unwrap_or(false);
    let mut rng = XorShift64::new(seed);
    let mut warnings = Vec::new();
    let mut selected_indices: Vec<usize> = Vec::new();

    if row_count == 0 || column_count == 0 {
        warnings.push("Dataset is empty. Preview keeps original dataset.".to_string());
        return Ok(ProcessingResult {
            preview_columns: columns,
            summary: ProcessingSummary {
                before_columns: Some(column_count),
                after_columns: Some(column_count),
                affected_rows: Some(0),
                ..ProcessingSummary::new("sample_rows", row_count, row_count, 0, 0)
            },
            warnings,
            diagnostics: json!({
                "mode": mode,
                "unit": unit,
                "replace": replace,
                "seed": seed,
                "sampled_rows": 0
            }),
        });
    }

    if mode == "stratified" {
        let strata_names = normalize_strata_columns(&config);
        if strata_names.is_empty() {
            return Err("sample_rows: stratified sampling requires valid stratify columns".to_string());
        }
        let mut strata_cols: Vec<&ColumnData> = Vec::with_capacity(strata_names.len());
        for name in &strata_names {
            let Some(col) = columns.iter().find(|col| col.name == *name) else {
                return Err("sample_rows: stratified sampling requires valid stratify columns".to_string());
            };
            strata_cols.push(col);
        }

        let allocation = match config
            .allocation
            .as_deref()
            .unwrap_or("proportional")
            .trim()
            .to_lowercase()
            .as_str()
        {
            "fixed_per_stratum" => "fixed_per_stratum",
            "fraction_per_stratum" => "fraction_per_stratum",
            _ => "proportional",
        };
        let min_per_stratum = config.min_per_stratum.unwrap_or(false);
        let missing_strategy = match config
            .missing_strategy
            .as_deref()
            .unwrap_or("as_stratum")
            .trim()
            .to_lowercase()
            .as_str()
        {
            "exclude" => "exclude",
            _ => "as_stratum",
        };
        let insufficient_strategy = match config
            .insufficient_strategy
            .as_deref()
            .unwrap_or("take_all")
            .trim()
            .to_lowercase()
            .as_str()
        {
            "error" => "error",
            "redistribute" => "redistribute",
            _ => "take_all",
        };

        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut excluded_rows = 0usize;
        for row_idx in 0..row_count {
            let Some(key) = make_stratum_key(&strata_cols, row_idx, missing_strategy) else {
                excluded_rows += 1;
                continue;
            };
            groups.entry(key).or_default().push(row_idx);
        }

        let eligible_rows = row_count.saturating_sub(excluded_rows);
        if eligible_rows == 0 {
            return Err(
                "sample_rows: no rows remain after applying the stratified missing-value strategy."
                    .to_string(),
            );
        }

        let mut desired: BTreeMap<String, usize> = BTreeMap::new();
        if allocation == "fixed_per_stratum" {
            for key in groups.keys() {
                desired.insert(key.clone(), config.count.unwrap_or(1));
            }
        } else if allocation == "fraction_per_stratum" {
            let frac = config.fraction.unwrap_or(0.1).clamp(0.0, 1.0);
            for (key, indices) in groups.iter() {
                desired.insert(key.clone(), ((indices.len() as f64) * frac).round() as usize);
            }
        } else {
            let requested_total =
                sample_size_for_population(eligible_rows, unit, config.count, config.fraction);
            if unit == "count" && config.count.unwrap_or(1) > eligible_rows {
                warnings.push(format!(
                    "Requested {} rows but only {} rows are eligible; all eligible rows were kept.",
                    config.count.unwrap_or(1),
                    eligible_rows
                ));
            }
            desired =
                allocate_proportional_strata(&groups, requested_total, eligible_rows, min_per_stratum);
        }

        if min_per_stratum {
            for (key, indices) in groups.iter() {
                if !indices.is_empty() && *desired.get(key).unwrap_or(&0) < 1 {
                    desired.insert(key.clone(), 1);
                }
            }
        }

        let allocations =
            resolve_stratum_capacity(&groups, &desired, insufficient_strategy, &mut warnings)?;
        let mut strata_sizes = serde_json::Map::new();
        let mut sampled_sizes = serde_json::Map::new();
        for (stratum, indices) in groups.iter_mut() {
            let requested = *allocations.get(stratum).unwrap_or(&0);
            shuffle_indices(indices, &mut rng);
            selected_indices.extend(indices.iter().take(requested).copied());
            strata_sizes.insert(stratum.clone(), Value::from(indices.len()));
            sampled_sizes.insert(stratum.clone(), Value::from(requested));
        }

        if keep_order {
            selected_indices.sort_unstable();
        }

        drop(strata_cols);
        let preview_columns = take_rows(columns, &selected_indices);
        let after_rows = selected_indices.len();
        let removed_rows = row_count.saturating_sub(after_rows);

        return Ok(ProcessingResult {
            preview_columns,
            summary: ProcessingSummary {
                before_columns: Some(column_count),
                after_columns: Some(column_count),
                affected_rows: Some(removed_rows),
                ..ProcessingSummary::new("sample_rows", row_count, after_rows, strata_names.len(), 0)
            },
            warnings,
            diagnostics: json!({
                "mode": mode,
                "unit": unit,
                "seed": seed,
                "allocation": allocation,
                "min_per_stratum": min_per_stratum,
                "missing_strategy": missing_strategy,
                "insufficient_strategy": insufficient_strategy,
                "strata_columns": strata_names,
                "eligible_rows": eligible_rows,
                "excluded_rows": excluded_rows,
                "sampled_rows": after_rows,
                "removed_rows": removed_rows,
                "strata": strata_sizes,
                "sampled_by_stratum": sampled_sizes
            }),
        });
    }

    let requested = sample_size_for_group(row_count, unit, config.count, config.fraction, replace);
    if !replace && unit == "count" && config.count.unwrap_or(1) > row_count {
        warnings.push(format!(
            "Requested {} rows but dataset only has {}; all rows were kept.",
            config.count.unwrap_or(1),
            row_count
        ));
    }

    if replace {
        selected_indices = (0..requested)
            .map(|_| (rng.next_u64() as usize) % row_count)
            .collect();
        if requested > row_count {
            warnings.push(
                "Sampling with replacement produced a sample larger than the source dataset; duplicate source rows may appear."
                    .to_string(),
            );
        }
    } else {
        selected_indices = (0..row_count).collect();
        shuffle_indices(&mut selected_indices, &mut rng);
        selected_indices.truncate(requested);
    }
    if keep_order {
        selected_indices.sort_unstable();
    }

    let preview_columns = take_rows(columns, &selected_indices);
    let after_rows = selected_indices.len();
    let removed_rows = row_count.saturating_sub(after_rows);
    let unique_sampled_rows = selected_indices
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>()
        .len();

    Ok(ProcessingResult {
        preview_columns,
        summary: ProcessingSummary {
            before_columns: Some(column_count),
            after_columns: Some(column_count),
            affected_rows: Some(removed_rows),
            ..ProcessingSummary::new("sample_rows", row_count, after_rows, 0, 0)
        },
        warnings,
        diagnostics: json!({
            "mode": mode,
            "unit": unit,
            "replace": replace,
            "seed": seed,
            "sampled_rows": after_rows,
            "unique_sampled_rows": unique_sampled_rows,
            "removed_rows": removed_rows
        }),
    })
}
