//! 二分类 responder / contingency 方法族。
//!
//! 这里放不依赖模型设计矩阵的轻量二分类 kernel。带协变量调整的 OR 仍属于
//! `linear-models` / 后续 generalized model 包。

use crate::common::{atom, composite_atom};
use crate::PACKAGE_KEY;
use report_shared::{
    AtomValue, Diagnostic, ExecutionLocation, ExecutionResultContract, LoadingHint, PluginFamily,
    PluginManifest, PluginRuntimeKind, ResultAtom, ResultAtomBundle, ResultAtomComponent,
    ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF};

pub const RISK_DIFFERENCE_KEY: &str = "binary.risk_difference";
pub const RISK_RATIO_KEY: &str = "binary.risk_ratio";
pub const ODDS_RATIO_KEY: &str = "binary.odds_ratio";
pub const FISHER_EXACT_KEY: &str = "binary.fisher_exact";
pub const CHI_SQUARE_KEY: &str = "binary.chi_square";
pub const CHI_SQUARE_YATES_KEY: &str = "binary.chi_square_yates";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryContrastRequest {
    pub reference_success: usize,
    pub reference_total: usize,
    pub comparator_success: usize,
    pub comparator_total: usize,
    pub reference_label: Option<String>,
    pub comparator_label: Option<String>,
    pub ci_level: Option<f64>,
    #[serde(default)]
    pub effect: Option<String>,
    #[serde(default)]
    pub ci_method: Option<String>,
    #[serde(default)]
    pub test_method: Option<String>,
    #[serde(default)]
    pub group_ci_method: Option<String>,
    #[serde(default)]
    pub strata: Vec<BinaryContrastStratum>,
    #[serde(default)]
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryContrastStratum {
    pub stratum_id: String,
    #[serde(default)]
    pub levels: Vec<BinaryStratumLevel>,
    pub reference_success: usize,
    pub reference_total: usize,
    pub comparator_success: usize,
    pub comparator_total: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryStratumLevel {
    pub variable: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryEffect {
    RiskDifference,
    RiskRatio,
    OddsRatio,
    PValueOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryCiMethod {
    Newcombe,
    MiettinenNurminen,
    Wald,
    LogWald,
    MantelHaenszel,
    Score,
    Exact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryTestMethod {
    Fisher,
    ChiSquare,
    ChiSquareYates,
    Wald,
    Cmh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryGroupCiMethod {
    Wilson,
    ClopperPearson,
    Wald,
}

pub fn manifests() -> Vec<PluginManifest> {
    [
        RISK_DIFFERENCE_KEY,
        RISK_RATIO_KEY,
        ODDS_RATIO_KEY,
        FISHER_EXACT_KEY,
        CHI_SQUARE_KEY,
        CHI_SQUARE_YATES_KEY,
    ]
    .into_iter()
    .map(|key| PluginManifest {
        key: key.to_string(),
        family: PluginFamily::Comparison,
        version: env!("CARGO_PKG_VERSION").to_string(),
        input_roles: vec![
            "reference_success".to_string(),
            "reference_total".to_string(),
            "comparator_success".to_string(),
            "comparator_total".to_string(),
        ],
        output_fields: vec![
            "reference_group".to_string(),
            "reference_n".to_string(),
            "reference_event_pct".to_string(),
            "reference_value_ci95".to_string(),
            "comparator_group".to_string(),
            "comparator_n".to_string(),
            "comparator_event_pct".to_string(),
            "comparator_value_ci95".to_string(),
            "estimate".to_string(),
            "ci95".to_string(),
            "statistic".to_string(),
            "p_value".to_string(),
        ],
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some(PACKAGE_KEY.to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    })
    .collect()
}

pub fn execute_risk_difference(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_effect(RISK_DIFFERENCE_KEY, request, BinaryEffect::RiskDifference)
}

pub fn execute_risk_ratio(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_effect(RISK_RATIO_KEY, request, BinaryEffect::RiskRatio)
}

pub fn execute_odds_ratio(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_effect(ODDS_RATIO_KEY, request, BinaryEffect::OddsRatio)
}

pub fn execute_fisher_exact(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_effect(FISHER_EXACT_KEY, request, BinaryEffect::PValueOnly)
}

pub fn execute_chi_square(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_test(CHI_SQUARE_KEY, request, false)
}

pub fn execute_chi_square_yates(request: BinaryContrastRequest) -> ResultAtomBundle {
    execute_binary_test(CHI_SQUARE_YATES_KEY, request, true)
}

fn execute_binary_effect(
    method_key: &str,
    request: BinaryContrastRequest,
    effect: BinaryEffect,
) -> ResultAtomBundle {
    if let Some(error) = validate_request(&request) {
        return error_bundle(method_key, error);
    }

    let ci_level = request.ci_level.unwrap_or(0.95);
    let group_ci_method = group_ci_method(&request);
    let reference = group_summary(
        request.reference_success,
        request.reference_total,
        ci_level,
        group_ci_method,
    );
    let comparator = group_summary(
        request.comparator_success,
        request.comparator_total,
        ci_level,
        group_ci_method,
    );
    let resolved_test = test_method(&request);
    let p_value = test_p_value(&request, &reference, &comparator, resolved_test);
    let statistic = match resolved_test {
        BinaryTestMethod::ChiSquare | BinaryTestMethod::ChiSquareYates => {
            Some(chi_square_statistic(
                &request,
                matches!(resolved_test, BinaryTestMethod::ChiSquareYates),
            ))
        }
        BinaryTestMethod::Wald => Some(diff_z(&reference, &comparator).powi(2)),
        BinaryTestMethod::Cmh => stratified_cmh_statistic(&request),
        BinaryTestMethod::Fisher => None,
    };
    let effect = requested_effect(&request).unwrap_or(effect);
    let ci_method = effect_ci_method(&request, effect);
    let (estimate, ci) = match effect {
        BinaryEffect::RiskDifference => {
            let stratified = stratified_risk_difference(&request, ci_level);
            let estimate = stratified
                .map(|estimate| estimate.estimate)
                .unwrap_or(comparator.rate - reference.rate);
            let (lower, upper) = stratified
                .map(|estimate| (estimate.lower, estimate.upper))
                .unwrap_or_else(|| {
                    risk_difference_ci(&reference, &comparator, ci_method, ci_level)
                });
            (
                Some(estimate),
                Some((lower.clamp(-1.0, 1.0), upper.clamp(-1.0, 1.0))),
            )
        }
        BinaryEffect::RiskRatio => stratified_mantel_haenszel_ratio(&request, false, ci_level)
            .unwrap_or_else(|| log_ratio_effect(&reference, &comparator, false, ci_level)),
        BinaryEffect::OddsRatio => stratified_mantel_haenszel_ratio(&request, true, ci_level)
            .unwrap_or_else(|| log_ratio_effect(&reference, &comparator, true, ci_level)),
        BinaryEffect::PValueOnly => (None, None),
    };

    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: binary_atoms(
            &request,
            estimate,
            ci,
            Some(p_value),
            statistic,
            &reference,
            &comparator,
        ),
        diagnostics: Vec::new(),
    }
}

fn execute_binary_test(
    method_key: &str,
    request: BinaryContrastRequest,
    yates: bool,
) -> ResultAtomBundle {
    if let Some(error) = validate_request(&request) {
        return error_bundle(method_key, error);
    }
    let ci_level = request.ci_level.unwrap_or(0.95);
    let group_ci_method = group_ci_method(&request);
    let reference = group_summary(
        request.reference_success,
        request.reference_total,
        ci_level,
        group_ci_method,
    );
    let comparator = group_summary(
        request.comparator_success,
        request.comparator_total,
        ci_level,
        group_ci_method,
    );
    let resolved_test = if yates {
        BinaryTestMethod::ChiSquareYates
    } else {
        test_method(&request)
    };
    let statistic = match resolved_test {
        BinaryTestMethod::ChiSquare | BinaryTestMethod::ChiSquareYates => {
            Some(chi_square_statistic(
                &request,
                matches!(resolved_test, BinaryTestMethod::ChiSquareYates),
            ))
        }
        BinaryTestMethod::Wald => Some(diff_z(&reference, &comparator).powi(2)),
        BinaryTestMethod::Cmh => stratified_cmh_statistic(&request),
        BinaryTestMethod::Fisher => None,
    };
    let p_value = test_p_value(&request, &reference, &comparator, resolved_test);

    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: binary_atoms(
            &request,
            None,
            None,
            Some(p_value),
            statistic,
            &reference,
            &comparator,
        ),
        diagnostics: Vec::new(),
    }
}

#[derive(Debug, Clone, Copy)]
struct BinaryGroupSummary {
    success: usize,
    total: usize,
    failure: usize,
    rate: f64,
    ci_lower: f64,
    ci_upper: f64,
}

fn group_summary(
    success: usize,
    total: usize,
    ci_level: f64,
    group_ci_method: BinaryGroupCiMethod,
) -> BinaryGroupSummary {
    let rate = success as f64 / total as f64;
    let (ci_lower, ci_upper) = match group_ci_method {
        BinaryGroupCiMethod::Wilson => wilson_interval(success, total, ci_level),
        BinaryGroupCiMethod::ClopperPearson => clopper_pearson_interval(success, total, ci_level),
        BinaryGroupCiMethod::Wald => wald_proportion_interval(success, total, ci_level),
    };
    BinaryGroupSummary {
        success,
        total,
        failure: total - success,
        rate,
        ci_lower,
        ci_upper,
    }
}

fn log_ratio_effect(
    reference: &BinaryGroupSummary,
    comparator: &BinaryGroupSummary,
    odds: bool,
    ci_level: f64,
) -> (Option<f64>, Option<(f64, f64)>) {
    let needs_correction = reference.success == 0
        || comparator.success == 0
        || reference.failure == 0
        || comparator.failure == 0;
    let c = if needs_correction { 0.5 } else { 0.0 };
    let rs = reference.success as f64 + c;
    let rf = reference.failure as f64 + c;
    let rt = reference.total as f64 + 2.0 * c;
    let cs = comparator.success as f64 + c;
    let cf = comparator.failure as f64 + c;
    let ct = comparator.total as f64 + 2.0 * c;
    let (log_estimate, se) = if odds {
        (
            (cs * rf / (cf * rs)).ln(),
            (1.0 / cs + 1.0 / cf + 1.0 / rs + 1.0 / rf).sqrt(),
        )
    } else {
        (
            (cs / ct / (rs / rt)).ln(),
            (1.0 / cs - 1.0 / ct + 1.0 / rs - 1.0 / rt).sqrt(),
        )
    };
    let z = z_for_ci_level(ci_level);
    (
        Some(log_estimate.exp()),
        Some(((log_estimate - z * se).exp(), (log_estimate + z * se).exp())),
    )
}

fn risk_difference_ci(
    reference: &BinaryGroupSummary,
    comparator: &BinaryGroupSummary,
    method: BinaryCiMethod,
    ci_level: f64,
) -> (f64, f64) {
    let estimate = comparator.rate - reference.rate;
    match method {
        BinaryCiMethod::Wald => {
            let se = ((comparator.rate * (1.0 - comparator.rate) / comparator.total as f64)
                + (reference.rate * (1.0 - reference.rate) / reference.total as f64))
                .sqrt();
            let z = z_for_ci_level(ci_level);
            (estimate - z * se, estimate + z * se)
        }
        BinaryCiMethod::Newcombe
        | BinaryCiMethod::MiettinenNurminen
        | BinaryCiMethod::MantelHaenszel
        | BinaryCiMethod::Score
        | BinaryCiMethod::Exact
        | BinaryCiMethod::LogWald => {
            let lower = estimate
                - ((comparator.rate - comparator.ci_lower).powi(2)
                    + (reference.ci_upper - reference.rate).powi(2))
                .sqrt();
            let upper = estimate
                + ((comparator.ci_upper - comparator.rate).powi(2)
                    + (reference.rate - reference.ci_lower).powi(2))
                .sqrt();
            (lower, upper)
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct StratifiedEstimate {
    estimate: f64,
    lower: f64,
    upper: f64,
}

fn stratified_risk_difference(
    request: &BinaryContrastRequest,
    ci_level: f64,
) -> Option<StratifiedEstimate> {
    let strata = valid_strata(request);
    if strata.is_empty() {
        return None;
    }
    let total_n = strata.iter().map(|stratum| stratum.total()).sum::<usize>() as f64;
    if total_n <= 0.0 {
        return None;
    }
    let mut estimate = 0.0;
    let mut variance = 0.0;
    for stratum in strata {
        let weight = stratum.total() as f64 / total_n;
        let rd = stratum.comparator_rate() - stratum.reference_rate();
        let var = proportion_variance(stratum.comparator_success, stratum.comparator_total)
            + proportion_variance(stratum.reference_success, stratum.reference_total);
        estimate += weight * rd;
        variance += weight * weight * var;
    }
    let z = z_for_ci_level(ci_level);
    let se = variance.sqrt();
    Some(StratifiedEstimate {
        estimate,
        lower: estimate - z * se,
        upper: estimate + z * se,
    })
}

fn stratified_mantel_haenszel_ratio(
    request: &BinaryContrastRequest,
    odds: bool,
    ci_level: f64,
) -> Option<(Option<f64>, Option<(f64, f64)>)> {
    let strata = valid_strata(request);
    if strata.is_empty() {
        return None;
    }
    let mut numerator = 0.0;
    let mut denominator = 0.0;
    for stratum in strata {
        let n = stratum.total() as f64;
        if n <= 0.0 {
            continue;
        }
        let cs = stratum.comparator_success as f64;
        let cf = stratum.comparator_failure() as f64;
        let rs = stratum.reference_success as f64;
        let rf = stratum.reference_failure() as f64;
        if odds {
            numerator += cs * rf / n;
            denominator += cf * rs / n;
        } else {
            numerator += cs * stratum.reference_total as f64 / n;
            denominator += rs * stratum.comparator_total as f64 / n;
        }
    }
    if numerator <= 0.0 || denominator <= 0.0 {
        return None;
    }
    let estimate = numerator / denominator;
    let log_estimate = estimate.ln();
    // 第一版用 MH 点估计 + log-Wald 方差近似；后续可替换为严格 Robins-Breslow-Greenland 方差。
    let (pooled_reference, pooled_comparator) = pooled_group_summaries(&valid_strata(request))?;
    let (_, ci) = log_ratio_effect(&pooled_reference, &pooled_comparator, odds, ci_level);
    let z = z_for_ci_level(ci_level);
    let se = ci
        .map(|(lower, upper)| ((upper.ln() - lower.ln()) / (2.0 * z)).abs())
        .unwrap_or(0.0);
    Some((
        Some(estimate),
        Some(((log_estimate - z * se).exp(), (log_estimate + z * se).exp())),
    ))
}

fn stratified_cmh_statistic(request: &BinaryContrastRequest) -> Option<f64> {
    let strata = valid_strata(request);
    if strata.is_empty() {
        return None;
    }
    let mut observed_minus_expected = 0.0;
    let mut variance = 0.0;
    for stratum in strata {
        let n = stratum.total() as f64;
        if n <= 1.0 {
            continue;
        }
        let row_comp = stratum.comparator_total as f64;
        let row_ref = stratum.reference_total as f64;
        let col_success = (stratum.comparator_success + stratum.reference_success) as f64;
        let col_failure = n - col_success;
        let expected = row_comp * col_success / n;
        let var = row_comp * row_ref * col_success * col_failure / (n * n * (n - 1.0));
        observed_minus_expected += stratum.comparator_success as f64 - expected;
        variance += var;
    }
    (variance > 0.0).then_some(observed_minus_expected.powi(2) / variance)
}

fn valid_strata(request: &BinaryContrastRequest) -> Vec<&BinaryContrastStratum> {
    request
        .strata
        .iter()
        .filter(|stratum| {
            stratum.reference_total > 0
                && stratum.comparator_total > 0
                && stratum.reference_success <= stratum.reference_total
                && stratum.comparator_success <= stratum.comparator_total
        })
        .collect()
}

fn pooled_group_summaries(
    strata: &[&BinaryContrastStratum],
) -> Option<(BinaryGroupSummary, BinaryGroupSummary)> {
    let reference_success = strata.iter().map(|stratum| stratum.reference_success).sum();
    let reference_total = strata.iter().map(|stratum| stratum.reference_total).sum();
    let comparator_success = strata
        .iter()
        .map(|stratum| stratum.comparator_success)
        .sum();
    let comparator_total = strata.iter().map(|stratum| stratum.comparator_total).sum();
    if reference_total == 0 || comparator_total == 0 {
        return None;
    }
    Some((
        group_summary(
            reference_success,
            reference_total,
            0.95,
            BinaryGroupCiMethod::Wilson,
        ),
        group_summary(
            comparator_success,
            comparator_total,
            0.95,
            BinaryGroupCiMethod::Wilson,
        ),
    ))
}

fn proportion_variance(success: usize, total: usize) -> f64 {
    if total == 0 {
        return 0.0;
    }
    let p = success as f64 / total as f64;
    p * (1.0 - p) / total as f64
}

impl BinaryContrastStratum {
    fn reference_failure(&self) -> usize {
        self.reference_total - self.reference_success
    }

    fn comparator_failure(&self) -> usize {
        self.comparator_total - self.comparator_success
    }

    fn reference_rate(&self) -> f64 {
        self.reference_success as f64 / self.reference_total as f64
    }

    fn comparator_rate(&self) -> f64 {
        self.comparator_success as f64 / self.comparator_total as f64
    }

    fn total(&self) -> usize {
        self.reference_total + self.comparator_total
    }
}

fn binary_atoms(
    request: &BinaryContrastRequest,
    estimate: Option<f64>,
    ci: Option<(f64, f64)>,
    p_value: Option<f64>,
    statistic: Option<f64>,
    reference: &BinaryGroupSummary,
    comparator: &BinaryGroupSummary,
) -> Vec<ResultAtom> {
    let semantic_unit_id = semantic_unit_id(request);
    let dimensions = dimensions(request);
    let metrics = metrics(request);
    let mut atoms = Vec::new();

    for metric in metrics {
        match metric.as_str() {
            "reference_group" => atoms.push(text_atom(
                &semantic_unit_id,
                &metric,
                request.reference_label.as_deref().unwrap_or("Reference"),
                &dimensions,
            )),
            "comparator_group" => atoms.push(text_atom(
                &semantic_unit_id,
                &metric,
                request.comparator_label.as_deref().unwrap_or("Comparator"),
                &dimensions,
            )),
            "reference_n" => atoms.push(number_atom(
                &semantic_unit_id,
                &metric,
                reference.total as f64,
                ResultFamilyKind::Descriptive,
                &dimensions,
            )),
            "comparator_n" => atoms.push(number_atom(
                &semantic_unit_id,
                &metric,
                comparator.total as f64,
                ResultFamilyKind::Descriptive,
                &dimensions,
            )),
            "reference_event_pct" => atoms.push(text_atom(
                &semantic_unit_id,
                &metric,
                &format_binary_event_pct(reference),
                &dimensions,
            )),
            "comparator_event_pct" => atoms.push(text_atom(
                &semantic_unit_id,
                &metric,
                &format_binary_event_pct(comparator),
                &dimensions,
            )),
            "reference_value_ci95" => atoms.push(interval_atom(
                &semantic_unit_id,
                &metric,
                Some(reference.rate),
                reference.ci_lower,
                reference.ci_upper,
                ResultFamilyKind::Descriptive,
                &dimensions,
            )),
            "comparator_value_ci95" => atoms.push(interval_atom(
                &semantic_unit_id,
                &metric,
                Some(comparator.rate),
                comparator.ci_lower,
                comparator.ci_upper,
                ResultFamilyKind::Descriptive,
                &dimensions,
            )),
            "estimate" => {
                if let Some(value) = estimate {
                    atoms.push(number_atom(
                        &semantic_unit_id,
                        &metric,
                        value,
                        ResultFamilyKind::Inference,
                        &dimensions,
                    ));
                }
            }
            "ci95" => {
                if let Some((lower, upper)) = ci {
                    atoms.push(interval_atom(
                        &semantic_unit_id,
                        &metric,
                        None,
                        lower,
                        upper,
                        ResultFamilyKind::Inference,
                        &dimensions,
                    ));
                }
            }
            "p_value" => {
                if let Some(value) = p_value {
                    atoms.push(number_atom(
                        &semantic_unit_id,
                        &metric,
                        value,
                        ResultFamilyKind::Inference,
                        &dimensions,
                    ));
                }
            }
            "statistic" => {
                if let Some(value) = statistic {
                    atoms.push(number_atom(
                        &semantic_unit_id,
                        &metric,
                        value,
                        ResultFamilyKind::Inference,
                        &dimensions,
                    ));
                }
            }
            _ => {}
        }
    }

    atoms
}

fn format_binary_event_pct(summary: &BinaryGroupSummary) -> String {
    format!("{} ({:.1}%)", summary.success, summary.rate * 100.0)
}

fn wilson_interval(success: usize, total: usize, ci_level: f64) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let z = if ci_level >= 0.99 {
        2.575829
    } else if ci_level <= 0.90 {
        1.644854
    } else {
        1.959964
    };
    let n = total as f64;
    let p = success as f64 / n;
    let z2 = z * z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let half_width = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    (
        (center - half_width).clamp(0.0, 1.0),
        (center + half_width).clamp(0.0, 1.0),
    )
}

fn wald_proportion_interval(success: usize, total: usize, ci_level: f64) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let p = success as f64 / total as f64;
    let se = (p * (1.0 - p) / total as f64).sqrt();
    let z = z_for_ci_level(ci_level);
    ((p - z * se).clamp(0.0, 1.0), (p + z * se).clamp(0.0, 1.0))
}

fn clopper_pearson_interval(success: usize, total: usize, ci_level: f64) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let alpha = (1.0 - ci_level).clamp(0.000001, 0.999999);
    let lower = if success == 0 {
        0.0
    } else {
        invert_binomial_tail(success, total, 1.0 - alpha / 2.0, true)
    };
    let upper = if success == total {
        1.0
    } else {
        invert_binomial_tail(success, total, alpha / 2.0, false)
    };
    (lower.clamp(0.0, 1.0), upper.clamp(0.0, 1.0))
}

fn invert_binomial_tail(success: usize, total: usize, target: f64, lower_tail: bool) -> f64 {
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        let value = if lower_tail {
            binomial_cdf(success - 1, total, mid)
        } else {
            binomial_cdf(success, total, mid)
        };
        if lower_tail {
            if value > target {
                lo = mid;
            } else {
                hi = mid;
            }
        } else if value > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

fn binomial_cdf(k: usize, n: usize, p: f64) -> f64 {
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return if k >= n { 1.0 } else { 0.0 };
    }
    let log_q = (1.0 - p).ln();
    let log_p = p.ln();
    (0..=k.min(n))
        .map(|i| log_combination(n, i) + i as f64 * log_p + (n - i) as f64 * log_q)
        .map(f64::exp)
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

fn requested_effect(request: &BinaryContrastRequest) -> Option<BinaryEffect> {
    let value = request
        .effect
        .as_deref()
        .or_else(|| request.result_contract.as_ref()?.binary_effect.as_deref())?;
    match normalize_method_token(value).as_str() {
        "risk_difference" | "difference" | "rd" => Some(BinaryEffect::RiskDifference),
        "risk_ratio" | "rr" => Some(BinaryEffect::RiskRatio),
        "odds_ratio" | "or" => Some(BinaryEffect::OddsRatio),
        _ => None,
    }
}

fn effect_ci_method(request: &BinaryContrastRequest, effect: BinaryEffect) -> BinaryCiMethod {
    let value = request
        .ci_method
        .as_deref()
        .or_else(|| {
            request
                .result_contract
                .as_ref()?
                .binary_ci_method
                .as_deref()
        })
        .map(normalize_method_token);
    match value.as_deref() {
        Some("wald") => BinaryCiMethod::Wald,
        Some("log_wald" | "logwald") => BinaryCiMethod::LogWald,
        Some("mantel_haenszel" | "mh") => BinaryCiMethod::MantelHaenszel,
        Some("miettinen_nurminen" | "mn") => BinaryCiMethod::MiettinenNurminen,
        Some("score") => BinaryCiMethod::Score,
        Some("exact") => BinaryCiMethod::Exact,
        Some("newcombe") => BinaryCiMethod::Newcombe,
        _ if matches!(effect, BinaryEffect::RiskRatio | BinaryEffect::OddsRatio) => {
            BinaryCiMethod::LogWald
        }
        _ => BinaryCiMethod::Newcombe,
    }
}

fn test_method(request: &BinaryContrastRequest) -> BinaryTestMethod {
    let value = request
        .test_method
        .as_deref()
        .or_else(|| {
            request
                .result_contract
                .as_ref()?
                .binary_test_method
                .as_deref()
        })
        .map(normalize_method_token);
    match value.as_deref() {
        Some("chi_square" | "chisq" | "pearson") => BinaryTestMethod::ChiSquare,
        Some("chi_square_yates" | "yates") => BinaryTestMethod::ChiSquareYates,
        Some("cmh" | "cochran_mantel_haenszel" | "mantel_haenszel") => BinaryTestMethod::Cmh,
        Some("wald") => BinaryTestMethod::Wald,
        _ => BinaryTestMethod::Fisher,
    }
}

fn group_ci_method(request: &BinaryContrastRequest) -> BinaryGroupCiMethod {
    let value = request
        .group_ci_method
        .as_deref()
        .or_else(|| {
            request
                .result_contract
                .as_ref()?
                .binary_group_ci_method
                .as_deref()
        })
        .map(normalize_method_token);
    match value.as_deref() {
        Some("clopper_pearson" | "clopperpearson" | "exact") => BinaryGroupCiMethod::ClopperPearson,
        Some("wald") => BinaryGroupCiMethod::Wald,
        _ => BinaryGroupCiMethod::Wilson,
    }
}

fn test_p_value(
    request: &BinaryContrastRequest,
    reference: &BinaryGroupSummary,
    comparator: &BinaryGroupSummary,
    method: BinaryTestMethod,
) -> f64 {
    match method {
        BinaryTestMethod::Fisher => fisher_exact_p_value(request)
            .unwrap_or_else(|| z_p_value(diff_z(reference, comparator))),
        BinaryTestMethod::ChiSquare | BinaryTestMethod::ChiSquareYates => {
            let statistic =
                chi_square_statistic(request, matches!(method, BinaryTestMethod::ChiSquareYates));
            ChiSquared::new(1.0)
                .ok()
                .map(|dist| 1.0 - dist.cdf(statistic))
                .unwrap_or(1.0)
                .clamp(0.0, 1.0)
        }
        BinaryTestMethod::Wald => z_p_value(diff_z(reference, comparator)),
        BinaryTestMethod::Cmh => stratified_cmh_statistic(request)
            .and_then(|statistic| {
                ChiSquared::new(1.0)
                    .ok()
                    .map(|dist| 1.0 - dist.cdf(statistic))
            })
            .unwrap_or_else(|| z_p_value(diff_z(reference, comparator)))
            .clamp(0.0, 1.0),
    }
}

fn normalize_method_token(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace('-', "_")
}

fn z_for_ci_level(ci_level: f64) -> f64 {
    if ci_level >= 0.99 {
        2.575829
    } else if ci_level <= 0.90 {
        1.644854
    } else {
        1.959964
    }
}

fn fisher_exact_p_value(request: &BinaryContrastRequest) -> Option<f64> {
    let a = request.reference_success;
    let b = request
        .reference_total
        .checked_sub(request.reference_success)?;
    let c = request.comparator_success;
    let d = request
        .comparator_total
        .checked_sub(request.comparator_success)?;
    let row1 = a + b;
    let row2 = c + d;
    let col1 = a + c;
    let total = row1 + row2;
    let min_a = col1.saturating_sub(row2);
    let max_a = col1.min(row1);
    let observed = hypergeometric_probability(a, row1, col1, total)?;
    Some(
        (min_a..=max_a)
            .filter_map(|candidate| hypergeometric_probability(candidate, row1, col1, total))
            .filter(|probability| *probability <= observed + 1e-12)
            .sum::<f64>()
            .clamp(0.0, 1.0),
    )
}

fn chi_square_statistic(request: &BinaryContrastRequest, yates: bool) -> f64 {
    let a = request.reference_success as f64;
    let b = (request.reference_total - request.reference_success) as f64;
    let c = request.comparator_success as f64;
    let d = (request.comparator_total - request.comparator_success) as f64;
    let n = a + b + c + d;
    let denominator = (a + b) * (c + d) * (a + c) * (b + d);
    if denominator <= 0.0 {
        return 0.0;
    }
    let numerator = (a * d - b * c).abs();
    let corrected = if yates {
        (numerator - n / 2.0).max(0.0)
    } else {
        numerator
    };
    n * corrected * corrected / denominator
}

fn diff_z(reference: &BinaryGroupSummary, comparator: &BinaryGroupSummary) -> f64 {
    let se = ((comparator.rate * (1.0 - comparator.rate) / comparator.total as f64)
        + (reference.rate * (1.0 - reference.rate) / reference.total as f64))
        .sqrt();
    if se > 0.0 {
        (comparator.rate - reference.rate) / se
    } else {
        0.0
    }
}

fn z_p_value(z: f64) -> f64 {
    (2.0 * (1.0 - normal_cdf(z.abs()))).clamp(0.0, 1.0)
}

fn normal_cdf(value: f64) -> f64 {
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let x = value.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let erf = 1.0
        - (((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp());
    0.5 * (1.0 + sign * erf)
}

fn hypergeometric_probability(a: usize, row1: usize, col1: usize, total: usize) -> Option<f64> {
    if a > row1 || a > col1 || row1 > total || col1 > total {
        return None;
    }
    Some(
        (log_combination(col1, a) + log_combination(total - col1, row1 - a)
            - log_combination(total, row1))
        .exp(),
    )
}

fn log_combination(n: usize, k: usize) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    log_factorial(n) - log_factorial(k) - log_factorial(n - k)
}

fn log_factorial(n: usize) -> f64 {
    (1..=n).map(|value| (value as f64).ln()).sum()
}

fn validate_request(request: &BinaryContrastRequest) -> Option<Diagnostic> {
    if request.reference_total == 0 || request.comparator_total == 0 {
        return Some(Diagnostic::error(
            "binary.invalid_total",
            "二分类比较需要 reference 与 comparator 均有非零 denominator。",
        ));
    }
    if request.reference_success > request.reference_total
        || request.comparator_success > request.comparator_total
    {
        return Some(Diagnostic::error(
            "binary.invalid_success",
            "二分类比较 success 不能大于 total。",
        ));
    }
    None
}

fn semantic_unit_id(request: &BinaryContrastRequest) -> String {
    request
        .result_contract
        .as_ref()
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "table".to_string())
}

fn metrics(request: &BinaryContrastRequest) -> Vec<String> {
    request
        .result_contract
        .as_ref()
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| {
            vec![
                "estimate".to_string(),
                "ci95".to_string(),
                "p_value".to_string(),
            ]
        })
}

fn dimensions(request: &BinaryContrastRequest) -> Vec<ResultAtomDimension> {
    request
        .result_contract
        .as_ref()
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default()
}

fn number_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: f64,
    family: ResultFamilyKind,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    let mut result = atom(
        &atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id,
        metric_key,
        family,
        AtomValue::Number(value),
    );
    result.dimensions = dimensions.to_vec();
    result
}

fn text_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: &str,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    let mut result = atom(
        &atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id,
        metric_key,
        ResultFamilyKind::Descriptive,
        AtomValue::Text(value.to_string()),
    );
    result.dimensions = dimensions.to_vec();
    result
}

fn interval_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: Option<f64>,
    lower: f64,
    upper: f64,
    family: ResultFamilyKind,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    let mut result = composite_atom(
        &atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id,
        metric_key,
        family,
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
    if let Some(value) = value {
        result.value = AtomValue::Number(value);
    }
    result.dimensions = dimensions.to_vec();
    result
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let suffix = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join(":");
    if suffix.is_empty() {
        format!("{semantic_unit_id}:{metric_key}")
    } else {
        format!("{semantic_unit_id}:{suffix}:{metric_key}")
    }
}

fn error_bundle(method_key: &str, diagnostic: Diagnostic) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: Vec::new(),
        diagnostics: vec![diagnostic],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_difference_handles_zero_variance_group() {
        let result = execute_risk_difference(BinaryContrastRequest {
            reference_success: 3,
            reference_total: 6,
            comparator_success: 6,
            comparator_total: 6,
            reference_label: Some("Placebo".to_string()),
            comparator_label: Some("Drug A".to_string()),
            ci_level: Some(0.95),
            effect: None,
            ci_method: None,
            test_method: None,
            group_ci_method: None,
            strata: Vec::new(),
            result_contract: None,
        });

        assert!(result.diagnostics.is_empty());
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "estimate"));
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "ci95"));
    }

    #[test]
    fn fisher_exact_returns_valid_p_value() {
        let result = execute_fisher_exact(BinaryContrastRequest {
            reference_success: 1,
            reference_total: 4,
            comparator_success: 3,
            comparator_total: 4,
            reference_label: None,
            comparator_label: None,
            ci_level: None,
            effect: None,
            ci_method: None,
            test_method: None,
            group_ci_method: None,
            strata: Vec::new(),
            result_contract: None,
        });
        let p_value = result
            .atoms
            .iter()
            .find(|atom| atom.metric_key == "p_value")
            .and_then(|atom| match &atom.value {
                AtomValue::Number(value) => Some(*value),
                _ => None,
            })
            .expect("p value");

        assert!((0.0..=1.0).contains(&p_value));
    }

    #[test]
    fn effect_ci_and_test_method_are_independent() {
        let result = execute_risk_difference(BinaryContrastRequest {
            reference_success: 2,
            reference_total: 8,
            comparator_success: 4,
            comparator_total: 8,
            reference_label: None,
            comparator_label: None,
            ci_level: Some(0.95),
            effect: Some("risk_difference".to_string()),
            ci_method: Some("wald".to_string()),
            test_method: Some("chi_square".to_string()),
            group_ci_method: Some("Clopper-Pearson".to_string()),
            strata: Vec::new(),
            result_contract: Some(ExecutionResultContract {
                semantic_unit_id: "statement:0:target:BOR".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "ci95".to_string(),
                    "statistic".to_string(),
                    "p_value".to_string(),
                ],
                ci_level: None,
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

        assert!(result.diagnostics.is_empty());
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "ci95"));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "statistic"));
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "p_value"));
    }

    #[test]
    fn stratified_binary_uses_cmh_and_mantel_haenszel_estimate() {
        let result = execute_odds_ratio(BinaryContrastRequest {
            reference_success: 2,
            reference_total: 8,
            comparator_success: 4,
            comparator_total: 8,
            reference_label: None,
            comparator_label: None,
            ci_level: Some(0.95),
            effect: Some("odds_ratio".to_string()),
            ci_method: Some("Mantel-Haenszel".to_string()),
            test_method: Some("CMH".to_string()),
            group_ci_method: None,
            strata: vec![
                BinaryContrastStratum {
                    stratum_id: "REGION=Europe".to_string(),
                    levels: vec![BinaryStratumLevel {
                        variable: "REGION".to_string(),
                        value: "Europe".to_string(),
                    }],
                    reference_success: 1,
                    reference_total: 4,
                    comparator_success: 3,
                    comparator_total: 4,
                },
                BinaryContrastStratum {
                    stratum_id: "REGION=Asia".to_string(),
                    levels: vec![BinaryStratumLevel {
                        variable: "REGION".to_string(),
                        value: "Asia".to_string(),
                    }],
                    reference_success: 1,
                    reference_total: 4,
                    comparator_success: 1,
                    comparator_total: 4,
                },
            ],
            result_contract: Some(ExecutionResultContract {
                semantic_unit_id: "statement:0:target:BOR".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "ci95".to_string(),
                    "statistic".to_string(),
                    "p_value".to_string(),
                ],
                ci_level: None,
                comparison: None,
                paired: None,
                binary_success_values: Vec::new(),
                binary_effect: None,
                binary_ci_method: None,
                binary_test_method: None,
                binary_group_ci_method: None,
                binary_strata: vec!["REGION".to_string()],
                binary_standardization: None,
                dimensions: Vec::new(),
                filters: Vec::new(),
                safety_overview_rules: Vec::new(),
                model_design: None,
                mmrm_design: None,
                lsmeans: Vec::new(),
            }),
        });

        assert!(result.diagnostics.is_empty());
        assert!(atom_number(&result, "estimate") > 1.0);
        assert!(atom_number(&result, "statistic") >= 0.0);
        assert!((0.0..=1.0).contains(&atom_number(&result, "p_value")));
    }

    fn atom_number(bundle: &ResultAtomBundle, metric_key: &str) -> f64 {
        bundle
            .atoms
            .iter()
            .find(|atom| atom.metric_key == metric_key)
            .and_then(|atom| match &atom.value {
                AtomValue::Number(value) => Some(*value),
                _ => None,
            })
            .expect("number atom")
    }
}
