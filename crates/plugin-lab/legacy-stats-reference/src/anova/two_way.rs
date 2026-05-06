use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use std::collections::HashMap;
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};

use super::one_way::{PostHocComparison, PostHocMethod};

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum TwoWayPostHocTarget {
    FactorA,
    FactorB,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct TwoWayPostHocResult {
    pub target: TwoWayPostHocTarget,
    pub method: PostHocMethod,
    pub alpha: f64,
    pub df_error: usize,
    pub comparisons_count: usize,
    pub comparisons: Vec<PostHocComparison>,
}

// Cell statistics (each A×B combination)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CellStats {
    pub factor_a: String,
    pub factor_b: String,
    pub n: usize,
    pub mean: f64,
    pub sum: f64,
}

fn parse_posthoc_target(target: &str) -> Result<TwoWayPostHocTarget, String> {
    match target.trim().to_lowercase().as_str() {
        "a" | "factor_a" | "factor-a" => Ok(TwoWayPostHocTarget::FactorA),
        "b" | "factor_b" | "factor-b" => Ok(TwoWayPostHocTarget::FactorB),
        other => Err(format!("不支持的事后检验目标: {}", other)),
    }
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

fn perform_two_way_posthoc(
    anova: &TwoWayAnovaResult,
    target: TwoWayPostHocTarget,
    method: PostHocMethod,
    alpha: f64,
) -> Result<TwoWayPostHocResult, String> {
    if !(0.0 < alpha && alpha < 1.0) {
        return Err("alpha 必须在 (0, 1) 之间".to_string());
    }
    if anova.df_error == 0 {
        return Err("误差自由度为 0，无法进行事后检验".to_string());
    }
    if anova.ms_error <= 0.0 {
        return Err("误差均方非正，无法进行事后检验".to_string());
    }

    let means: &Vec<(String, f64, usize)> = match target {
        TwoWayPostHocTarget::FactorA => &anova.marginal_means_a,
        TwoWayPostHocTarget::FactorB => &anova.marginal_means_b,
    };

    if means.len() < 2 {
        return Err("至少需要 2 个水平才能进行事后检验".to_string());
    }

    let df_error = anova.df_error as f64;
    let t_dist = StudentsT::new(0.0, 1.0, df_error)
        .map_err(|e| format!("创建 t 分布失败: {}", e))?;

    let mut comparisons: Vec<PostHocComparison> = Vec::new();
    let mut p_raw: Vec<f64> = Vec::new();

    for i in 0..means.len() {
        for j in (i + 1)..means.len() {
            let (li, mi, ni) = &means[i];
            let (lj, mj, nj) = &means[j];

            let diff = *mi - *mj;
            let se = (anova.ms_error * (1.0 / *ni as f64 + 1.0 / *nj as f64)).sqrt();
            let t_statistic = if se == 0.0 { 0.0 } else { diff / se };

            let p = if se == 0.0 {
                if diff == 0.0 { 1.0 } else { 0.0 }
            } else {
                let t_abs = t_statistic.abs();
                let cdf = t_dist.cdf(t_abs);
                (2.0 * (1.0 - cdf)).max(0.0).min(1.0)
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

    Ok(TwoWayPostHocResult {
        target,
        method,
        alpha,
        df_error: anova.df_error,
        comparisons_count: comparisons.len(),
        comparisons,
    })
}

// Two-way ANOVA result
#[derive(Serialize, Deserialize, Debug)]
pub struct TwoWayAnovaResult {
    // Factor A effects
    pub ss_a: f64,
    pub df_a: usize,
    pub ms_a: f64,
    pub f_a: f64,
    pub p_a: f64,
    
    // Factor B effects
    pub ss_b: f64,
    pub df_b: usize,
    pub ms_b: f64,
    pub f_b: f64,
    pub p_b: f64,
    
    // Interaction A×B
    pub ss_ab: f64,
    pub df_ab: usize,
    pub ms_ab: f64,
    pub f_ab: f64,
    pub p_ab: f64,
    
    // Error (within groups)
    pub ss_error: f64,
    pub df_error: usize,
    pub ms_error: f64,
    
    // Total
    pub ss_total: f64,
    pub df_total: usize,
    
    // Overall statistics
    pub grand_mean: f64,
    pub total_n: usize,
    
    // Cell statistics
    pub cell_stats: Vec<CellStats>,
    
    // Marginal means
    pub marginal_means_a: Vec<(String, f64, usize)>, // (level, mean, n)
    pub marginal_means_b: Vec<(String, f64, usize)>,
}

// Data preparation: group by both factors
fn prepare_two_way_data(
    factor_a_values: &[String],
    factor_b_values: &[String],
    numeric_values: &[f64],
) -> Result<HashMap<(String, String), Vec<f64>>, String> {
    // Check lengths match
    if factor_a_values.len() != factor_b_values.len() 
        || factor_a_values.len() != numeric_values.len() {
        return Err("All input arrays must have the same length".to_string());
    }
    
    let mut cells: HashMap<(String, String), Vec<f64>> = HashMap::new();
    
    // Group data by both factors
    for i in 0..factor_a_values.len() {
        let a = &factor_a_values[i];
        let b = &factor_b_values[i];
        let val = numeric_values[i];
        
        // Skip NaN values
        if val.is_nan() {
            continue;
        }
        
        let key = (a.clone(), b.clone());
        cells.entry(key)
            .or_insert_with(Vec::new)
            .push(val);
    }
    
    // Validate: need at least one cell with data
    if cells.is_empty() {
        return Err("No valid data found".to_string());
    }
    
    // Check that we have multiple levels for each factor
    let unique_a: std::collections::HashSet<_> = cells.keys().map(|(a, _)| a).collect();
    let unique_b: std::collections::HashSet<_> = cells.keys().map(|(_, b)| b).collect();
    
    if unique_a.len() < 2 {
        return Err("Factor A must have at least 2 levels".to_string());
    }
    
    if unique_b.len() < 2 {
        return Err("Factor B must have at least 2 levels".to_string());
    }
    
    Ok(cells)
}

// Perform two-way ANOVA
fn perform_two_way_anova(
    cells: &HashMap<(String, String), Vec<f64>>
) -> Result<TwoWayAnovaResult, String> {
    // Step 1: Calculate cell statistics and overall statistics
    let mut all_values = Vec::new();
    let mut cell_stats_vec = Vec::new();
    
    for ((a, b), values) in cells {
        let n = values.len();
        let sum: f64 = values.iter().sum();
        let mean = sum / n as f64;
        
        all_values.extend(values);
        
        cell_stats_vec.push(CellStats {
            factor_a: a.clone(),
            factor_b: b.clone(),
            n,
            mean,
            sum,
        });
    }
    
    let total_n = all_values.len();
    let grand_mean: f64 = all_values.iter().sum::<f64>() / total_n as f64;
    
    // Step 2: Calculate SST (total sum of squares)
    let ss_total: f64 = all_values.iter()
        .map(|x| (x - grand_mean).powi(2))
        .sum();
    
    // Step 3: Calculate marginal means
    let mut a_sums: HashMap<String, (f64, usize)> = HashMap::new();
    let mut b_sums: HashMap<String, (f64, usize)> = HashMap::new();
    
    for cell in &cell_stats_vec {
        let a_entry = a_sums.entry(cell.factor_a.clone()).or_insert((0.0, 0));
        a_entry.0 += cell.sum;
        a_entry.1 += cell.n;
        
        let b_entry = b_sums.entry(cell.factor_b.clone()).or_insert((0.0, 0));
        b_entry.0 += cell.sum;
        b_entry.1 += cell.n;
    }
    
    let mut marginal_means_a: Vec<(String, f64, usize)> = a_sums.iter()
        .map(|(level, (sum, n))| (level.clone(), sum / *n as f64, *n))
        .collect();
    marginal_means_a.sort_by(|a, b| a.0.cmp(&b.0));
    
    let mut marginal_means_b: Vec<(String, f64, usize)> = b_sums.iter()
        .map(|(level, (sum, n))| (level.clone(), sum / *n as f64, *n))
        .collect();
    marginal_means_b.sort_by(|a, b| a.0.cmp(&b.0));
    
    // Step 4: Calculate SSA (factor A sum of squares)
    let ss_a: f64 = marginal_means_a.iter()
        .map(|(_, mean, n)| *n as f64 * (mean - grand_mean).powi(2))
        .sum();
    
    // Step 5: Calculate SSB (factor B sum of squares)
    let ss_b: f64 = marginal_means_b.iter()
        .map(|(_, mean, n)| *n as f64 * (mean - grand_mean).powi(2))
        .sum();
    
    // Step 6: Calculate SSAB (interaction sum of squares)
    // SSAB = SS(cells) - SSA - SSB
    let ss_cells: f64 = cell_stats_vec.iter()
        .map(|cell| cell.n as f64 * (cell.mean - grand_mean).powi(2))
        .sum();
    
    let ss_ab = ss_cells - ss_a - ss_b;
    
    // Step 7: Calculate SSE (error sum of squares)
    let ss_error = ss_total - ss_cells;
    
    // Step 8: Calculate degrees of freedom
    let a_levels = marginal_means_a.len();
    let b_levels = marginal_means_b.len();
    
    let df_a = a_levels - 1;
    let df_b = b_levels - 1;
    let df_ab = df_a * df_b;
    let df_total = total_n - 1;
    let df_error = df_total - df_a - df_b - df_ab;
    
    if df_error == 0 {
        return Err("Not enough data: degrees of freedom for error is 0".to_string());
    }
    
    // Step 9: Calculate mean squares
    let ms_a = ss_a / df_a as f64;
    let ms_b = ss_b / df_b as f64;
    let ms_ab = ss_ab / df_ab as f64;
    let ms_error = ss_error / df_error as f64;
    
    if ms_error == 0.0 {
        return Err("Error mean square is 0, cannot calculate F statistics".to_string());
    }
    
    // Step 10: Calculate F statistics
    let f_a = ms_a / ms_error;
    let f_b = ms_b / ms_error;
    let f_ab = ms_ab / ms_error;
    
    // Step 11: Calculate p-values
    let f_dist_a = FisherSnedecor::new(df_a as f64, df_error as f64)
        .map_err(|e| format!("Failed to create F distribution for A: {}", e))?;
    let p_a = 1.0 - f_dist_a.cdf(f_a);
    
    let f_dist_b = FisherSnedecor::new(df_b as f64, df_error as f64)
        .map_err(|e| format!("Failed to create F distribution for B: {}", e))?;
    let p_b = 1.0 - f_dist_b.cdf(f_b);
    
    let f_dist_ab = FisherSnedecor::new(df_ab as f64, df_error as f64)
        .map_err(|e| format!("Failed to create F distribution for A×B: {}", e))?;
    let p_ab = 1.0 - f_dist_ab.cdf(f_ab);
    
    Ok(TwoWayAnovaResult {
        ss_a,
        df_a,
        ms_a,
        f_a,
        p_a,
        ss_b,
        df_b,
        ms_b,
        f_b,
        p_b,
        ss_ab,
        df_ab,
        ms_ab,
        f_ab,
        p_ab,
        ss_error,
        df_error,
        ms_error,
        ss_total,
        df_total,
        grand_mean,
        total_n,
        cell_stats: cell_stats_vec,
        marginal_means_a,
        marginal_means_b,
    })
}

// WASM export function
#[wasm_bindgen]
pub fn two_way_anova(
    factor_a_js: JsValue,
    factor_b_js: JsValue,
    numeric_js: JsValue,
) -> Result<JsValue, JsValue> {
    // Parse inputs
    let factor_a: Vec<String> = serde_wasm_bindgen::from_value(factor_a_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor A: {}", e)))?;
    
    let factor_b: Vec<String> = serde_wasm_bindgen::from_value(factor_b_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor B: {}", e)))?;
    
    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {}", e)))?;
    
    // Prepare data
    let cells = prepare_two_way_data(&factor_a, &factor_b, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // Perform analysis
    let result = perform_two_way_anova(&cells)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // Return result
    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("Failed to serialize result: {}", e)))
}

#[wasm_bindgen]
pub fn two_way_anova_posthoc(
    factor_a_js: JsValue,
    factor_b_js: JsValue,
    numeric_js: JsValue,
    target_js: JsValue,
    method_js: JsValue,
    alpha: f64,
) -> Result<JsValue, JsValue> {
    let target_str: String = serde_wasm_bindgen::from_value(target_js)
        .map_err(|e| JsValue::from_str(&format!("解析目标失败: {}", e)))?;
    let target = parse_posthoc_target(&target_str)
        .map_err(|e| JsValue::from_str(&e))?;

    let method_str: String = serde_wasm_bindgen::from_value(method_js)
        .map_err(|e| JsValue::from_str(&format!("解析方法失败: {}", e)))?;
    let method = parse_posthoc_method(&method_str)
        .map_err(|e| JsValue::from_str(&e))?;

    let factor_a: Vec<String> = serde_wasm_bindgen::from_value(factor_a_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor A: {}", e)))?;

    let factor_b: Vec<String> = serde_wasm_bindgen::from_value(factor_b_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse factor B: {}", e)))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_js)
        .map_err(|e| JsValue::from_str(&format!("Failed to parse numeric values: {}", e)))?;

    let cells = prepare_two_way_data(&factor_a, &factor_b, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;

    let anova = perform_two_way_anova(&cells)
        .map_err(|e| JsValue::from_str(&e))?;

    let posthoc = perform_two_way_posthoc(&anova, target, method, alpha)
        .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&posthoc)
        .map_err(|e| JsValue::from_str(&format!("序列化结果失败: {}", e)))
}
