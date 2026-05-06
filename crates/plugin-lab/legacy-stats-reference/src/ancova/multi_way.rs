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

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SlopeHeterogeneityTest {
    pub covariate_name: String,
    pub factor_name: String,
    pub effect: AncovaEffectResult,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MultiWayAncovaResult {
    pub factor_coding: String,
    pub factor_names: Vec<String>,
    pub factor_levels: Vec<Vec<String>>,
    pub factor_reference_levels: Vec<String>,
    pub covariate_names: Vec<String>,
    pub covariate_centered: bool,

    pub terms: Vec<TermResult>,

    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,

    pub ss_total: f64,
    pub df_total: usize,

    pub total_n: usize,
    pub grand_mean: f64,
    pub covariate_grand_means: Vec<f64>,

    pub coefficients: Vec<f64>,
    pub residuals: Vec<f64>,

    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub residual_sd: f64,
    pub model_f: f64,
    pub model_df1: usize,
    pub model_df2: usize,
    pub model_p_value: f64,

    pub slope_heterogeneity_tests: Vec<SlopeHeterogeneityTest>,
    pub slope_heterogeneity_overall: Option<AncovaEffectResult>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TermResult {
    pub source: String,
    pub effect: AncovaEffectResult,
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

fn select_columns(x: &Array2<f64>, cols: &[usize]) -> Result<Array2<f64>, String> {
    if cols.is_empty() {
        return Err("multi_way_ancova: reduced model has 0 columns".to_string());
    }
    if cols.iter().any(|&c| c >= x.ncols()) {
        return Err("multi_way_ancova: column index out of range".to_string());
    }
    Ok(x.select(Axis(1), cols))
}

#[derive(Debug, Clone)]
struct EffectBlock {
    name: String,
    cols: Vec<usize>,
}

fn prepare_data(
    factors: &[Vec<String>],
    covariates: &[Vec<f64>],
    y: &[f64],
) -> Result<(Vec<Vec<String>>, Vec<Vec<f64>>, Vec<f64>), String> {
    if factors.is_empty() {
        return Err("multi_way_ancova: need at least 1 factor".to_string());
    }
    let n = y.len();
    if factors.iter().any(|f| f.len() != n) {
        return Err("multi_way_ancova: all factor arrays must have the same length as numeric values".to_string());
    }
    if covariates.iter().any(|c| c.len() != n) {
        return Err("multi_way_ancova: all covariate arrays must have the same length as numeric values".to_string());
    }

    let mut kept_idx: Vec<usize> = Vec::new();
    'row: for i in 0..n {
        if y[i].is_nan() {
            continue;
        }
        for f in factors {
            let s = f[i].trim();
            if s.is_empty() || s == "Missing" {
                continue 'row;
            }
        }
        for c in covariates {
            if c[i].is_nan() {
                continue 'row;
            }
        }
        kept_idx.push(i);
    }

    if kept_idx.len() < 5 {
        return Err("multi_way_ancova: not enough valid observations".to_string());
    }

    let mut f_out: Vec<Vec<String>> = Vec::with_capacity(factors.len());
    for f in factors {
        let mut v: Vec<String> = Vec::with_capacity(kept_idx.len());
        for &i in &kept_idx {
            v.push(f[i].clone());
        }
        f_out.push(v);
    }

    let mut c_out: Vec<Vec<f64>> = Vec::with_capacity(covariates.len());
    for c in covariates {
        let mut v: Vec<f64> = Vec::with_capacity(kept_idx.len());
        for &i in &kept_idx {
            v.push(c[i]);
        }
        c_out.push(v);
    }

    let mut y_out: Vec<f64> = Vec::with_capacity(kept_idx.len());
    for &i in &kept_idx {
        y_out.push(y[i]);
    }

    Ok((f_out, c_out, y_out))
}

fn build_design_matrix(
    factor_names: &[String],
    factors: &[Vec<String>],
    covariate_names: &[String],
    covariates_centered: &[Vec<f64>],
    factor_interactions: &[(usize, usize)],
    include_slope_heterogeneity: bool,
) -> Result<(
    Array2<f64>,
    Vec<String>,
    Vec<Vec<String>>,
    Vec<String>,
    Vec<EffectBlock>,
    Vec<(usize, usize, EffectBlock)>,
    Option<EffectBlock>,
), String> {
    let k = factors.len();
    let p = covariates_centered.len();
    let n = factors[0].len();

    let mut levels_per_factor: Vec<Vec<String>> = Vec::with_capacity(k);
    let mut ref_levels: Vec<String> = Vec::with_capacity(k);

    let mut factor_dummy_cols: Vec<Vec<(String, Vec<f64>)>> = Vec::with_capacity(k);

    for (j, fvals) in factors.iter().enumerate() {
        let levels = unique_levels(fvals);
        if levels.len() < 2 {
            return Err(format!("multi_way_ancova: factor '{}' must have at least 2 levels", factor_names.get(j).cloned().unwrap_or_else(|| format!("factor_{j}"))));
        }
        let ref_level = levels.first().cloned().unwrap_or_else(|| "".to_string());
        levels_per_factor.push(levels.clone());
        ref_levels.push(ref_level);

        let mut dummies: Vec<(String, Vec<f64>)> = Vec::new();
        for lvl in levels.iter().skip(1) {
            let mut col: Vec<f64> = Vec::with_capacity(n);
            for i in 0..n {
                col.push(if &fvals[i] == lvl { 1.0 } else { 0.0 });
            }
            dummies.push((lvl.clone(), col));
        }
        factor_dummy_cols.push(dummies);
    }

    let mut col_names: Vec<String> = Vec::new();
    col_names.push("(Intercept)".to_string());

    let mut blocks: Vec<EffectBlock> = Vec::new();

    // Intercept col index 0
    let mut columns: Vec<Vec<f64>> = Vec::new();
    columns.push(vec![1.0; n]);

    // Main effects
    let mut factor_main_cols: Vec<Vec<usize>> = vec![Vec::new(); k];
    for j in 0..k {
        for (lvl, data) in factor_dummy_cols[j].iter() {
            let col_idx = columns.len();
            columns.push(data.clone());
            col_names.push(format!("{}:{}", factor_names[j], lvl));
            factor_main_cols[j].push(col_idx);
        }
        blocks.push(EffectBlock {
            name: factor_names[j].clone(),
            cols: factor_main_cols[j].clone(),
        });
    }

    // Factor × Factor interactions (dummy-by-dummy)
    let mut interaction_blocks: Vec<EffectBlock> = Vec::new();
    for &(a, b) in factor_interactions {
        if a >= k || b >= k || a == b {
            return Err("multi_way_ancova: factor interaction index out of range".to_string());
        }

        let mut cols_idx: Vec<usize> = Vec::new();
        for &ca in &factor_main_cols[a] {
            for &cb in &factor_main_cols[b] {
                let mut col: Vec<f64> = Vec::with_capacity(n);
                for i in 0..n {
                    col.push(columns[ca][i] * columns[cb][i]);
                }
                let col_idx = columns.len();
                columns.push(col);
                col_names.push(format!("{}×{}:{}:{}", factor_names[a], factor_names[b], col_names[ca], col_names[cb]));
                cols_idx.push(col_idx);
            }
        }

        let name = format!("{} × {}", factor_names[a], factor_names[b]);
        let block = EffectBlock { name, cols: cols_idx };
        interaction_blocks.push(block);
    }

    for b in &interaction_blocks {
        blocks.push(b.clone());
    }

    // Covariates
    let mut cov_cols: Vec<usize> = Vec::with_capacity(p);
    for ci in 0..p {
        let col_idx = columns.len();
        columns.push(covariates_centered[ci].clone());
        col_names.push(format!("cov:{}", covariate_names.get(ci).cloned().unwrap_or_else(|| format!("cov_{ci}"))));
        cov_cols.push(col_idx);

        blocks.push(EffectBlock {
            name: covariate_names.get(ci).cloned().unwrap_or_else(|| format!("cov_{ci}")),
            cols: vec![col_idx],
        });
    }

    // Slope heterogeneity: cov × factor (cov * factor dummy)
    let mut slope_blocks: Vec<(usize, usize, EffectBlock)> = Vec::new();
    let mut slope_overall_cols: Vec<usize> = Vec::new();

    if include_slope_heterogeneity {
        for ci in 0..p {
            for fj in 0..k {
                let mut cols_idx: Vec<usize> = Vec::new();
                for &fcol in &factor_main_cols[fj] {
                    let mut col: Vec<f64> = Vec::with_capacity(n);
                    for i in 0..n {
                        col.push(columns[cov_cols[ci]][i] * columns[fcol][i]);
                    }
                    let col_idx = columns.len();
                    columns.push(col);
                    col_names.push(format!("cov:{}×{}:{}", covariate_names[ci], factor_names[fj], col_names[fcol]));
                    cols_idx.push(col_idx);
                }

                let block = EffectBlock {
                    name: format!("{} × {}", covariate_names[ci], factor_names[fj]),
                    cols: cols_idx,
                };

                slope_overall_cols.extend(block.cols.iter().copied());
                slope_blocks.push((ci, fj, block));
            }
        }
    }

    let slope_overall_block = if include_slope_heterogeneity && !slope_overall_cols.is_empty() {
        Some(EffectBlock {
            name: "Slope Heterogeneity (All Cov×Factor)".to_string(),
            cols: slope_overall_cols,
        })
    } else {
        None
    };

    let m = columns.len();
    let mut x = Array2::<f64>::zeros((n, m));
    for j in 0..m {
        for i in 0..n {
            x[(i, j)] = columns[j][i];
        }
    }

    Ok((
        x,
        col_names,
        levels_per_factor,
        ref_levels,
        blocks,
        slope_blocks,
        slope_overall_block,
    ))
}

fn cols_except(total_cols: usize, drop: &[usize]) -> Vec<usize> {
    let mut drop_set = vec![false; total_cols];
    for &c in drop {
        if c < total_cols {
            drop_set[c] = true;
        }
    }

    let mut out: Vec<usize> = Vec::with_capacity(total_cols - drop.len());
    for c in 0..total_cols {
        if !drop_set[c] {
            out.push(c);
        }
    }
    out
}

fn perform_multi_way_ancova(
    factor_names: Vec<String>,
    factors: Vec<Vec<String>>,
    covariate_names: Vec<String>,
    covariates: Vec<Vec<f64>>,
    y: Vec<f64>,
    factor_interactions: Vec<(usize, usize)>,
    include_slope_heterogeneity: bool,
) -> Result<MultiWayAncovaResult, String> {
    let (factors_clean, covs_clean, y_clean) = prepare_data(&factors, &covariates, &y)?;

    let k = factors_clean.len();
    let p = covs_clean.len();
    if factor_names.len() != k {
        return Err("multi_way_ancova: factor_names length must match factors length".to_string());
    }
    if covariate_names.len() != p {
        return Err("multi_way_ancova: covariate_names length must match covariates length".to_string());
    }

    let n = y_clean.len();

    let mut cov_centered_all: Vec<Vec<f64>> = Vec::with_capacity(p);
    let mut cov_grand_means: Vec<f64> = Vec::with_capacity(p);
    for c in &covs_clean {
        let (cc, m) = mean_center(c);
        cov_centered_all.push(cc);
        cov_grand_means.push(m);
    }

    let (x_full, _col_names, levels, ref_levels, blocks, slope_blocks, slope_overall_block) = build_design_matrix(
        &factor_names,
        &factors_clean,
        &covariate_names,
        &cov_centered_all,
        &factor_interactions,
        include_slope_heterogeneity,
    )?;

    let m_full = x_full.ncols();
    if n <= m_full {
        return Err("multi_way_ancova: need n > number_of_parameters".to_string());
    }

    let y_arr = Array1::<f64>::from(y_clean.clone());
    let (b_full, _se_full, _t_full, resid_full) = solve_ols(&y_arr, &x_full, Some(SolveMethod::QR), None);
    let rss_full = rss(&resid_full);

    let df_error = n - m_full;
    let ms_error = rss_full / df_error as f64;

    let grand_mean = mean(&y_clean);
    let ss_total: f64 = y_clean.iter().map(|yi| (yi - grand_mean).powi(2)).sum();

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

    let df_model = m_full - 1;
    let ss_model = ss_total - rss_full;
    let model_f = if df_model > 0 && ms_error.is_finite() && ms_error > 0.0 {
        (ss_model / df_model as f64) / ms_error
    } else {
        f64::NAN
    };
    let model_p_value = if model_f.is_finite() && df_model > 0 {
        let f_dist = FisherSnedecor::new(df_model as f64, df_error as f64)
            .map_err(|e| format!("multi_way_ancova: failed to create overall F distribution: {e}"))?;
        clamp01(1.0 - f_dist.cdf(model_f))
    } else {
        f64::NAN
    };

    let mut terms: Vec<TermResult> = Vec::new();

    for blk in &blocks {
        if blk.cols.is_empty() {
            continue;
        }
        let keep = cols_except(m_full, &blk.cols);
        let x_red = select_columns(&x_full, &keep)?;
        let (.., resid_red) = {
            let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_red, Some(SolveMethod::QR), None);
            (b2, se2, t2, resid2)
        };
        let rss_red = rss(&resid_red);
        let mut eff = effect_test(rss_red, rss_full, blk.cols.len(), df_error)?;
        eff = with_effect_sizes(eff, rss_full, ss_total);
        terms.push(TermResult {
            source: blk.name.clone(),
            effect: eff,
        });
    }

    // Slope heterogeneity tests per cov×factor
    let mut slope_tests: Vec<SlopeHeterogeneityTest> = Vec::new();
    for (ci, fj, blk) in &slope_blocks {
        if blk.cols.is_empty() {
            continue;
        }
        let keep = cols_except(m_full, &blk.cols);
        let x_red = select_columns(&x_full, &keep)?;
        let (.., resid_red) = {
            let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_red, Some(SolveMethod::QR), None);
            (b2, se2, t2, resid2)
        };
        let rss_red = rss(&resid_red);
        let mut eff = effect_test(rss_red, rss_full, blk.cols.len(), df_error)?;
        eff = with_effect_sizes(eff, rss_full, ss_total);
        slope_tests.push(SlopeHeterogeneityTest {
            covariate_name: covariate_names[*ci].clone(),
            factor_name: factor_names[*fj].clone(),
            effect: eff,
        });
    }

    let slope_overall = if let Some(blk) = slope_overall_block {
        if blk.cols.is_empty() {
            None
        } else {
            let keep = cols_except(m_full, &blk.cols);
            let x_red = select_columns(&x_full, &keep)?;
            let (.., resid_red) = {
                let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_red, Some(SolveMethod::QR), None);
                (b2, se2, t2, resid2)
            };
            let rss_red = rss(&resid_red);
            let mut eff = effect_test(rss_red, rss_full, blk.cols.len(), df_error)?;
            eff = with_effect_sizes(eff, rss_full, ss_total);
            Some(eff)
        }
    } else {
        None
    };

    Ok(MultiWayAncovaResult {
        factor_coding: "dummy_treatment".to_string(),
        factor_names,
        factor_levels: levels,
        factor_reference_levels: ref_levels,
        covariate_names,
        covariate_centered: true,
        terms,
        ss_error: rss_full,
        df_error,
        ms_error,
        ss_total,
        df_total: n - 1,
        total_n: n,
        grand_mean,
        covariate_grand_means: cov_grand_means,
        coefficients: b_full.to_vec(),
        residuals: resid_full.to_vec(),
        r_squared,
        adj_r_squared,
        residual_sd,
        model_f,
        model_df1: df_model,
        model_df2: df_error,
        model_p_value,
        slope_heterogeneity_tests: slope_tests,
        slope_heterogeneity_overall: slope_overall,
    })
}

