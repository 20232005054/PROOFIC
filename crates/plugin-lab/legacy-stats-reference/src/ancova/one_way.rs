use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, FisherSnedecor};
use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

use ndarray::{Array1, Array2};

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
pub struct AdjustedGroupMean {
    pub group_name: String,
    pub n: usize,
    pub covariate_mean: f64,
    pub adjusted_mean: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct OneWayAncovaResult {
    pub factor_coding: String,
    pub group_levels: Vec<String>,
    pub group_reference_level: String,
    pub covariate_centered: bool,

    pub group_effect: AncovaEffectResult,
    pub covariate_effect: AncovaEffectResult,

    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,

    pub ss_total: f64,
    pub df_total: usize,

    pub total_n: usize,
    pub grand_mean: f64,
    pub covariate_grand_mean: f64,

    pub adjusted_group_means: Vec<AdjustedGroupMean>,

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

fn build_design_one_way(group: &[String], cov: &[f64], levels: &[String]) -> Result<(Array2<f64>, Vec<String>), String> {
    if levels.len() < 2 {
        return Err("one_way_ancova: need at least 2 group levels".to_string());
    }

    let n = group.len();
    let k = levels.len();
    let m = 1 + (k - 1) + 1;

    let mut x = Array2::<f64>::zeros((n, m));
    let mut col_names: Vec<String> = Vec::with_capacity(m);

    col_names.push("(Intercept)".to_string());
    for j in 1..m {
        x[(0, j)] = 0.0;
    }

    for i in 0..n {
        x[(i, 0)] = 1.0;
    }

    for (j, lvl) in levels.iter().skip(1).enumerate() {//做了dummy编码
        col_names.push(format!("group:{}", lvl));
        let col = 1 + j;
        for i in 0..n {
            x[(i, col)] = if &group[i] == lvl { 1.0 } else { 0.0 };
        }
    }

    col_names.push("covariate".to_string());
    let cov_col = m - 1;
    for i in 0..n {
        x[(i, cov_col)] = cov[i];
    }

    Ok((x, col_names))
}

fn build_design_intercept_cov(cov: &[f64]) -> Array2<f64> {
    let n = cov.len();
    let mut x = Array2::<f64>::zeros((n, 2));
    for i in 0..n {
        x[(i, 0)] = 1.0;
        x[(i, 1)] = cov[i];
    }
    x
}

fn build_design_intercept_group(group: &[String], levels: &[String]) -> Result<Array2<f64>, String> {
    if levels.len() < 2 {
        return Err("one_way_ancova: need at least 2 group levels".to_string());
    }
    let n = group.len();
    let k = levels.len();
    let m = 1 + (k - 1);

    let mut x = Array2::<f64>::zeros((n, m));
    for i in 0..n {
        x[(i, 0)] = 1.0;
    }
    for (j, lvl) in levels.iter().skip(1).enumerate() {
        let col = 1 + j;
        for i in 0..n {
            x[(i, col)] = if &group[i] == lvl { 1.0 } else { 0.0 };
        }
    }
    Ok(x)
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

fn prepare_data(group_values: &[String], covariate_values: &[f64], numeric_values: &[f64]) -> Result<(Vec<String>, Vec<f64>, Vec<f64>), String> {
    if group_values.len() != covariate_values.len() || group_values.len() != numeric_values.len() {
        return Err("one_way_ancova: all input arrays must have the same length".to_string());
    }

    let mut g: Vec<String> = Vec::new();
    let mut c: Vec<f64> = Vec::new();
    let mut y: Vec<f64> = Vec::new();

    for i in 0..group_values.len() {
        let yi = numeric_values[i];
        let ci = covariate_values[i];
        if yi.is_nan() || ci.is_nan() {
            continue;
        }
        g.push(group_values[i].clone());
        c.push(ci);
        y.push(yi);
    }

    if g.len() < 3 {
        return Err("one_way_ancova: not enough valid observations".to_string());
    }

    Ok((g, c, y))
}

fn perform_one_way_ancova(group: Vec<String>, cov: Vec<f64>, y: Vec<f64>) -> Result<OneWayAncovaResult, String> {
    let levels = unique_levels(&group);//自变量水平
    if levels.len() < 2 {
        return Err("one_way_ancova: need at least 2 group levels".to_string());
    }

    let n = y.len();

    // Center covariate for numerical stability. Keep the original grand mean for reporting.
    let (cov_centered, cov_grand_mean) = mean_center(&cov);

    let (x_full, _col_names) = build_design_one_way(&group, &cov_centered, &levels)?;//构建自变量矩阵
    let m_full = x_full.ncols();
    if n <= m_full {
        return Err("one_way_ancova: need n > number_of_parameters".to_string());
    }
    
    //拟合完整模型，得到rss_full与误差自由度
    let y_arr = Array1::<f64>::from(y.clone());

    let (b_full, _se_full, _t_full, resid_full) = solve_ols(&y_arr, &x_full, Some(SolveMethod::QR), None);
    let rss_full = rss(&resid_full);

    let df_error = n - m_full;
    let ms_error = rss_full / df_error as f64;
    
    //组效应检验
    let x_reduced_group = build_design_intercept_cov(&cov_centered);
    let (.., resid_reduced_group) = {
        let (b, se, t, resid) = solve_ols(&y_arr, &x_reduced_group, Some(SolveMethod::QR), None);
        (b, se, t, resid)
    };
    let rss_reduced_group = rss(&resid_reduced_group);
    let df_group = levels.len() - 1;
    let mut group_effect = effect_test(rss_reduced_group, rss_full, df_group, df_error)?;
    
    //协变量效应检验
    let x_reduced_cov = build_design_intercept_group(&group, &levels)?;
    let (.., resid_reduced_cov) = {
        let (b, se, t, resid) = solve_ols(&y_arr, &x_reduced_cov, Some(SolveMethod::QR), None);
        (b, se, t, resid)
    };
    let rss_reduced_cov = rss(&resid_reduced_cov);
    let mut covariate_effect = effect_test(rss_reduced_cov, rss_full, 1, df_error)?;
    
    //计算总体均值与总平方和SST
    let grand_mean = mean(&y);

    let ss_total: f64 = y.iter().map(|yi| (yi - grand_mean).powi(2)).sum();

    group_effect = with_effect_sizes(group_effect, rss_full, ss_total);
    covariate_effect = with_effect_sizes(covariate_effect, rss_full, ss_total);
    
    //调整均值
    let mut per_group: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    let mut per_group_cov: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for i in 0..n {
        let g = &group[i];
        per_group.entry(g.clone()).and_modify(|e| {
            e.0 += 1;
            e.1 += y[i];
        }).or_insert((1, y[i]));

        per_group_cov.entry(g.clone()).and_modify(|e| {
            e.0 += 1;
            e.1 += cov[i];
        }).or_insert((1, cov[i]));
    }

    let mut adjusted_group_means: Vec<AdjustedGroupMean> = Vec::with_capacity(levels.len());

    let b_vec = b_full.to_vec();
    let intercept = b_vec[0];
    let cov_beta = *b_vec.last().unwrap();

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

    // Overall model F: compare intercept-only vs full model.
    let df_model = m_full - 1;
    let ss_model = ss_total - rss_full;
    let model_f = if df_model > 0 && ms_error.is_finite() && ms_error > 0.0 {
        (ss_model / df_model as f64) / ms_error
    } else {
        f64::NAN
    };
    let model_p_value = if model_f.is_finite() && df_model > 0 {
        let f_dist = FisherSnedecor::new(df_model as f64, df_error as f64)
            .map_err(|e| format!("one_way_ancova: failed to create overall F distribution: {e}"))?;
        clamp01(1.0 - f_dist.cdf(model_f))
    } else {
        f64::NAN
    };

    for (idx, lvl) in levels.iter().enumerate() {
        let (n_g, sum_y) = per_group.get(lvl).cloned().unwrap_or((0, 0.0));
        let (n_c, sum_c) = per_group_cov.get(lvl).cloned().unwrap_or((0, 0.0));
        if n_g == 0 || n_c == 0 {
            continue;
        }
        let cov_mean_g = sum_c / n_c as f64;

        let dummy_effect = if idx == 0 {
            0.0
        } else {
            let col = idx;
            b_vec[col]
        };

        // Since covariate is mean-centered by cov_grand_mean, predicting at the grand mean means cov_centered = 0.
        let adjusted = intercept + dummy_effect;
        adjusted_group_means.push(AdjustedGroupMean {
            group_name: lvl.clone(),
            n: n_g,
            covariate_mean: cov_mean_g,
            adjusted_mean: adjusted,
        });
    }

    Ok(OneWayAncovaResult {
        factor_coding: "dummy_treatment".to_string(),
        group_levels: levels.clone(),
        group_reference_level: levels
            .first()
            .cloned()
            .unwrap_or_else(|| "".to_string()),
        covariate_centered: true,
        group_effect,
        covariate_effect,
        ss_error: rss_full,
        df_error,
        ms_error,
        ss_total,
        df_total: n - 1,
        total_n: n,
        grand_mean,
        covariate_grand_mean: cov_grand_mean,
        adjusted_group_means,
        coefficients: b_vec,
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
pub fn one_way_ancova(group_values_js: JsValue, covariate_values_js: JsValue, numeric_values_js: JsValue) -> Result<JsValue, JsValue> {
    let group_values: Vec<String> = serde_wasm_bindgen::from_value(group_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析分组变量失败: {e}")))?;

    let covariate_values: Vec<f64> = serde_wasm_bindgen::from_value(covariate_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析协变量失败: {e}")))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析数值变量失败: {e}")))?;

    let (g, c, y) = prepare_data(&group_values, &covariate_values, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;

    let result = perform_one_way_ancova(g, c, y)
        .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("序列化结果失败: {e}")))
}
