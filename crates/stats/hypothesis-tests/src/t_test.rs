//! t-test 方法族。
//!
//! 方法族使用统一 package、多个 method key。这样 TableOut、FigureOut 或 report-level
//! 自动解释都可以复用同一组统计 executor，而不需要为每个 t-test 变体新增 crate。

use crate::common::{atom, composite_atom, mean, preprocess_finite, sample_sd};
use crate::PACKAGE_KEY;
use report_shared::{
    AtomValue, Diagnostic, ExecutionLocation, ExecutionResultContract, LoadingHint, PluginFamily,
    PluginManifest, PluginRuntimeKind, ResultAtomBundle, ResultAtomComponent, ResultAtomDimension,
    ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal, StudentsT};
use thiserror::Error;

pub const ONE_SAMPLE_KEY: &str = "ttest.one_sample";
pub const INDEPENDENT_KEY: &str = "ttest.independent";
pub const WELCH_KEY: &str = "ttest.welch";
pub const PAIRED_KEY: &str = "ttest.paired";
pub const WILCOXON_SIGNED_RANK_KEY: &str = "wilcoxon.signed_rank";
const ZERO_VARIANCE_TOLERANCE: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneSampleTTestRequest {
    pub values: Vec<f64>,
    pub mu: f64,
    pub ci_level: Option<f64>,
    pub tail: Option<Tail>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoSampleTTestRequest {
    pub group_a: Vec<f64>,
    pub group_b: Vec<f64>,
    pub group_a_label: Option<String>,
    pub group_b_label: Option<String>,
    pub ci_level: Option<f64>,
    pub tail: Option<Tail>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedTTestRequest {
    pub before: Vec<f64>,
    pub after: Vec<f64>,
    pub ci_level: Option<f64>,
    pub tail: Option<Tail>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tail {
    #[default]
    TwoSided,
    Greater,
    Less,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneSampleTTestSummary {
    pub n_used: usize,
    pub mean: f64,
    pub sd: f64,
    pub se: f64,
    pub mean_diff: f64,
    pub t: f64,
    pub df: f64,
    pub p_value: f64,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoSampleTTestSummary {
    pub n_a: usize,
    pub n_b: usize,
    pub mean_a: f64,
    pub mean_b: f64,
    pub sd_a: f64,
    pub sd_b: f64,
    pub se: f64,
    pub mean_diff: f64,
    pub t: f64,
    pub df: f64,
    pub p_value: f64,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairedTTestSummary {
    pub n_pairs: usize,
    pub mean_before: f64,
    pub mean_after: f64,
    pub mean_diff: f64,
    pub sd_diff: f64,
    pub se: f64,
    pub t: f64,
    pub df: f64,
    pub p_value: f64,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WilcoxonSignedRankSummary {
    pub n_pairs: usize,
    pub n_used: usize,
    pub median_diff: f64,
    pub w_positive: f64,
    pub w_negative: f64,
    pub statistic: f64,
    pub z_value: f64,
    pub p_value: f64,
}

#[derive(Debug, Error, PartialEq)]
pub enum TTestError {
    #[error("{method} requires at least 2 finite values")]
    NotEnoughValues { method: &'static str },
    #[error("{method} requires at least 2 finite values in each group")]
    NotEnoughValuesPerGroup { method: &'static str },
    #[error("{method} requires paired vectors with the same length")]
    PairLengthMismatch { method: &'static str },
    #[error("{method} variance is zero")]
    ZeroVariance { method: &'static str },
    #[error("{method} invalid degrees of freedom")]
    InvalidDegreesOfFreedom { method: &'static str },
    #[error("{method} invalid ci_level")]
    InvalidCiLevel { method: &'static str },
    #[error("{method} failed to construct t distribution")]
    InvalidDistribution { method: &'static str },
    #[error("{method} failed to construct normal distribution")]
    InvalidNormalDistribution { method: &'static str },
}

pub fn manifests() -> Vec<PluginManifest> {
    vec![
        manifest(
            ONE_SAMPLE_KEY,
            vec!["analysis_variable".to_string(), "null_value".to_string()],
            one_sample_output_fields(),
        ),
        manifest(
            INDEPENDENT_KEY,
            vec![
                "analysis_variable".to_string(),
                "group_variable".to_string(),
            ],
            two_sample_output_fields(),
        ),
        manifest(
            WELCH_KEY,
            vec![
                "analysis_variable".to_string(),
                "group_variable".to_string(),
            ],
            two_sample_output_fields(),
        ),
        manifest(
            PAIRED_KEY,
            vec!["before_variable".to_string(), "after_variable".to_string()],
            paired_output_fields(),
        ),
        manifest(
            WILCOXON_SIGNED_RANK_KEY,
            vec!["before_variable".to_string(), "after_variable".to_string()],
            wilcoxon_output_fields(),
        ),
    ]
}

pub fn execute_one_sample(request: OneSampleTTestRequest) -> ResultAtomBundle {
    match compute_one_sample(
        &request.values,
        request.mu,
        request.tail.unwrap_or_default(),
        request.ci_level,
    ) {
        Ok(summary) => one_sample_atoms(summary, request.result_contract.as_ref()),
        Err(error) => error_bundle(ONE_SAMPLE_KEY, error),
    }
}

pub fn execute_independent(request: TwoSampleTTestRequest) -> ResultAtomBundle {
    match compute_independent(
        &request.group_a,
        &request.group_b,
        request.tail.unwrap_or_default(),
        request.ci_level,
    ) {
        Ok(summary) => two_sample_atoms(
            INDEPENDENT_KEY,
            summary,
            request.result_contract.as_ref(),
            request.group_a_label.as_deref(),
            request.group_b_label.as_deref(),
            request.ci_level,
        ),
        Err(error) => error_bundle(INDEPENDENT_KEY, error),
    }
}

pub fn execute_welch(request: TwoSampleTTestRequest) -> ResultAtomBundle {
    match compute_welch(
        &request.group_a,
        &request.group_b,
        request.tail.unwrap_or_default(),
        request.ci_level,
    ) {
        Ok(summary) => two_sample_atoms(
            WELCH_KEY,
            summary,
            request.result_contract.as_ref(),
            request.group_a_label.as_deref(),
            request.group_b_label.as_deref(),
            request.ci_level,
        ),
        Err(error) => error_bundle(WELCH_KEY, error),
    }
}

pub fn execute_paired(request: PairedTTestRequest) -> ResultAtomBundle {
    match compute_paired(
        &request.before,
        &request.after,
        request.tail.unwrap_or_default(),
        request.ci_level,
    ) {
        Ok(summary) => paired_atoms(summary, request.result_contract.as_ref()),
        Err(error) => error_bundle(PAIRED_KEY, error),
    }
}

pub fn execute_wilcoxon_signed_rank(request: PairedTTestRequest) -> ResultAtomBundle {
    match compute_wilcoxon_signed_rank(
        &request.before,
        &request.after,
        request.tail.unwrap_or_default(),
    ) {
        Ok(summary) => wilcoxon_atoms(summary, request.result_contract.as_ref()),
        Err(error) => error_bundle(WILCOXON_SIGNED_RANK_KEY, error),
    }
}

pub fn compute_one_sample(
    values: &[f64],
    mu: f64,
    tail: Tail,
    ci_level: Option<f64>,
) -> Result<OneSampleTTestSummary, TTestError> {
    let values = preprocess_finite(values);
    if values.len() < 2 {
        return Err(TTestError::NotEnoughValues {
            method: ONE_SAMPLE_KEY,
        });
    }

    let n = values.len();
    let mean = mean(&values);
    let sd = sample_sd(&values, mean);
    if sd == 0.0 {
        return Err(TTestError::ZeroVariance {
            method: ONE_SAMPLE_KEY,
        });
    }

    let se = sd / (n as f64).sqrt();
    let mean_diff = mean - mu;
    let df = (n as f64) - 1.0;
    let (t, p_value, ci_low, ci_high) =
        infer_from_difference(ONE_SAMPLE_KEY, mean_diff, se, df, tail, ci_level)?;

    Ok(OneSampleTTestSummary {
        n_used: n,
        mean,
        sd,
        se,
        mean_diff,
        t,
        df,
        p_value,
        ci_low,
        ci_high,
    })
}

pub fn compute_independent(
    group_a: &[f64],
    group_b: &[f64],
    tail: Tail,
    ci_level: Option<f64>,
) -> Result<TwoSampleTTestSummary, TTestError> {
    let a = preprocess_finite(group_a);
    let b = preprocess_finite(group_b);
    let stats = two_group_stats(INDEPENDENT_KEY, &a, &b)?;

    let df = (stats.n_a + stats.n_b - 2) as f64;
    let pooled_variance = (((stats.n_a - 1) as f64) * stats.sd_a.powi(2)
        + ((stats.n_b - 1) as f64) * stats.sd_b.powi(2))
        / df;
    let se = (pooled_variance * (1.0 / stats.n_a as f64 + 1.0 / stats.n_b as f64)).sqrt();
    let (t, p_value, ci_low, ci_high) =
        infer_from_difference(INDEPENDENT_KEY, stats.mean_diff, se, df, tail, ci_level)?;

    Ok(stats.into_summary(se, t, df, p_value, ci_low, ci_high))
}

pub fn compute_welch(
    group_a: &[f64],
    group_b: &[f64],
    tail: Tail,
    ci_level: Option<f64>,
) -> Result<TwoSampleTTestSummary, TTestError> {
    let a = preprocess_finite(group_a);
    let b = preprocess_finite(group_b);
    let stats = two_group_stats(WELCH_KEY, &a, &b)?;

    let var_a_over_n = stats.sd_a.powi(2) / stats.n_a as f64;
    let var_b_over_n = stats.sd_b.powi(2) / stats.n_b as f64;
    let se = (var_a_over_n + var_b_over_n).sqrt();
    let df_denominator = var_a_over_n.powi(2) / ((stats.n_a - 1) as f64)
        + var_b_over_n.powi(2) / ((stats.n_b - 1) as f64);
    let df = (var_a_over_n + var_b_over_n).powi(2) / df_denominator;
    let (t, p_value, ci_low, ci_high) =
        infer_from_difference(WELCH_KEY, stats.mean_diff, se, df, tail, ci_level)?;

    Ok(stats.into_summary(se, t, df, p_value, ci_low, ci_high))
}

pub fn compute_paired(
    before: &[f64],
    after: &[f64],
    tail: Tail,
    ci_level: Option<f64>,
) -> Result<PairedTTestSummary, TTestError> {
    if before.len() != after.len() {
        return Err(TTestError::PairLengthMismatch { method: PAIRED_KEY });
    }

    let pairs = before
        .iter()
        .zip(after.iter())
        .filter_map(|(before, after)| {
            if before.is_finite() && after.is_finite() {
                Some((*before, *after, after - before))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    if pairs.len() < 2 {
        return Err(TTestError::NotEnoughValues { method: PAIRED_KEY });
    }

    let before_values = pairs
        .iter()
        .map(|(before, _, _)| *before)
        .collect::<Vec<_>>();
    let after_values = pairs.iter().map(|(_, after, _)| *after).collect::<Vec<_>>();
    let diffs = pairs.iter().map(|(_, _, diff)| *diff).collect::<Vec<_>>();
    let mean_before = mean(&before_values);
    let mean_after = mean(&after_values);
    let mean_diff = mean(&diffs);
    let sd_diff = sample_sd(&diffs, mean_diff);
    if sd_diff <= ZERO_VARIANCE_TOLERANCE {
        return Err(TTestError::ZeroVariance { method: PAIRED_KEY });
    }

    let se = sd_diff / (pairs.len() as f64).sqrt();
    let df = (pairs.len() as f64) - 1.0;
    let (t, p_value, ci_low, ci_high) =
        infer_from_difference(PAIRED_KEY, mean_diff, se, df, tail, ci_level)?;

    Ok(PairedTTestSummary {
        n_pairs: pairs.len(),
        mean_before,
        mean_after,
        mean_diff,
        sd_diff,
        se,
        t,
        df,
        p_value,
        ci_low,
        ci_high,
    })
}

pub fn compute_wilcoxon_signed_rank(
    before: &[f64],
    after: &[f64],
    tail: Tail,
) -> Result<WilcoxonSignedRankSummary, TTestError> {
    if before.len() != after.len() {
        return Err(TTestError::PairLengthMismatch {
            method: WILCOXON_SIGNED_RANK_KEY,
        });
    }

    let diffs = before
        .iter()
        .zip(after.iter())
        .filter_map(|(before, after)| {
            (before.is_finite() && after.is_finite()).then_some(after - before)
        })
        .collect::<Vec<_>>();
    let non_zero_diffs = diffs
        .iter()
        .copied()
        .filter(|diff| diff.abs() > ZERO_VARIANCE_TOLERANCE)
        .collect::<Vec<_>>();
    if non_zero_diffs.len() < 2 {
        return Err(TTestError::NotEnoughValues {
            method: WILCOXON_SIGNED_RANK_KEY,
        });
    }

    let ranks = signed_abs_ranks(&non_zero_diffs);
    let w_positive = ranks
        .iter()
        .filter(|(diff, _rank)| *diff > 0.0)
        .map(|(_diff, rank)| *rank)
        .sum::<f64>();
    let w_negative = ranks
        .iter()
        .filter(|(diff, _rank)| *diff < 0.0)
        .map(|(_diff, rank)| *rank)
        .sum::<f64>();
    let statistic = w_positive.min(w_negative);
    let n = non_zero_diffs.len() as f64;
    let mean_w = n * (n + 1.0) / 4.0;
    let variance_w = wilcoxon_variance_with_tie_correction(&non_zero_diffs);
    if variance_w <= ZERO_VARIANCE_TOLERANCE || !variance_w.is_finite() {
        return Err(TTestError::ZeroVariance {
            method: WILCOXON_SIGNED_RANK_KEY,
        });
    }
    let z_value = wilcoxon_z(w_positive, mean_w, variance_w.sqrt(), tail);
    let distribution =
        Normal::new(0.0, 1.0).map_err(|_| TTestError::InvalidNormalDistribution {
            method: WILCOXON_SIGNED_RANK_KEY,
        })?;
    let p_value = p_value_from_normal(z_value, &distribution, tail);

    Ok(WilcoxonSignedRankSummary {
        n_pairs: diffs.len(),
        n_used: non_zero_diffs.len(),
        median_diff: median(non_zero_diffs.clone()),
        w_positive,
        w_negative,
        statistic,
        z_value,
        p_value,
    })
}

struct TwoGroupStats {
    n_a: usize,
    n_b: usize,
    mean_a: f64,
    mean_b: f64,
    sd_a: f64,
    sd_b: f64,
    mean_diff: f64,
}

impl TwoGroupStats {
    fn into_summary(
        self,
        se: f64,
        t: f64,
        df: f64,
        p_value: f64,
        ci_low: Option<f64>,
        ci_high: Option<f64>,
    ) -> TwoSampleTTestSummary {
        TwoSampleTTestSummary {
            n_a: self.n_a,
            n_b: self.n_b,
            mean_a: self.mean_a,
            mean_b: self.mean_b,
            sd_a: self.sd_a,
            sd_b: self.sd_b,
            se,
            mean_diff: self.mean_diff,
            t,
            df,
            p_value,
            ci_low,
            ci_high,
        }
    }
}

fn two_group_stats(
    method: &'static str,
    a: &[f64],
    b: &[f64],
) -> Result<TwoGroupStats, TTestError> {
    if a.len() < 2 || b.len() < 2 {
        return Err(TTestError::NotEnoughValuesPerGroup { method });
    }

    let mean_a = mean(a);
    let mean_b = mean(b);
    let sd_a = sample_sd(a, mean_a);
    let sd_b = sample_sd(b, mean_b);
    if sd_a == 0.0 || sd_b == 0.0 {
        return Err(TTestError::ZeroVariance { method });
    }

    Ok(TwoGroupStats {
        n_a: a.len(),
        n_b: b.len(),
        mean_a,
        mean_b,
        sd_a,
        sd_b,
        mean_diff: mean_a - mean_b,
    })
}

fn infer_from_difference(
    method: &'static str,
    mean_diff: f64,
    se: f64,
    df: f64,
    tail: Tail,
    ci_level: Option<f64>,
) -> Result<(f64, f64, Option<f64>, Option<f64>), TTestError> {
    if !df.is_finite() || df <= 0.0 || !se.is_finite() || se <= 0.0 {
        return Err(TTestError::InvalidDegreesOfFreedom { method });
    }

    let t = mean_diff / se;
    let distribution =
        StudentsT::new(0.0, 1.0, df).map_err(|_| TTestError::InvalidDistribution { method })?;
    let p_value = p_value_from_t(t, &distribution, tail);
    let (ci_low, ci_high) = confidence_interval(method, mean_diff, se, &distribution, ci_level)?;

    Ok((t, p_value, ci_low, ci_high))
}

fn confidence_interval(
    method: &'static str,
    estimate: f64,
    se: f64,
    distribution: &StudentsT,
    ci_level: Option<f64>,
) -> Result<(Option<f64>, Option<f64>), TTestError> {
    match ci_level {
        Some(level) => {
            if !(0.0 < level && level < 1.0) {
                return Err(TTestError::InvalidCiLevel { method });
            }
            let alpha = 1.0 - level;
            let tcrit = distribution.inverse_cdf(1.0 - alpha / 2.0);
            Ok((Some(estimate - tcrit * se), Some(estimate + tcrit * se)))
        }
        None => Ok((None, None)),
    }
}

fn p_value_from_t(t: f64, distribution: &StudentsT, tail: Tail) -> f64 {
    let p = match tail {
        Tail::TwoSided => 2.0 * (1.0 - distribution.cdf(t.abs())),
        Tail::Greater => 1.0 - distribution.cdf(t),
        Tail::Less => distribution.cdf(t),
    };
    p.clamp(0.0, 1.0)
}

fn p_value_from_normal(z: f64, distribution: &Normal, tail: Tail) -> f64 {
    let p = match tail {
        Tail::TwoSided => 2.0 * (1.0 - distribution.cdf(z.abs())),
        Tail::Greater => 1.0 - distribution.cdf(z),
        Tail::Less => distribution.cdf(z),
    };
    p.clamp(0.0, 1.0)
}

fn wilcoxon_z(w_positive: f64, mean_w: f64, sd_w: f64, tail: Tail) -> f64 {
    let continuity = match tail {
        Tail::TwoSided if w_positive > mean_w => -0.5,
        Tail::TwoSided if w_positive < mean_w => 0.5,
        Tail::Greater => -0.5,
        Tail::Less => 0.5,
        Tail::TwoSided => 0.0,
    };
    (w_positive - mean_w + continuity) / sd_w
}

fn signed_abs_ranks(diffs: &[f64]) -> Vec<(f64, f64)> {
    let mut indexed = diffs
        .iter()
        .enumerate()
        .map(|(index, diff)| (index, *diff, diff.abs()))
        .collect::<Vec<_>>();
    indexed.sort_by(|left, right| left.2.total_cmp(&right.2));
    let mut ranks = vec![0.0; diffs.len()];
    let mut start = 0;
    while start < indexed.len() {
        let mut end = start + 1;
        while end < indexed.len()
            && (indexed[end].2 - indexed[start].2).abs() <= ZERO_VARIANCE_TOLERANCE
        {
            end += 1;
        }
        let average_rank = ((start + 1 + end) as f64) / 2.0;
        for item in &indexed[start..end] {
            ranks[item.0] = average_rank;
        }
        start = end;
    }
    diffs.iter().copied().zip(ranks).collect()
}

fn wilcoxon_variance_with_tie_correction(diffs: &[f64]) -> f64 {
    let n = diffs.len() as f64;
    let mut abs_values = diffs.iter().map(|diff| diff.abs()).collect::<Vec<_>>();
    abs_values.sort_by(f64::total_cmp);
    let mut tie_correction = 0.0;
    let mut start = 0;
    while start < abs_values.len() {
        let mut end = start + 1;
        while end < abs_values.len()
            && (abs_values[end] - abs_values[start]).abs() <= ZERO_VARIANCE_TOLERANCE
        {
            end += 1;
        }
        let tie = (end - start) as f64;
        if tie > 1.0 {
            tie_correction += tie * (tie + 1.0) * (2.0 * tie + 1.0);
        }
        start = end;
    }
    (n * (n + 1.0) * (2.0 * n + 1.0) - tie_correction) / 24.0
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len() % 2 == 0 {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    }
}

fn manifest(key: &str, input_roles: Vec<String>, output_fields: Vec<String>) -> PluginManifest {
    PluginManifest {
        key: key.to_string(),
        family: PluginFamily::Comparison,
        version: env!("CARGO_PKG_VERSION").to_string(),
        input_roles,
        output_fields,
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some(PACKAGE_KEY.to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    }
}

fn one_sample_output_fields() -> Vec<String> {
    canonical_output_fields()
}

fn two_sample_output_fields() -> Vec<String> {
    canonical_output_fields()
}

fn paired_output_fields() -> Vec<String> {
    canonical_output_fields()
}

fn wilcoxon_output_fields() -> Vec<String> {
    ["estimate", "statistic", "z_value", "p_value"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

fn canonical_output_fields() -> Vec<String> {
    ["estimate", "ci95", "p_value"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

fn one_sample_atoms(
    summary: OneSampleTTestSummary,
    contract: Option<&ExecutionResultContract>,
) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: ONE_SAMPLE_KEY.to_string(),
        atoms: canonical_ttest_atoms(
            contract,
            summary.mean_diff,
            summary.se,
            summary.df,
            summary.p_value,
        ),
        diagnostics: Vec::new(),
    }
}

fn two_sample_atoms(
    method_key: &str,
    summary: TwoSampleTTestSummary,
    contract: Option<&ExecutionResultContract>,
    group_a_label: Option<&str>,
    group_b_label: Option<&str>,
    ci_level: Option<f64>,
) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: two_sample_ttest_atoms(
            contract,
            &summary,
            group_a_label,
            group_b_label,
            ci_level.unwrap_or(0.95),
        ),
        diagnostics: Vec::new(),
    }
}

fn two_sample_ttest_atoms(
    contract: Option<&ExecutionResultContract>,
    summary: &TwoSampleTTestSummary,
    comparator_label: Option<&str>,
    reference_label: Option<&str>,
    ci_level: f64,
) -> Vec<report_shared::ResultAtom> {
    canonical_ttest_atoms(
        contract,
        summary.mean_diff,
        summary.se,
        summary.df,
        summary.p_value,
    )
    .into_iter()
    .chain(group_summary_atoms(
        contract,
        "comparator",
        comparator_label.unwrap_or("Comparator"),
        summary.n_a,
        summary.mean_a,
        summary.sd_a,
        ci_level,
    ))
    .chain(group_summary_atoms(
        contract,
        "reference",
        reference_label.unwrap_or("Reference"),
        summary.n_b,
        summary.mean_b,
        summary.sd_b,
        ci_level,
    ))
    .collect()
}

fn group_summary_atoms(
    contract: Option<&ExecutionResultContract>,
    prefix: &str,
    label: &str,
    n: usize,
    mean: f64,
    sd: f64,
    ci_level: f64,
) -> Vec<report_shared::ResultAtom> {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("table");
    let dimensions = contract
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default();
    let metrics = contract
        .map(|contract| contract.metrics.as_slice())
        .unwrap_or(&[]);
    let group_metric = format!("{prefix}_group");
    let n_metric = format!("{prefix}_n");
    let value_metric = format!("{prefix}_value_ci95");
    let mut atoms = Vec::new();

    if metrics.contains(&group_metric) {
        let mut result_atom = atom(
            &atom_id(semantic_unit_id, &group_metric, &dimensions),
            semantic_unit_id,
            &group_metric,
            ResultFamilyKind::Descriptive,
            AtomValue::Text(label.to_string()),
        );
        result_atom.dimensions = dimensions.clone();
        atoms.push(result_atom);
    }

    if metrics.contains(&n_metric) {
        let mut result_atom = atom(
            &atom_id(semantic_unit_id, &n_metric, &dimensions),
            semantic_unit_id,
            &n_metric,
            ResultFamilyKind::Descriptive,
            AtomValue::Number(n as f64),
        );
        result_atom.dimensions = dimensions.clone();
        atoms.push(result_atom);
    }

    if metrics.contains(&value_metric) {
        if let Some((lower, upper)) = group_mean_ci(mean, sd, n, ci_level) {
            let mut result_atom = composite_atom(
                &atom_id(semantic_unit_id, &value_metric, &dimensions),
                semantic_unit_id,
                &value_metric,
                ResultFamilyKind::Descriptive,
                vec![
                    ResultAtomComponent {
                        key: "lower".to_string(),
                        value: AtomValue::Number(lower),
                        label: Some("Lower".to_string()),
                    },
                    ResultAtomComponent {
                        key: "upper".to_string(),
                        value: AtomValue::Number(upper),
                        label: Some("Upper".to_string()),
                    },
                ],
            );
            result_atom.value = AtomValue::Number(mean);
            result_atom.dimensions = dimensions.clone();
            atoms.push(result_atom);
        }
    }

    atoms
}

fn group_mean_ci(mean: f64, sd: f64, n: usize, ci_level: f64) -> Option<(f64, f64)> {
    if n < 2 || !mean.is_finite() || !sd.is_finite() {
        return None;
    }

    let alpha = 1.0 - ci_level;
    let distribution = StudentsT::new(0.0, 1.0, (n as f64) - 1.0).ok()?;
    let critical = distribution.inverse_cdf(1.0 - alpha / 2.0);
    let margin = critical * sd / (n as f64).sqrt();
    Some((mean - margin, mean + margin))
}

fn paired_atoms(
    summary: PairedTTestSummary,
    contract: Option<&ExecutionResultContract>,
) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: PAIRED_KEY.to_string(),
        atoms: canonical_ttest_atoms(
            contract,
            summary.mean_diff,
            summary.se,
            summary.df,
            summary.p_value,
        ),
        diagnostics: Vec::new(),
    }
}

fn wilcoxon_atoms(
    summary: WilcoxonSignedRankSummary,
    contract: Option<&ExecutionResultContract>,
) -> ResultAtomBundle {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("table");
    let default_metrics = vec![
        "estimate".to_string(),
        "statistic".to_string(),
        "p_value".to_string(),
    ];
    let metrics = contract
        .map(|contract| contract.metrics.as_slice())
        .unwrap_or(default_metrics.as_slice());
    let dimensions = contract
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default();
    let mut atoms = Vec::new();

    for metric in metrics {
        let value = match metric.as_str() {
            "estimate" => Some(summary.median_diff),
            "statistic" => Some(summary.statistic),
            "z_value" => Some(summary.z_value),
            "p_value" => Some(summary.p_value),
            "n" | "n_pairs" => Some(summary.n_pairs as f64),
            _ => None,
        };
        if let Some(value) = value {
            let mut result_atom = atom(
                &atom_id(semantic_unit_id, metric, &dimensions),
                semantic_unit_id,
                metric,
                ResultFamilyKind::Inference,
                AtomValue::Number(value),
            );
            result_atom.dimensions = dimensions.clone();
            atoms.push(result_atom);
        }
    }

    ResultAtomBundle {
        plugin_key: WILCOXON_SIGNED_RANK_KEY.to_string(),
        atoms,
        diagnostics: Vec::new(),
    }
}

fn canonical_ttest_atoms(
    contract: Option<&ExecutionResultContract>,
    estimate: f64,
    se: f64,
    df: f64,
    p_value: f64,
) -> Vec<report_shared::ResultAtom> {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("table");
    let default_metrics = vec![
        "estimate".to_string(),
        "ci95".to_string(),
        "p_value".to_string(),
    ];
    let metrics = contract
        .map(|contract| contract.metrics.as_slice())
        .unwrap_or(default_metrics.as_slice());
    let dimensions = contract
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default();
    let mut atoms = Vec::new();

    for metric in metrics {
        match metric.as_str() {
            "estimate" => {
                let mut result_atom = atom(
                    &atom_id(semantic_unit_id, "estimate", &dimensions),
                    semantic_unit_id,
                    "estimate",
                    ResultFamilyKind::Inference,
                    AtomValue::Number(estimate),
                );
                result_atom.dimensions = dimensions.clone();
                atoms.push(result_atom);
            }
            "p_value" => {
                let mut result_atom = atom(
                    &atom_id(semantic_unit_id, "p_value", &dimensions),
                    semantic_unit_id,
                    "p_value",
                    ResultFamilyKind::Inference,
                    AtomValue::Number(p_value),
                );
                result_atom.dimensions = dimensions.clone();
                atoms.push(result_atom);
            }
            metric if ci_level_from_metric_key(metric).is_some() => {
                if let Some((ci_low, ci_high)) =
                    interval_for_level(estimate, se, df, ci_level_from_metric_key(metric).unwrap())
                {
                    let mut result_atom = composite_atom(
                        &atom_id(semantic_unit_id, metric, &dimensions),
                        semantic_unit_id,
                        metric,
                        ResultFamilyKind::Inference,
                        vec![
                            ResultAtomComponent {
                                key: "lower".to_string(),
                                value: AtomValue::Number(ci_low),
                                label: Some("Lower".to_string()),
                            },
                            ResultAtomComponent {
                                key: "upper".to_string(),
                                value: AtomValue::Number(ci_high),
                                label: Some("Upper".to_string()),
                            },
                        ],
                    );
                    result_atom.dimensions = dimensions.clone();
                    atoms.push(result_atom);
                }
            }
            _ => {}
        }
    }

    atoms
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let dimension_suffix = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|");

    if dimension_suffix.is_empty() {
        format!("{semantic_unit_id}:{metric_key}")
    } else {
        format!("{semantic_unit_id}:{dimension_suffix}:{metric_key}")
    }
}

fn ci_level_from_metric_key(metric_key: &str) -> Option<f64> {
    let normalized = metric_key.to_ascii_lowercase();
    if let Some(raw) = normalized.strip_prefix("ci=") {
        return parse_ci_level(raw);
    }
    if let Some(raw) = normalized.strip_prefix("ci") {
        if raw.len() == 2 && raw.chars().all(|ch| ch.is_ascii_digit()) {
            return parse_ci_level(&format!("0.{raw}"));
        }
    }
    None
}

fn parse_ci_level(raw: &str) -> Option<f64> {
    let level = raw.parse::<f64>().ok()?;
    (level.is_finite() && level > 0.0 && level < 1.0).then_some(level)
}

fn interval_for_level(estimate: f64, se: f64, df: f64, level: f64) -> Option<(f64, f64)> {
    let distribution = StudentsT::new(0.0, 1.0, df).ok()?;
    let critical = distribution.inverse_cdf(1.0 - (1.0 - level) / 2.0);
    Some((estimate - critical * se, estimate + critical * se))
}

fn error_bundle(method_key: &str, error: TTestError) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: Vec::new(),
        diagnostics: vec![Diagnostic::error(
            "stats.ttest.execution_failed",
            error.to_string(),
        )],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use report_shared::AtomValue;

    #[test]
    fn computes_one_sample_t_test_atoms() {
        let bundle = execute_one_sample(OneSampleTTestRequest {
            values: vec![2.0, 4.0, 6.0, 8.0],
            mu: 0.0,
            ci_level: Some(0.95),
            tail: None,
            result_contract: None,
        });

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, ONE_SAMPLE_KEY);
        assert_close(number_atom(&bundle, "p_value"), 0.030_466_291_662_170_977);
        assert_close(
            component_atom(&bundle, "ci95", "lower"),
            0.891_479_486_478_962_4,
        );
        assert_close(
            component_atom(&bundle, "ci95", "upper"),
            9.108_520_513_521_038,
        );
    }

    #[test]
    fn computes_independent_t_test_atoms() {
        let bundle = execute_independent(TwoSampleTTestRequest {
            group_a: vec![10.0, 12.0, 13.0, 15.0],
            group_b: vec![6.0, 8.0, 9.0, 11.0],
            group_a_label: None,
            group_b_label: None,
            ci_level: Some(0.95),
            tail: Some(Tail::TwoSided),
            result_contract: None,
        });

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, INDEPENDENT_KEY);
        assert_close(number_atom(&bundle, "estimate"), 4.0);
        assert_close(number_atom(&bundle, "p_value"), 0.034_759_606_610_009_1);
    }

    #[test]
    fn computes_requested_ci90_and_parameterized_ci_atoms() {
        let bundle = execute_independent(TwoSampleTTestRequest {
            group_a: vec![10.0, 12.0, 13.0, 15.0],
            group_b: vec![6.0, 8.0, 9.0, 11.0],
            group_a_label: None,
            group_b_label: None,
            ci_level: Some(0.95),
            tail: Some(Tail::TwoSided),
            result_contract: Some(ExecutionResultContract {
                semantic_unit_id: "statement:0:target:CHG:comparison:pairwise".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "ci90".to_string(),
                    "ci=0.8".to_string(),
                ],
                ci_level: Some("0.9".to_string()),
                comparison: None,
                paired: None,
                binary_success_values: Vec::new(),
                binary_effect: None,
                binary_ci_method: None,
                binary_test_method: None,
                binary_group_ci_method: None,
                binary_strata: Vec::new(),
                binary_standardization: None,
                dimensions: Vec::new(),
                filters: Vec::new(),
                safety_overview_rules: Vec::new(),
                model_design: None,
                mmrm_design: None,
                lsmeans: Vec::new(),
            }),
        });

        assert!(bundle.diagnostics.is_empty());
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "ci90"));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "ci=0.8"));
        assert!(
            component_atom(&bundle, "ci=0.8", "upper") < component_atom(&bundle, "ci90", "upper")
        );
    }

    #[test]
    fn computes_welch_t_test_atoms() {
        let bundle = execute_welch(TwoSampleTTestRequest {
            group_a: vec![10.0, 12.0, 13.0, 15.0],
            group_b: vec![6.0, 8.0, 9.0, 11.0],
            group_a_label: None,
            group_b_label: None,
            ci_level: Some(0.95),
            tail: Some(Tail::TwoSided),
            result_contract: None,
        });

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, WELCH_KEY);
        assert_close(number_atom(&bundle, "estimate"), 4.0);
        assert_close(number_atom(&bundle, "p_value"), 0.034_759_606_610_009_1);
    }

    #[test]
    fn computes_paired_t_test_atoms() {
        let bundle = execute_paired(PairedTTestRequest {
            before: vec![10.0, 12.0, 13.0, 15.0],
            after: vec![12.0, 13.0, 15.0, 18.0],
            ci_level: Some(0.95),
            tail: Some(Tail::TwoSided),
            result_contract: None,
        });

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, PAIRED_KEY);
        assert_close(number_atom(&bundle, "estimate"), 2.0);
        assert_close(number_atom(&bundle, "p_value"), 0.016_276_603_459_428_607);
    }

    #[test]
    fn rejects_zero_variance() {
        let bundle = execute_one_sample(OneSampleTTestRequest {
            values: vec![1.0, 1.0, 1.0],
            mu: 0.0,
            ci_level: None,
            tail: None,
            result_contract: None,
        });

        assert!(bundle.atoms.is_empty());
        assert_eq!(bundle.diagnostics.len(), 1);
        assert_eq!(bundle.diagnostics[0].code, "stats.ttest.execution_failed");
    }

    #[test]
    fn paired_t_test_rejects_near_zero_difference_variance() {
        let bundle = execute_paired(PairedTTestRequest {
            before: vec![10.0, 12.0, 14.0],
            after: vec![8.6, 10.6, 12.6],
            ci_level: Some(0.95),
            tail: Some(Tail::TwoSided),
            result_contract: None,
        });

        assert!(bundle.atoms.is_empty());
        assert_eq!(bundle.diagnostics.len(), 1);
        assert_eq!(bundle.diagnostics[0].code, "stats.ttest.execution_failed");
    }

    #[test]
    fn computes_wilcoxon_signed_rank_atoms() {
        let bundle = execute_wilcoxon_signed_rank(PairedTTestRequest {
            before: vec![10.0, 12.0, 14.0, 9.0, 13.0, 11.0],
            after: vec![4.8, 6.5, 9.0, 3.7, 8.1, 5.6],
            ci_level: None,
            tail: Some(Tail::TwoSided),
            result_contract: None,
        });

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, WILCOXON_SIGNED_RANK_KEY);
        assert_close(number_atom(&bundle, "estimate"), -5.25);
        assert_close(number_atom(&bundle, "statistic"), 0.0);
        assert!(number_atom(&bundle, "p_value") > 0.0);
    }

    fn number_atom(bundle: &ResultAtomBundle, metric_key: &str) -> f64 {
        bundle
            .atoms
            .iter()
            .find(|atom| atom.metric_key == metric_key)
            .and_then(|atom| match atom.value {
                AtomValue::Number(value) => Some(value),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing numeric atom {metric_key}"))
    }

    fn component_atom(bundle: &ResultAtomBundle, metric_key: &str, component_key: &str) -> f64 {
        bundle
            .atoms
            .iter()
            .find(|atom| atom.metric_key == metric_key)
            .and_then(|atom| {
                atom.components
                    .iter()
                    .find(|component| component.key == component_key)
            })
            .and_then(|component| match component.value {
                AtomValue::Number(value) => Some(value),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing component {metric_key}.{component_key}"))
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "actual {actual} expected {expected}"
        );
    }
}