#[wasm_bindgen]
pub fn multi_way_ancova(
    factor_names_js: JsValue,
    factors_js: JsValue,
    covariate_names_js: JsValue,
    covariates_js: JsValue,
    numeric_values_js: JsValue,
    factor_interactions_js: JsValue,
    include_slope_heterogeneity: bool,
) -> Result<JsValue, JsValue> {
    let factor_names: Vec<String> = serde_wasm_bindgen::from_value(factor_names_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor names: {e}")))?;

    let factors: Vec<Vec<String>> = serde_wasm_bindgen::from_value(factors_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factors: {e}")))?;

    let covariate_names: Vec<String> = serde_wasm_bindgen::from_value(covariate_names_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse covariate names: {e}")))?;

    let covariates: Vec<Vec<f64>> = serde_wasm_bindgen::from_value(covariates_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse covariates: {e}")))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_values_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {e}")))?;

    let raw_pairs: Vec<Vec<usize>> = serde_wasm_bindgen::from_value(factor_interactions_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor interactions: {e}")))?;

    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for p in raw_pairs {
        if p.len() != 2 {
            return Err(JsValue::from_str("factor_interactions must be an array of pairs"));
        }
        pairs.push((p[0], p[1]));
    }

    let result = perform_multi_way_ancova(
        factor_names,
        factors,
        covariate_names,
        covariates,
        numeric_values,
        pairs,
        include_slope_heterogeneity,
    )
    .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {e}")))
}
