use std::collections::HashMap;

use serde_json::Value;

use crate::mixed_effects::types::{ColumnData, LmmConfig, MmrmConfig};

#[derive(Debug, Clone)]
pub struct PreparedLmmData {
    pub y: Vec<f64>,
    pub fixed_effects: Vec<PreparedFixedEffect>,
    pub model_terms: Vec<String>,
    pub random_effects: Vec<Vec<f64>>, // row-major: n x k_random_slopes (no intercept column)
    pub random_effect_names: Vec<String>,
    pub group: Vec<String>,
    pub n_total_rows: usize,
    pub n_used_rows: usize,
}

#[derive(Debug, Clone)]
pub struct PreparedMmrmData {
    pub y: Vec<f64>,
    pub subject: Vec<String>,
    pub visit: Vec<String>,
    pub fixed_effects: Vec<PreparedFixedEffect>,
    pub model_terms: Vec<String>,
    pub n_total_rows: usize,
    pub n_used_rows: usize,
}

#[derive(Debug, Clone)]
pub enum PreparedFixedEffect {
    Numeric { name: String, values: Vec<f64> },
    Categorical { name: String, values: Vec<String> },
}

fn push_unique(target: &mut Vec<String>, value: &str) {
    let trimmed = value.trim();
    if !trimmed.is_empty() && !target.iter().any(|existing| existing == trimmed) {
        target.push(trimmed.to_string());
    }
}

fn build_col_map<'a>(columns: &'a [ColumnData]) -> HashMap<&'a str, &'a ColumnData> {
    let mut map = HashMap::with_capacity(columns.len());
    for col in columns {
        map.insert(col.name.as_str(), col);
    }
    map
}

fn get_col<'a>(
    col_map: &'a HashMap<&'a str, &'a ColumnData>,
    name: &str,
) -> Result<&'a ColumnData, String> {
    col_map
        .get(name)
        .copied()
        .ok_or_else(|| format!("column not found: {}", name))
}

fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                t.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

fn as_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn parse_term_variables(term: &str, model_name: &str) -> Result<Vec<String>, String> {
    let trimmed = term.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    if trimmed.contains('*') {
        let parts = trimmed
            .split('*')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        if parts.len() != 2 {
            return Err(format!(
                "{model_name} config error: only two-way '*' terms are supported, got '{trimmed}'"
            ));
        }
        return Ok(parts.into_iter().map(str::to_string).collect());
    }

    if trimmed.contains(':') {
        let parts = trimmed
            .split(':')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        if parts.len() != 2 {
            return Err(format!(
                "{model_name} config error: only two-way ':' terms are supported, got '{trimmed}'"
            ));
        }
        return Ok(parts.into_iter().map(str::to_string).collect());
    }

    Ok(vec![trimmed.to_string()])
}

fn normalize_model_terms(
    explicit_terms: Option<&Vec<String>>,
    fallback_main_effects: &[String],
    model_name: &str,
) -> Result<Vec<String>, String> {
    let mut terms = Vec::new();

    if let Some(explicit_terms) = explicit_terms.filter(|terms| !terms.is_empty()) {
        for raw_term in explicit_terms {
            let trimmed = raw_term.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.contains('*') {
                let parts = trimmed
                    .split('*')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>();
                if parts.len() != 2 {
                    return Err(format!(
                        "{model_name} config error: only two-way '*' terms are supported, got '{trimmed}'"
                    ));
                }
                push_unique(&mut terms, parts[0]);
                push_unique(&mut terms, parts[1]);
                push_unique(&mut terms, &format!("{}:{}", parts[0], parts[1]));
            } else if trimmed.contains(':') {
                let parts = trimmed
                    .split(':')
                    .map(str::trim)
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>();
                if parts.len() != 2 {
                    return Err(format!(
                        "{model_name} config error: only two-way ':' terms are supported, got '{trimmed}'"
                    ));
                }
                push_unique(&mut terms, &format!("{}:{}", parts[0], parts[1]));
            } else {
                push_unique(&mut terms, trimmed);
            }
        }
    } else {
        for effect in fallback_main_effects {
            push_unique(&mut terms, effect);
        }
    }

    if terms.is_empty() {
        return Err(format!(
            "{model_name} config error: at least one fixed-effect term is required"
        ));
    }

    Ok(terms)
}

fn collect_term_variable_names(
    terms: &[String],
    excluded: &[&str],
    model_name: &str,
) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for raw_term in terms {
        for variable in parse_term_variables(raw_term, model_name)? {
            if !excluded.contains(&variable.as_str()) {
                push_unique(&mut names, &variable);
            }
        }
    }
    Ok(names)
}

