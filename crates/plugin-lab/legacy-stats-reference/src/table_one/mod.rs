pub use crate::data_bridge::SharedColumnData as ColumnData;
use crate::{contingency, nonparametric, normality, t_test};
use getrandom::getrandom;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TableOneConfig {
    pub group_column: String,
    #[serde(default)]
    pub selected_vars: Vec<String>,
    #[serde(default)]
    pub continuous_vars: Vec<String>,
    #[serde(default)]
    pub categorical_vars: Vec<String>,
    #[serde(default)]
    pub include_overall: Option<bool>,
    #[serde(default)]
    pub show_missing: Option<bool>,
    #[serde(default)]
    pub continuous_stat: ContinuousStat,
    #[serde(default)]
    pub auto_select_stat: Option<bool>,
    #[serde(default)]
    pub show_p_value: Option<bool>,
    #[serde(default)]
    pub show_test_statistic: Option<bool>,
    #[serde(default)]
    pub show_normality_note: Option<bool>,
    #[serde(default)]
    pub assumption_alpha: Option<f64>,
    #[serde(default)]
    pub layout: TableLayout,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum ContinuousStat {
    #[default]
    #[serde(rename = "MeanSd", alias = "mean_sd", alias = "meanSd")]
    MeanSd,
    #[serde(rename = "MedianIqr", alias = "median_iqr", alias = "medianIqr")]
    MedianIqr,
    #[serde(rename = "Both", alias = "both")]
    Both,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TableLayout {
    #[default]
    #[serde(rename = "Expanded", alias = "expanded")]
    Expanded,
    #[serde(rename = "Compact", alias = "compact")]
    Compact,
}

#[derive(Debug, Clone, Serialize)]
pub struct CellTrace {
    pub row_label: String,
    pub variable: String,
    pub level: Option<String>,
    pub metric_id: String,
    pub group: String,
    pub display_value: String,
    pub numerator: Option<usize>,
    pub denominator: usize,
    pub n_used: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestResult {
    pub variable: String,
    pub test_used: String,
    pub statistic: f64,
    pub p_value: f64,
    pub p_display: String,
    pub statistic_display: String,
    pub normality_violated: bool,
    pub variance_homogeneous: Option<bool>,
    pub expected_cell_min: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableOneOutput {
    pub title: String,
    pub headers: Vec<String>,
    pub rows: Vec<TableRow>,
    pub groups: Vec<String>,
    pub metric_catalog: Vec<(String, String)>,
    pub traces: Vec<CellTrace>,
    pub test_results: Vec<TestResult>,
    pub footnotes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RowType {
    VariableHeader,
    ContinuousStat,
    CategoricalLevel,
    MissingRow,
}

#[derive(Debug, Clone, Serialize)]
pub struct TableRow {
    pub row_type: RowType,
    pub cells: Vec<String>,
    pub indent_level: u8,
    pub variable: String,
    pub p_value_display: Option<String>,
    pub stat_display: Option<String>,
}

#[derive(Debug, Clone)]
struct ContinuousDecision {
    use_nonparametric: bool,
    normality_violated: bool,
    variance_homogeneous: Option<bool>,
    test_used: String,
    statistic: f64,
    p_value: f64,
    statistic_display: String,
    normality_reason: Option<String>,
}

#[derive(Clone)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(mut seed: u64) -> Self {
        if seed == 0 {
            seed = 0x9E37_79B9_7F4A_7C15;
        }
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn gen_index(&mut self, upper_exclusive: usize) -> usize {
        if upper_exclusive <= 1 {
            return 0;
        }
        (self.next_u64() % upper_exclusive as u64) as usize
    }
}

fn is_missing(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.trim().is_empty(),
        _ => false,
    }
}

fn as_trimmed_string(v: &Value) -> Option<String> {
    if is_missing(v) {
        return None;
    }
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        _ => Some(v.to_string()),
    }
}

fn as_f64(v: &Value) -> Option<f64> {
    if is_missing(v) {
        return None;
    }
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn mean(nums: &[f64]) -> Option<f64> {
    if nums.is_empty() {
        return None;
    }
    Some(nums.iter().sum::<f64>() / nums.len() as f64)
}

fn sample_sd(nums: &[f64]) -> Option<f64> {
    if nums.len() < 2 {
        return None;
    }
    let m = mean(nums)?;
    let var = nums
        .iter()
        .map(|x| {
            let d = x - m;
            d * d
        })
        .sum::<f64>()
        / (nums.len() as f64 - 1.0);
    Some(var.sqrt())
}

fn median(nums: &[f64]) -> Option<f64> {
    if nums.is_empty() {
        return None;
    }
    let mut sorted = nums.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n % 2 == 1 {
        Some(sorted[n / 2])
    } else {
        Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0)
    }
}

fn mean_sd(nums: &[f64]) -> Option<(f64, Option<f64>)> {
    if nums.is_empty() {
        return None;
    }
    Some((mean(nums)?, sample_sd(nums)))
}

fn quantile_type7(sorted_nums: &[f64], p: f64) -> Option<f64> {
    if sorted_nums.is_empty() {
        return None;
    }
    if sorted_nums.len() == 1 {
        return Some(sorted_nums[0]);
    }
    let n = sorted_nums.len() as f64;
    let h = 1.0 + (n - 1.0) * p.clamp(0.0, 1.0);
    let hf = h.floor();
    let idx = (hf as usize).saturating_sub(1);
    let frac = h - hf;
    if idx + 1 >= sorted_nums.len() {
        return Some(*sorted_nums.last().unwrap_or(&sorted_nums[idx]));
    }
    Some(sorted_nums[idx] + frac * (sorted_nums[idx + 1] - sorted_nums[idx]))
}

// FIX1: 返回 (median, q1, q3) 三元组，不再是 IQR 差值
fn median_q1_q3(nums: &[f64]) -> Option<(f64, f64, f64)> {
    if nums.is_empty() {
        return None;
    }
    let mut sorted = nums.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let med = quantile_type7(&sorted, 0.5)?;
    let q1  = quantile_type7(&sorted, 0.25)?;
    let q3  = quantile_type7(&sorted, 0.75)?;
    Some((med, q1, q3))
}

// 保留旧名称供 Levene 等内部逻辑使用（只需要 IQR 数值）
fn median_iqr(nums: &[f64]) -> Option<(f64, f64)> {
    let (med, q1, q3) = median_q1_q3(nums)?;
    Some((med, q3 - q1))
}

// FIX2: 去掉 % 号，顶刊惯例（表头已注明 no. (%)）
fn fmt_pct(numer: usize, denom: usize) -> String {
    if denom == 0 {
        return format!("{numer} (NA)");
    }
    let pct = numer as f64 * 100.0 / denom as f64;
    format!("{numer} ({pct:.1})")
}

fn fmt_mean_sd(nums: &[f64]) -> String {
    match mean_sd(nums) {
        None => "NA".to_string(),
        Some((mean, None)) => format!("{mean:.2} (NA)"),
        Some((mean, Some(sd))) => format!("{mean:.2} ({sd:.2})"),
    }
}

// FIX3: median (Q1–Q3) 格式，en-dash 分隔
fn fmt_median_iqr(nums: &[f64]) -> String {
    match median_q1_q3(nums) {
        None => "NA".to_string(),
        Some((med, q1, q3)) => format!("{med:.2} ({q1:.2}\u{2013}{q3:.2})"),
    }
}

fn fmt_p_value(p: f64) -> String {
    if !p.is_finite() {
        return "NA".to_string();
    }
    if p < 0.001 {
        "< 0.001".to_string()
    } else {
        format!("{p:.3}")
    }
}

fn ordered_group_levels(values: &[Value]) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut levels: Vec<String> = Vec::new();
    for v in values {
        if let Some(g) = as_trimmed_string(v) {
            if seen.insert(g.clone()) {
                levels.push(g);
            }
        }
    }
    levels
}

fn effective_alpha(config_alpha: Option<f64>) -> f64 {
    let alpha = config_alpha.unwrap_or(0.05);
    if alpha > 0.0 && alpha < 1.0 {
        alpha
    } else {
        0.05
    }
}

fn p_from_f(f: f64, df1: f64, df2: f64) -> Result<f64, String> {
    let dist = FisherSnedecor::new(df1, df2).map_err(|e| format!("invalid F distribution: {e}"))?;
    Ok((1.0 - dist.cdf(f)).clamp(0.0, 1.0))
}

fn levene_k_groups(groups: &[Vec<f64>], alpha: f64) -> Result<(f64, f64, bool), String> {
    if groups.len() < 2 {
        return Err("levene requires at least 2 groups".to_string());
    }
    if groups.iter().any(|g| g.len() < 2) {
        return Err("levene requires at least 2 values per group".to_string());
    }

    let mut transformed: Vec<Vec<f64>> = Vec::with_capacity(groups.len());
    for g in groups {
        let center = median(g).ok_or_else(|| "levene: empty group".to_string())?;
        transformed.push(g.iter().map(|v| (v - center).abs()).collect());
    }

    let k = transformed.len();
    let n_total: usize = transformed.iter().map(Vec::len).sum();
    if n_total <= k {
        return Err("levene: not enough observations".to_string());
    }

    let mut means: Vec<f64> = Vec::with_capacity(k);
    for g in &transformed {
        means.push(mean(g).ok_or_else(|| "levene: failed group mean".to_string())?);
    }
    let grand_mean = transformed
        .iter()
        .zip(means.iter())
        .map(|(g, m)| *m * g.len() as f64)
        .sum::<f64>()
        / n_total as f64;

    let ss_between = transformed
        .iter()
        .zip(means.iter())
        .map(|(g, m)| g.len() as f64 * (m - grand_mean).powi(2))
        .sum::<f64>();

    let mut ss_within = 0.0f64;
    for (g, m) in transformed.iter().zip(means.iter()) {
        for v in g {
            ss_within += (v - m).powi(2);
        }
    }

    let df1 = (k - 1) as f64;
    let df2 = (n_total - k) as f64;
    if df1 <= 0.0 || df2 <= 0.0 || ss_within <= 0.0 {
        return Err("levene: invalid degrees of freedom or within variance".to_string());
    }
    let f = (ss_between / df1) / (ss_within / df2);
    let p = p_from_f(f, df1, df2)?;
    Ok((f, p, p > alpha))
}

fn one_way_anova(groups: &[Vec<f64>]) -> Result<(f64, f64), String> {
    if groups.len() < 2 {
        return Err("ANOVA requires at least 2 groups".to_string());
    }
    if groups.iter().any(Vec::is_empty) {
        return Err("ANOVA group cannot be empty".to_string());
    }

    let k = groups.len();
    let n_total: usize = groups.iter().map(Vec::len).sum();
    if n_total <= k {
        return Err("ANOVA needs total n > group count".to_string());
    }

    let grand_mean = groups.iter().flat_map(|g| g.iter()).sum::<f64>() / n_total as f64;
    let mut ss_between = 0.0f64;
    let mut ss_within = 0.0f64;
    for g in groups {
        let gm = mean(g).ok_or_else(|| "ANOVA failed group mean".to_string())?;
        ss_between += g.len() as f64 * (gm - grand_mean).powi(2);
        for v in g {
            ss_within += (v - gm).powi(2);
        }
    }

    let df1 = (k - 1) as f64;
    let df2 = (n_total - k) as f64;
    if df1 <= 0.0 || df2 <= 0.0 || ss_within <= 0.0 {
        return Err("ANOVA invalid degrees of freedom or within variance".to_string());
    }

    let f = (ss_between / df1) / (ss_within / df2);
    let p = p_from_f(f, df1, df2)?;
    Ok((f, p))
}

fn welch_anova(groups: &[Vec<f64>]) -> Result<(f64, f64), String> {
    let k = groups.len();
    if k < 2 {
        return Err("Welch ANOVA requires at least 2 groups".to_string());
    }

    let mut means: Vec<f64> = Vec::with_capacity(k);
    let mut ns: Vec<f64> = Vec::with_capacity(k);
    let mut vars: Vec<f64> = Vec::with_capacity(k);
    for g in groups {
        if g.len() < 2 {
            return Err("Welch ANOVA requires n>=2 for every group".to_string());
        }
        let m = mean(g).ok_or_else(|| "Welch ANOVA failed group mean".to_string())?;
        let sd = sample_sd(g).ok_or_else(|| "Welch ANOVA failed group sd".to_string())?;
        let var = sd * sd;
        if var <= 0.0 || !var.is_finite() {
            return Err("Welch ANOVA requires positive variance in every group".to_string());
        }
        means.push(m);
        ns.push(g.len() as f64);
        vars.push(var);
    }

    let wi: Vec<f64> = ns
        .iter()
        .zip(vars.iter())
        .map(|(n, var)| n / var)
        .collect();
    let w_sum: f64 = wi.iter().sum();
    if w_sum <= 0.0 || !w_sum.is_finite() {
        return Err("Welch ANOVA invalid weights".to_string());
    }
    let y_bar_w = wi
        .iter()
        .zip(means.iter())
        .map(|(w, m)| w * m)
        .sum::<f64>()
        / w_sum;

    let df1 = (k - 1) as f64;
    let numerator = wi
        .iter()
        .zip(means.iter())
        .map(|(w, m)| w * (m - y_bar_w).powi(2))
        .sum::<f64>()
        / df1;

    let a = wi
        .iter()
        .zip(ns.iter())
        .map(|(w, n)| (1.0 - w / w_sum).powi(2) / (n - 1.0))
        .sum::<f64>();

    let correction = 1.0 + (2.0 * (k as f64 - 2.0) / ((k * k - 1) as f64)) * a;
    if correction <= 0.0 || !correction.is_finite() {
        return Err("Welch ANOVA correction is invalid".to_string());
    }
    let f = numerator / correction;

    if a <= 0.0 || !a.is_finite() {
        return Err("Welch ANOVA cannot estimate denominator df".to_string());
    }
    let df2 = ((k * k - 1) as f64) / (3.0 * a);
    if !df2.is_finite() || df2 <= 0.0 {
        return Err("Welch ANOVA denominator df is invalid".to_string());
    }

    let dist = FisherSnedecor::new(df1, df2).map_err(|e| format!("Welch ANOVA F init failed: {e}"))?;
    let p = (1.0 - dist.cdf(f)).clamp(0.0, 1.0);
    Ok((f, p))
}

fn assess_normality_per_group(groups: &[Vec<f64>], group_names: &[String], alpha: f64) -> (bool, Vec<String>) {
    let mut violated = false;
    let mut reasons: Vec<String> = Vec::new();

    for (g_name, values) in group_names.iter().zip(groups.iter()) {
        if values.len() < 5 {
            violated = true;
            reasons.push(format!("{g_name}: n={} < 5", values.len()));
            continue;
        }
        match normality::shapiro_wilk_impl(values.clone(), alpha) {
            Ok(sw) => {
                let p = sw.p_value.unwrap_or(0.0);
                if p <= alpha {
                    violated = true;
                    reasons.push(format!("{g_name}: Shapiro-Wilk p={p:.3} <= {alpha:.3}"));
                }
            }
            Err(e) => {
                violated = true;
                reasons.push(format!("{g_name}: Shapiro-Wilk failed ({e})"));
            }
        }
    }

    (violated, reasons)
}

fn decide_continuous_test(
    variable: &str,
    groups: &[Vec<f64>],
    group_names: &[String],
    alpha: f64,
) -> ContinuousDecision {
    let k = groups.len();
    if k < 2 || groups.iter().all(|g| g.is_empty()) {
        return ContinuousDecision {
            use_nonparametric: true,
            normality_violated: true,
            variance_homogeneous: None,
            test_used: "Insufficient data".to_string(),
            statistic: f64::NAN,
            p_value: f64::NAN,
            statistic_display: "NA".to_string(),
            normality_reason: Some(format!("{variable}: insufficient non-missing values for hypothesis test")),
        };
    }

    let (normality_violated, reasons) = assess_normality_per_group(groups, group_names, alpha);
    let normality_reason = if reasons.is_empty() {
        None
    } else {
        Some(format!(
            "{variable}: non-parametric route triggered ({})",
            reasons.join("; ")
        ))
    };

    let levene_outcome = if k == 2 {
        if groups[0].len() >= 2 && groups[1].len() >= 2 {
            let r = t_test::t_test_independent_impl(
                groups[0].clone(),
                groups[1].clone(),
                t_test::Tail::TwoSided,
                false,
                0.95,
                true,
                t_test::LeveneCenter::Median,
            );
            match r {
                Ok(out) => out
                    .levene
                    .map(|lv| (lv.statistic, lv.p_value, lv.p_value > alpha)),
                Err(_) => None,
            }
        } else {
            None
        }
    } else {
        match levene_k_groups(groups, alpha) {
            Ok(v) => Some(v),
            Err(_) => None,
        }
    };

    let variance_homogeneous = levene_outcome.map(|(_, _, ok)| ok);

    if normality_violated {
        if k == 2 {
            let mw = nonparametric::mann_whitney_u_impl(
                groups[0].clone(),
                groups[1].clone(),
                nonparametric::Alternative::TwoSided,
                true,
            );
            match mw {
                Ok(out) => {
                    return ContinuousDecision {
                        use_nonparametric: true,
                        normality_violated: true,
                        variance_homogeneous,
                        test_used: "Mann-Whitney U".to_string(),
                        statistic: out.u,
                        p_value: out.p_value,
                        statistic_display: format!("{:.2}", out.u),
                        normality_reason,
                    }
                }
                Err(_) => {
                    return ContinuousDecision {
                        use_nonparametric: true,
                        normality_violated: true,
                        variance_homogeneous,
                        test_used: "Mann-Whitney U".to_string(),
                        statistic: f64::NAN,
                        p_value: f64::NAN,
                        statistic_display: "NA".to_string(),
                        normality_reason,
                    }
                }
            }
        }

        let mut values: Vec<f64> = Vec::new();
        let mut labels: Vec<u32> = Vec::new();
        for (gi, g) in groups.iter().enumerate() {
            for &v in g {
                values.push(v);
                labels.push(gi as u32);
            }
        }
        let kw = nonparametric::kruskal_wallis_impl(values, labels);
        match kw {
            Ok(out) => ContinuousDecision {
                use_nonparametric: true,
                normality_violated: true,
                variance_homogeneous,
                test_used: "Kruskal-Wallis".to_string(),
                statistic: out.h_corrected,
                p_value: out.p_value,
                statistic_display: format!("{:.2}", out.h_corrected),
                normality_reason,
            },
            Err(_) => ContinuousDecision {
                use_nonparametric: true,
                normality_violated: true,
                variance_homogeneous,
                test_used: "Kruskal-Wallis".to_string(),
                statistic: f64::NAN,
                p_value: f64::NAN,
                statistic_display: "NA".to_string(),
                normality_reason,
            },
        }
    } else if k == 2 {
        let t_res = t_test::t_test_independent_impl(
            groups[0].clone(),
            groups[1].clone(),
            t_test::Tail::TwoSided,
            false,
            0.95,
            true,
            t_test::LeveneCenter::Median,
        );
        match t_res {
            Ok(out) => {
                if variance_homogeneous.unwrap_or(true) {
                    ContinuousDecision {
                        use_nonparametric: false,
                        normality_violated: false,
                        variance_homogeneous,
                        test_used: "Student t-test".to_string(),
                        statistic: out.equal_var.t,
                        p_value: out.equal_var.p_value,
                        statistic_display: format!("{:.2}", out.equal_var.t),
                        normality_reason: None,
                    }
                } else {
                    ContinuousDecision {
                        use_nonparametric: false,
                        normality_violated: false,
                        variance_homogeneous,
                        test_used: "Welch t-test".to_string(),
                        statistic: out.welch.t,
                        p_value: out.welch.p_value,
                        statistic_display: format!("{:.2}", out.welch.t),
                        normality_reason: None,
                    }
                }
            }
            Err(_) => ContinuousDecision {
                use_nonparametric: false,
                normality_violated: false,
                variance_homogeneous,
                test_used: "t-test".to_string(),
                statistic: f64::NAN,
                p_value: f64::NAN,
                statistic_display: "NA".to_string(),
                normality_reason: None,
            },
        }
    } else {
        if variance_homogeneous.unwrap_or(true) {
            match one_way_anova(groups) {
                Ok((f, p)) => ContinuousDecision {
                    use_nonparametric: false,
                    normality_violated: false,
                    variance_homogeneous,
                    test_used: "ANOVA".to_string(),
                    statistic: f,
                    p_value: p,
                    statistic_display: format!("{:.2}", f),
                    normality_reason: None,
                },
                Err(_) => ContinuousDecision {
                    use_nonparametric: false,
                    normality_violated: false,
                    variance_homogeneous,
                    test_used: "ANOVA".to_string(),
                    statistic: f64::NAN,
                    p_value: f64::NAN,
                    statistic_display: "NA".to_string(),
                    normality_reason: None,
                },
            }
        } else {
            match welch_anova(groups) {
                Ok((f, p)) => ContinuousDecision {
                    use_nonparametric: false,
                    normality_violated: false,
                    variance_homogeneous,
                    test_used: "Welch ANOVA".to_string(),
                    statistic: f,
                    p_value: p,
                    statistic_display: format!("{:.2}", f),
                    normality_reason: None,
                },
                Err(_) => ContinuousDecision {
                    use_nonparametric: false,
                    normality_violated: false,
                    variance_homogeneous,
                    test_used: "Welch ANOVA".to_string(),
                    statistic: f64::NAN,
                    p_value: f64::NAN,
                    statistic_display: "NA".to_string(),
                    normality_reason: None,
                },
            }
        }
    }
}

fn chi_square_statistic(observed: &[f64], expected: &[f64], rows: usize, cols: usize, yates: bool) -> Result<f64, String> {
    if observed.len() != expected.len() || observed.len() != rows * cols {
        return Err("chi-square statistic shape mismatch".to_string());
    }
    let mut chi2 = 0.0f64;
    for i in 0..observed.len() {
        let e = expected[i];
        if e <= 0.0 {
            continue;
        }
        let diff = (observed[i] - expected[i]).abs();
        let adjusted = if yates && rows == 2 && cols == 2 {
            (diff - 0.5).max(0.0)
        } else {
            diff
        };
        chi2 += adjusted * adjusted / e;
    }
    Ok(chi2)
}

fn expected_frequencies(observed: &[f64], rows: usize, cols: usize) -> Result<(Vec<f64>, f64), String> {
    if observed.len() != rows * cols || rows == 0 || cols == 0 {
        return Err("expected frequencies shape mismatch".to_string());
    }
    let mut row_sums = vec![0.0f64; rows];
    let mut col_sums = vec![0.0f64; cols];
    let mut n = 0.0f64;
    for r in 0..rows {
        for c in 0..cols {
            let v = observed[r * cols + c];
            if !v.is_finite() || v < 0.0 {
                return Err("observed table contains invalid count".to_string());
            }
            row_sums[r] += v;
            col_sums[c] += v;
            n += v;
        }
    }
    if n <= 0.0 {
        return Err("observed table total count must be > 0".to_string());
    }
    let mut expected = vec![0.0f64; rows * cols];
    let mut min_expected = f64::INFINITY;
    for r in 0..rows {
        for c in 0..cols {
            let e = row_sums[r] * col_sums[c] / n;
            expected[r * cols + c] = e;
            if e < min_expected {
                min_expected = e;
            }
        }
    }
    Ok((expected, min_expected))
}

fn shuffle_in_place<T>(data: &mut [T], rng: &mut XorShift64) {
    if data.len() < 2 {
        return;
    }
    for i in (1..data.len()).rev() {
        let j = rng.gen_index(i + 1);
        data.swap(i, j);
    }
}

fn monte_carlo_fisher_p_value(
    row_idx: &[usize],
    col_idx: &[usize],
    rows: usize,
    cols: usize,
    expected: &[f64],
    observed_chi2: f64,
    simulations: usize,
) -> Result<f64, String> {
    if row_idx.len() != col_idx.len() || row_idx.is_empty() {
        return Err("monte carlo fisher requires paired indices".to_string());
    }
    let mut seed_bytes = [0u8; 8];
    let seed = if getrandom(&mut seed_bytes).is_ok() {
        u64::from_le_bytes(seed_bytes)
    } else {
        0xA5A5_5A5A_1234_5678
    };
    let mut rng = XorShift64::new(seed);

    let mut shuffled_col = col_idx.to_vec();
    let mut extreme = 0usize;
    for _ in 0..simulations {
        shuffle_in_place(&mut shuffled_col, &mut rng);
        let mut sim_observed = vec![0.0f64; rows * cols];
        for i in 0..row_idx.len() {
            sim_observed[row_idx[i] * cols + shuffled_col[i]] += 1.0;
        }
        let sim_chi2 = chi_square_statistic(&sim_observed, expected, rows, cols, false)?;
        if sim_chi2 + 1e-12 >= observed_chi2 {
            extreme += 1;
        }
    }
    Ok((extreme as f64 + 1.0) / (simulations as f64 + 1.0))
}

pub fn build_table_one_impl(columns: Vec<ColumnData>, config: TableOneConfig) -> Result<TableOneOutput, String> {
    let group_name = config.group_column.trim().to_string();
    if group_name.is_empty() {
        return Err("group_column is required.".to_string());
    }

    let include_overall     = config.include_overall.unwrap_or(true);
    let show_missing        = config.show_missing.unwrap_or(true);
    let auto_select_stat    = config.auto_select_stat.unwrap_or(true);
    let show_p_value        = config.show_p_value.unwrap_or(true);
    let show_test_statistic = config.show_test_statistic.unwrap_or(false);
    let show_normality_note = config.show_normality_note.unwrap_or(true);
    let assumption_alpha    = effective_alpha(config.assumption_alpha);
    let layout              = config.layout;

    let col_map: HashMap<String, ColumnData> = columns.into_iter().map(|c| (c.name.clone(), c)).collect();
    let group_col = col_map
        .get(&group_name)
        .ok_or_else(|| format!("group_column not found: {group_name}"))?;

    let groups = ordered_group_levels(&group_col.values);
    if groups.is_empty() {
        return Err("group_column has no non-missing levels.".to_string());
    }

    let mut group_rows: HashMap<String, Vec<usize>> =
        groups.iter().map(|g| (g.clone(), Vec::new())).collect();
    for (i, gv) in group_col.values.iter().enumerate() {
        if let Some(g) = as_trimmed_string(gv) {
            if let Some(indices) = group_rows.get_mut(&g) {
                indices.push(i);
            }
        }
    }

    let mut candidate_vars = if !config.selected_vars.is_empty() {
        config.selected_vars.clone()
    } else {
        col_map
            .keys()
            .filter(|name| name.as_str() != group_name)
            .cloned()
            .collect::<Vec<_>>()
    };
    candidate_vars.retain(|name| col_map.contains_key(name));

    let mut continuous_vars: Vec<String> = Vec::new();
    let mut categorical_vars: Vec<String> = Vec::new();

    if !config.continuous_vars.is_empty() || !config.categorical_vars.is_empty() {
        continuous_vars = config
            .continuous_vars
            .into_iter()
            .filter(|name| col_map.contains_key(name) && name != &group_name)
            .collect();
        categorical_vars = config
            .categorical_vars
            .into_iter()
            .filter(|name| col_map.contains_key(name) && name != &group_name)
            .collect();
    } else {
        for name in candidate_vars {
            if name == group_name {
                continue;
            }
            if let Some(c) = col_map.get(&name) {
                if c.col_type == "numeric" {
                    continuous_vars.push(name);
                } else {
                    categorical_vars.push(name);
                }
            }
        }
    }

    if continuous_vars.is_empty() && categorical_vars.is_empty() {
        return Err("No variables available for Table One.".to_string());
    }

    let mut row_entries: Vec<TableRow> = Vec::new();
    let mut traces: Vec<CellTrace> = Vec::new();
    let mut test_results: Vec<TestResult> = Vec::new();
    let mut footnotes: Vec<String> = Vec::new();
    // FIX4: compact_footnotes 现在会被实际使用并合并进 footnotes
    let mut compact_footnotes: Vec<String> = Vec::new();

    let mut included_indices: Vec<usize> = Vec::new();
    for g in &groups {
        if let Some(v) = group_rows.get(g) {
            included_indices.extend(v.iter().copied());
        }
    }

    let mut col_order: Vec<(&str, Vec<usize>)> = Vec::new();
    if include_overall {
        col_order.push(("Overall", included_indices.clone()));
    }
    for g in &groups {
        let idx = group_rows.get(g).cloned().unwrap_or_default();
        col_order.push((g.as_str(), idx));
    }
    let data_column_count = col_order.len();

    let mut headers = Vec::new();
    headers.push("Characteristic".to_string());
    if include_overall {
        headers.push(format!("Overall (N={})", included_indices.len()));
    }
    // 顶刊惯例：各组用小n
    headers.extend(
        groups
            .iter()
            .map(|g| format!("{g} (n={})", group_rows.get(g).map_or(0, Vec::len))),
    );

    // ════════════════════════════════════════════════════════════════
    // 连续变量
    // ════════════════════════════════════════════════════════════════
    for var in &continuous_vars {
        let Some(col) = col_map.get(var) else { continue };

        let mut per_group_values: Vec<Vec<f64>> = Vec::with_capacity(groups.len());
        for g in &groups {
            let idx = group_rows.get(g).cloned().unwrap_or_default();
            let nums: Vec<f64> = idx
                .iter()
                .filter_map(|&i| col.values.get(i).and_then(as_f64))
                .collect();
            per_group_values.push(nums);
        }

        let decision = decide_continuous_test(var, &per_group_values, &groups, assumption_alpha);
        let chosen_stat = if auto_select_stat {
            if decision.use_nonparametric { ContinuousStat::MedianIqr } else { ContinuousStat::MeanSd }
        } else {
            config.continuous_stat
        };
        let emit_mean_sd    = chosen_stat == ContinuousStat::MeanSd    || chosen_stat == ContinuousStat::Both;
        let emit_median_iqr = chosen_stat == ContinuousStat::MedianIqr || chosen_stat == ContinuousStat::Both;
        let p_display        = fmt_p_value(decision.p_value);
        let statistic_display = decision.statistic_display.clone();

        if layout == TableLayout::Compact {
            // FIX1+FIX2: 变量名后缀改用 Q1–Q3 表述
            let var_label = if emit_mean_sd && emit_median_iqr {
                format!("{var}, mean (SD) / median (Q1\u{2013}Q3)")
            } else if emit_mean_sd {
                format!("{var}, mean (SD)")
            } else {
                format!("{var}, median (Q1\u{2013}Q3)")
            };

            let mut header_cells = vec![var_label.clone()];
            for (group_label, indices) in &col_order {
                let nums: Vec<f64> = indices
                    .iter()
                    .filter_map(|&i| col.values.get(i).and_then(as_f64))
                    .collect();
                let display = if emit_mean_sd && emit_median_iqr {
                    format!("{} / {}", fmt_mean_sd(&nums), fmt_median_iqr(&nums))
                } else if emit_mean_sd {
                    fmt_mean_sd(&nums)
                } else {
                    fmt_median_iqr(&nums)
                };
                header_cells.push(display.clone());
                let metric_id = if emit_mean_sd && emit_median_iqr {
                    "cont.mean_sd_median_iqr"
                } else if emit_mean_sd {
                    "cont.mean_sd"
                } else {
                    "cont.median_iqr"
                };
                traces.push(CellTrace {
                    row_label: var_label.clone(),
                    variable: var.clone(),
                    level: None,
                    metric_id: metric_id.to_string(),
                    group: (*group_label).to_string(),
                    display_value: display,
                    numerator: None,
                    denominator: indices.len(),
                    n_used: nums.len(),
                });
            }
            row_entries.push(TableRow {
                row_type: RowType::VariableHeader,
                cells: header_cells,
                indent_level: 0,
                variable: var.clone(),
                p_value_display: Some(p_display.clone()),
                stat_display: Some(statistic_display.clone()),
            });

            // FIX5: Compact 模式 Missing 进 footer，不展开行
            if show_missing {
                let total_missing: usize = col_order.iter().map(|(_, indices)| {
                    indices.iter().filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true)).count()
                }).sum();
                if total_missing > 0 {
                    let detail: Vec<String> = col_order.iter().filter_map(|(lbl, indices)| {
                        let n = indices.iter().filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true)).count();
                        if n > 0 { Some(format!("{lbl}: {n}")) } else { None }
                    }).collect();
                    compact_footnotes.push(format!("{var}: missing data ({})", detail.join(", ")));
                }
            }
        } else {
            // Expanded 模式：空 header 行 + 独立 stat 子行
            let mut header_cells = vec![var.clone()];
            header_cells.extend(vec![String::new(); data_column_count]);
            row_entries.push(TableRow {
                row_type: RowType::VariableHeader,
                cells: header_cells,
                indent_level: 0,
                variable: var.clone(),
                p_value_display: Some(p_display.clone()),
                stat_display: Some(statistic_display.clone()),
            });

            if emit_mean_sd {
                let row_label = format!("{var}, mean (SD)");
                let mut row = vec!["mean (SD)".to_string()];
                for (group_label, indices) in &col_order {
                    let nums: Vec<f64> = indices
                        .iter()
                        .filter_map(|&i| col.values.get(i).and_then(as_f64))
                        .collect();
                    let display = fmt_mean_sd(&nums);
                    row.push(display.clone());
                    traces.push(CellTrace {
                        row_label: row_label.clone(),
                        variable: var.clone(),
                        level: None,
                        metric_id: "cont.mean_sd".to_string(),
                        group: (*group_label).to_string(),
                        display_value: display,
                        numerator: None,
                        denominator: indices.len(),
                        n_used: nums.len(),
                    });
                }
                row_entries.push(TableRow {
                    row_type: RowType::ContinuousStat,
                    cells: row,
                    indent_level: 1,
                    variable: var.clone(),
                    p_value_display: None,
                    stat_display: None,
                });
            }

            if emit_median_iqr {
                // FIX1: 子行标题也更新为 Q1–Q3
                let row_label = format!("{var}, median (Q1\u{2013}Q3)");
                let mut row = vec!["median (Q1\u{2013}Q3)".to_string()];
                for (group_label, indices) in &col_order {
                    let nums: Vec<f64> = indices
                        .iter()
                        .filter_map(|&i| col.values.get(i).and_then(as_f64))
                        .collect();
                    let display = fmt_median_iqr(&nums);
                    row.push(display.clone());
                    traces.push(CellTrace {
                        row_label: row_label.clone(),
                        variable: var.clone(),
                        level: None,
                        metric_id: "cont.median_iqr".to_string(),
                        group: (*group_label).to_string(),
                        display_value: display,
                        numerator: None,
                        denominator: indices.len(),
                        n_used: nums.len(),
                    });
                }
                row_entries.push(TableRow {
                    row_type: RowType::ContinuousStat,
                    cells: row,
                    indent_level: 1,
                    variable: var.clone(),
                    p_value_display: None,
                    stat_display: None,
                });
            }

            // FIX5: Expanded 模式才展开 Missing 行
            if show_missing {
                let row_label = format!("{var}, Missing n (%)");
                let mut miss_row = vec!["Missing n (%)".to_string()];
                for (group_label, indices) in &col_order {
                    let missing_n = indices
                        .iter()
                        .filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true))
                        .count();
                    let display = fmt_pct(missing_n, indices.len());
                    miss_row.push(display.clone());
                    traces.push(CellTrace {
                        row_label: row_label.clone(),
                        variable: var.clone(),
                        level: None,
                        metric_id: "cont.missing_n_pct".to_string(),
                        group: (*group_label).to_string(),
                        display_value: display,
                        numerator: Some(missing_n),
                        denominator: indices.len(),
                        n_used: indices.len().saturating_sub(missing_n),
                    });
                }
                row_entries.push(TableRow {
                    row_type: RowType::MissingRow,
                    cells: miss_row,
                    indent_level: 1,
                    variable: var.clone(),
                    p_value_display: None,
                    stat_display: None,
                });
            }
        }

        test_results.push(TestResult {
            variable: var.clone(),
            test_used: decision.test_used.clone(),
            statistic: decision.statistic,
            p_value: decision.p_value,
            p_display,
            statistic_display,
            normality_violated: decision.normality_violated,
            variance_homogeneous: decision.variance_homogeneous,
            expected_cell_min: None,
        });

        if show_normality_note && decision.use_nonparametric {
            if let Some(reason) = decision.normality_reason {
                footnotes.push(reason);
            }
        }
    }

    // ════════════════════════════════════════════════════════════════
    // 分类变量
    // ════════════════════════════════════════════════════════════════
    for var in &categorical_vars {
        let Some(col) = col_map.get(var) else { continue };

        let mut level_seen: HashSet<String> = HashSet::new();
        let mut levels: Vec<String> = Vec::new();
        for v in &col.values {
            if let Some(s) = as_trimmed_string(v) {
                if level_seen.insert(s.clone()) {
                    levels.push(s);
                }
            }
        }
        levels.sort_unstable();

        // FIX6: 判断是否二分类
        let is_binary = levels.len() == 2;

        let rows_n = levels.len();
        let cols_n = groups.len();
        let mut observed = vec![0.0f64; rows_n * cols_n];
        let mut row_idx_raw: Vec<usize> = Vec::new();
        let mut col_idx_raw: Vec<usize> = Vec::new();
        let level_index: HashMap<String, usize> = levels
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), i))
            .collect();

        for (gi, g) in groups.iter().enumerate() {
            if let Some(indices) = group_rows.get(g) {
                for &idx in indices {
                    if let Some(v) = col.values.get(idx).and_then(as_trimmed_string) {
                        if let Some(&ri) = level_index.get(&v) {
                            observed[ri * cols_n + gi] += 1.0;
                            row_idx_raw.push(ri);
                            col_idx_raw.push(gi);
                        }
                    }
                }
            }
        }

        let mut result = TestResult {
            variable: var.clone(),
            test_used: "No test".to_string(),
            statistic: f64::NAN,
            p_value: f64::NAN,
            p_display: "NA".to_string(),
            statistic_display: "NA".to_string(),
            normality_violated: false,
            variance_homogeneous: None,
            expected_cell_min: None,
        };

        if rows_n >= 2 && cols_n >= 2 && !row_idx_raw.is_empty() {
            let (expected, min_expected) = expected_frequencies(&observed, rows_n, cols_n)?;
            result.expected_cell_min = Some(min_expected);

            if min_expected >= 5.0 {
                let yates = rows_n == 2 && cols_n == 2;
                let chi2 = chi_square_statistic(&observed, &expected, rows_n, cols_n, yates)?;
                let df = (rows_n - 1) * (cols_n - 1);
                let dist = ChiSquared::new(df as f64).map_err(|e| format!("chi-square init failed: {e}"))?;
                let p = (1.0 - dist.cdf(chi2)).clamp(0.0, 1.0);
                result.test_used = if yates {
                    "Pearson chi-square (Yates corrected)".to_string()
                } else {
                    "Pearson chi-square".to_string()
                };
                result.statistic = chi2;
                result.p_value = p;
                result.p_display = fmt_p_value(p);
                result.statistic_display = format!("{:.2}", chi2);
            } else if rows_n == 2 && cols_n == 2 {
                let fisher = contingency::fisher_exact_impl(
                    observed.clone(),
                    2,
                    2,
                    contingency::FisherAlternative::TwoSided,
                )?;
                let chi2 = chi_square_statistic(&observed, &expected, rows_n, cols_n, false)?;
                result.test_used = "Fisher exact".to_string();
                result.statistic = chi2;
                result.p_value = fisher.p_value;
                result.p_display = fmt_p_value(fisher.p_value);
                result.statistic_display = format!("{:.2}", chi2);
            } else {
                let chi2 = chi_square_statistic(&observed, &expected, rows_n, cols_n, false)?;
                let p_mc = monte_carlo_fisher_p_value(
                    &row_idx_raw,
                    &col_idx_raw,
                    rows_n,
                    cols_n,
                    &expected,
                    chi2,
                    5000,
                )?;
                result.test_used = "Fisher exact (Monte Carlo)".to_string();
                result.statistic = chi2;
                result.p_value = p_mc;
                result.p_display = fmt_p_value(p_mc);
                result.statistic_display = format!("{:.2}", chi2);
            }
        }

        let p_display_cat   = result.p_display.clone();
        let stat_display_cat = result.statistic_display.clone();

        // FIX6: Compact + 二分类 → 折叠成一行，只展示 levels[0]
        if layout == TableLayout::Compact && is_binary {
            let show_level = &levels[0];
            let ref_level  = &levels[1];
            let var_label  = format!("{var}, no. (%)");

            let mut cells = vec![var_label.clone()];
            for (group_label, indices) in &col_order {
                let numer = indices.iter().filter(|&&i| {
                    col.values.get(i).and_then(as_trimmed_string).as_deref() == Some(show_level.as_str())
                }).count();
                let display = fmt_pct(numer, indices.len());
                cells.push(display.clone());
                traces.push(CellTrace {
                    row_label: var_label.clone(),
                    variable: var.clone(),
                    level: Some(show_level.clone()),
                    metric_id: "cat.n_pct".to_string(),
                    group: (*group_label).to_string(),
                    display_value: display,
                    numerator: Some(numer),
                    denominator: indices.len(),
                    n_used: indices.len(),
                });
            }
            row_entries.push(TableRow {
                row_type: RowType::VariableHeader,
                cells,
                indent_level: 0,
                variable: var.clone(),
                p_value_display: Some(p_display_cat.clone()),
                stat_display: Some(stat_display_cat.clone()),
            });

            // footer 注明展示 level 和参照 level
            compact_footnotes.push(format!(
                "{var}: showing \"{show_level}\"; reference = \"{ref_level}\""
            ));

            // FIX5: Compact 分类变量 Missing 也进 footer
            if show_missing {
                let total_missing: usize = col_order.iter().map(|(_, indices)| {
                    indices.iter().filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true)).count()
                }).sum();
                if total_missing > 0 {
                    let detail: Vec<String> = col_order.iter().filter_map(|(lbl, indices)| {
                        let n = indices.iter().filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true)).count();
                        if n > 0 { Some(format!("{lbl}: {n}")) } else { None }
                    }).collect();
                    compact_footnotes.push(format!("{var}: missing data ({})", detail.join(", ")));
                }
            }
        } else {
            // 多分类 或 Expanded 模式：展开所有 level 子行
            let mut header_cells = vec![format!("{var}, no. (%)")];
            header_cells.extend(vec![String::new(); data_column_count]);
            row_entries.push(TableRow {
                row_type: RowType::VariableHeader,
                cells: header_cells,
                indent_level: 0,
                variable: var.clone(),
                p_value_display: Some(p_display_cat.clone()),
                stat_display: Some(stat_display_cat.clone()),
            });

            for level in &levels {
                let row_label = format!("{var}: {level}, n (%)");
                let mut row = vec![level.clone()];
                for (group_label, indices) in &col_order {
                    let numer = indices.iter().filter(|&&i| {
                        col.values.get(i).and_then(as_trimmed_string).as_deref() == Some(level.as_str())
                    }).count();
                    let display = fmt_pct(numer, indices.len());
                    row.push(display.clone());
                    traces.push(CellTrace {
                        row_label: row_label.clone(),
                        variable: var.clone(),
                        level: Some(level.clone()),
                        metric_id: "cat.n_pct".to_string(),
                        group: (*group_label).to_string(),
                        display_value: display,
                        numerator: Some(numer),
                        denominator: indices.len(),
                        n_used: indices.len(),
                    });
                }
                row_entries.push(TableRow {
                    row_type: RowType::CategoricalLevel,
                    cells: row,
                    indent_level: 1,
                    variable: var.clone(),
                    p_value_display: None,
                    stat_display: None,
                });
            }

            // FIX5: Expanded 模式才展开 Missing 行
            if show_missing {
                let row_label = format!("{var}, Missing n (%)");
                let mut row = vec!["Missing n (%)".to_string()];
                for (group_label, indices) in &col_order {
                    let missing_n = indices
                        .iter()
                        .filter(|&&i| col.values.get(i).map(is_missing).unwrap_or(true))
                        .count();
                    let display = fmt_pct(missing_n, indices.len());
                    row.push(display.clone());
                    traces.push(CellTrace {
                        row_label: row_label.clone(),
                        variable: var.clone(),
                        level: None,
                        metric_id: "cat.missing_n_pct".to_string(),
                        group: (*group_label).to_string(),
                        display_value: display,
                        numerator: Some(missing_n),
                        denominator: indices.len(),
                        n_used: indices.len().saturating_sub(missing_n),
                    });
                }
                row_entries.push(TableRow {
                    row_type: RowType::MissingRow,
                    cells: row,
                    indent_level: 1,
                    variable: var.clone(),
                    p_value_display: None,
                    stat_display: None,
                });
            }
        }

        test_results.push(result);
    }

    // FIX4: 将 compact_footnotes 合并进 footnotes
    if !compact_footnotes.is_empty() {
        footnotes.extend(compact_footnotes);
    }

    if show_test_statistic {
        headers.push("Statistic".to_string());
    }
    if show_p_value {
        headers.push("P value".to_string());
    }

    let rows: Vec<TableRow> = row_entries
        .into_iter()
        .map(|mut row| {
            if show_test_statistic {
                row.cells.push(row.stat_display.clone().unwrap_or_default());
            }
            if show_p_value {
                row.cells.push(row.p_value_display.clone().unwrap_or_default());
            }
            row
        })
        .collect();

    let metric_catalog = vec![
        (
            "cont.mean_sd".to_string(),
            "Continuous variable summary: mean (SD).".to_string(),
        ),
        (
            "cont.median_iqr".to_string(),
            "Continuous variable summary: median (Q1\u{2013}Q3).".to_string(),
        ),
        (
            "cont.mean_sd_median_iqr".to_string(),
            "Continuous variable summary: mean (SD) / median (Q1\u{2013}Q3).".to_string(),
        ),
        (
            "cont.missing_n_pct".to_string(),
            "Continuous variable missing count and percentage.".to_string(),
        ),
        (
            "cat.n_pct".to_string(),
            "Categorical level count and percentage.".to_string(),
        ),
        (
            "cat.missing_n_pct".to_string(),
            "Categorical variable missing count and percentage.".to_string(),
        ),
    ];

    Ok(TableOneOutput {
        title: "Table 1. Baseline Characteristics".to_string(),
        headers,
        rows,
        groups,
        metric_catalog,
        traces,
        test_results,
        footnotes,
    })
}
