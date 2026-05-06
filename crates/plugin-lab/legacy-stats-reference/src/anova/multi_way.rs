use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};
use std::collections::BTreeSet;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

use ndarray::{Array1, Array2, Axis};

use crate::linear_regression::least_squares::{solve_ols, SolveMethod};

use super::one_way::{PostHocComparison, PostHocMethod};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MultiWayMainEffectPostHocResult {
    pub target_factor_index: usize,
    pub target_factor_name: String,
    pub method: PostHocMethod,
    pub alpha: f64,
    pub df_error: usize,
    pub comparisons_count: usize,
    pub comparisons: Vec<PostHocComparison>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SimpleEffectsSliceResult {
    pub within_level: String,
    pub df_error: usize,
    pub comparisons_count: usize,
    pub comparisons: Vec<PostHocComparison>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MultiWaySimpleEffectsPostHocResult {
    pub effect_factor_index: usize,
    pub effect_factor_name: String,
    pub within_factor_index: usize,
    pub within_factor_name: String,
    pub method: PostHocMethod,
    pub alpha: f64,
    pub slices: Vec<SimpleEffectsSliceResult>,
}

fn parse_posthoc_method(method: &str) -> Result<PostHocMethod, String> {
    match method.trim().to_lowercase().as_str() {
        "holm" => Ok(PostHocMethod::Holm),
        "bonferroni" => Ok(PostHocMethod::Bonferroni),
        other => Err(format!("不支持的事后检验方法: {}", other)),
    }
}

fn adjust_pvalues(method: PostHocMethod, p_raw: &[f64]) -> Vec<f64> {
    let m = p_raw.len();
    if m == 0 {
        return Vec::new();
    }

    match method {
        PostHocMethod::Bonferroni => p_raw
            .iter()
            .map(|p| (p * m as f64).min(1.0))
            .collect(),
        PostHocMethod::Holm => {
            let mut indexed: Vec<(usize, f64)> = p_raw.iter().cloned().enumerate().collect();
            indexed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));

            let mut adj_sorted = vec![0.0; m];
            for (rank, (_, p)) in indexed.iter().enumerate() {
                let factor = (m - rank) as f64;
                adj_sorted[rank] = (p * factor).min(1.0);
            }

            for i in 1..m {
                if adj_sorted[i] < adj_sorted[i - 1] {
                    adj_sorted[i] = adj_sorted[i - 1];
                }
            }

            let mut out = vec![0.0; m];
            for (rank, (orig_idx, _)) in indexed.iter().enumerate() {
                out[*orig_idx] = adj_sorted[rank];
            }
            out
        }
    }
}