fn collect_effect_names(
    primary: &[String],
    secondary: &[String],
    excluded: &[&str],
) -> Vec<String> {
    let mut names = Vec::new();
    for source in [primary, secondary] {
        for raw_name in source {
            let trimmed = raw_name.trim();
            if !trimmed.is_empty() && !excluded.contains(&trimmed) {
                push_unique(&mut names, trimmed);
            }
        }
    }
    names
}

fn build_prepared_fixed_effects(
    fixed_effect_cols: &[&ColumnData],
    fixed_effect_names: &[String],
    fixed_effect_rows: &[Vec<Value>],
    model_name: &str,
) -> Result<Vec<PreparedFixedEffect>, String> {
    let mut fixed_effects = Vec::with_capacity(fixed_effect_names.len());

    for (col_idx, name) in fixed_effect_names.iter().enumerate() {
        let col = fixed_effect_cols[col_idx];
        if col.col_type == "numeric" {
            let mut values = Vec::with_capacity(fixed_effect_rows.len());
            for row in fixed_effect_rows {
                let value = row
                    .get(col_idx)
                    .and_then(as_f64)
                    .ok_or_else(|| {
                        format!(
                            "{model_name} preprocess error: failed to parse numeric fixed effect {name}"
                        )
                    })?;
                values.push(value);
            }
            fixed_effects.push(PreparedFixedEffect::Numeric {
                name: name.clone(),
                values,
            });
        } else {
            let mut values = Vec::with_capacity(fixed_effect_rows.len());
            for row in fixed_effect_rows {
                let value = row
                    .get(col_idx)
                    .and_then(as_string)
                    .ok_or_else(|| {
                        format!(
                            "{model_name} preprocess error: failed to parse categorical fixed effect {name}"
                        )
                    })?;
                values.push(value);
            }
            fixed_effects.push(PreparedFixedEffect::Categorical {
                name: name.clone(),
                values,
            });
        }
    }

    Ok(fixed_effects)
}

pub fn prepare_lmm_data(
    columns: &[ColumnData],
    config: &LmmConfig,
) -> Result<PreparedLmmData, String> {
    if config.response.trim().is_empty() {
        return Err("LMM config error: response is required".to_string());
    }
    if config.group.trim().is_empty() {
        return Err("LMM config error: group is required".to_string());
    }

    let excluded = [config.response.trim(), config.group.trim()];
    let fallback_fixed_effect_names = collect_effect_names(&config.fixed_effects, &[], &excluded);
    let model_terms =
        normalize_model_terms(config.terms.as_ref(), &fallback_fixed_effect_names, "LMM")?;
    let fixed_effect_names = collect_term_variable_names(&model_terms, &excluded, "LMM")?;
    if fixed_effect_names.is_empty() {
        return Err("LMM config error: fixed_effects is required".to_string());
    }

    let col_map = build_col_map(columns);
    let y_col = get_col(&col_map, &config.response)?;
    let group_col = get_col(&col_map, &config.group)?;

    let mut fixed_effect_cols = Vec::with_capacity(fixed_effect_names.len());
    for name in &fixed_effect_names {
        fixed_effect_cols.push(get_col(&col_map, name)?);
    }

    let random_effect_names = config
        .random_slope
        .as_ref()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .map(|name| vec![name.to_string()])
        .unwrap_or_default();
    let mut random_effect_cols = Vec::with_capacity(random_effect_names.len());
    for name in &random_effect_names {
        let col = get_col(&col_map, name)?;
        if col.col_type != "numeric" {
            return Err(format!(
                "LMM config error: random_slope must reference a numeric column, got '{}'",
                name
            ));
        }
        random_effect_cols.push(col);
    }

    let mut n = y_col.values.len().min(group_col.values.len());
    for col in &fixed_effect_cols {
        n = n.min(col.values.len());
    }
    for col in &random_effect_cols {
        n = n.min(col.values.len());
    }

    let mut y = Vec::new();
    let mut fixed_effect_rows = Vec::new();
    let mut random_effects = Vec::new();
    let mut group = Vec::new();

    for i in 0..n {
        let y_value = y_col.values.get(i).and_then(as_f64);
        let group_value = group_col.values.get(i).and_then(as_string);

        if y_value.is_none() || group_value.is_none() {
            continue;
        }

        let mut fixed_effect_row = Vec::with_capacity(fixed_effect_cols.len());
        let mut row_ok = true;

        for col in &fixed_effect_cols {
            if col.col_type == "numeric" {
                match col.values.get(i).and_then(as_f64) {
                    Some(v) => fixed_effect_row.push(Value::from(v)),
                    None => {
                        row_ok = false;
                        break;
                    }
                }
            } else {
                match col.values.get(i).and_then(as_string) {
                    Some(v) => fixed_effect_row.push(Value::from(v)),
                    None => {
                        row_ok = false;
                        break;
                    }
                }
            }
        }

        if !row_ok {
            continue;
        }

        let mut random_effect_row = Vec::with_capacity(random_effect_cols.len());
        for col in &random_effect_cols {
            match col.values.get(i).and_then(as_f64) {
                Some(v) => random_effect_row.push(v),
                None => {
                    row_ok = false;
                    break;
                }
            }
        }

        if !row_ok {
            continue;
        }

        y.push(y_value.unwrap());
        fixed_effect_rows.push(fixed_effect_row);
        random_effects.push(random_effect_row);
        group.push(group_value.unwrap());
    }

    if y.is_empty() {
        return Err(
            "LMM preprocess error: no complete rows after dropping missing values".to_string(),
        );
    }

    let fixed_effects = build_prepared_fixed_effects(
        &fixed_effect_cols,
        &fixed_effect_names,
        &fixed_effect_rows,
        "LMM",
    )?;

    Ok(PreparedLmmData {
        y,
        fixed_effects,
        model_terms,
        random_effects,
        random_effect_names,
        group,
        n_total_rows: n,
        n_used_rows: fixed_effect_rows.len(),
    })
}

