use serde::{Deserialize,Serialize};
use wasm_bindgen::prelude::*;

#[derive(Serialize, Deserialize, Debug, Clone, Copy)]
pub enum PostHocMethod {
    Holm,
    Bonferroni,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PostHocComparison {
    pub group_i: String,
    pub group_j: String,
    pub mean_i: f64,
    pub mean_j: f64,
    pub n_i: usize,
    pub n_j: usize,
    pub diff: f64,
    pub se: f64,
    pub t_statistic: f64,
    pub p_raw: f64,
    pub p_adj: f64,
    pub reject: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct OneWayPostHocResult {
    pub method: PostHocMethod,
    pub alpha: f64,
    pub df_error: usize,
    pub comparisons_count: usize,
    pub comparisons: Vec<PostHocComparison>,
}

#[derive(Serialize,Deserialize,Debug,Clone)]
pub struct GroupStats{
    pub group_name:String,//组名
    pub n:usize,
    pub mean:f64,
    pub std_dev:f64,
    pub min:f64,
    pub max:f64,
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

fn perform_one_way_posthoc(
    anova: &OneWayAnovaResult,
    method: PostHocMethod,
    alpha: f64,
) -> Result<OneWayPostHocResult, String> {
    if !(0.0 < alpha && alpha < 1.0) {
        return Err("alpha 必须在 (0, 1) 之间".to_string());
    }
    if anova.df_within == 0 {
        return Err("组内自由度为 0，无法进行事后检验".to_string());
    }
    if anova.ms_within <= 0.0 {
        return Err("组内均方非正，无法进行事后检验".to_string());
    }

    let mut groups = anova.group_stats.clone();
    groups.sort_by(|a, b| a.group_name.cmp(&b.group_name));
    let k = groups.len();
    if k < 2 {
        return Err("至少需要 2 个组才能进行事后检验".to_string());
    }

    let df_error = anova.df_within as f64;
    let t_dist = StudentsT::new(0.0, 1.0, df_error)
        .map_err(|e| format!("创建 t 分布失败: {}", e))?;

    let mut comparisons = Vec::new();
    let mut p_raw = Vec::new();

    for i in 0..k {
        for j in (i + 1)..k {
            let gi = &groups[i];
            let gj = &groups[j];

            let diff = gi.mean - gj.mean;
            let se = (anova.ms_within * (1.0 / gi.n as f64 + 1.0 / gj.n as f64)).sqrt();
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
                group_i: gi.group_name.clone(),
                group_j: gj.group_name.clone(),
                mean_i: gi.mean,
                mean_j: gj.mean,
                n_i: gi.n,
                n_j: gj.n,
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

    Ok(OneWayPostHocResult {
        method,
        alpha,
        df_error: anova.df_within,
        comparisons_count: comparisons.len(),
        comparisons,
    })
}

#[derive(Serialize,Deserialize,Debug)]
pub struct OneWayAnovaResult{
    //F检验结果
    pub f_statistic:f64,
    pub p_value:f64,

    //自由度
    pub df_between:usize,
    pub df_within:usize,
    pub df_total:usize,

    //平方和
    pub ss_between:f64,
    pub ss_within:f64,
    pub ss_total:f64,

    //均方
    pub ms_between:f64,
    pub ms_within:f64,

    //效应量
    pub eta_squared:f64,

    //各组统计信息
    pub group_stats:Vec<GroupStats>,

    //总体统计
    pub grand_mean:f64,
    pub total_n:usize,
}

use std::collections::HashMap;

// 数据预处理：按组分类数据
// 参数：
//   - group_values: 分组变量的值（字符串数组）
//   - numeric_values: 连续变量的值（数值数组）
// 返回：HashMap，key是组名，value是该组的所有数值
fn prepare_data(
    group_values: &[String],
    numeric_values: &[f64],
) -> Result<HashMap<String, Vec<f64>>, String> {
    // 1. 检查输入长度是否一致
    if group_values.len() != numeric_values.len() {
        return Err("分组变量和数值变量的长度不一致".to_string());
    }
    
    // 2. 创建HashMap存储分组数据
    let mut groups: HashMap<String, Vec<f64>> = HashMap::new();
    
    // 3. 遍历数据，按组分类
    for (group, value) in group_values.iter().zip(numeric_values.iter()) {
        // 跳过缺失值（NaN）
        if value.is_nan() {
            continue;
        }
        
        // 将数据添加到对应的组
        groups.entry(group.clone())
            .or_insert_with(Vec::new)
            .push(*value);
    }
    
    // 4. 验证数据有效性
    if groups.len() < 2 {
        return Err("至少需要2个组才能进行方差分析".to_string());
    }
    
    // 检查每个组是否至少有1个观测值
    for (group_name, values) in &groups {
        if values.is_empty() {
            return Err(format!("组 '{}' 没有有效数据", group_name));
        }
    }
    
    Ok(groups)
}

fn calculate_group_stats(group_name:&str, values: &[f64]) -> GroupStats {
    let n = values.len();

    let sum: f64 = values.iter().sum();
    let mean = sum / n as f64;
    
    let variance: f64 = values.iter()
    .map(|x| (x-mean).powi(2))
    .sum::<f64>() / (n-1) as f64;
    let std_dev = variance.sqrt();

    let min = values.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);

    GroupStats{
        group_name: group_name.to_string(),
        n,
        mean,
        std_dev,
        min,
        max,
    }
}

use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};

// 执行单因素方差分析
// 参数：
//   - groups: 已经按组分类好的数据（HashMap）
// 返回：OneWayAnovaResult 或错误信息
fn perform_anova(groups: &HashMap<String, Vec<f64>>) -> Result<OneWayAnovaResult, String> {
    // 第一步：计算总样本量和总均值
    let mut all_values = Vec::new();
    let mut group_stats_vec = Vec::new();
    
    // 收集所有数据并计算各组统计量
    for (group_name, values) in groups {
        all_values.extend(values);
        let stats = calculate_group_stats(group_name, values);
        group_stats_vec.push(stats);
    }
    
    let total_n = all_values.len();
    let grand_mean: f64 = all_values.iter().sum::<f64>() / total_n as f64;
    
    // 第二步：计算组间平方和 (SSB)
    // SSB = Σ n_j * (x̄_j - x̄)²
    let mut ss_between = 0.0;
    for stats in &group_stats_vec {
        let group_contribution = stats.n as f64 * (stats.mean - grand_mean).powi(2);
        ss_between += group_contribution;
    }
    
    // 第三步：计算总平方和 (SST)
    // SST = Σ (x_i - x̄)²
    let ss_total: f64 = all_values.iter()
        .map(|x| (x - grand_mean).powi(2))
        .sum();
    
    // 第四步：计算组内平方和 (SSW)
    // SSW = SST - SSB
    let ss_within = ss_total - ss_between;
    
    // 第五步：计算自由度
    let k = groups.len();  // 组数
    let df_between = k - 1;
    let df_within = total_n - k;
    let df_total = total_n - 1;
    
    // 第六步：计算均方
    let ms_between = ss_between / df_between as f64;
    let ms_within = ss_within / df_within as f64;
    
    // 第七步：计算F统计量
    // 处理特殊情况：如果组内均方为0，说明所有组内数据完全相同
    if ms_within == 0.0 {
        return Err("组内方差为0,无法计算F统计量".to_string());
    }
    
    let f_statistic = ms_between / ms_within;
    
    // 第八步：计算p值
    // 使用F分布的累积分布函数
    let f_dist = FisherSnedecor::new(df_between as f64, df_within as f64)
        .map_err(|e| format!("创建F分布失败: {}", e))?;
    
    // p值 = P(F > f_statistic) = 1 - CDF(f_statistic)
    let p_value = 1.0 - f_dist.cdf(f_statistic);
    
    // 第九步：计算效应量 η²
    let eta_squared = ss_between / ss_total;
    
    // 返回结果
    Ok(OneWayAnovaResult {
        f_statistic,
        p_value,
        df_between,
        df_within,
        df_total,
        ss_between,
        ss_within,
        ss_total,
        ms_between,
        ms_within,
        eta_squared,
        group_stats: group_stats_vec,
        grand_mean,
        total_n,
    })
}

// WASM导出函数：供JavaScript调用的公共接口
// 参数：
//   - group_values_js: 分组变量的JSON字符串数组
//   - numeric_values_js: 数值变量的JSON字符串数组
// 返回：OneWayAnovaResult的JSON字符串，或错误信息
#[wasm_bindgen]
pub fn one_way_anova(
    group_values_js: JsValue,
    numeric_values_js: JsValue,
) -> Result<JsValue, JsValue> {
    // 第一步：将JavaScript的JsValue转换为Rust类型
    // serde_wasm_bindgen用于在JS和Rust之间转换数据
    let group_values: Vec<String> = serde_wasm_bindgen::from_value(group_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析分组变量失败: {}", e)))?;
    
    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析数值变量失败: {}", e)))?;
    
    // 第二步：数据预处理
    let groups = prepare_data(&group_values, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // 第三步：执行ANOVA分析
    let result = perform_anova(&groups)
        .map_err(|e| JsValue::from_str(&e))?;
    
    // 第四步：将结果转换为JsValue返回给JavaScript
    serde_wasm_bindgen::to_value(&result)
        .map_err(|e| JsValue::from_str(&format!("序列化结果失败: {}", e)))
}

#[wasm_bindgen]
pub fn one_way_anova_posthoc(
    group_values_js: JsValue,
    numeric_values_js: JsValue,
    method_js: JsValue,
    alpha: f64,
) -> Result<JsValue, JsValue> {
    let method_str: String = serde_wasm_bindgen::from_value(method_js)
        .map_err(|e| JsValue::from_str(&format!("解析方法失败: {}", e)))?;
    let method = parse_posthoc_method(&method_str)
        .map_err(|e| JsValue::from_str(&e))?;

    let group_values: Vec<String> = serde_wasm_bindgen::from_value(group_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析分组变量失败: {}", e)))?;

    let numeric_values: Vec<f64> = serde_wasm_bindgen::from_value(numeric_values_js)
        .map_err(|e| JsValue::from_str(&format!("解析数值变量失败: {}", e)))?;

    let groups = prepare_data(&group_values, &numeric_values)
        .map_err(|e| JsValue::from_str(&e))?;

    let anova = perform_anova(&groups)
        .map_err(|e| JsValue::from_str(&e))?;

    let posthoc = perform_one_way_posthoc(&anova, method, alpha)
        .map_err(|e| JsValue::from_str(&e))?;

    serde_wasm_bindgen::to_value(&posthoc)
        .map_err(|e| JsValue::from_str(&format!("序列化结果失败: {}", e)))
}