fn clamp_p(x: f64) -> f64 {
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

fn compute_one_way_ms_within_and_group_means(
    group_values: &[String],
    numeric_values: &[f64],
) -> Result<(f64, usize, Vec<(String, f64, usize)>), String> {
    if group_values.len() != numeric_values.len() {
        return Err("分组变量和数值变量的长度不一致".to_string());
    }

    let mut groups: HashMap<String, Vec<f64>> = HashMap::new();
    for (g, y) in group_values.iter().zip(numeric_values.iter()) {
        if y.is_nan() {
            continue;
        }
        groups.entry(g.clone()).or_insert_with(Vec::new).push(*y);
    }

    if groups.len() < 2 {
        return Err("至少需要2个组才能进行方差分析".to_string());
    }

    let mut total_n = 0usize;
    let mut grand_sum = 0.0;
    let mut group_means: Vec<(String, f64, usize)> = Vec::with_capacity(groups.len());
    for (name, vals) in &groups {
        if vals.is_empty() {
            continue;
        }
        let n = vals.len();
        let sum: f64 = vals.iter().sum();
        let mean = sum / n as f64;
        total_n += n;
        grand_sum += sum;
        group_means.push((name.clone(), mean, n));
    }
    if total_n == 0 {
        return Err("没有有效数据".to_string());
    }
    let grand_mean = grand_sum / total_n as f64;

    let mut ss_total = 0.0;
    let mut ss_between = 0.0;
    for (name, vals) in &groups {
        let n = vals.len();
        if n == 0 {
            continue;
        }
        let sum: f64 = vals.iter().sum();
        let mean = sum / n as f64;
        ss_between += n as f64 * (mean - grand_mean).powi(2);
        ss_total += vals.iter().map(|v| (v - grand_mean).powi(2)).sum::<f64>();
    }
    let ss_within = ss_total - ss_between;

    let k = groups.len();
    let df_within = total_n.saturating_sub(k);
    if df_within == 0 {
        return Err("组内自由度为 0，无法进行事后检验".to_string());
    }

    let ms_within = ss_within / df_within as f64;
    if !(ms_within.is_finite() && ms_within > 0.0) {
        return Err("组内均方非正，无法进行事后检验".to_string());
    }

    group_means.sort_by(|a, b| a.0.cmp(&b.0));
    Ok((ms_within, df_within, group_means))
}

fn build_posthoc_comparisons(
    means: &[(String, f64, usize)],
    ms_error: f64,
    df_error: usize,
    method: PostHocMethod,
    alpha: f64,
) -> Result<Vec<PostHocComparison>, String> {
    if !(0.0 < alpha && alpha < 1.0) {
        return Err("alpha 必须在 (0, 1) 之间".to_string());
    }
    if df_error == 0 {
        return Err("误差自由度为 0，无法进行事后检验".to_string());
    }
    if !(ms_error.is_finite() && ms_error > 0.0) {
        return Err("误差均方非正，无法进行事后检验".to_string());
    }
    if means.len() < 2 {
        return Err("至少需要 2 个水平才能进行事后检验".to_string());
    }

    let df = df_error as f64;
    let t_dist = StudentsT::new(0.0, 1.0, df)
        .map_err(|e| format!("创建 t 分布失败: {}", e))?;

    let mut comparisons: Vec<PostHocComparison> = Vec::new();
    let mut p_raw: Vec<f64> = Vec::new();

    for i in 0..means.len() {
        for j in (i + 1)..means.len() {
            let (li, mi, ni) = &means[i];
            let (lj, mj, nj) = &means[j];

            let diff = *mi - *mj;
            let se = (ms_error * (1.0 / *ni as f64 + 1.0 / *nj as f64)).sqrt();
            let t_statistic = if se == 0.0 { 0.0 } else { diff / se };

            let p = if se == 0.0 {
                if diff == 0.0 { 1.0 } else { 0.0 }
            } else {
                let t_abs = t_statistic.abs();
                let cdf = t_dist.cdf(t_abs);
                clamp_p(2.0 * (1.0 - cdf))
            };

            p_raw.push(p);
            comparisons.push(PostHocComparison {
                group_i: li.clone(),
                group_j: lj.clone(),
                mean_i: *mi,
                mean_j: *mj,
                n_i: *ni,
                n_j: *nj,
                diff,
                se,
                t_statistic,
                p_raw: p,
                p_adj: p,
                reject: false,
            });
        }
    }

    let p_adj = adjust_pvalues(method, &p_raw);
    for (idx, adj) in p_adj.into_iter().enumerate() {
        comparisons[idx].p_adj = adj;
        comparisons[idx].reject = adj < alpha;
    }

    Ok(comparisons)
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MultiWayTermResult {
    pub source: String,
    pub ss: f64,
    pub df: usize,
    pub ms: f64,
    pub f: f64,
    pub p_value: f64,
    pub eta_sq_partial: f64,
    pub eta_sq: f64,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct MultiWayModelSummary {
    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,
    pub ss_total: f64,
    pub df_total: usize,
    pub total_n: usize,
    pub grand_mean: f64,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub model_f: f64,
    pub model_df1: usize,
    pub model_df2: usize,
    pub model_p_value: f64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MultiWayAnovaResult {
    pub factor_coding: String,
    pub factor_names: Vec<String>,
    pub factor_levels: Vec<Vec<String>>,
    pub reference_levels: Vec<String>,
    pub interactions: Vec<(usize, usize)>,

    pub full_model: MultiWayModelSummary,
    pub no_interaction_model: Option<MultiWayModelSummary>,
    pub interaction_overall: Option<MultiWayTermResult>,

    pub terms: Vec<MultiWayTermResult>,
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

fn unique_levels(values: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = values.iter().cloned().collect();
    set.into_iter().collect()
}

fn select_columns(x: &Array2<f64>, cols: &[usize]) -> Result<Array2<f64>, String> {
    if cols.is_empty() {
        return Err("multi_way_anova: reduced model has 0 columns".to_string());
    }
    if cols.iter().any(|&c| c >= x.ncols()) {
        return Err("multi_way_anova: column index out of range".to_string());
    }
    Ok(x.select(Axis(1), cols))
}

fn effect_test(
    rss_reduced: f64,
    rss_full: f64,
    df1: usize,
    df2: usize,
) -> Result<(f64, f64, f64, f64), String> {
    if df1 == 0 {
        return Err("multi_way_anova: df1 must be > 0".to_string());
    }
    if df2 == 0 {
        return Err("multi_way_anova: df2 must be > 0".to_string());
    }
    if !rss_reduced.is_finite() || !rss_full.is_finite() {
        return Err("multi_way_anova: RSS must be finite".to_string());
    }
    if rss_reduced < rss_full {
        return Err("multi_way_anova: reduced RSS must be >= full RSS".to_string());
    }

    let ss = rss_reduced - rss_full;
    let ms = ss / df1 as f64;
    let ms_error = rss_full / df2 as f64;
    if ms_error == 0.0 {
        return Err("multi_way_anova: ms_error is 0".to_string());
    }
    let f = ms / ms_error;

    let f_dist = FisherSnedecor::new(df1 as f64, df2 as f64)
        .map_err(|e| format!("multi_way_anova: failed to create F distribution: {e}"))?;
    let p_value = clamp01(1.0 - f_dist.cdf(f));

    Ok((ss, ms, f, p_value))
}

fn compute_model_summary(y: &[f64], rss_full: f64, df_error: usize, m_full: usize) -> Result<MultiWayModelSummary, String> {
    let n = y.len();
    if n == 0 {
        return Err("multi_way_anova: empty data".to_string());
    }

    let grand_mean = mean(y);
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

    let ms_error = rss_full / df_error as f64;

    let df_model = m_full.saturating_sub(1);
    let ss_model = ss_total - rss_full;
    let model_f = if df_model > 0 && ms_error.is_finite() && ms_error > 0.0 {
        (ss_model / df_model as f64) / ms_error
    } else {
        f64::NAN
    };

    let model_p_value = if model_f.is_finite() && df_model > 0 {
        let f_dist = FisherSnedecor::new(df_model as f64, df_error as f64)
            .map_err(|e| format!("multi_way_anova: failed to create overall F distribution: {e}"))?;
        clamp01(1.0 - f_dist.cdf(model_f))
    } else {
        f64::NAN
    };

    Ok(MultiWayModelSummary {
        ss_error: rss_full,
        df_error,
        ms_error,
        ss_total,
        df_total: n - 1,
        total_n: n,
        grand_mean,
        r_squared,
        adj_r_squared,
        model_f,
        model_df1: df_model,
        model_df2: df_error,
        model_p_value,
    })
}

fn compute_marginal_means_for_factor(
    factors: &[Vec<String>],
    y: &[f64],
    target_factor_index: usize,
    target_levels: &[String],
) -> Result<Vec<(String, f64, usize)>, String> {
    if target_factor_index >= factors.len() {
        return Err("target_factor_index out of range".to_string());
    }
    if factors[target_factor_index].len() != y.len() {
        return Err("factor length does not match y length".to_string());
    }

    let mut map: HashMap<String, (f64, usize)> = HashMap::new();
    for lvl in target_levels {
        map.insert(lvl.clone(), (0.0, 0));
    }

    for i in 0..y.len() {
        let yi = y[i];
        if yi.is_nan() {
            continue;
        }
        let lvl = &factors[target_factor_index][i];
        let entry = map.entry(lvl.clone()).or_insert((0.0, 0));
        entry.0 += yi;
        entry.1 += 1;
    }

    let mut out: Vec<(String, f64, usize)> = Vec::new();
    for lvl in target_levels {
        if let Some((sum, n)) = map.get(lvl) {
            if *n > 0 {
                out.push((lvl.clone(), *sum / *n as f64, *n));
            }
        }
    }
    Ok(out)
}

#[wasm_bindgen]
pub fn multi_way_main_effect_posthoc(
    factor_names_js: JsValue,
    factors_js: JsValue,
    numeric_js: JsValue,
    interactions_js: JsValue,
    target_factor_index: usize,
    method_js: JsValue,
    alpha: f64,
) -> Result<JsValue, JsValue> {
    let factor_names: Vec<String> = serde_wasm_bindgen::from_value(factor_names_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor names: {e}")))?;
    let factors: Vec<Vec<String>> = serde_wasm_bindgen::from_value(factors_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factors: {e}")))?;
    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {e}")))?;
    let interactions: Vec<(usize, usize)> = if interactions_js.is_null() || interactions_js.is_undefined() {
        Vec::new()
    } else {
        serde_wasm_bindgen::from_value(interactions_js)
            .map_err(|e| JsValue::from_str(&format!("Failed to parse interactions: {e}")))?
    };

    let method_str: String = serde_wasm_bindgen::from_value(method_js)
        .map_err(|e| JsValue::from_str(&format!("解析方法失败: {e}")))?;
    let method = parse_posthoc_method(&method_str)
        .map_err(|e| JsValue::from_str(&e))?;

    let anova = perform_multi_way_anova(factor_names.clone(), factors.clone(), numeric_values.clone(), interactions)
        .map_err(|e| JsValue::from_str(&e))?;

    if target_factor_index >= anova.factor_names.len() {
        return Err(JsValue::from_str("target_factor_index out of range"));
    }

    let means = compute_marginal_means_for_factor(
        &factors,
        &numeric_values,
        target_factor_index,
        &anova.factor_levels[target_factor_index],
    )
    .map_err(|e| JsValue::from_str(&e))?;

    let comparisons = build_posthoc_comparisons(
        &means,
        anova.full_model.ms_error,
        anova.full_model.df_error,
        method,
        alpha,
    )
    .map_err(|e| JsValue::from_str(&e))?;

    let out = MultiWayMainEffectPostHocResult {
        target_factor_index,
        target_factor_name: anova.factor_names[target_factor_index].clone(),
        method,
        alpha,
        df_error: anova.full_model.df_error,
        comparisons_count: comparisons.len(),
        comparisons,
    };

    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {e}")))
}

#[wasm_bindgen]
pub fn multi_way_simple_effects_posthoc(
    factor_names_js: JsValue,
    factors_js: JsValue,
    numeric_js: JsValue,
    effect_factor_index: usize,
    within_factor_index: usize,
    method_js: JsValue,
    alpha: f64,
) -> Result<JsValue, JsValue> {
    let factor_names: Vec<String> = serde_wasm_bindgen::from_value(factor_names_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor names: {e}")))?;
    let factors: Vec<Vec<String>> = serde_wasm_bindgen::from_value(factors_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factors: {e}")))?;
    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {e}")))?;

    if effect_factor_index >= factors.len() || within_factor_index >= factors.len() {
        return Err(JsValue::from_str("factor index out of range"));
    }
    if effect_factor_index == within_factor_index {
        return Err(JsValue::from_str("effect_factor_index and within_factor_index must be different"));
    }

    let method_str: String = serde_wasm_bindgen::from_value(method_js)
        .map_err(|e| JsValue::from_str(&format!("解析方法失败: {e}")))?;
    let method = parse_posthoc_method(&method_str)
        .map_err(|e| JsValue::from_str(&e))?;

    let within_levels = unique_levels(&factors[within_factor_index]);
    let mut slices: Vec<SimpleEffectsSliceResult> = Vec::new();

    for lvl in within_levels {
        let mut g: Vec<String> = Vec::new();
        let mut y: Vec<f64> = Vec::new();

        for i in 0..numeric_values.len() {
            let yi = numeric_values[i];
            if yi.is_nan() {
                continue;
            }
            if factors[within_factor_index][i] == lvl {
                g.push(factors[effect_factor_index][i].clone());
                y.push(yi);
            }
        }

        if g.is_empty() {
            continue;
        }

        let (ms_within, df_within, means) = match compute_one_way_ms_within_and_group_means(&g, &y) {
            Ok(v) => v,
            Err(_) => {
                continue;
            }
        };

        let comparisons = match build_posthoc_comparisons(&means, ms_within, df_within, method, alpha) {
            Ok(c) => c,
            Err(_) => {
                continue;
            }
        };

        slices.push(SimpleEffectsSliceResult {
            within_level: lvl,
            df_error: df_within,
            comparisons_count: comparisons.len(),
            comparisons,
        });
    }

    let out = MultiWaySimpleEffectsPostHocResult {
        effect_factor_index,
        effect_factor_name: factor_names
            .get(effect_factor_index)
            .cloned()
            .unwrap_or_else(|| format!("Factor[{effect_factor_index}]")),
        within_factor_index,
        within_factor_name: factor_names
            .get(within_factor_index)
            .cloned()
            .unwrap_or_else(|| format!("Factor[{within_factor_index}]")),
        method,
        alpha,
        slices,
    };

    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {e}")))
}

fn prepare_data(
    factors: &[Vec<String>],
    y: &[f64],
) -> Result<(Vec<Vec<String>>, Vec<f64>), String> {
    if factors.is_empty() {
        return Err("multi_way_anova: at least one factor is required".to_string());
    }
    let n = y.len();
    for (idx, f) in factors.iter().enumerate() {
        if f.len() != n {
            return Err(format!("multi_way_anova: factor[{idx}] length does not match y length"));
        }
    }

    let mut kept_y: Vec<f64> = Vec::new();
    let mut kept_factors: Vec<Vec<String>> = factors.iter().map(|_| Vec::new()).collect();

    for i in 0..n {
        let yi = y[i];
        if yi.is_nan() {
            continue;
        }
        kept_y.push(yi);
        for (j, f) in factors.iter().enumerate() {
            kept_factors[j].push(f[i].clone());
        }
    }

    if kept_y.is_empty() {
        return Err("multi_way_anova: no valid data".to_string());
    }

    Ok((kept_factors, kept_y))
}

fn build_design_matrix(
    factors: &[Vec<String>],
    levels: &[Vec<String>],
    interactions: &[(usize, usize)],
) -> Result<(Array2<f64>, Vec<Vec<usize>>, Vec<Vec<usize>>), String> {
    let n = factors[0].len();
    let p = factors.len();

    let mut factor_col_indices: Vec<Vec<usize>> = Vec::with_capacity(p);
    let mut factor_df: Vec<usize> = Vec::with_capacity(p);

    for lvls in levels {
        if lvls.len() < 2 {
            return Err("multi_way_anova: each factor must have at least 2 levels".to_string());
        }
        factor_df.push(lvls.len() - 1);
    }

    let mut interaction_col_indices: Vec<Vec<usize>> = Vec::with_capacity(interactions.len());

    let mut m = 1usize;
    for j in 0..p {
        let cols: Vec<usize> = (m..(m + factor_df[j])).collect();
        factor_col_indices.push(cols);
        m += factor_df[j];
    }

    for (a, b) in interactions {
        if *a >= p || *b >= p || a == b {
            return Err("multi_way_anova: invalid interaction pair".to_string());
        }
        let a_df = factor_df[*a];
        let b_df = factor_df[*b];
        let cols: Vec<usize> = (m..(m + a_df * b_df)).collect();
        interaction_col_indices.push(cols);
        m += a_df * b_df;
    }

    let mut x = Array2::<f64>::zeros((n, m));
    for i in 0..n {
        x[(i, 0)] = 1.0;
    }

    let mut dummy_cache: Vec<Vec<Vec<f64>>> = Vec::with_capacity(p);

    for j in 0..p {
        let df = factor_df[j];
        let mut dummy: Vec<Vec<f64>> = vec![vec![0.0; df]; n];
        for (k, lvl) in levels[j].iter().skip(1).enumerate() {
            let col_idx = factor_col_indices[j][k];
            for i in 0..n {
                let v = if &factors[j][i] == lvl { 1.0 } else { 0.0 };
                x[(i, col_idx)] = v;
                dummy[i][k] = v;
            }
        }
        dummy_cache.push(dummy);
    }

    for (int_idx, (a, b)) in interactions.iter().enumerate() {
        let a_df = factor_df[*a];
        let b_df = factor_df[*b];
        let mut base = interaction_col_indices[int_idx][0];
        for ja in 0..a_df {
            for jb in 0..b_df {
                let col = base;
                for i in 0..n {
                    x[(i, col)] = dummy_cache[*a][i][ja] * dummy_cache[*b][i][jb];
                }
                base += 1;
            }
        }
    }

    Ok((x, factor_col_indices, interaction_col_indices))
}

fn with_effect_sizes(mut term: MultiWayTermResult, ss_error: f64, ss_total: f64) -> MultiWayTermResult {
    if ss_error.is_finite() && ss_error > 0.0 && term.ss.is_finite() && term.ss >= 0.0 {
        term.eta_sq_partial = term.ss / (term.ss + ss_error);
    } else {
        term.eta_sq_partial = f64::NAN;
    }

    if ss_total.is_finite() && ss_total > 0.0 && term.ss.is_finite() && term.ss >= 0.0 {
        term.eta_sq = term.ss / ss_total;
    } else {
        term.eta_sq = f64::NAN;
    }

    term
}

fn perform_multi_way_anova(
    factor_names: Vec<String>,
    factors: Vec<Vec<String>>,
    y: Vec<f64>,
    interactions: Vec<(usize, usize)>,
) -> Result<MultiWayAnovaResult, String> {
    let (factors, y) = prepare_data(&factors, &y)?;
    let p = factors.len();

    if factor_names.len() != p {
        return Err("multi_way_anova: factor_names length must match factors length".to_string());
    }

    let mut factor_levels: Vec<Vec<String>> = Vec::with_capacity(p);
    let mut reference_levels: Vec<String> = Vec::with_capacity(p);

    for j in 0..p {
        let lvls = unique_levels(&factors[j]);
        if lvls.len() < 2 {
            return Err(format!("multi_way_anova: factor '{}' must have at least 2 levels", factor_names[j]));
        }
        reference_levels.push(lvls.first().cloned().unwrap_or_else(|| "".to_string()));
        factor_levels.push(lvls);
    }

    let (x_full, factor_cols, interaction_cols) = build_design_matrix(&factors, &factor_levels, &interactions)?;
    let m_full = x_full.ncols();
    let n = y.len();
    if n <= m_full {
        return Err("multi_way_anova: need n > number_of_parameters".to_string());
    }

    let y_arr = Array1::<f64>::from(y.clone());
    let (_b_full, _se_full, _t_full, resid_full) = solve_ols(&y_arr, &x_full, Some(SolveMethod::QR), None);
    let rss_full = rss(&resid_full);

    let df_error = n - m_full;
    if df_error == 0 {
        return Err("multi_way_anova: df_error is 0".to_string());
    }

    let full_model = compute_model_summary(&y, rss_full, df_error, m_full)?;

    let mut terms: Vec<MultiWayTermResult> = Vec::new();

    // Main effects (Type III / drop-one)
    for j in 0..p {
        let mut cols: Vec<usize> = Vec::new();
        cols.push(0);
        for k in 0..p {
            if k == j {
                continue;
            }
            cols.extend_from_slice(&factor_cols[k]);
        }
        for cols_int in &interaction_cols {
            cols.extend_from_slice(cols_int);
        }
        cols.sort_unstable();

        let x_reduced = select_columns(&x_full, &cols)?;
        let (.., resid_reduced) = {
            let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_reduced, Some(SolveMethod::QR), None);
            (b2, se2, t2, resid2)
        };
        let rss_reduced = rss(&resid_reduced);

        let df1 = factor_cols[j].len();
        let (ss, ms, f, p_value) = effect_test(rss_reduced, rss_full, df1, df_error)?;
        let term = MultiWayTermResult {
            source: factor_names[j].clone(),
            ss,
            df: df1,
            ms,
            f,
            p_value,
            eta_sq_partial: f64::NAN,
            eta_sq: f64::NAN,
        };
        terms.push(with_effect_sizes(term, rss_full, full_model.ss_total));
    }

    // Interaction effects (Type III / drop-one)
    for (idx, (a, b)) in interactions.iter().enumerate() {
        let mut cols: Vec<usize> = Vec::new();
        cols.push(0);
        for k in 0..p {
            cols.extend_from_slice(&factor_cols[k]);
        }
        for (j, cols_int) in interaction_cols.iter().enumerate() {
            if j == idx {
                continue;
            }
            cols.extend_from_slice(cols_int);
        }
        cols.sort_unstable();

        let x_reduced = select_columns(&x_full, &cols)?;
        let (.., resid_reduced) = {
            let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_reduced, Some(SolveMethod::QR), None);
            (b2, se2, t2, resid2)
        };
        let rss_reduced = rss(&resid_reduced);

        let df1 = interaction_cols[idx].len();
        let (ss, ms, f, p_value) = effect_test(rss_reduced, rss_full, df1, df_error)?;
        let term = MultiWayTermResult {
            source: format!("{} × {}", factor_names[*a], factor_names[*b]),
            ss,
            df: df1,
            ms,
            f,
            p_value,
            eta_sq_partial: f64::NAN,
            eta_sq: f64::NAN,
        };
        terms.push(with_effect_sizes(term, rss_full, full_model.ss_total));
    }

    // Overall comparison: remove all interactions
    let (no_interaction_model, interaction_overall) = if !interaction_cols.is_empty() {
        let mut cols_no_interaction: Vec<usize> = Vec::new();
        cols_no_interaction.push(0);
        for k in 0..p {
            cols_no_interaction.extend_from_slice(&factor_cols[k]);
        }
        cols_no_interaction.sort_unstable();

        let x_no_interaction = select_columns(&x_full, &cols_no_interaction)?;
        let (.., resid_no_interaction) = {
            let (b2, se2, t2, resid2) = solve_ols(&y_arr, &x_no_interaction, Some(SolveMethod::QR), None);
            (b2, se2, t2, resid2)
        };
        let rss_no_interaction = rss(&resid_no_interaction);
        let m_no_interaction = x_no_interaction.ncols();
        if n <= m_no_interaction {
            return Err("multi_way_anova: need n > number_of_parameters (no_interaction model)".to_string());
        }
        let df_error_no_interaction = n - m_no_interaction;
        if df_error_no_interaction == 0 {
            return Err("multi_way_anova: df_error_no_interaction is 0".to_string());
        }

        let model = compute_model_summary(&y, rss_no_interaction, df_error_no_interaction, m_no_interaction)?;

        let df1 = interaction_cols.iter().map(|c| c.len()).sum::<usize>();
        let (ss, ms, f, p_value) = effect_test(rss_no_interaction, rss_full, df1, df_error)?;
        let term = MultiWayTermResult {
            source: "All Interactions".to_string(),
            ss,
            df: df1,
            ms,
            f,
            p_value,
            eta_sq_partial: f64::NAN,
            eta_sq: f64::NAN,
        };
        (Some(model), Some(with_effect_sizes(term, rss_full, full_model.ss_total)))
    } else {
        (None, None)
    };

    Ok(MultiWayAnovaResult {
        factor_coding: "dummy_treatment".to_string(),
        factor_names,
        factor_levels,
        reference_levels,
        interactions,
        full_model,
        no_interaction_model,
        interaction_overall,
        terms,
    })
}

#[wasm_bindgen]
pub fn multi_way_anova(
    factor_names_js: JsValue,
    factors_js: JsValue,
    numeric_js: JsValue,
    interactions_js: JsValue,
) -> Result<JsValue, JsValue> {
    let factor_names: Vec<String> = serde_wasm_bindgen::from_value(factor_names_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor names: {e}")))?;

    let factors: Vec<Vec<String>> = serde_wasm_bindgen::from_value(factors_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factors: {e}")))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {e}")))?;

    let interactions: Vec<(usize, usize)> = if interactions_js.is_null() || interactions_js.is_undefined() {
        Vec::new()
    } else {
        serde_wasm_bindgen::from_value(interactions_js)
            .map_err(|e| JsValue::from_str(&format!("Failed to parse interactions: {e}")))?
    };

    let result = perform_multi_way_anova(factor_names, factors, numeric_values, interactions)
        .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {e}")))
}