pub fn prepare_mmrm_data(
    columns: &[ColumnData],
    config: &MmrmConfig,
) -> Result<PreparedMmrmData, String> {
    if config.response.trim().is_empty() {
        return Err("MMRM config error: response is required".to_string());
    }
    if config.subject.trim().is_empty() {
        return Err("MMRM config error: subject is required".to_string());
    }
    if config.visit.trim().is_empty() {
        return Err("MMRM config error: visit is required".to_string());
    }

    let excluded = [
        config.response.trim(),
        config.subject.trim(),
        config.visit.trim(),
    ];
    let fallback_fixed_effect_names = collect_effect_names(
        &config.fixed_effects.clone().unwrap_or_default(),
        &config.covariates.clone().unwrap_or_default(),
        &excluded,
    );
    let fallback_terms = {
        let mut terms = vec![config.visit.clone()];
        for name in &fallback_fixed_effect_names {
            push_unique(&mut terms, name);
        }
        terms
    };
    let model_terms = normalize_model_terms(config.terms.as_ref(), &fallback_terms, "MMRM")?;
    let fixed_effect_names = collect_term_variable_names(&model_terms, &excluded, "MMRM")?;

    let col_map = build_col_map(columns);
    let y_col = get_col(&col_map, &config.response)?;
    let subject_col = get_col(&col_map, &config.subject)?;
    let visit_col = get_col(&col_map, &config.visit)?;

    let mut fixed_effect_cols = Vec::with_capacity(fixed_effect_names.len());
    for name in &fixed_effect_names {
        fixed_effect_cols.push(get_col(&col_map, name)?);
    }

    let mut n = y_col
        .values
        .len()
        .min(subject_col.values.len())
        .min(visit_col.values.len());
    for col in &fixed_effect_cols {
        n = n.min(col.values.len());
    }

    let mut y = Vec::new();
    let mut subject = Vec::new();
    let mut visit = Vec::new();
    let mut fixed_effect_rows = Vec::new();

    for i in 0..n {
        let y_value = y_col.values.get(i).and_then(as_f64);
        let subject_value = subject_col.values.get(i).and_then(as_string);
        let visit_value = visit_col.values.get(i).and_then(as_string);

        if y_value.is_none() || subject_value.is_none() || visit_value.is_none() {
            continue;
        }

        let mut fixed_effect_row = Vec::with_capacity(fixed_effect_cols.len());
        let mut row_ok = true;

        for col in &fixed_effect_cols {
            if col.col_type == "numeric" {
                match col.values.get(i).and_then(as_f64) {
                    Some(v) => fixed_effect_row.push(Value::from(v)),
                    None => {
                        row_ok = false;
                        break;
                    }
                }
            } else {
                match col.values.get(i).and_then(as_string) {
                    Some(v) => fixed_effect_row.push(Value::from(v)),
                    None => {
                        row_ok = false;
                        break;
                    }
                }
            }
        }

        if !row_ok {
            continue;
        }

        y.push(y_value.unwrap());
        subject.push(subject_value.unwrap());
        visit.push(visit_value.unwrap());
        fixed_effect_rows.push(fixed_effect_row);
    }

    if y.is_empty() {
        return Err(
            "MMRM preprocess error: no complete rows after dropping missing values".to_string(),
        );
    }

    let fixed_effects = build_prepared_fixed_effects(
        &fixed_effect_cols,
        &fixed_effect_names,
        &fixed_effect_rows,
        "MMRM",
    )?;

    Ok(PreparedMmrmData {
        y,
        subject,
        visit,
        fixed_effects,
        model_terms,
        n_total_rows: n,
        n_used_rows: fixed_effect_rows.len(),
    })
}
