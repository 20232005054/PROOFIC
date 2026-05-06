use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, FisherSnedecor};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

use ndarray::{Array1, Array2, Axis};

use crate::linear_regression::least_squares::{solve_ols, SolveMethod};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AncovaEffectResult {
    pub ss: f64,
    pub df: usize,
    pub ms: f64,
    pub f: f64,
    pub p_value: f64,
    pub eta_sq_partial: f64,
    pub eta_sq: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct TwoWayAncovaResult {
    pub factor_coding: String,
    pub factor_a_levels: Vec<String>,
    pub factor_b_levels: Vec<String>,
    pub factor_a_reference_level: String,
    pub factor_b_reference_level: String,
    pub covariate_centered: bool,

    pub effect_a: AncovaEffectResult,
    pub effect_b: AncovaEffectResult,
    pub effect_ab: AncovaEffectResult,
    pub effect_covariate: AncovaEffectResult,

    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,

    pub ss_total: f64,
    pub df_total: usize,

    pub total_n: usize,
    pub grand_mean: f64,
    pub covariate_grand_mean: f64,

    pub coefficients: Vec<f64>,
    pub residuals: Vec<f64>,

    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub residual_sd: f64,
    pub covariate_beta: f64,
    pub model_f: f64,
    pub model_df1: usize,
    pub model_df2: usize,
    pub model_p_value: f64,
}

fn clamp01(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

fn rss(residuals: &Array1<f64>) -> f64 {
    residuals.iter().map(|r| r * r).sum()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

fn mean_center(v: &[f64]) -> (Vec<f64>, f64) {
    let m = mean(v);
    let centered: Vec<f64> = v.iter().map(|x| x - m).collect();
    (centered, m)
}

fn unique_levels(values: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = values.iter().cloned().collect();
    set.into_iter().collect()
}

#[derive(Debug, Clone, Copy)]
struct TwoWayColumnLayout {
    intercept: usize,
    a_start: usize,
    a_len: usize,
    b_start: usize,
    b_len: usize,
    ab_start: usize,
    ab_len: usize,
    cov_col: usize,
    m: usize,
}

fn build_layout(a_levels: usize, b_levels: usize, include_interaction: bool) -> Result<TwoWayColumnLayout, String> {
    if a_levels < 2 {
        return Err("two_way_ancova: factor A must have at least 2 levels".to_string());
    }
    if b_levels < 2 {
        return Err("two_way_ancova: factor B must have at least 2 levels".to_string());
    }

    let a_len = a_levels - 1;
    let b_len = b_levels - 1;
    let ab_len = if include_interaction { a_len * b_len } else { 0 };

    let intercept = 0;
    let a_start = 1;
    let b_start = a_start + a_len;
    let ab_start = b_start + b_len;
    let cov_col = ab_start + ab_len;
    let m = cov_col + 1;

    Ok(TwoWayColumnLayout {
        intercept,
        a_start,
        a_len,
        b_start,
        b_len,
        ab_start,
        ab_len,
        cov_col,
        m,
    })
}

fn select_columns(x: &Array2<f64>, cols: &[usize]) -> Result<Array2<f64>, String> {
    if cols.is_empty() {
        return Err("two_way_ancova: reduced model has 0 columns".to_string());
    }
    if cols.iter().any(|&c| c >= x.ncols()) {
        return Err("two_way_ancova: column index out of range".to_string());
    }
    Ok(x.select(Axis(1), cols))
}

fn effect_test(rss_reduced: f64, rss_full: f64, df1: usize, df2: usize) -> Result<AncovaEffectResult, String> {
    if df1 == 0 {
        return Err("effect_test: df1 must be > 0".to_string());
    }
    if df2 == 0 {
        return Err("effect_test: df2 must be > 0".to_string());
    }
    if !rss_reduced.is_finite() || !rss_full.is_finite() {
        return Err("effect_test: RSS must be finite".to_string());
    }
    if rss_reduced < rss_full {
        return Err("effect_test: reduced RSS must be >= full RSS".to_string());
    }

    let ss = rss_reduced - rss_full;
    let ms = ss / df1 as f64;
    let ms_error = rss_full / df2 as f64;
    if ms_error == 0.0 {
        return Err("effect_test: ms_error is 0".to_string());
    }
    let f = ms / ms_error;

    let f_dist = FisherSnedecor::new(df1 as f64, df2 as f64)
        .map_err(|e| format!("effect_test: failed to create F distribution: {e}"))?;
    let p_value = clamp01(1.0 - f_dist.cdf(f));

    Ok(AncovaEffectResult {
        ss,
        df: df1,
        ms,
        f,
        p_value,
        eta_sq_partial: f64::NAN,
        eta_sq: f64::NAN,
    })
}

fn with_effect_sizes(mut eff: AncovaEffectResult, ss_error: f64, ss_total: f64) -> AncovaEffectResult {
    if ss_error.is_finite() && ss_error > 0.0 && eff.ss.is_finite() && eff.ss >= 0.0 {
        eff.eta_sq_partial = eff.ss / (eff.ss + ss_error);
    } else {
        eff.eta_sq_partial = f64::NAN;
    }

    if ss_total.is_finite() && ss_total > 0.0 && eff.ss.is_finite() && eff.ss >= 0.0 {
        eff.eta_sq = eff.ss / ss_total;
    } else {
        eff.eta_sq = f64::NAN;
    }

    eff
}

fn build_design_two_way(
    a: &[String],
    b: &[String],
    cov: &[f64],
    a_levels: &[String],
    b_levels: &[String],
    include_interaction: bool,
) -> Result<Array2<f64>, String> {
    let n = a.len();
    let layout = build_layout(a_levels.len(), b_levels.len(), include_interaction)?;
    let a_df = layout.a_len;
    let b_df = layout.b_len;
    let m = layout.m;

    let mut x = Array2::<f64>::zeros((n, m));

    for i in 0..n {
        x[(i, 0)] = 1.0;
    }

    let mut a_dummy: Vec<Vec<f64>> = vec![vec![0.0; a_df]; n];
    let mut b_dummy: Vec<Vec<f64>> = vec![vec![0.0; b_df]; n];

    for (j, lvl) in a_levels.iter().skip(1).enumerate() {
        let col = layout.a_start + j;
        for i in 0..n {
            let v = if &a[i] == lvl { 1.0 } else { 0.0 };
            x[(i, col)] = v;
            a_dummy[i][j] = v;
        }
    }

    for (j, lvl) in b_levels.iter().skip(1).enumerate() {
        let col = layout.b_start + j;
        for i in 0..n {
            let v = if &b[i] == lvl { 1.0 } else { 0.0 };
            x[(i, col)] = v;
            b_dummy[i][j] = v;
        }
    }

    if include_interaction {
        let mut base = layout.ab_start;
        for ja in 0..a_df {
            for jb in 0..b_df {
                let col = base;
                for i in 0..n {
                    x[(i, col)] = a_dummy[i][ja] * b_dummy[i][jb];
                }
                base += 1;
            }
        }
    }

    let cov_col = layout.cov_col;
    for i in 0..n {
        x[(i, cov_col)] = cov[i];
    }

    Ok(x)
}

fn prepare_data(
    a_values: &[String],
    b_values: &[String],
    covariate_values: &[f64],
    numeric_values: &[f64],
) -> Result<(Vec<String>, Vec<String>, Vec<f64>, Vec<f64>), String> {
    if a_values.len() != b_values.len() || a_values.len() != covariate_values.len() || a_values.len() != numeric_values.len() {
        return Err("two_way_ancova: all input arrays must have the same length".to_string());
    }

    let mut a: Vec<String> = Vec::new();
    let mut b: Vec<String> = Vec::new();
    let mut cov: Vec<f64> = Vec::new();
    let mut y: Vec<f64> = Vec::new();

    for i in 0..a_values.len() {
        let yi = numeric_values[i];
        let ci = covariate_values[i];
        if yi.is_nan() || ci.is_nan() {
            continue;
        }
        a.push(a_values[i].clone());
        b.push(b_values[i].clone());
        cov.push(ci);
        y.push(yi);
    }

    if a.is_empty() {
        return Err("two_way_ancova: no valid data".to_string());
    }

    Ok((a, b, cov, y))
}

fn perform_two_way_ancova(
    a: Vec<String>,
    b: Vec<String>,
    cov: Vec<f64>,
    y: Vec<f64>,
) -> Result<TwoWayAncovaResult, String> {
    let a_levels = unique_levels(&a);
    let b_levels = unique_levels(&b);

    let n = y.len();
    let include_interaction = true;
    let layout = build_layout(a_levels.len(), b_levels.len(), include_interaction)?;

    // Center covariate for numerical stability. Keep original grand mean for reporting.
    let (cov_centered, cov_grand_mean) = mean_center(&cov);

    let x_full = build_design_two_way(&a, &b, &cov_centered, &a_levels, &b_levels, include_interaction)?;
    let m_full = x_full.ncols();
    if n <= m_full {
        return Err("two_way_ancova: need n > number_of_parameters".to_string());
    }

    let y_arr = Array1::<f64>::from(y.clone());
    let (b_full, _se_full, _t_full, resid_full) = solve_ols(&y_arr, &x_full, Some(SolveMethod::QR), None);
    let rss_full = rss(&resid_full);

    let df_error = n - m_full;
    let ms_error = rss_full / df_error as f64;

    let a_df = layout.a_len;
    let b_df = layout.b_len;
    let ab_df = layout.ab_len;

    let mut cols_full_no_ab: Vec<usize> = Vec::new();
    cols_full_no_ab.push(layout.intercept);
    for j in 0..a_df {
        cols_full_no_ab.push(layout.a_start + j);
    }
    for j in 0..b_df {
        cols_full_no_ab.push(layout.b_start + j);
    }
    cols_full_no_ab.push(layout.cov_col);
    let x_no_interaction = select_columns(&x_full, &cols_full_no_ab)?;
    let (.., resid_no_interaction) = {
        let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_no_interaction, Some(SolveMethod::QR), None);
        (b2, se2, t2, resid2)
    };
    let rss_no_interaction = rss(&resid_no_interaction);
    let mut effect_ab = effect_test(rss_no_interaction, rss_full, ab_df, df_error)?;

    let mut cols_no_a: Vec<usize> = Vec::new();
    cols_no_a.push(layout.intercept);
    for j in 0..b_df {
        cols_no_a.push(layout.b_start + j);
    }
    for j in 0..ab_df {
        cols_no_a.push(layout.ab_start + j);
    }
    cols_no_a.push(layout.cov_col);
    let x_no_a = select_columns(&x_full, &cols_no_a)?;
    let (.., resid_no_a) = {
        let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_no_a, Some(SolveMethod::QR), None);
        (b2, se2, t2, resid2)
    };
    let rss_no_a = rss(&resid_no_a);
    let mut effect_a = effect_test(rss_no_a, rss_full, a_df, df_error)?;

    let mut cols_no_b: Vec<usize> = Vec::new();
    cols_no_b.push(layout.intercept);
    for j in 0..a_df {
        cols_no_b.push(layout.a_start + j);
    }
    for j in 0..ab_df {
        cols_no_b.push(layout.ab_start + j);
    }
    cols_no_b.push(layout.cov_col);
    let x_no_b = select_columns(&x_full, &cols_no_b)?;
    let (.., resid_no_b) = {
        let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_no_b, Some(SolveMethod::QR), None);
        (b2, se2, t2, resid2)
    };
    let rss_no_b = rss(&resid_no_b);
    let mut effect_b = effect_test(rss_no_b, rss_full, b_df, df_error)?;

    let mut cols_no_cov: Vec<usize> = Vec::new();
    cols_no_cov.push(layout.intercept);
    for j in 0..a_df {
        cols_no_cov.push(layout.a_start + j);
    }
    for j in 0..b_df {
        cols_no_cov.push(layout.b_start + j);
    }
    for j in 0..ab_df {
        cols_no_cov.push(layout.ab_start + j);
    }
    let x_no_cov = select_columns(&x_full, &cols_no_cov)?;
    let (.., resid_no_cov) = {
        let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_no_cov, Some(SolveMethod::QR), None);
        (b2, se2, t2, resid2)
    };
    let rss_no_cov = rss(&resid_no_cov);
    let mut effect_covariate = effect_test(rss_no_cov, rss_full, 1, df_error)?;

    let grand_mean = mean(&y);
    let ss_total: f64 = y.iter().map(|yi| (yi - grand_mean).powi(2)).sum();

    let r_squared = if ss_total.is_finite() && ss_total > 0.0 {
        1.0 - (rss_full / ss_total)
    } else {
        f64::NAN
    };
    let adj_r_squared = if r_squared.is_finite() && (n as i64 - 1) > 0 && (df_error as i64) > 0 {
        1.0 - (1.0 - r_squared) * ((n - 1) as f64 / df_error as f64)
    } else {
        f64::NAN
    };
    let residual_sd = if ms_error.is_finite() && ms_error >= 0.0 { ms_error.sqrt() } else { f64::NAN };
    let cov_beta = *b_full.to_vec().last().unwrap_or(&f64::NAN);

    let df_model = m_full - 1;
    let ss_model = ss_total - rss_full;
    let model_f = if df_model > 0 && ms_error.is_finite() && ms_error > 0.0 {
        (ss_model / df_model as f64) / ms_error
    } else {
        f64::NAN
    };
    let model_p_value = if model_f.is_finite() && df_model > 0 {
        let f_dist = FisherSnedecor::new(df_model as f64, df_error as f64)
            .map_err(|e| format!("two_way_ancova: failed to create overall F distribution: {e}"))?;
        clamp01(1.0 - f_dist.cdf(model_f))
    } else {
        f64::NAN
    };

    effect_a = with_effect_sizes(effect_a, rss_full, ss_total);
    effect_b = with_effect_sizes(effect_b, rss_full, ss_total);
    effect_ab = with_effect_sizes(effect_ab, rss_full, ss_total);
    effect_covariate = with_effect_sizes(effect_covariate, rss_full, ss_total);

    Ok(TwoWayAncovaResult {
        factor_coding: "dummy_treatment".to_string(),
        factor_a_levels: a_levels.clone(),
        factor_b_levels: b_levels.clone(),
        factor_a_reference_level: a_levels
            .first()
            .cloned()
            .unwrap_or_else(|| "".to_string()),
        factor_b_reference_level: b_levels
            .first()
            .cloned()
            .unwrap_or_else(|| "".to_string()),
        covariate_centered: true,
        effect_a,
        effect_b,
        effect_ab,
        effect_covariate,
        ss_error: rss_full,
        df_error,
        ms_error,
        ss_total,
        df_total: n - 1,
        total_n: n,
        grand_mean,
        covariate_grand_mean: cov_grand_mean,
        coefficients: b_full.to_vec(),
        residuals: resid_full.to_vec(),

        r_squared,
        adj_r_squared,
        residual_sd,
        covariate_beta: cov_beta,
        model_f,
        model_df1: df_model,
        model_df2: df_error,
        model_p_value,
    })
}

#[wasm_bindgen]
pub fn two_way_ancova(
    factor_a_js: JsValue,
    factor_b_js: JsValue,
    covariate_js: JsValue,
    numeric_js: JsValue,
) -> Result<JsValue, JsValue> {
    let factor_a: Vec<String> = serde_wasm_bindgen::from_value(factor_a_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor A: {e}")))?;

    let factor_b: Vec<String> = serde_wasm_bindgen::from_value(factor_b_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor B: {e}")))?;

    let covariate_values: Vec<f64> = serde_wasm_bindgen::from_value(covariate_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse covariate: {e}")))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {e}")))?;

    let (a, b, cov, y) = prepare_data(&factor_a, &factor_b, &covariate_values, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;

    let result = perform_two_way_ancova(a, b, cov, y)
        .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {e}")))
}
