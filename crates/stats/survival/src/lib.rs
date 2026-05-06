//! 生存分析统计包。
//!
//! v1 实现 KM 曲线、median survival、log-rank 和 Cox PH 基础 atoms。
//! 生存分析统计能力保持在同一包内聚，FigureOut/TableOut 通过 method key 按需加载。

use std::collections::{BTreeMap, BTreeSet};

use report_shared::{
    AtomValue, Diagnostic, DiagnosticSeverity, ExecutionLocation, ExecutionResultContract,
    LoadingHint, PluginFamily, PluginManifest, PluginRuntimeKind, ResultAtom, ResultAtomBundle,
    ResultAtomComponent, ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use stats_model_kernel::{dot, invert, mat_vec_mul, quadratic_form};

pub const PACKAGE_KEY: &str = "stats-survival";
pub const KM_KEY: &str = "survival.km";
pub const LOGRANK_KEY: &str = "survival.logrank";
pub const COX_PH_KEY: &str = "cox_ph.fit";
pub const RMST_CONTRAST_KEY: &str = "survival.rmst_contrast";
pub const RMST_REGRESSION_KEY: &str = "rmst.regression.fit";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KmRequest {
    pub observations: Vec<KmObservation>,
    #[serde(default)]
    pub risk_table_times: Vec<f64>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KmObservation {
    pub time: Option<f64>,
    /// ADaM TTE 约定：CNSR = 0 表示事件，非 0 表示删失。
    pub event: Option<bool>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogRankRequest {
    pub observations: Vec<KmObservation>,
    /// 分层 log-rank 使用的维度 key。默认空数组保持旧行为：按全部 dimensions 作为比较组。
    #[serde(default)]
    pub strata_keys: Vec<String>,
    /// Fleming-Harrington 权重参数。默认 rho=0,gamma=0，即普通 log-rank。
    #[serde(default)]
    pub weight: LogRankWeight,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LogRankWeight {
    #[serde(default)]
    pub rho: f64,
    #[serde(default)]
    pub gamma: f64,
}

impl Default for LogRankWeight {
    fn default() -> Self {
        Self {
            rho: 0.0,
            gamma: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RmstContrastRequest {
    pub observations: Vec<KmObservation>,
    pub tau: Option<f64>,
    pub time_unit: Option<String>,
    pub reference: Option<String>,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    #[serde(default = "default_pairwise_compare")]
    pub compare: RmstCompareStrategy,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RmstCompareStrategy {
    Pairwise,
    AllVsControl,
}

fn default_pairwise_compare() -> RmstCompareStrategy {
    RmstCompareStrategy::Pairwise
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxPhFitRequest {
    pub time: String,
    pub event: String,
    pub predictors: Vec<String>,
    pub observations: Vec<CoxObservation>,
    #[serde(default)]
    pub ties: CoxTiesMethod,
    #[serde(default)]
    pub strata_keys: Vec<String>,
    pub cluster_key: Option<String>,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoxTiesMethod {
    Efron,
    Breslow,
}

impl Default for CoxTiesMethod {
    fn default() -> Self {
        Self::Efron
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoxObservation {
    pub time: Option<f64>,
    pub event: Option<bool>,
    pub predictors: Vec<Option<f64>>,
    #[serde(default)]
    pub strata: Vec<ResultAtomDimension>,
    pub cluster: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RmstRegressionFitRequest {
    pub time: String,
    pub event: String,
    pub predictors: Vec<String>,
    pub observations: Vec<CoxObservation>,
    pub tau: Option<f64>,
    pub time_unit: Option<String>,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq)]
struct KmGroup {
    dimensions: Vec<ResultAtomDimension>,
    observations: Vec<KmObservation>,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxCoefficient {
    term: String,
    beta: f64,
    se: f64,
    z_value: f64,
    p_value: f64,
    ci_low: f64,
    ci_high: f64,
    ph_p_value: Option<f64>,
    ph_statistic: Option<f64>,
    ph_df: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxPhFit {
    coefficients: Vec<CoxCoefficient>,
    covariance: Vec<Vec<f64>>,
    interaction_tests: Vec<CoxInteractionTest>,
    ph_global: Option<CoxPhTest>,
    ph_residuals: Vec<CoxPhResidualPoint>,
    ties: CoxTiesMethod,
    strata_count: usize,
    robust_cluster_count: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxInteractionTest {
    interaction: String,
    p_value: f64,
    df: usize,
    statistic: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxPhResidualPoint {
    term: String,
    time: f64,
    log_time: f64,
    residual: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxRecord {
    time: f64,
    event: bool,
    predictors: Vec<f64>,
    stratum_key: String,
    cluster_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct CoxPhTest {
    statistic: f64,
    df: usize,
    p_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct LogRankTest {
    statistic: f64,
    df: usize,
    p_value: f64,
    strata_count: usize,
    effective_strata_count: usize,
    skipped_strata_count: usize,
    weight: LogRankWeight,
}

#[derive(Debug, Clone, PartialEq)]
struct RmstEstimate {
    group: KmGroup,
    n: usize,
    event_n: usize,
    tau: f64,
    rmst: f64,
    rmst_var: f64,
    rmst_se: f64,
    rmst_ci_low: f64,
    rmst_ci_high: f64,
    rmtl: f64,
    rmtl_se: f64,
    rmtl_ci_low: f64,
    rmtl_ci_high: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct RmstRegressionFit {
    tau: f64,
    n_used: usize,
    coefficients: Vec<RmstRegressionCoefficient>,
    residual_df: usize,
    residual_std_error: f64,
    r_squared: f64,
    adj_r_squared: f64,
    wald: Option<CoxPhTest>,
}

#[derive(Debug, Clone, PartialEq)]
struct RmstRegressionCoefficient {
    term: String,
    estimate: f64,
    se: f64,
    z_value: f64,
    p_value: f64,
    ci_low: f64,
    ci_high: f64,
}

pub fn manifests() -> Vec<PluginManifest> {
    vec![
        manifest(
            KM_KEY,
            vec![
                "survival",
                "survival_ci95",
                "censor",
                "risk_table_n",
                "n",
                "event_n",
                "censor_n",
                "followup_total",
                "followup_mean",
                "followup_median",
                "median_survival",
                "median_survival_ci95",
            ],
            vec!["time", "event", "strata"],
        ),
        manifest(
            LOGRANK_KEY,
            vec!["p_value", "statistic", "df", "method"],
            vec!["time", "event", "strata"],
        ),
        manifest(
            COX_PH_KEY,
            vec![
                "hazard_ratio",
                "hazard_ratio_ci95",
                "beta",
                "se",
                "z_value",
                "p_value",
                "ph_test",
                "ph_status",
                "ph_p_value",
                "ph_global_p_value",
                "ph_global_status",
            ],
            vec!["time", "event", "predictors"],
        ),
        manifest(
            RMST_CONTRAST_KEY,
            vec![
                "rmst",
                "rmst_ci95",
                "rmtl",
                "rmtl_ci95",
                "rmst_difference",
                "rmst_difference_ci95",
                "se",
                "z_value",
                "p_value",
                "method",
                "tau",
            ],
            vec!["time", "event", "strata"],
        ),
        manifest(
            RMST_REGRESSION_KEY,
            vec![
                "estimate",
                "ci95",
                "se",
                "z_value",
                "p_value",
                "wald_chi_square",
                "wald_p_value",
                "r_squared",
                "adj_r_squared",
                "tau",
            ],
            vec!["time", "event", "predictors"],
        ),
    ]
}

pub fn execute_method(method_key: &str, request_json: &str) -> ResultAtomBundle {
    match method_key {
        KM_KEY => match serde_json::from_str::<KmRequest>(request_json) {
            Ok(request) => execute_km(request),
            Err(error) => invalid_request_bundle(KM_KEY, error),
        },
        LOGRANK_KEY => match serde_json::from_str::<LogRankRequest>(request_json) {
            Ok(request) => execute_logrank(request),
            Err(error) => invalid_request_bundle(LOGRANK_KEY, error),
        },
        COX_PH_KEY => match serde_json::from_str::<CoxPhFitRequest>(request_json) {
            Ok(request) => execute_cox_ph(request),
            Err(error) => invalid_request_bundle(COX_PH_KEY, error),
        },
        RMST_CONTRAST_KEY => match serde_json::from_str::<RmstContrastRequest>(request_json) {
            Ok(request) => execute_rmst_contrast(request),
            Err(error) => invalid_request_bundle(RMST_CONTRAST_KEY, error),
        },
        RMST_REGRESSION_KEY => match serde_json::from_str::<RmstRegressionFitRequest>(request_json)
        {
            Ok(request) => execute_rmst_regression(request),
            Err(error) => invalid_request_bundle(RMST_REGRESSION_KEY, error),
        },
        _ => ResultAtomBundle {
            plugin_key: method_key.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.survival.method.unsupported",
                format!("不支持的生存分析方法: {method_key}"),
            )],
        },
    }
}

fn manifest(key: &str, output_fields: Vec<&str>, input_roles: Vec<&str>) -> PluginManifest {
    PluginManifest {
        key: key.to_string(),
        family: PluginFamily::Survival,
        version: "0.1.0".to_string(),
        input_roles: input_roles.into_iter().map(str::to_string).collect(),
        output_fields: output_fields.into_iter().map(str::to_string).collect(),
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some(PACKAGE_KEY.to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    }
}

pub fn execute_km(request: KmRequest) -> ResultAtomBundle {
    let mut atoms = Vec::new();
    for group in group_observations(&request.observations) {
        atoms.extend(km_atoms_for_group(
            &group,
            &request.risk_table_times,
            request.result_contract.as_ref(),
        ));
    }

    ResultAtomBundle {
        plugin_key: KM_KEY.to_string(),
        atoms,
        diagnostics: Vec::new(),
    }
}

fn group_observations(observations: &[KmObservation]) -> Vec<KmGroup> {
    let mut groups: BTreeMap<String, KmGroup> = BTreeMap::new();
    for observation in observations {
        let grouping_dimensions = observation.dimensions.clone();
        let key = grouping_dimensions
            .iter()
            .map(|dimension| format!("{}={}", dimension.key, dimension.value))
            .collect::<Vec<_>>()
            .join("|");
        groups
            .entry(key)
            .or_insert_with(|| KmGroup {
                dimensions: grouping_dimensions,
                observations: Vec::new(),
            })
            .observations
            .push(observation.clone());
    }
    groups.into_values().collect()
}

fn km_atoms_for_group(
    group: &KmGroup,
    risk_table_times: &[f64],
    contract: Option<&ExecutionResultContract>,
) -> Vec<ResultAtom> {
    let mut records = group
        .observations
        .iter()
        .filter_map(|observation| {
            Some((
                observation.time?.is_finite().then_some(observation.time?)?,
                observation.event?,
            ))
        })
        .collect::<Vec<_>>();
    records.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if records.is_empty() {
        return Vec::new();
    }

    let mut atoms = vec![km_atom(
        "survival",
        0.0,
        1.0,
        group,
        contract,
        vec![
            component("n_risk", records.len() as f64),
            component("n_event", 0.0),
        ],
    )];
    atoms.push(km_interval_atom(
        "survival_ci95",
        0.0,
        1.0,
        1.0,
        group,
        contract,
        vec![component("greenwood_sum", 0.0)],
    ));
    let mut survival = 1.0_f64;
    let mut greenwood_sum = 0.0_f64;
    let mut median_survival: Option<f64> = None;
    let n = records.len();
    let event_n = records.iter().filter(|(_, event)| *event).count();
    let censor_n = n.saturating_sub(event_n);
    let followup_total = records.iter().map(|(time, _)| *time).sum::<f64>();
    let followup_mean = followup_total / n as f64;
    let followup_median = median(records.iter().map(|(time, _)| *time).collect());
    let mut median_ci_steps: Vec<(f64, f64, f64)> = Vec::new();

    let mut index = 0usize;
    while index < records.len() {
        let time = records[index].0;
        let n_risk = records[index..].len();
        let mut n_event = 0usize;
        let mut n_censor = 0usize;
        while index < records.len() && (records[index].0 - time).abs() < f64::EPSILON {
            if records[index].1 {
                n_event += 1;
            } else {
                n_censor += 1;
            }
            index += 1;
        }

        if n_event > 0 && n_risk > 0 {
            survival *= 1.0 - (n_event as f64 / n_risk as f64);
            if n_risk > n_event {
                greenwood_sum += n_event as f64 / (n_risk as f64 * (n_risk - n_event) as f64);
            }
            if median_survival.is_none() && survival <= 0.5 {
                median_survival = Some(time);
            }
        }
        let (ci_lower, ci_upper) = greenwood_loglog_ci(survival, greenwood_sum);
        median_ci_steps.push((time, ci_lower, ci_upper));

        // KM 曲线的 step 几何需要覆盖所有观察时点。删失时点不改变 survival，
        // 但仍是曲线的支撑点，否则末端删失会显示为孤立 censor mark。
        atoms.push(km_atom(
            "survival",
            time,
            survival,
            group,
            contract,
            vec![
                component("n_risk", n_risk as f64),
                component("n_event", n_event as f64),
                component("n_censor", n_censor as f64),
            ],
        ));
        atoms.push(km_interval_atom(
            "survival_ci95",
            time,
            ci_lower,
            ci_upper,
            group,
            contract,
            vec![
                component("n_risk", n_risk as f64),
                component("n_event", n_event as f64),
                component("n_censor", n_censor as f64),
                component("greenwood_sum", greenwood_sum),
            ],
        ));

        if n_censor > 0 {
            atoms.push(km_atom(
                "censor",
                time,
                survival,
                group,
                contract,
                vec![
                    component("n_risk", n_risk as f64),
                    component("n_censor", n_censor as f64),
                ],
            ));
        }
    }

    atoms.push(group_level_atom(
        "n",
        n as f64,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));
    atoms.push(group_level_atom(
        "event_n",
        event_n as f64,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));
    atoms.push(group_level_atom(
        "censor_n",
        censor_n as f64,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));
    atoms.push(group_level_atom(
        "followup_total",
        followup_total,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));
    atoms.push(group_level_atom(
        "followup_mean",
        followup_mean,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));
    atoms.push(group_level_atom(
        "followup_median",
        followup_median,
        group,
        contract,
        Vec::new(),
        ResultFamilyKind::Descriptive,
    ));

    atoms.push(match median_survival {
        Some(median) => group_level_atom(
            "median_survival",
            median,
            group,
            contract,
            vec![text_component("status", "reached")],
            ResultFamilyKind::Descriptive,
        ),
        None => group_level_text_atom(
            "median_survival",
            "Not reached",
            group,
            contract,
            vec![text_component("status", "not_reached")],
            ResultFamilyKind::Descriptive,
        ),
    });
    let (median_ci_lower, median_ci_upper) = median_survival_ci(&median_ci_steps);
    atoms.push(group_level_interval_atom(
        "median_survival_ci95",
        median_ci_lower,
        median_ci_upper,
        group,
        contract,
        vec![text_component("method", "brookmeyer-crowley-log-log")],
        ResultFamilyKind::Descriptive,
    ));

    for time in risk_table_times
        .iter()
        .copied()
        .filter(|time| time.is_finite())
    {
        let n_risk = records
            .iter()
            .filter(|(record_time, _)| *record_time >= time)
            .count();
        atoms.push(km_atom(
            "risk_table_n",
            time,
            n_risk as f64,
            group,
            contract,
            vec![component("n_risk", n_risk as f64)],
        ));
    }

    atoms
}

pub fn execute_logrank(request: LogRankRequest) -> ResultAtomBundle {
    let preflight = logrank_preflight_diagnostics(&request);
    match logrank_result(&request) {
        Ok(test) => {
            let semantic_unit_id = request
                .result_contract
                .as_ref()
                .map(|contract| contract.semantic_unit_id.as_str())
                .unwrap_or("survival.logrank");
            let metrics = request
                .result_contract
                .as_ref()
                .map(|contract| contract.metrics.clone())
                .unwrap_or_else(|| {
                    vec![
                        "p_value".to_string(),
                        "statistic".to_string(),
                        "df".to_string(),
                        "method".to_string(),
                    ]
                });
            let dimensions = request
                .result_contract
                .as_ref()
                .map(|contract| {
                    contract
                        .dimensions
                        .iter()
                        .map(|dimension| ResultAtomDimension {
                            key: dimension.key.clone(),
                            value: dimension.value.clone(),
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut atoms = Vec::new();
            for metric in metrics {
                let (value, components) = match metric.as_str() {
                    "p_value" => (AtomValue::Number(test.p_value), Vec::new()),
                    "statistic" => (
                        AtomValue::Text(format!("chi-square={:.3}", test.statistic)),
                        vec![text_component("statistic_label", "chi_square")],
                    ),
                    "df" => (AtomValue::Number(test.df as f64), Vec::new()),
                    "method" => (
                        AtomValue::Text(logrank_method_label(&test)),
                        logrank_method_components(&test),
                    ),
                    _ => continue,
                };
                atoms.push(ResultAtom {
                    atom_id: format!("{semantic_unit_id}:{metric}"),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: metric,
                    result_family: ResultFamilyKind::Inference,
                    value,
                    components,
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                });
            }
            ResultAtomBundle {
                plugin_key: LOGRANK_KEY.to_string(),
                atoms,
                diagnostics: preflight,
            }
        }
        Err(message) => ResultAtomBundle {
            plugin_key: LOGRANK_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: with_error(
                preflight,
                Diagnostic::error("stats.survival.logrank_failed", message),
            ),
        },
    }
}

pub fn execute_cox_ph(request: CoxPhFitRequest) -> ResultAtomBundle {
    let preflight = model_complete_case_diagnostics(
        "cox_ph.fit",
        "stats.survival.cox_complete_case",
        request.observations.len(),
        complete_case_summary(&request.observations, request.predictors.len()),
        request.predictors.len(),
        request.predictors.len() + 1,
    );
    match fit_cox_ph(&request) {
        Ok(fit) => {
            let mut bundle = cox_atoms(&request, &fit);
            bundle.diagnostics = with_diagnostics(preflight, bundle.diagnostics);
            bundle
        }
        Err(message) => ResultAtomBundle {
            plugin_key: COX_PH_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: with_error(
                preflight,
                Diagnostic::error("stats.survival.cox_failed", message),
            ),
        },
    }
}

pub fn execute_rmst_contrast(request: RmstContrastRequest) -> ResultAtomBundle {
    let preflight = rmst_contrast_preflight_diagnostics(&request);
    match rmst_contrast_atoms(&request) {
        Ok(atoms) => ResultAtomBundle {
            plugin_key: RMST_CONTRAST_KEY.to_string(),
            atoms,
            diagnostics: preflight,
        },
        Err(message) => ResultAtomBundle {
            plugin_key: RMST_CONTRAST_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: with_error(
                preflight,
                Diagnostic::error("stats.survival.rmst_contrast_failed", message),
            ),
        },
    }
}

pub fn execute_rmst_regression(request: RmstRegressionFitRequest) -> ResultAtomBundle {
    let complete_case = complete_case_summary(&request.observations, request.predictors.len());
    let mut preflight = model_complete_case_diagnostics(
        "rmst.regression.fit",
        "stats.survival.rmst_regression_complete_case",
        request.observations.len(),
        complete_case,
        request.predictors.len(),
        request.predictors.len() + 2,
    );
    preflight.extend(rmst_regression_tau_diagnostics(&request, complete_case));
    match fit_rmst_regression(&request) {
        Ok(fit) => {
            let mut bundle = rmst_regression_atoms(&request, &fit);
            bundle.diagnostics = with_diagnostics(preflight, bundle.diagnostics);
            bundle
        }
        Err(message) => ResultAtomBundle {
            plugin_key: RMST_REGRESSION_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: with_error(
                preflight,
                Diagnostic::error("stats.survival.rmst_regression_failed", message),
            ),
        },
    }
}

fn with_error(mut diagnostics: Vec<Diagnostic>, error: Diagnostic) -> Vec<Diagnostic> {
    diagnostics.push(error);
    diagnostics
}

fn with_diagnostics(mut first: Vec<Diagnostic>, mut second: Vec<Diagnostic>) -> Vec<Diagnostic> {
    first.append(&mut second);
    first
}

fn diagnostic_info(code: impl Into<String>, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        severity: DiagnosticSeverity::Info,
        code: code.into(),
        message: message.into(),
        span: None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SurvivalCountSummary {
    n: usize,
    events: usize,
    censored: usize,
}

impl SurvivalCountSummary {
    fn add(&mut self, event: bool) {
        self.n += 1;
        if event {
            self.events += 1;
        } else {
            self.censored += 1;
        }
    }
}

fn logrank_preflight_diagnostics(request: &LogRankRequest) -> Vec<Diagnostic> {
    let records = logrank_records(&request.observations, &request.strata_keys);
    let missing = request.observations.len().saturating_sub(records.len());
    let mut diagnostics = vec![diagnostic_info(
        "stats.survival.logrank_preflight",
        format!(
            "Log-rank preflight: total observations={}, complete observations={}, excluded observations={}.",
            request.observations.len(),
            records.len(),
            missing
        ),
    )];
    if missing > 0 {
        diagnostics.push(Diagnostic::warning(
            "stats.survival.logrank_excluded_observations",
            format!(
                "Log-rank excluded {missing} observations with missing/non-finite time, missing event, or missing comparison group dimensions."
            ),
        ));
    }

    let mut counts = BTreeMap::<(String, String), SurvivalCountSummary>::new();
    let mut groups_by_stratum = BTreeMap::<String, BTreeSet<String>>::new();
    for record in &records {
        counts
            .entry((record.stratum_key.clone(), record.group_key.clone()))
            .or_insert(SurvivalCountSummary {
                n: 0,
                events: 0,
                censored: 0,
            })
            .add(record.event);
        groups_by_stratum
            .entry(record.stratum_key.clone())
            .or_default()
            .insert(record.group_key.clone());
    }
    for ((stratum, group), count) in counts {
        diagnostics.push(diagnostic_info(
            "stats.survival.logrank_group_counts",
            format!(
                "Log-rank group counts: stratum={}, group={}, n={}, events={}, censored={}.",
                display_stratum(&stratum),
                group,
                count.n,
                count.events,
                count.censored
            ),
        ));
    }

    if !request.strata_keys.is_empty() && !groups_by_stratum.is_empty() {
        let ineffective = groups_by_stratum
            .values()
            .filter(|groups| groups.len() < 2)
            .count();
        diagnostics.push(diagnostic_info(
            "stats.survival.logrank_strata_summary",
            format!(
                "Stratified log-rank strata summary: strata={}, effective_strata={}, skipped_strata={}.",
                groups_by_stratum.len(),
                groups_by_stratum.len().saturating_sub(ineffective),
                ineffective
            ),
        ));
        if ineffective > 0 {
            diagnostics.push(Diagnostic::warning(
                "stats.survival.logrank_ineffective_strata",
                format!(
                    "Stratified log-rank has {ineffective}/{} strata with fewer than two comparison groups; those strata provide no within-stratum treatment contrast.",
                    groups_by_stratum.len()
                ),
            ));
        }
        if ineffective == groups_by_stratum.len() && groups_by_stratum.len() > 1 {
            diagnostics.push(Diagnostic::warning(
                "stats.survival.logrank_strata_group_confounding",
                "Stratification variables appear completely confounded with comparison groups; the log-rank covariance matrix may be singular.",
            ));
        }
    }

    diagnostics
}

fn display_stratum(stratum: &str) -> &str {
    if stratum.is_empty() {
        "overall"
    } else {
        stratum
    }
}

fn km_dimensions_label(dimensions: &[ResultAtomDimension]) -> String {
    if dimensions.is_empty() {
        return "Overall".to_string();
    }
    dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|")
}

fn rmst_contrast_preflight_diagnostics(request: &RmstContrastRequest) -> Vec<Diagnostic> {
    let groups = group_observations(&request.observations);
    let mut diagnostics = vec![diagnostic_info(
        "stats.survival.rmst_contrast_preflight",
        format!(
            "RMST contrast preflight: total observations={}, groups={}.",
            request.observations.len(),
            groups.len()
        ),
    )];
    let mut group_max_times = Vec::new();
    for group in &groups {
        let mut count = SurvivalCountSummary {
            n: 0,
            events: 0,
            censored: 0,
        };
        let mut max_time: Option<f64> = None;
        let mut excluded = 0usize;
        for observation in &group.observations {
            match (
                observation.time.filter(|value| value.is_finite()),
                observation.event,
            ) {
                (Some(time), Some(event)) => {
                    count.add(event);
                    max_time = Some(max_time.map_or(time, |current| current.max(time)));
                }
                _ => excluded += 1,
            }
        }
        if let Some(max_time) = max_time {
            group_max_times.push(max_time);
        }
        diagnostics.push(diagnostic_info(
            "stats.survival.rmst_contrast_group_counts",
            format!(
                "RMST contrast group counts: group={}, n={}, events={}, censored={}, excluded={}, max_followup={}.",
                km_dimensions_label(&group.dimensions),
                count.n,
                count.events,
                count.censored,
                excluded,
                max_time
                    .map(|value| format!("{value:.4}"))
                    .unwrap_or_else(|| "NA".to_string())
            ),
        ));
    }
    if let Some(resolved_tau) = request
        .tau
        .or_else(|| group_max_times.iter().copied().reduce(f64::min))
    {
        diagnostics.push(rmst_tau_note_diagnostic(
            "stats.survival.rmst_tau_note",
            resolved_tau,
            request.time_unit.as_deref(),
            if request.tau.is_some() {
                "explicit_tau"
            } else {
                "min_group_max_followup"
            },
            "RMST difference = comparator - reference.",
        ));
    }
    if let (Some(tau), Some(min_max_time)) = (
        request.tau,
        group_max_times.iter().copied().reduce(f64::min),
    ) {
        if tau > min_max_time {
            diagnostics.push(Diagnostic::warning(
                "stats.survival.rmst_tau_exceeds_followup",
                format!(
                    "RMST tau={tau} exceeds the minimum group maximum event/follow-up time ({min_max_time:.4}); estimates require extrapolating the last KM step for at least one group."
                ),
            ));
        }
    }
    diagnostics
}

fn rmst_tau_note_diagnostic(
    code: &str,
    tau: f64,
    time_unit: Option<&str>,
    strategy: &str,
    estimand_note: &str,
) -> Diagnostic {
    let unit_text = time_unit
        .filter(|unit| !unit.trim().is_empty())
        .map(|unit| format!(" {}", unit.trim()))
        .unwrap_or_default();
    let strategy_text = match strategy {
        "explicit_tau" => "explicit tau from DSL; use this for a prespecified clinical time point",
        "min_group_max_followup" => {
            "default tau = min(max follow-up by group), avoiding extrapolation beyond the shortest group follow-up"
        }
        "max_followup" => "default tau = maximum complete-case follow-up",
        _ => strategy,
    };
    diagnostic_info(
        code,
        format!(
            "RMST tau selection: tau={tau}{unit_text}; strategy={strategy_text}. {estimand_note}"
        ),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompleteCaseSummary {
    complete: usize,
    missing_time: usize,
    missing_event: usize,
    missing_predictor: usize,
}

fn complete_case_summary(observations: &[CoxObservation], p: usize) -> CompleteCaseSummary {
    let mut summary = CompleteCaseSummary {
        complete: 0,
        missing_time: 0,
        missing_event: 0,
        missing_predictor: 0,
    };
    for observation in observations {
        if observation.time.is_none_or(|value| !value.is_finite()) {
            summary.missing_time += 1;
            continue;
        }
        if observation.event.is_none() {
            summary.missing_event += 1;
            continue;
        }
        if observation.predictors.len() != p
            || observation
                .predictors
                .iter()
                .any(|value| value.is_none_or(|value| !value.is_finite()))
        {
            summary.missing_predictor += 1;
            continue;
        }
        summary.complete += 1;
    }
    summary
}

fn model_complete_case_diagnostics(
    method: &str,
    code: &str,
    total: usize,
    summary: CompleteCaseSummary,
    parameter_count: usize,
    minimum_complete: usize,
) -> Vec<Diagnostic> {
    let excluded = total.saturating_sub(summary.complete);
    let mut diagnostics = vec![diagnostic_info(
        code,
        format!(
            "{method} complete-case preflight: total observations={total}, complete observations={}, parameters={}, excluded observations={} (missing/non-finite time={}, missing event={}, missing/non-finite predictor={}).",
            summary.complete,
            parameter_count,
            excluded,
            summary.missing_time,
            summary.missing_event,
            summary.missing_predictor
        ),
    )];
    if excluded > 0 {
        diagnostics.push(Diagnostic::warning(
            format!("{code}_excluded_observations"),
            format!(
                "{method} excluded {excluded} observations before fitting; check missing/non-finite time, event, and predictor values."
            ),
        ));
    }
    if summary.complete < minimum_complete {
        diagnostics.push(Diagnostic::warning(
            format!("{code}_insufficient_complete_cases"),
            format!(
                "{method} has {} complete observations but needs at least {minimum_complete} for this model specification.",
                summary.complete
            ),
        ));
    }
    diagnostics
}

fn rmst_regression_tau_diagnostics(
    request: &RmstRegressionFitRequest,
    complete_case: CompleteCaseSummary,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let resolved_tau = request.tau.or_else(|| {
        request
            .observations
            .iter()
            .filter_map(|observation| observation.time.filter(|value| value.is_finite()))
            .reduce(f64::max)
    });
    if let Some(tau) = resolved_tau {
        diagnostics.push(rmst_tau_note_diagnostic(
            "stats.survival.rmst_regression_tau_note",
            tau,
            request.time_unit.as_deref(),
            if request.tau.is_some() {
                "explicit_tau"
            } else {
                "max_followup"
            },
            "RMST regression coefficients are effects on restricted mean survival time at tau.",
        ));
    }
    let Some(tau) = request.tau else {
        return diagnostics;
    };
    let max_time = request
        .observations
        .iter()
        .filter_map(|observation| observation.time.filter(|value| value.is_finite()))
        .reduce(f64::max);
    match max_time {
        Some(max_time) if tau > max_time => diagnostics.push(Diagnostic::warning(
            "stats.survival.rmst_regression_tau_exceeds_followup",
            format!(
                "RMST regression tau={tau} exceeds the maximum complete-case event/follow-up time ({max_time:.4}); pseudo-values require extrapolating the last KM step."
            ),
        )),
        None if complete_case.complete == 0 => diagnostics.push(Diagnostic::warning(
            "stats.survival.rmst_regression_tau_no_complete_followup",
            "RMST regression cannot assess tau against event/follow-up range because there are no complete observations.",
        )),
        _ => {}
    }
    diagnostics
}

fn logrank_result(request: &LogRankRequest) -> Result<LogRankTest, String> {
    if !request.weight.rho.is_finite()
        || !request.weight.gamma.is_finite()
        || request.weight.rho < 0.0
        || request.weight.gamma < 0.0
    {
        return Err("log-rank Fleming-Harrington rho/gamma must be finite and >= 0.".to_string());
    }

    let records = logrank_records(&request.observations, &request.strata_keys);
    if records.is_empty() {
        return Err("log-rank requires complete finite time/event observations.".to_string());
    }

    let mut group_index_by_key = BTreeMap::<String, usize>::new();
    for record in &records {
        let next_index = group_index_by_key.len();
        group_index_by_key
            .entry(record.group_key.clone())
            .or_insert(next_index);
    }
    if group_index_by_key.len() < 2 {
        return Err("log-rank requires at least two comparison groups.".to_string());
    }

    let mut strata = BTreeMap::<String, Vec<LogRankRecord>>::new();
    for record in records {
        strata
            .entry(record.stratum_key.clone())
            .or_default()
            .push(record);
    }
    let strata_count = strata.len();
    let effective_strata_count = strata
        .values()
        .filter(|records| {
            records
                .iter()
                .map(|record| record.group_key.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                >= 2
        })
        .count();
    let skipped_strata_count = strata_count.saturating_sub(effective_strata_count);

    let k = group_index_by_key.len();
    let mut observed = vec![0.0; k];
    let mut expected = vec![0.0; k];
    let mut covariance = vec![vec![0.0; k]; k];
    let mut contributed_event_time = false;

    for stratum_records in strata.values_mut() {
        stratum_records.sort_by(|left, right| left.time.total_cmp(&right.time));
        let mut event_times = stratum_records
            .iter()
            .filter(|record| record.event)
            .map(|record| record.time)
            .collect::<Vec<_>>();
        event_times.sort_by(f64::total_cmp);
        event_times.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);

        let mut pooled_survival = 1.0_f64;
        for time in event_times {
            let mut at_risk = vec![0.0; k];
            let mut events = vec![0.0; k];
            for record in stratum_records.iter() {
                let group_index = group_index_by_key[&record.group_key];
                if record.time >= time {
                    at_risk[group_index] += 1.0;
                }
                if (record.time - time).abs() < f64::EPSILON && record.event {
                    events[group_index] += 1.0;
                }
            }
            let n_total = at_risk.iter().sum::<f64>();
            let d_total = events.iter().sum::<f64>();
            if n_total <= 0.0 || d_total <= 0.0 {
                continue;
            }
            let weight = pooled_survival.powf(request.weight.rho)
                * (1.0 - pooled_survival).powf(request.weight.gamma);
            if n_total > 1.0 {
                contributed_event_time = true;
                let finite_population = d_total * (n_total - d_total) / (n_total - 1.0);
                for i in 0..k {
                    observed[i] += weight * events[i];
                    expected[i] += weight * d_total * at_risk[i] / n_total;
                    for j in 0..k {
                        let delta = if i == j { 1.0 } else { 0.0 };
                        covariance[i][j] += weight
                            * weight
                            * finite_population
                            * (at_risk[i] / n_total)
                            * (delta - at_risk[j] / n_total);
                    }
                }
            }
            pooled_survival *= 1.0 - (d_total / n_total);
        }
    }

    if !contributed_event_time {
        return Err(
            "log-rank requires at least one event time with risk set size > 1.".to_string(),
        );
    }

    let df = k - 1;
    let diff = observed[..df]
        .iter()
        .zip(expected[..df].iter())
        .map(|(observed, expected)| observed - expected)
        .collect::<Vec<_>>();
    let covariance_reduced = covariance[..df]
        .iter()
        .map(|row| row[..df].to_vec())
        .collect::<Vec<_>>();
    let Some(inv) = invert(covariance_reduced) else {
        return Err("log-rank covariance matrix is singular.".to_string());
    };
    let statistic = dot(&diff, &mat_vec_mul(&inv, &diff));
    let p_value = chi_square_survival_approx(statistic.max(0.0), df);
    Ok(LogRankTest {
        statistic,
        df,
        p_value,
        strata_count,
        effective_strata_count,
        skipped_strata_count,
        weight: request.weight,
    })
}

#[derive(Debug, Clone, PartialEq)]
struct LogRankRecord {
    time: f64,
    event: bool,
    group_key: String,
    stratum_key: String,
}

fn logrank_records(observations: &[KmObservation], strata_keys: &[String]) -> Vec<LogRankRecord> {
    observations
        .iter()
        .filter_map(|observation| {
            let time = observation.time?;
            if !time.is_finite() {
                return None;
            }
            let event = observation.event?;
            let (group_key, stratum_key) =
                logrank_dimension_keys(&observation.dimensions, strata_keys);
            if group_key.is_empty() {
                return None;
            }
            Some(LogRankRecord {
                time,
                event,
                group_key,
                stratum_key,
            })
        })
        .collect()
}

fn logrank_dimension_keys(
    dimensions: &[ResultAtomDimension],
    strata_keys: &[String],
) -> (String, String) {
    let mut group_parts = Vec::new();
    let mut stratum_parts = Vec::new();
    for dimension in dimensions {
        let part = format!("{}={}", dimension.key, dimension.value);
        if strata_keys.iter().any(|key| key == &dimension.key) {
            stratum_parts.push(part);
        } else {
            group_parts.push(part);
        }
    }
    (group_parts.join("|"), stratum_parts.join("|"))
}

fn logrank_method_label(test: &LogRankTest) -> String {
    let weighted = test.weight.rho > 0.0 || test.weight.gamma > 0.0;
    match (test.strata_count > 1, weighted) {
        (false, false) => "log-rank".to_string(),
        (true, false) => "stratified log-rank".to_string(),
        (false, true) => format!(
            "{} weighted log-rank ({})",
            logrank_weight_label(test.weight),
            logrank_weight_emphasis(test.weight)
        ),
        (true, true) => format!(
            "stratified {} weighted log-rank ({})",
            logrank_weight_label(test.weight),
            logrank_weight_emphasis(test.weight)
        ),
    }
}

fn logrank_method_components(test: &LogRankTest) -> Vec<ResultAtomComponent> {
    let mut components = vec![
        component("rho", test.weight.rho),
        component("gamma", test.weight.gamma),
        component("strata_count", test.strata_count as f64),
        component("effective_strata_count", test.effective_strata_count as f64),
        component("skipped_strata_count", test.skipped_strata_count as f64),
    ];
    components.push(text_component(
        "weight_family",
        if test.weight.rho > 0.0 || test.weight.gamma > 0.0 {
            "fleming_harrington"
        } else {
            "none"
        },
    ));
    components.push(text_component(
        "weight_label",
        &logrank_weight_label(test.weight),
    ));
    components.push(text_component(
        "weight_emphasis",
        &logrank_weight_emphasis(test.weight),
    ));
    components
}

fn logrank_weight_label(weight: LogRankWeight) -> String {
    if weight.rho > 0.0 || weight.gamma > 0.0 {
        format!(
            "FH({},{})",
            compact_float(weight.rho),
            compact_float(weight.gamma)
        )
    } else {
        "unweighted".to_string()
    }
}

fn logrank_weight_emphasis(weight: LogRankWeight) -> String {
    match (weight.rho > 0.0, weight.gamma > 0.0) {
        (true, false) => "early emphasis".to_string(),
        (false, true) => "late emphasis".to_string(),
        (true, true) => "middle follow-up emphasis".to_string(),
        (false, false) => "equal event-time weights".to_string(),
    }
}

fn compact_float(value: f64) -> String {
    if (value.fract()).abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        let formatted = format!("{value:.4}");
        formatted
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn rmst_contrast_atoms(request: &RmstContrastRequest) -> Result<Vec<ResultAtom>, String> {
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err("survival.rmst_contrast ci_level must be in (0, 1).".to_string());
    }
    let groups = group_observations(&request.observations);
    if groups.len() < 2 {
        return Err("survival.rmst_contrast requires at least two strata.".to_string());
    }
    let tau = match request.tau {
        Some(value) if value.is_finite() && value >= 0.0 => value,
        Some(_) => return Err("survival.rmst_contrast tau must be finite and >= 0.".to_string()),
        None => default_rmst_tau(&groups)?,
    };
    let z = z_critical(request.ci_level);
    let estimates = groups
        .iter()
        .map(|group| rmst_estimate_for_group(group, tau, z))
        .collect::<Result<Vec<_>, _>>()?;
    let contract = request.result_contract.as_ref();
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("survival.rmst_contrast");
    let contract_dimensions = contract
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default();
    let metrics = contract
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| {
            vec![
                "rmst".to_string(),
                "rmst_ci95".to_string(),
                "rmtl".to_string(),
                "rmtl_ci95".to_string(),
                "rmst_difference".to_string(),
                "rmst_difference_ci95".to_string(),
                "se".to_string(),
                "z_value".to_string(),
                "p_value".to_string(),
                "method".to_string(),
                "tau".to_string(),
            ]
        });
    let mut atoms = Vec::new();
    for estimate in &estimates {
        let mut dimensions = contract_dimensions.clone();
        extend_unique_dimensions(&mut dimensions, &estimate.group.dimensions);
        for metric in &metrics {
            let (value, components) = match metric.as_str() {
                "rmst" => (
                    AtomValue::Number(estimate.rmst),
                    vec![component("tau", tau)],
                ),
                "rmst_ci95" => (
                    AtomValue::Missing,
                    interval_components(estimate.rmst_ci_low, estimate.rmst_ci_high),
                ),
                "rmtl" => (
                    AtomValue::Number(estimate.rmtl),
                    vec![component("tau", tau)],
                ),
                "rmtl_ci95" => (
                    AtomValue::Missing,
                    interval_components(estimate.rmtl_ci_low, estimate.rmtl_ci_high),
                ),
                "tau" => (AtomValue::Number(estimate.tau), Vec::new()),
                _ => continue,
            };
            atoms.push(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, &estimate.group.dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::Descriptive,
                value,
                components,
                unit: None,
                dimensions: dimensions.clone(),
                provenance_refs: Vec::new(),
            });
        }
    }

    let comparisons = rmst_comparisons(&estimates, request.compare, request.reference.as_deref())?;
    for (reference, comparator) in comparisons {
        let diff = comparator.rmst - reference.rmst;
        let se = (reference.rmst_var + comparator.rmst_var).max(0.0).sqrt();
        let z_value = if se > 0.0 { diff / se } else { f64::NAN };
        let p_value = if z_value.is_finite() {
            2.0 * (1.0 - normal_cdf(z_value.abs()))
        } else {
            f64::NAN
        };
        let dimensions = if contract_dimensions.is_empty() {
            let mut dimensions = common_rmst_dimensions(reference, comparator);
            dimensions.extend([
                ResultAtomDimension {
                    key: "reference".to_string(),
                    value: rmst_group_label(reference),
                },
                ResultAtomDimension {
                    key: "comparator".to_string(),
                    value: rmst_group_label(comparator),
                },
            ]);
            dimensions.push(ResultAtomDimension {
                key: "comparison".to_string(),
                value: format!(
                    "{} vs {}",
                    rmst_group_label(comparator),
                    rmst_group_label(reference)
                ),
            });
            dimensions
        } else {
            contract_dimensions.clone()
        };
        for metric in &metrics {
            let (value, components) = match metric.as_str() {
                "rmst_difference" => (AtomValue::Number(diff), vec![component("tau", tau)]),
                "rmst_difference_ci95" => (
                    AtomValue::Missing,
                    interval_components(diff - z * se, diff + z * se),
                ),
                "se" => (AtomValue::Number(se), Vec::new()),
                "z_value" => (AtomValue::Number(z_value), Vec::new()),
                "p_value" => (AtomValue::Number(p_value), Vec::new()),
                "method" => (
                    AtomValue::Text("RMST difference Wald test".to_string()),
                    vec![component("tau", tau)],
                ),
                "tau" => (AtomValue::Number(tau), Vec::new()),
                _ => continue,
            };
            atoms.push(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::Inference,
                value,
                components,
                unit: None,
                dimensions: dimensions.clone(),
                provenance_refs: Vec::new(),
            });
        }
    }

    Ok(atoms)
}

fn extend_unique_dimensions(target: &mut Vec<ResultAtomDimension>, source: &[ResultAtomDimension]) {
    for dimension in source {
        if !target
            .iter()
            .any(|existing| existing.key == dimension.key && existing.value == dimension.value)
        {
            target.push(dimension.clone());
        }
    }
}

fn default_rmst_tau(groups: &[KmGroup]) -> Result<f64, String> {
    groups
        .iter()
        .filter_map(|group| {
            group
                .observations
                .iter()
                .filter_map(|observation| observation.time.filter(|time| time.is_finite()))
                .max_by(f64::total_cmp)
        })
        .reduce(f64::min)
        .ok_or_else(|| "cannot determine RMST tau from empty observations.".to_string())
}

fn rmst_estimate_for_group(group: &KmGroup, tau: f64, z: f64) -> Result<RmstEstimate, String> {
    let mut records = group
        .observations
        .iter()
        .filter_map(|observation| {
            Some((
                observation.time?.is_finite().then_some(observation.time?)?,
                observation.event?,
            ))
        })
        .collect::<Vec<_>>();
    records.sort_by(|left, right| left.0.total_cmp(&right.0));
    if records.is_empty() {
        return Err("RMST requires at least one complete observation per stratum.".to_string());
    }
    let n = records.len();
    let event_n = records.iter().filter(|(_, event)| *event).count();
    let mut time_counts: BTreeMap<i64, (f64, usize, usize)> = BTreeMap::new();
    for (time, event) in &records {
        let key = time_key(*time);
        let entry = time_counts.entry(key).or_insert((*time, 0, 0));
        if *event {
            entry.1 += 1;
        } else {
            entry.2 += 1;
        }
    }

    let mut rmst = 0.0;
    let mut previous_time = 0.0;
    let mut survival = 1.0;
    let mut n_risk = n;
    let mut event_terms = Vec::new();
    for (_, (time, event_count, censor_count)) in &time_counts {
        let upper = (*time).min(tau);
        if upper > previous_time {
            rmst += survival * (upper - previous_time);
            previous_time = upper;
        }
        if *time >= tau {
            break;
        }
        if *event_count > 0 && n_risk > 0 {
            let before = survival;
            survival *= 1.0 - (*event_count as f64 / n_risk as f64);
            let greenwood_term = if n_risk > *event_count {
                *event_count as f64 / ((n_risk * (n_risk - *event_count)) as f64)
            } else {
                0.0
            };
            event_terms.push((*time, before, greenwood_term));
        }
        n_risk = n_risk.saturating_sub(event_count + censor_count);
    }
    if tau > previous_time {
        rmst += survival * (tau - previous_time);
    }

    let mut variance = 0.0;
    for (event_time, survival_before, greenwood_term) in event_terms {
        if greenwood_term <= 0.0 || event_time >= tau {
            continue;
        }
        let tail = restricted_tail_area(&time_counts, event_time, tau, survival_before);
        variance += tail * tail * greenwood_term;
    }
    let se = variance.max(0.0).sqrt();
    let rmtl = tau - rmst;
    Ok(RmstEstimate {
        group: group.clone(),
        n,
        event_n,
        tau,
        rmst,
        rmst_var: variance,
        rmst_se: se,
        rmst_ci_low: (rmst - z * se).max(0.0),
        rmst_ci_high: rmst + z * se,
        rmtl,
        rmtl_se: se,
        rmtl_ci_low: (rmtl - z * se).max(0.0),
        rmtl_ci_high: rmtl + z * se,
    })
}

fn restricted_tail_area(
    time_counts: &BTreeMap<i64, (f64, usize, usize)>,
    start_time: f64,
    tau: f64,
    mut survival: f64,
) -> f64 {
    let mut area = 0.0;
    let mut previous_time = start_time;
    let mut n_risk = time_counts
        .values()
        .filter(|(time, _, _)| *time >= start_time)
        .map(|(_, event_count, censor_count)| event_count + censor_count)
        .sum::<usize>();
    for (_, (time, event_count, censor_count)) in time_counts {
        if *time <= start_time {
            continue;
        }
        let upper = (*time).min(tau);
        if upper > previous_time {
            area += survival * (upper - previous_time);
            previous_time = upper;
        }
        if *time >= tau {
            return area;
        }
        if *event_count > 0 && n_risk > 0 {
            survival *= 1.0 - (*event_count as f64 / n_risk as f64);
        }
        n_risk = n_risk.saturating_sub(event_count + censor_count);
    }
    if tau > previous_time {
        area += survival * (tau - previous_time);
    }
    area
}

fn rmst_comparisons<'a>(
    estimates: &'a [RmstEstimate],
    strategy: RmstCompareStrategy,
    reference: Option<&str>,
) -> Result<Vec<(&'a RmstEstimate, &'a RmstEstimate)>, String> {
    match strategy {
        RmstCompareStrategy::Pairwise => {
            let mut comparisons = Vec::new();
            for i in 0..estimates.len() {
                for j in (i + 1)..estimates.len() {
                    comparisons.push((&estimates[i], &estimates[j]));
                }
            }
            Ok(comparisons)
        }
        RmstCompareStrategy::AllVsControl => {
            let reference = reference
                .ok_or_else(|| "all_vs_control RMST contrast requires reference.".to_string())?;
            let Some(reference_estimate) = estimates
                .iter()
                .find(|estimate| rmst_group_label(estimate) == reference)
            else {
                return Err(format!("RMST reference stratum not found: {reference}"));
            };
            Ok(estimates
                .iter()
                .filter(|estimate| *estimate != reference_estimate)
                .map(|estimate| (reference_estimate, estimate))
                .collect())
        }
    }
}

fn rmst_group_label(estimate: &RmstEstimate) -> String {
    estimate
        .group
        .dimensions
        .last()
        .map(|dimension| dimension.value.clone())
        .unwrap_or_else(|| "Overall".to_string())
}

fn common_rmst_dimensions(
    reference: &RmstEstimate,
    comparator: &RmstEstimate,
) -> Vec<ResultAtomDimension> {
    reference
        .group
        .dimensions
        .iter()
        .filter(|left| {
            comparator
                .group
                .dimensions
                .iter()
                .any(|right| right.key == left.key && right.value == left.value)
        })
        .cloned()
        .collect()
}

fn fit_cox_ph(request: &CoxPhFitRequest) -> Result<CoxPhFit, String> {
    if request.predictors.is_empty() {
        return Err("cox_ph.fit requires at least one predictor.".to_string());
    }
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err("cox_ph.fit ci_level must be in (0, 1).".to_string());
    }
    let p = request.predictors.len();
    let mut records = Vec::new();
    for observation in &request.observations {
        if observation.predictors.len() != p {
            return Err("cox_ph.fit predictor length mismatch.".to_string());
        }
        let Some(time) = observation.time.filter(|value| value.is_finite()) else {
            continue;
        };
        let Some(event) = observation.event else {
            continue;
        };
        let Some(predictors) = observation
            .predictors
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if predictors.iter().any(|value| !value.is_finite()) {
            continue;
        }
        records.push(CoxRecord {
            time,
            event,
            predictors,
            stratum_key: cox_stratum_key(&observation.strata, &request.strata_keys),
            cluster_key: observation.cluster.clone(),
        });
    }
    if records.len() <= p {
        return Err("cox_ph.fit requires more complete observations than parameters.".to_string());
    }
    if !records.iter().any(|record| record.event) {
        return Err("cox_ph.fit requires at least one event.".to_string());
    }
    records.sort_by(|left, right| left.time.total_cmp(&right.time));

    let mut beta = vec![0.0; p];
    let mut information = vec![vec![0.0; p]; p];
    for _ in 0..50 {
        let (score, info) = cox_score_information(&records, &beta, request.ties);
        let Some(inv) = invert(info.clone()) else {
            return Err("cox_ph.fit information matrix is singular.".to_string());
        };
        let step = mat_vec_mul(&inv, &score);
        let max_step = step.iter().map(|value| value.abs()).fold(0.0, f64::max);
        for (coefficient, delta) in beta.iter_mut().zip(step.iter()) {
            *coefficient += delta;
        }
        information = info;
        if max_step < 1e-8 {
            break;
        }
    }
    let Some(model_based_covariance) = invert(information.clone()) else {
        return Err("cox_ph.fit information matrix is singular.".to_string());
    };
    let cluster_count = request
        .cluster_key
        .as_ref()
        .and_then(|_| cox_cluster_count(&records));
    let covariance = if request.cluster_key.is_some() {
        robust_cox_covariance(&records, &beta, &model_based_covariance, request.ties)
            .unwrap_or_else(|| model_based_covariance.clone())
    } else {
        model_based_covariance
    };
    let z_crit = z_critical(request.ci_level);
    let ph_by_term = cox_ph_tests(&records, &beta);
    let coefficients = request
        .predictors
        .iter()
        .enumerate()
        .map(|(index, term)| {
            let se = covariance[index][index].max(0.0).sqrt();
            let z_value = beta[index] / se;
            let p_value = 2.0 * (1.0 - normal_cdf(z_value.abs()));
            CoxCoefficient {
                term: term.clone(),
                beta: beta[index],
                se,
                z_value,
                p_value,
                ci_low: beta[index] - z_crit * se,
                ci_high: beta[index] + z_crit * se,
                ph_p_value: ph_by_term
                    .as_ref()
                    .and_then(|tests| tests.terms.get(index))
                    .and_then(|test| test.as_ref())
                    .map(|test| test.p_value),
                ph_statistic: ph_by_term
                    .as_ref()
                    .and_then(|tests| tests.terms.get(index))
                    .and_then(|test| test.as_ref())
                    .map(|test| test.statistic),
                ph_df: ph_by_term
                    .as_ref()
                    .and_then(|tests| tests.terms.get(index))
                    .and_then(|test| test.as_ref())
                    .map(|test| test.df),
            }
        })
        .collect();
    let ph_residuals = cox_schoenfeld_residual_points(&records, &beta, &request.predictors);
    let interaction_tests = cox_interaction_tests(&request.predictors, &beta, &covariance);
    Ok(CoxPhFit {
        coefficients,
        covariance,
        interaction_tests,
        ph_global: ph_by_term.and_then(|tests| tests.global),
        ph_residuals,
        ties: request.ties,
        strata_count: cox_strata_count(&records),
        robust_cluster_count: cluster_count,
    })
}

fn cox_interaction_tests(
    predictors: &[String],
    beta: &[f64],
    covariance: &[Vec<f64>],
) -> Vec<CoxInteractionTest> {
    interaction_term_groups(predictors)
        .into_iter()
        .filter_map(|(interaction, indices)| {
            let df = indices.len();
            if df == 0 {
                return None;
            }
            let beta_sub = indices.iter().map(|index| beta[*index]).collect::<Vec<_>>();
            let covariance_sub = indices
                .iter()
                .map(|row| {
                    indices
                        .iter()
                        .map(|col| covariance[*row][*col])
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let covariance_inv = invert(covariance_sub)?;
            let statistic = quadratic_form(&beta_sub, &covariance_inv).max(0.0);
            Some(CoxInteractionTest {
                interaction,
                p_value: chi_square_survival_approx(statistic, df),
                df,
                statistic,
            })
        })
        .collect()
}

fn interaction_term_groups(terms: &[String]) -> Vec<(String, Vec<usize>)> {
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, term) in terms.iter().enumerate() {
        let Some(key) = interaction_group_key(term) else {
            continue;
        };
        if let Some((_, indices)) = groups
            .iter_mut()
            .find(|(existing_key, _)| existing_key == &key)
        {
            indices.push(index);
        } else {
            groups.push((key, vec![index]));
        }
    }
    groups
}

fn interaction_group_key(term: &str) -> Option<String> {
    if !term.contains(':') {
        return None;
    }
    let parts = term
        .split(':')
        .map(|part| {
            part.split_once('=')
                .map(|(name, _)| name)
                .unwrap_or(part)
                .trim()
        })
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    (parts.len() > 1).then(|| parts.join(":"))
}

fn cox_stratum_key(dimensions: &[ResultAtomDimension], strata_keys: &[String]) -> String {
    if strata_keys.is_empty() {
        return String::new();
    }
    dimensions
        .iter()
        .filter(|dimension| strata_keys.iter().any(|key| key == &dimension.key))
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|")
}

fn cox_strata_count(records: &[CoxRecord]) -> usize {
    records
        .iter()
        .map(|record| record.stratum_key.clone())
        .collect::<BTreeSet<_>>()
        .len()
        .max(1)
}

fn cox_cluster_count(records: &[CoxRecord]) -> Option<usize> {
    let count = records
        .iter()
        .filter_map(|record| record.cluster_key.clone())
        .collect::<BTreeSet<_>>()
        .len();
    (count > 0).then_some(count)
}

#[derive(Debug, Clone, PartialEq)]
struct CoxPhTestSet {
    terms: Vec<Option<CoxPhTest>>,
    global: Option<CoxPhTest>,
}

fn cox_score_information(
    records: &[CoxRecord],
    beta: &[f64],
    ties: CoxTiesMethod,
) -> (Vec<f64>, Vec<Vec<f64>>) {
    let p = beta.len();
    let mut score = vec![0.0; p];
    let mut information = vec![vec![0.0; p]; p];
    let mut strata = BTreeMap::<String, Vec<CoxRecord>>::new();
    for record in records {
        strata
            .entry(record.stratum_key.clone())
            .or_default()
            .push(record.clone());
    }

    for stratum_records in strata.values() {
        let mut event_times = stratum_records
            .iter()
            .filter(|record| record.event)
            .map(|record| record.time)
            .collect::<Vec<_>>();
        event_times.sort_by(f64::total_cmp);
        event_times.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);

        for time in event_times {
            let mut event_count = 0.0;
            let mut event_sum = vec![0.0; p];
            let mut event_risk_sum = 0.0;
            let mut event_risk_x_sum = vec![0.0; p];
            let mut event_risk_xx_sum = vec![vec![0.0; p]; p];
            let mut risk_sum = 0.0;
            let mut risk_x_sum = vec![0.0; p];
            let mut risk_xx_sum = vec![vec![0.0; p]; p];

            for record in stratum_records {
                let predictors = &record.predictors;
                let eta_weight = dot(predictors, beta).clamp(-30.0, 30.0).exp();
                if (record.time - time).abs() < f64::EPSILON && record.event {
                    event_count += 1.0;
                    for i in 0..p {
                        event_sum[i] += predictors[i];
                    }
                    event_risk_sum += eta_weight;
                    for i in 0..p {
                        event_risk_x_sum[i] += eta_weight * predictors[i];
                        for j in 0..p {
                            event_risk_xx_sum[i][j] += eta_weight * predictors[i] * predictors[j];
                        }
                    }
                }
                if record.time >= time {
                    risk_sum += eta_weight;
                    for i in 0..p {
                        risk_x_sum[i] += eta_weight * predictors[i];
                        for j in 0..p {
                            risk_xx_sum[i][j] += eta_weight * predictors[i] * predictors[j];
                        }
                    }
                }
            }
            if event_count <= 0.0 || risk_sum <= 0.0 {
                continue;
            }
            let tie_steps = match ties {
                CoxTiesMethod::Breslow => 1,
                CoxTiesMethod::Efron => event_count as usize,
            };
            for i in 0..p {
                score[i] += event_sum[i];
            }
            for step in 0..tie_steps {
                let fraction = match ties {
                    CoxTiesMethod::Breslow => 0.0,
                    CoxTiesMethod::Efron => step as f64 / event_count,
                };
                let adjusted_risk_sum = risk_sum - fraction * event_risk_sum;
                if adjusted_risk_sum <= 0.0 {
                    continue;
                }
                let scale = match ties {
                    CoxTiesMethod::Breslow => event_count,
                    CoxTiesMethod::Efron => 1.0,
                };
                for i in 0..p {
                    let adjusted_x_i = risk_x_sum[i] - fraction * event_risk_x_sum[i];
                    let mean_i = adjusted_x_i / adjusted_risk_sum;
                    score[i] -= scale * mean_i;
                    for j in 0..p {
                        let adjusted_x_j = risk_x_sum[j] - fraction * event_risk_x_sum[j];
                        let adjusted_xx = risk_xx_sum[i][j] - fraction * event_risk_xx_sum[i][j];
                        information[i][j] += scale
                            * (adjusted_xx / adjusted_risk_sum
                                - mean_i * adjusted_x_j / adjusted_risk_sum);
                    }
                }
            }
        }
    }

    (score, information)
}

fn cox_ph_tests(records: &[CoxRecord], beta: &[f64]) -> Option<CoxPhTestSet> {
    let p = beta.len();
    let mut residuals_by_term = vec![Vec::new(); p];
    let mut transformed_times = Vec::new();
    let points = cox_schoenfeld_residual_points(records, beta, &Vec::new());
    let mut by_time = BTreeMap::<String, Vec<&CoxPhResidualPoint>>::new();
    for point in &points {
        by_time
            .entry(format!("{}:{:.8}", point.term, point.time))
            .or_default()
            .push(point);
    }
    let mut event_keys = points.iter().map(|point| point.time).collect::<Vec<_>>();
    event_keys.sort_by(f64::total_cmp);
    event_keys.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);
    for time in event_keys {
        if time <= 0.0 {
            continue;
        }
        transformed_times.push(time.ln());
        for i in 0..p {
            let fallback = format!("term_{i}");
            let key = format!("{}:{:.8}", fallback, time);
            let residual = by_time
                .get(&key)
                .and_then(|values| values.first())
                .map(|point| point.residual)
                .unwrap_or(0.0);
            residuals_by_term[i].push(residual);
        }
    }

    if transformed_times.len() < 3 {
        return None;
    }

    // 这里采用 Schoenfeld residual 与 log(time) 的相关性检验近似 PH 假设检验。
    // 完整 Grambsch-Therneau 检验需要更完整的缩放残差方差过程；当前实现先给
    // 报告层稳定的摘要信号，后续可替换为更严格的 scaled Schoenfeld score test。
    let mut terms = Vec::with_capacity(p);
    let mut global_statistic = 0.0;
    let mut global_df = 0usize;
    for residuals in &residuals_by_term {
        let Some(test) = correlation_chi_square_test(&transformed_times, residuals) else {
            terms.push(None);
            continue;
        };
        global_statistic += test.statistic;
        global_df += 1;
        terms.push(Some(test));
    }

    let global = (global_df > 0).then(|| CoxPhTest {
        statistic: global_statistic,
        df: global_df,
        p_value: chi_square_survival_approx(global_statistic.max(0.0), global_df),
    });
    Some(CoxPhTestSet { terms, global })
}

fn cox_schoenfeld_residual_points(
    records: &[CoxRecord],
    beta: &[f64],
    terms: &[String],
) -> Vec<CoxPhResidualPoint> {
    let p = beta.len();
    let mut points = Vec::new();
    let mut strata = BTreeMap::<String, Vec<CoxRecord>>::new();
    for record in records {
        strata
            .entry(record.stratum_key.clone())
            .or_default()
            .push(record.clone());
    }
    for stratum_records in strata.values() {
        let mut event_times = stratum_records
            .iter()
            .filter(|record| record.event)
            .map(|record| record.time)
            .filter(|time| *time > 0.0)
            .collect::<Vec<_>>();
        event_times.sort_by(f64::total_cmp);
        event_times.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);

        for time in event_times {
            let mut event_count = 0.0;
            let mut event_sum = vec![0.0; p];
            let mut risk_sum = 0.0;
            let mut risk_x_sum = vec![0.0; p];
            for record in stratum_records {
                let predictors = &record.predictors;
                if (record.time - time).abs() < f64::EPSILON && record.event {
                    event_count += 1.0;
                    for i in 0..p {
                        event_sum[i] += predictors[i];
                    }
                }
                if record.time >= time {
                    let weight = dot(predictors, beta).clamp(-30.0, 30.0).exp();
                    risk_sum += weight;
                    for i in 0..p {
                        risk_x_sum[i] += weight * predictors[i];
                    }
                }
            }
            if event_count <= 0.0 || risk_sum <= 0.0 {
                continue;
            }
            for i in 0..p {
                points.push(CoxPhResidualPoint {
                    term: terms.get(i).cloned().unwrap_or_else(|| format!("term_{i}")),
                    time,
                    log_time: time.ln(),
                    residual: event_sum[i] / event_count - risk_x_sum[i] / risk_sum,
                });
            }
        }
    }

    points
}

fn robust_cox_covariance(
    records: &[CoxRecord],
    beta: &[f64],
    bread: &[Vec<f64>],
    ties: CoxTiesMethod,
) -> Option<Vec<Vec<f64>>> {
    let p = beta.len();
    let mut cluster_scores = BTreeMap::<String, Vec<f64>>::new();
    for record in records {
        let cluster = record.cluster_key.clone()?;
        cluster_scores
            .entry(cluster)
            .or_insert_with(|| vec![0.0; p]);
    }
    if cluster_scores.len() < 2 {
        return None;
    }

    let mut strata = BTreeMap::<String, Vec<CoxRecord>>::new();
    for record in records {
        strata
            .entry(record.stratum_key.clone())
            .or_default()
            .push(record.clone());
    }

    for stratum_records in strata.values() {
        let mut event_times = stratum_records
            .iter()
            .filter(|record| record.event)
            .map(|record| record.time)
            .collect::<Vec<_>>();
        event_times.sort_by(f64::total_cmp);
        event_times.dedup_by(|left, right| (*left - *right).abs() < f64::EPSILON);
        for time in event_times {
            let event_count = stratum_records
                .iter()
                .filter(|record| (record.time - time).abs() < f64::EPSILON && record.event)
                .count() as f64;
            if event_count <= 0.0 {
                continue;
            }
            let mut risk_sum = 0.0;
            let mut event_risk_sum = 0.0;
            for record in stratum_records {
                let weight = dot(&record.predictors, beta).clamp(-30.0, 30.0).exp();
                if (record.time - time).abs() < f64::EPSILON && record.event {
                    event_risk_sum += weight;
                }
                if record.time >= time {
                    risk_sum += weight;
                }
            }
            if risk_sum <= 0.0 {
                continue;
            }
            for record in stratum_records {
                let Some(cluster) = record.cluster_key.as_ref() else {
                    continue;
                };
                let Some(score) = cluster_scores.get_mut(cluster) else {
                    continue;
                };
                if (record.time - time).abs() < f64::EPSILON && record.event {
                    for i in 0..p {
                        score[i] += record.predictors[i];
                    }
                }
            }
            let tie_steps = match ties {
                CoxTiesMethod::Breslow => 1,
                CoxTiesMethod::Efron => event_count as usize,
            };
            for step in 0..tie_steps {
                let fraction = match ties {
                    CoxTiesMethod::Breslow => 0.0,
                    CoxTiesMethod::Efron => step as f64 / event_count,
                };
                let adjusted_risk_sum = risk_sum - fraction * event_risk_sum;
                if adjusted_risk_sum <= 0.0 {
                    continue;
                }
                let scale = match ties {
                    CoxTiesMethod::Breslow => event_count,
                    CoxTiesMethod::Efron => 1.0,
                };
                for record in stratum_records {
                    if record.time < time {
                        continue;
                    }
                    let Some(cluster) = record.cluster_key.as_ref() else {
                        continue;
                    };
                    let Some(score) = cluster_scores.get_mut(cluster) else {
                        continue;
                    };
                    let mut weight = dot(&record.predictors, beta).clamp(-30.0, 30.0).exp();
                    if (record.time - time).abs() < f64::EPSILON && record.event {
                        weight *= 1.0 - fraction;
                    }
                    for i in 0..p {
                        score[i] -= scale * weight / adjusted_risk_sum * record.predictors[i];
                    }
                }
            }
        }
    }

    let mut meat = vec![vec![0.0; p]; p];
    for score in cluster_scores.values() {
        for i in 0..p {
            for j in 0..p {
                meat[i][j] += score[i] * score[j];
            }
        }
    }
    let left = mat_mul(bread, &meat);
    Some(mat_mul(&left, bread))
}

fn fit_rmst_regression(request: &RmstRegressionFitRequest) -> Result<RmstRegressionFit, String> {
    if request.predictors.is_empty() {
        return Err("rmst.regression.fit requires at least one predictor.".to_string());
    }
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err("rmst.regression.fit ci_level must be in (0, 1).".to_string());
    }
    let p = request.predictors.len();
    let mut times = Vec::new();
    let mut events = Vec::new();
    let mut x_rows = Vec::new();
    for observation in &request.observations {
        if observation.predictors.len() != p {
            return Err("rmst.regression.fit predictor length mismatch.".to_string());
        }
        let Some(time) = observation.time.filter(|value| value.is_finite()) else {
            continue;
        };
        let Some(event) = observation.event else {
            continue;
        };
        let Some(predictors) = observation
            .predictors
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if predictors.iter().any(|value| !value.is_finite()) {
            continue;
        }
        times.push(time);
        events.push(event);
        x_rows.push(predictors);
    }
    let n = times.len();
    if n <= p + 1 {
        return Err("rmst.regression.fit requires n > p + 1 complete observations.".to_string());
    }
    let tau = match request.tau {
        Some(value) if value.is_finite() && value >= 0.0 => value,
        Some(_) => return Err("rmst.regression.fit tau must be finite and >= 0.".to_string()),
        None => times
            .iter()
            .copied()
            .reduce(f64::max)
            .ok_or_else(|| "cannot determine RMST tau from empty observations.".to_string())?,
    };
    let (_, pseudo) = rmst_pseudo_values(&times, &events, tau)?;
    let design = rmst_design_matrix(&x_rows);
    let xtx = crossprod(&design);
    let xtx_inv = invert_with_ridge(xtx)
        .ok_or_else(|| "rmst.regression.fit design matrix is singular.".to_string())?;
    let xty = transpose_vec_mul(&design, &pseudo);
    let beta = mat_vec_mul(&xtx_inv, &xty);
    let fitted = design.iter().map(|row| dot(row, &beta)).collect::<Vec<_>>();
    let residuals = pseudo
        .iter()
        .zip(fitted.iter())
        .map(|(observed, fitted)| observed - fitted)
        .collect::<Vec<_>>();
    let residual_df = n - (p + 1);
    let rss = residuals.iter().map(|value| value * value).sum::<f64>();
    let y_mean = pseudo.iter().sum::<f64>() / n as f64;
    let tss = pseudo
        .iter()
        .map(|value| (value - y_mean) * (value - y_mean))
        .sum::<f64>();
    let residual_std_error = (rss / residual_df as f64).sqrt();
    let r_squared = if tss > 0.0 { 1.0 - rss / tss } else { 1.0 };
    let adj_r_squared = 1.0 - (1.0 - r_squared) * ((n - 1) as f64 / residual_df as f64);
    let robust_cov = robust_hc1_covariance(&design, &residuals, &xtx_inv, residual_df);
    let z = z_critical(request.ci_level);
    let mut coefficients = Vec::with_capacity(p + 1);
    for index in 0..(p + 1) {
        let estimate = beta[index];
        let se = robust_cov[index][index].max(0.0).sqrt();
        let z_value = if se > 0.0 { estimate / se } else { f64::NAN };
        let p_value = if z_value.is_finite() {
            2.0 * (1.0 - normal_cdf(z_value.abs()))
        } else {
            f64::NAN
        };
        coefficients.push(RmstRegressionCoefficient {
            term: if index == 0 {
                "Intercept".to_string()
            } else {
                request.predictors[index - 1].clone()
            },
            estimate,
            se,
            z_value,
            p_value,
            ci_low: estimate - z * se,
            ci_high: estimate + z * se,
        });
    }
    let wald = rmst_regression_wald(&beta, &robust_cov);
    Ok(RmstRegressionFit {
        tau,
        n_used: n,
        coefficients,
        residual_df,
        residual_std_error,
        r_squared,
        adj_r_squared,
        wald,
    })
}

fn rmst_pseudo_values(times: &[f64], events: &[bool], tau: f64) -> Result<(f64, Vec<f64>), String> {
    let n = times.len();
    if n < 2 || n != events.len() {
        return Err("RMST pseudo-values require at least two aligned observations.".to_string());
    }
    let full_rmst = rmst_for_records(times, events, tau)?;
    let mut pseudo = Vec::with_capacity(n);
    for leave_out in 0..n {
        let mut loo_times = Vec::with_capacity(n - 1);
        let mut loo_events = Vec::with_capacity(n - 1);
        for index in 0..n {
            if index == leave_out {
                continue;
            }
            loo_times.push(times[index]);
            loo_events.push(events[index]);
        }
        let loo_rmst = rmst_for_records(&loo_times, &loo_events, tau)?;
        pseudo.push(n as f64 * full_rmst - (n - 1) as f64 * loo_rmst);
    }
    Ok((full_rmst, pseudo))
}

fn rmst_for_records(times: &[f64], events: &[bool], tau: f64) -> Result<f64, String> {
    let group = KmGroup {
        dimensions: Vec::new(),
        observations: times
            .iter()
            .zip(events.iter())
            .map(|(time, event)| KmObservation {
                time: Some(*time),
                event: Some(*event),
                dimensions: Vec::new(),
            })
            .collect(),
    };
    Ok(rmst_estimate_for_group(&group, tau, z_critical(0.95))?.rmst)
}

fn rmst_design_matrix(x_rows: &[Vec<f64>]) -> Vec<Vec<f64>> {
    x_rows
        .iter()
        .map(|row| {
            let mut values = Vec::with_capacity(row.len() + 1);
            values.push(1.0);
            values.extend(row.iter().copied());
            values
        })
        .collect()
}

fn crossprod(matrix: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let p = matrix.first().map(|row| row.len()).unwrap_or(0);
    let mut out = vec![vec![0.0; p]; p];
    for row in matrix {
        for i in 0..p {
            for j in 0..p {
                out[i][j] += row[i] * row[j];
            }
        }
    }
    out
}

fn transpose_vec_mul(matrix: &[Vec<f64>], values: &[f64]) -> Vec<f64> {
    let p = matrix.first().map(|row| row.len()).unwrap_or(0);
    let mut out = vec![0.0; p];
    for (row, value) in matrix.iter().zip(values.iter()) {
        for i in 0..p {
            out[i] += row[i] * value;
        }
    }
    out
}

fn invert_with_ridge(matrix: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    for ridge in [0.0, 1e-10, 1e-8, 1e-6, 1e-4] {
        let mut candidate = matrix.clone();
        if ridge > 0.0 {
            for (index, row) in candidate.iter_mut().enumerate() {
                row[index] += ridge;
            }
        }
        if let Some(inverse) = invert(candidate) {
            return Some(inverse);
        }
    }
    None
}

fn robust_hc1_covariance(
    design: &[Vec<f64>],
    residuals: &[f64],
    bread: &[Vec<f64>],
    residual_df: usize,
) -> Vec<Vec<f64>> {
    let p = bread.len();
    let mut meat = vec![vec![0.0; p]; p];
    for (row, residual) in design.iter().zip(residuals.iter()) {
        let scale = residual * residual;
        for i in 0..p {
            for j in 0..p {
                meat[i][j] += row[i] * row[j] * scale;
            }
        }
    }
    let left = mat_mul(bread, &meat);
    let mut cov = mat_mul(&left, bread);
    let hc1 = design.len() as f64 / residual_df as f64;
    for row in &mut cov {
        for value in row {
            *value *= hc1;
        }
    }
    cov
}

fn mat_mul(left: &[Vec<f64>], right: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let rows = left.len();
    let cols = right.first().map(|row| row.len()).unwrap_or(0);
    let inner = right.len();
    let mut out = vec![vec![0.0; cols]; rows];
    for i in 0..rows {
        for k in 0..inner {
            for j in 0..cols {
                out[i][j] += left[i][k] * right[k][j];
            }
        }
    }
    out
}

fn rmst_regression_wald(beta: &[f64], covariance: &[Vec<f64>]) -> Option<CoxPhTest> {
    let q = beta.len().checked_sub(1)?;
    if q == 0 {
        return None;
    }
    let cov = covariance[1..]
        .iter()
        .map(|row| row[1..].to_vec())
        .collect::<Vec<_>>();
    let inv = invert_with_ridge(cov)?;
    let beta_sub = beta[1..].to_vec();
    let statistic = dot(&beta_sub, &mat_vec_mul(&inv, &beta_sub)).max(0.0);
    Some(CoxPhTest {
        statistic,
        df: q,
        p_value: chi_square_survival_approx(statistic, q),
    })
}

fn rmst_regression_atoms(
    request: &RmstRegressionFitRequest,
    fit: &RmstRegressionFit,
) -> ResultAtomBundle {
    let contract = request.result_contract.as_ref();
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("rmst.regression.fit");
    let metrics = contract
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| {
            vec![
                "estimate".to_string(),
                "ci95".to_string(),
                "se".to_string(),
                "z_value".to_string(),
                "p_value".to_string(),
                "wald_chi_square".to_string(),
                "wald_p_value".to_string(),
                "r_squared".to_string(),
                "adj_r_squared".to_string(),
                "tau".to_string(),
            ]
        });
    let mut atoms = Vec::new();
    for coefficient in &fit.coefficients {
        let dimensions = vec![ResultAtomDimension {
            key: "model_term".to_string(),
            value: coefficient.term.clone(),
        }];
        for metric in &metrics {
            let (value, components) = match metric.as_str() {
                "estimate" => (AtomValue::Number(coefficient.estimate), Vec::new()),
                "ci95" => (
                    AtomValue::Missing,
                    interval_components(coefficient.ci_low, coefficient.ci_high),
                ),
                "se" => (AtomValue::Number(coefficient.se), Vec::new()),
                "z_value" => (AtomValue::Number(coefficient.z_value), Vec::new()),
                "p_value" => (AtomValue::Number(coefficient.p_value), Vec::new()),
                "tau" => (AtomValue::Number(fit.tau), Vec::new()),
                _ => continue,
            };
            atoms.push(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::ModelEstimate,
                value,
                components,
                unit: None,
                dimensions: dimensions.clone(),
                provenance_refs: Vec::new(),
            });
        }
    }
    let model_dimensions = Vec::new();
    for metric in &metrics {
        let (value, components) = match metric.as_str() {
            "wald_chi_square" => match &fit.wald {
                Some(wald) => (
                    AtomValue::Number(wald.statistic),
                    vec![component("df", wald.df as f64)],
                ),
                None => (AtomValue::Missing, Vec::new()),
            },
            "wald_p_value" => match &fit.wald {
                Some(wald) => (
                    AtomValue::Number(wald.p_value),
                    vec![component("df", wald.df as f64)],
                ),
                None => (AtomValue::Missing, Vec::new()),
            },
            "r_squared" => (AtomValue::Number(fit.r_squared), Vec::new()),
            "adj_r_squared" => (AtomValue::Number(fit.adj_r_squared), Vec::new()),
            "tau" => (AtomValue::Number(fit.tau), Vec::new()),
            _ => continue,
        };
        atoms.push(ResultAtom {
            atom_id: atom_id(semantic_unit_id, metric, &model_dimensions),
            semantic_unit_id: semantic_unit_id.to_string(),
            metric_key: metric.clone(),
            result_family: ResultFamilyKind::ModelEstimate,
            value,
            components,
            unit: None,
            dimensions: model_dimensions.clone(),
            provenance_refs: Vec::new(),
        });
    }
    ResultAtomBundle {
        plugin_key: RMST_REGRESSION_KEY.to_string(),
        atoms,
        diagnostics: vec![Diagnostic {
            severity: DiagnosticSeverity::Info,
            code: "stats.survival.rmst_regression_pseudo_value".to_string(),
            message: format!(
                "RMST regression uses pseudo-values at tau={}{} with robust HC1 standard errors; n_used={}, residual_df={}, residual_se={:.4}.",
                fit.tau,
                rmst_unit_suffix(request.time_unit.as_deref()),
                fit.n_used,
                fit.residual_df,
                fit.residual_std_error
            ),
            span: None,
        }],
    }
}

fn rmst_unit_suffix(time_unit: Option<&str>) -> String {
    time_unit
        .filter(|unit| !unit.trim().is_empty())
        .map(|unit| format!(" {}", unit.trim()))
        .unwrap_or_default()
}

fn correlation_chi_square_test(x: &[f64], y: &[f64]) -> Option<CoxPhTest> {
    if x.len() != y.len() || x.len() < 3 {
        return None;
    }
    let n = x.len() as f64;
    let mean_x = x.iter().sum::<f64>() / n;
    let mean_y = y.iter().sum::<f64>() / n;
    let mut ss_x = 0.0;
    let mut ss_y = 0.0;
    let mut ss_xy = 0.0;
    for (left, right) in x.iter().zip(y.iter()) {
        let dx = left - mean_x;
        let dy = right - mean_y;
        ss_x += dx * dx;
        ss_y += dy * dy;
        ss_xy += dx * dy;
    }
    if ss_x <= 0.0 || ss_y <= 0.0 {
        return None;
    }
    let r = (ss_xy / (ss_x.sqrt() * ss_y.sqrt())).clamp(-0.999_999, 0.999_999);
    let statistic = ((n - 2.0) * r * r / (1.0 - r * r)).max(0.0);
    Some(CoxPhTest {
        statistic,
        df: 1,
        p_value: chi_square_survival_approx(statistic, 1),
    })
}

fn cox_atoms(request: &CoxPhFitRequest, fit: &CoxPhFit) -> ResultAtomBundle {
    let contract = request.result_contract.as_ref();
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("cox_ph.fit");
    let metrics = contract
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| {
            vec![
                "hazard_ratio".to_string(),
                "hazard_ratio_ci95".to_string(),
                "beta".to_string(),
                "se".to_string(),
                "z_value".to_string(),
                "p_value".to_string(),
                "ph_test".to_string(),
                "ph_status".to_string(),
                "ph_p_value".to_string(),
                "ph_global_p_value".to_string(),
                "ph_global_status".to_string(),
            ]
        });
    let mut atoms = Vec::new();
    for coefficient in &fit.coefficients {
        let dimensions = vec![ResultAtomDimension {
            key: "model_term".to_string(),
            value: coefficient.term.clone(),
        }];
        for metric in &metrics {
            let (value, components) = match metric.as_str() {
                "hazard_ratio" => (AtomValue::Number(coefficient.beta.exp()), Vec::new()),
                "hazard_ratio_ci95" => (
                    AtomValue::Missing,
                    interval_components(coefficient.ci_low.exp(), coefficient.ci_high.exp()),
                ),
                "beta" => (AtomValue::Number(coefficient.beta), Vec::new()),
                "se" => (AtomValue::Number(coefficient.se), Vec::new()),
                "z_value" => (AtomValue::Number(coefficient.z_value), Vec::new()),
                "p_value" => (AtomValue::Number(coefficient.p_value), Vec::new()),
                "ph_p_value" => match coefficient.ph_p_value {
                    Some(value) => (
                        AtomValue::Number(value),
                        vec![
                            component("statistic", coefficient.ph_statistic.unwrap_or(f64::NAN)),
                            component("df", coefficient.ph_df.unwrap_or(1) as f64),
                        ],
                    ),
                    None => (AtomValue::Missing, Vec::new()),
                },
                "ph_status" => match coefficient.ph_p_value {
                    Some(value) => (
                        AtomValue::Text(ph_status(value).to_string()),
                        vec![component("p_value", value)],
                    ),
                    None => (AtomValue::Missing, Vec::new()),
                },
                "ph_global_p_value" => match &fit.ph_global {
                    Some(global) => (
                        AtomValue::Number(global.p_value),
                        vec![
                            component("statistic", global.statistic),
                            component("df", global.df as f64),
                        ],
                    ),
                    None => (AtomValue::Missing, Vec::new()),
                },
                "ph_test" | "ph_global_status" => continue,
                _ => continue,
            };
            atoms.push(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::ModelEstimate,
                value,
                components,
                unit: None,
                dimensions: dimensions.clone(),
                provenance_refs: Vec::new(),
            });
        }
    }
    if metrics.iter().any(|metric| metric == "p_interaction") {
        atoms.extend(cox_interaction_atoms(
            semantic_unit_id,
            &fit.interaction_tests,
        ));
    }
    if metrics.iter().any(|metric| {
        matches!(
            metric.as_str(),
            "ph_test" | "ph_status" | "ph_global_p_value" | "ph_global_status"
        )
    }) {
        if let Some(global) = &fit.ph_global {
            let status = ph_status(global.p_value);
            let dimensions = vec![ResultAtomDimension {
                key: "model_term".to_string(),
                value: "Global".to_string(),
            }];
            if metrics.iter().any(|metric| metric == "ph_test") {
                atoms.push(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, "ph_test", &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: "ph_test".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Text(format!(
                        "PH assumption {status}; global Schoenfeld test p={:.4}",
                        global.p_value
                    )),
                    components: vec![
                        component("statistic", global.statistic),
                        component("df", global.df as f64),
                        component("p_value", global.p_value),
                        text_component("status", status),
                        text_component("method", "schoenfeld_residual_log_time_correlation"),
                    ],
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                });
            }
            if metrics.iter().any(|metric| metric == "ph_global_p_value") {
                atoms.push(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, "ph_global_p_value", &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: "ph_global_p_value".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Number(global.p_value),
                    components: vec![
                        component("statistic", global.statistic),
                        component("df", global.df as f64),
                    ],
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                });
            }
            if metrics.iter().any(|metric| metric == "ph_p_value") {
                atoms.push(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, "ph_p_value", &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: "ph_p_value".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Number(global.p_value),
                    components: vec![
                        component("statistic", global.statistic),
                        component("df", global.df as f64),
                    ],
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                });
            }
            if metrics.iter().any(|metric| metric == "ph_global_status") {
                atoms.push(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, "ph_global_status", &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: "ph_global_status".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Text(status.to_string()),
                    components: vec![component("p_value", global.p_value)],
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                });
            }
            if metrics.iter().any(|metric| metric == "ph_status") {
                atoms.push(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, "ph_status", &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: "ph_status".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Text(status.to_string()),
                    components: vec![component("p_value", global.p_value)],
                    unit: None,
                    dimensions,
                    provenance_refs: Vec::new(),
                });
            }
        }
    }
    for point in &fit.ph_residuals {
        let dimensions = vec![
            ResultAtomDimension {
                key: "model_term".to_string(),
                value: point.term.clone(),
            },
            ResultAtomDimension {
                key: "diagnostic".to_string(),
                value: "schoenfeld_residual".to_string(),
            },
            ResultAtomDimension {
                key: "time".to_string(),
                value: format!("{:.6}", point.time),
            },
            ResultAtomDimension {
                key: "log_time".to_string(),
                value: format!("{:.6}", point.log_time),
            },
        ];
        atoms.push(ResultAtom {
            atom_id: atom_id(semantic_unit_id, "schoenfeld_residual", &dimensions),
            semantic_unit_id: semantic_unit_id.to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(point.residual),
            components: vec![text_component("diagnostic", "schoenfeld_residual")],
            unit: None,
            dimensions,
            provenance_refs: Vec::new(),
        });
    }
    ResultAtomBundle {
        plugin_key: COX_PH_KEY.to_string(),
        atoms,
        diagnostics: cox_fit_diagnostics(request, fit),
    }
}

fn cox_interaction_atoms(semantic_unit_id: &str, tests: &[CoxInteractionTest]) -> Vec<ResultAtom> {
    tests
        .iter()
        .map(|test| {
            let dimensions = vec![ResultAtomDimension {
                key: "interaction".to_string(),
                value: test.interaction.clone(),
            }];
            ResultAtom {
                atom_id: atom_id(semantic_unit_id, "p_interaction", &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: "p_interaction".to_string(),
                result_family: ResultFamilyKind::ModelEstimate,
                value: AtomValue::Number(test.p_value),
                components: vec![
                    component("statistic", test.statistic),
                    component("df_num", test.df as f64),
                    text_component("test", "wald_chi_square"),
                ],
                unit: None,
                dimensions,
                provenance_refs: Vec::new(),
            }
        })
        .collect()
}

fn cox_fit_diagnostics(request: &CoxPhFitRequest, fit: &CoxPhFit) -> Vec<Diagnostic> {
    let ties = match fit.ties {
        CoxTiesMethod::Efron => "Efron",
        CoxTiesMethod::Breslow => "Breslow",
    };
    let mut message = format!(
        "Cox PH fit uses {ties} ties; strata_count={}.",
        fit.strata_count
    );
    if let Some(cluster_count) = fit.robust_cluster_count {
        message.push_str(&format!(
            " Robust sandwich SE enabled by cluster {} with {cluster_count} clusters.",
            request.cluster_key.as_deref().unwrap_or("<unknown>")
        ));
    }
    vec![Diagnostic {
        severity: DiagnosticSeverity::Info,
        code: "stats.survival.cox_fit_options".to_string(),
        message,
        span: None,
    }]
}

fn ph_status(p_value: f64) -> &'static str {
    if p_value.is_finite() && p_value < 0.05 {
        "violated"
    } else {
        "met"
    }
}

fn time_key(time: f64) -> i64 {
    (time * 1_000_000.0).round() as i64
}

fn greenwood_loglog_ci(survival: f64, greenwood_sum: f64) -> (f64, f64) {
    const Z_95: f64 = 1.959963984540054;
    if !survival.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    if survival >= 1.0 {
        return (1.0, 1.0);
    }
    if survival <= 0.0 {
        return (0.0, 0.0);
    }
    if greenwood_sum <= 0.0 || !greenwood_sum.is_finite() {
        return (survival, survival);
    }

    let log_survival = survival.ln();
    let se_loglog = greenwood_sum.sqrt() / log_survival.abs();
    let log_neg_log = (-log_survival).ln();
    let lower = (-((log_neg_log + Z_95 * se_loglog).exp())).exp();
    let upper = (-((log_neg_log - Z_95 * se_loglog).exp())).exp();
    (lower.clamp(0.0, 1.0), upper.clamp(0.0, 1.0))
}

fn median_survival_ci(steps: &[(f64, f64, f64)]) -> (Option<f64>, Option<f64>) {
    let lower = steps
        .iter()
        .find(|(_, lower, _)| lower.is_finite() && *lower <= 0.5)
        .map(|(time, _, _)| *time);
    let upper = steps
        .iter()
        .find(|(_, _, upper)| upper.is_finite() && *upper <= 0.5)
        .map(|(time, _, _)| *time);
    (lower, upper)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|left, right| left.total_cmp(right));
    match values.len() {
        0 => f64::NAN,
        len if len % 2 == 1 => values[len / 2],
        len => (values[len / 2 - 1] + values[len / 2]) / 2.0,
    }
}

fn km_interval_atom(
    metric_key: &str,
    time: f64,
    lower: f64,
    upper: f64,
    group: &KmGroup,
    contract: Option<&ExecutionResultContract>,
    mut components: Vec<ResultAtomComponent>,
) -> ResultAtom {
    components.push(ResultAtomComponent {
        key: "lower".to_string(),
        value: AtomValue::Number(lower),
        label: Some("Lower".to_string()),
    });
    components.push(ResultAtomComponent {
        key: "upper".to_string(),
        value: AtomValue::Number(upper),
        label: Some("Upper".to_string()),
    });

    let mut atom = km_atom(metric_key, time, f64::NAN, group, contract, components);
    atom.value = AtomValue::Missing;
    atom
}

fn km_atom(
    metric_key: &str,
    time: f64,
    value: f64,
    group: &KmGroup,
    contract: Option<&ExecutionResultContract>,
    components: Vec<ResultAtomComponent>,
) -> ResultAtom {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "km_curve".to_string());
    let mut dimensions = group.dimensions.clone();
    dimensions.push(ResultAtomDimension {
        key: "time".to_string(),
        value: time.to_string(),
    });
    let group_key = group
        .dimensions
        .iter()
        .map(|dimension| dimension.value.as_str())
        .collect::<Vec<_>>()
        .join("-");
    ResultAtom {
        atom_id: format!("{semantic_unit_id}:{group_key}:{metric_key}:{time}"),
        semantic_unit_id,
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Descriptive,
        value: AtomValue::Number(value),
        components,
        unit: None,
        dimensions,
        provenance_refs: Vec::new(),
    }
}

fn group_level_atom(
    metric_key: &str,
    value: f64,
    group: &KmGroup,
    contract: Option<&ExecutionResultContract>,
    components: Vec<ResultAtomComponent>,
    result_family: ResultFamilyKind,
) -> ResultAtom {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "km_curve".to_string());
    let group_key = group
        .dimensions
        .iter()
        .map(|dimension| dimension.value.as_str())
        .collect::<Vec<_>>()
        .join("-");
    ResultAtom {
        atom_id: format!("{semantic_unit_id}:{group_key}:{metric_key}"),
        semantic_unit_id,
        metric_key: metric_key.to_string(),
        result_family,
        value: AtomValue::Number(value),
        components,
        unit: None,
        dimensions: group.dimensions.clone(),
        provenance_refs: Vec::new(),
    }
}

fn group_level_text_atom(
    metric_key: &str,
    value: &str,
    group: &KmGroup,
    contract: Option<&ExecutionResultContract>,
    components: Vec<ResultAtomComponent>,
    result_family: ResultFamilyKind,
) -> ResultAtom {
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "km_curve".to_string());
    let group_key = group
        .dimensions
        .iter()
        .map(|dimension| dimension.value.as_str())
        .collect::<Vec<_>>()
        .join("-");
    ResultAtom {
        atom_id: format!("{semantic_unit_id}:{group_key}:{metric_key}"),
        semantic_unit_id,
        metric_key: metric_key.to_string(),
        result_family,
        value: AtomValue::Text(value.to_string()),
        components,
        unit: None,
        dimensions: group.dimensions.clone(),
        provenance_refs: Vec::new(),
    }
}

fn group_level_interval_atom(
    metric_key: &str,
    lower: Option<f64>,
    upper: Option<f64>,
    group: &KmGroup,
    contract: Option<&ExecutionResultContract>,
    mut components: Vec<ResultAtomComponent>,
    result_family: ResultFamilyKind,
) -> ResultAtom {
    components.push(optional_bound_component("lower", lower));
    components.push(optional_bound_component("upper", upper));

    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "km_curve".to_string());
    let group_key = group
        .dimensions
        .iter()
        .map(|dimension| dimension.value.as_str())
        .collect::<Vec<_>>()
        .join("-");
    ResultAtom {
        atom_id: format!("{semantic_unit_id}:{group_key}:{metric_key}"),
        semantic_unit_id,
        metric_key: metric_key.to_string(),
        result_family,
        value: AtomValue::Missing,
        components,
        unit: None,
        dimensions: group.dimensions.clone(),
        provenance_refs: Vec::new(),
    }
}

fn optional_bound_component(key: &str, value: Option<f64>) -> ResultAtomComponent {
    ResultAtomComponent {
        key: key.to_string(),
        value: match value {
            Some(value) => AtomValue::Number(value),
            None => AtomValue::Text("NE".to_string()),
        },
        label: Some(match key {
            "lower" => "Lower".to_string(),
            "upper" => "Upper".to_string(),
            _ => key.to_string(),
        }),
    }
}

fn component(key: &str, value: f64) -> ResultAtomComponent {
    ResultAtomComponent {
        key: key.to_string(),
        value: AtomValue::Number(value),
        label: None,
    }
}

fn text_component(key: &str, value: &str) -> ResultAtomComponent {
    ResultAtomComponent {
        key: key.to_string(),
        value: AtomValue::Text(value.to_string()),
        label: None,
    }
}

fn interval_components(lower: f64, upper: f64) -> Vec<ResultAtomComponent> {
    vec![component("lower", lower), component("upper", upper)]
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let dimension_key = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join(":");
    format!("{semantic_unit_id}:{dimension_key}:{metric_key}")
}

fn invalid_request_bundle(method_key: &str, error: serde_json::Error) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: Vec::new(),
        diagnostics: vec![Diagnostic::error(
            "stats.survival.invalid_request",
            format!("无法解析生存分析请求 JSON: {error}"),
        )],
    }
}

fn z_critical(ci_level: f64) -> f64 {
    if (ci_level - 0.95).abs() < 1e-9 {
        1.959963984540054
    } else if (ci_level - 0.90).abs() < 1e-9 {
        1.6448536269514722
    } else if (ci_level - 0.99).abs() < 1e-9 {
        2.5758293035489004
    } else {
        1.959963984540054
    }
}

fn chi_square_survival_approx(statistic: f64, df: usize) -> f64 {
    if !statistic.is_finite() {
        return f64::NAN;
    }
    if statistic <= 0.0 {
        return 1.0;
    }
    match df {
        0 => f64::NAN,
        1 => 2.0 * (1.0 - normal_cdf(statistic.sqrt())),
        2 => (-0.5 * statistic).exp(),
        _ => {
            let df = df as f64;
            let z = ((statistic / df).powf(1.0 / 3.0) - (1.0 - 2.0 / (9.0 * df)))
                / (2.0 / (9.0 * df)).sqrt();
            1.0 - normal_cdf(z)
        }
    }
    .clamp(0.0, 1.0)
}

fn normal_cdf(value: f64) -> f64 {
    0.5 * (1.0 + erf_approx(value / std::f64::consts::SQRT_2))
}

fn erf_approx(value: f64) -> f64 {
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let x = value.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

fn default_ci_level() -> f64 {
    0.95
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executes_km_steps_and_censor_marks() {
        let bundle = execute_km(KmRequest {
            observations: vec![
                obs(2.0, true, "Drug A"),
                obs(3.0, false, "Drug A"),
                obs(4.0, true, "Drug A"),
            ],
            risk_table_times: Vec::new(),
            result_contract: None,
        });

        let survival = bundle
            .atoms
            .iter()
            .filter(|atom| atom.metric_key == "survival")
            .map(|atom| match atom.value {
                AtomValue::Number(value) => value,
                _ => f64::NAN,
            })
            .collect::<Vec<_>>();
        assert_eq!(survival.len(), 4);
        assert!((survival[0] - 1.0).abs() < 1e-12);
        assert!((survival[1] - 2.0 / 3.0).abs() < 1e-12);
        assert!((survival[2] - 2.0 / 3.0).abs() < 1e-12);
        assert!((survival[3] - 0.0).abs() < 1e-12);
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "censor"));
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "median_survival" && atom.value == AtomValue::Number(4.0)
        }));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| { atom.metric_key == "n" && atom.value == AtomValue::Number(3.0) }));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| { atom.metric_key == "event_n" && atom.value == AtomValue::Number(2.0) }));
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "followup_total" && atom.value == AtomValue::Number(9.0)
        }));
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "followup_median" && atom.value == AtomValue::Number(3.0)
        }));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "median_survival_ci95"
                && component_value(atom, "lower").is_some()));
        let ci_atoms = bundle
            .atoms
            .iter()
            .filter(|atom| atom.metric_key == "survival_ci95")
            .collect::<Vec<_>>();
        assert_eq!(ci_atoms.len(), 4);
        let week2_ci = ci_atoms
            .iter()
            .find(|atom| {
                atom.dimensions
                    .iter()
                    .any(|dimension| dimension.key == "time" && dimension.value == "2")
            })
            .expect("week 2 ci");
        let lower = component_value(week2_ci, "lower");
        let upper = component_value(week2_ci, "upper");
        assert!(lower.is_some_and(|value| value >= 0.0 && value <= 2.0 / 3.0));
        assert!(upper.is_some_and(|value| value >= 2.0 / 3.0 && value <= 1.0));
    }

    #[test]
    fn extends_curve_to_last_censor_time() {
        let bundle = execute_km(KmRequest {
            observations: vec![
                obs(2.0, true, "Drug A"),
                obs(4.0, false, "Drug A"),
                obs(6.0, false, "Drug A"),
            ],
            risk_table_times: vec![0.0, 4.0, 6.0],
            result_contract: None,
        });

        let survival_times = bundle
            .atoms
            .iter()
            .filter(|atom| atom.metric_key == "survival")
            .filter_map(|atom| {
                atom.dimensions
                    .iter()
                    .find(|dimension| dimension.key == "time")?
                    .value
                    .parse::<f64>()
                    .ok()
            })
            .collect::<Vec<_>>();

        assert_eq!(survival_times, vec![0.0, 2.0, 4.0, 6.0]);
        let risk_table = bundle
            .atoms
            .iter()
            .filter(|atom| atom.metric_key == "risk_table_n")
            .count();
        assert_eq!(risk_table, 3);
    }

    #[test]
    fn logrank_outputs_overall_p_value() {
        let bundle = execute_logrank(LogRankRequest {
            observations: vec![
                obs(2.0, true, "Placebo"),
                obs(3.0, true, "Placebo"),
                obs(4.0, false, "Placebo"),
                obs(5.0, true, "Drug"),
                obs(6.0, false, "Drug"),
                obs(7.0, false, "Drug"),
            ],
            strata_keys: Vec::new(),
            weight: LogRankWeight::default(),
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "p_value"
            && matches!(atom.value, AtomValue::Number(value) if (0.0..=1.0).contains(&value))));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "method"
            && atom.value == AtomValue::Text("log-rank".to_string())));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "statistic"
            && matches!(atom.value, AtomValue::Text(ref value) if value.starts_with("chi-square="))));
    }

    #[test]
    fn logrank_accepts_legacy_request_without_weight_or_strata_keys() {
        let request_json = serde_json::json!({
            "observations": [
                {"time": 2.0, "event": true, "dimensions": [{"key": "TRT01A", "value": "Placebo"}]},
                {"time": 3.0, "event": true, "dimensions": [{"key": "TRT01A", "value": "Placebo"}]},
                {"time": 5.0, "event": true, "dimensions": [{"key": "TRT01A", "value": "Drug"}]},
                {"time": 6.0, "event": false, "dimensions": [{"key": "TRT01A", "value": "Drug"}]}
            ],
            "result_contract": null
        })
        .to_string();

        let bundle = execute_method(LOGRANK_KEY, &request_json);

        assert_no_error_diagnostics(&bundle);
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "method" && atom.value == AtomValue::Text("log-rank".to_string())
        }));
    }

    #[test]
    fn logrank_fleming_harrington_zero_weight_matches_plain_logrank() {
        let observations = vec![
            obs(2.0, true, "Placebo"),
            obs(3.0, true, "Placebo"),
            obs(4.0, false, "Placebo"),
            obs(5.0, true, "Drug"),
            obs(6.0, false, "Drug"),
            obs(7.0, false, "Drug"),
        ];
        let plain = logrank_result(&LogRankRequest {
            observations: observations.clone(),
            strata_keys: Vec::new(),
            weight: LogRankWeight::default(),
            result_contract: None,
        })
        .expect("plain logrank");
        let fh_zero = logrank_result(&LogRankRequest {
            observations,
            strata_keys: Vec::new(),
            weight: LogRankWeight {
                rho: 0.0,
                gamma: 0.0,
            },
            result_contract: None,
        })
        .expect("FH(0,0) logrank");

        assert!((plain.statistic - fh_zero.statistic).abs() < 1e-12);
        assert_eq!(plain.df, fh_zero.df);
        assert!((plain.p_value - fh_zero.p_value).abs() < 1e-12);
    }

    #[test]
    fn logrank_outputs_stratified_weighted_result() {
        let bundle = execute_logrank(LogRankRequest {
            observations: vec![
                obs_dims(1.0, true, "Placebo", "A"),
                obs_dims(4.0, false, "Placebo", "A"),
                obs_dims(2.0, false, "Drug", "A"),
                obs_dims(5.0, true, "Drug", "A"),
                obs_dims(2.0, true, "Placebo", "B"),
                obs_dims(5.0, false, "Placebo", "B"),
                obs_dims(1.0, false, "Drug", "B"),
                obs_dims(6.0, true, "Drug", "B"),
            ],
            strata_keys: vec!["SITEID".to_string()],
            weight: LogRankWeight {
                rho: 1.0,
                gamma: 0.0,
            },
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "p_value"
            && matches!(atom.value, AtomValue::Number(value) if (0.0..=1.0).contains(&value))));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "df" && atom.value == AtomValue::Number(1.0)));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "method"
            && matches!(atom.value, AtomValue::Text(ref value) if value.contains("stratified FH(1,0) weighted log-rank") && value.contains("early emphasis"))
            && component_value(atom, "rho") == Some(1.0)
            && component_value(atom, "gamma") == Some(0.0)
            && component_value(atom, "strata_count") == Some(2.0)
            && component_value(atom, "effective_strata_count") == Some(2.0)
            && component_value(atom, "skipped_strata_count") == Some(0.0)));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.logrank_strata_summary"
                && diagnostic.message.contains("strata=2")
                && diagnostic.message.contains("effective_strata=2")
                && diagnostic.message.contains("skipped_strata=0")
        }));
    }

    #[test]
    fn logrank_warns_when_strata_are_confounded_with_groups() {
        let bundle = execute_logrank(LogRankRequest {
            observations: vec![
                obs_dims(1.0, true, "Placebo", "A"),
                obs_dims(2.0, false, "Placebo", "A"),
                obs_dims(3.0, true, "Drug", "B"),
                obs_dims(4.0, false, "Drug", "B"),
            ],
            strata_keys: vec!["SITEID".to_string()],
            weight: LogRankWeight::default(),
            result_contract: None,
        });

        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.logrank_strata_group_confounding"
                && diagnostic.severity == report_shared::DiagnosticSeverity::Warning
        }));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.logrank_strata_summary"
                && diagnostic.message.contains("effective_strata=0")
                && diagnostic.message.contains("skipped_strata=2")
        }));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.logrank_failed"
                && diagnostic.message.contains("singular")
        }));
    }

    #[test]
    fn logrank_outputs_late_fleming_harrington_result() {
        let bundle = execute_logrank(LogRankRequest {
            observations: vec![
                obs(1.0, true, "Placebo"),
                obs(3.0, true, "Placebo"),
                obs(6.0, false, "Placebo"),
                obs(1.0, false, "Drug"),
                obs(4.0, true, "Drug"),
                obs(5.0, true, "Drug"),
            ],
            strata_keys: Vec::new(),
            weight: LogRankWeight {
                rho: 0.0,
                gamma: 1.0,
            },
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "method"
            && matches!(atom.value, AtomValue::Text(ref value) if value.contains("FH(0,1) weighted log-rank") && value.contains("late emphasis"))
            && component_value(atom, "rho") == Some(0.0)
            && component_value(atom, "gamma") == Some(1.0)));
    }

    #[test]
    fn cox_ph_outputs_hazard_ratio_atoms() {
        let bundle = execute_cox_ph(CoxPhFitRequest {
            time: "AVAL".to_string(),
            event: "CNSR".to_string(),
            predictors: vec!["TRT01A=Drug".to_string()],
            observations: vec![
                cox_obs(2.0, true, 0.0),
                cox_obs(3.0, false, 0.0),
                cox_obs(4.0, true, 0.0),
                cox_obs(5.0, false, 0.0),
                cox_obs(6.0, true, 0.0),
                cox_obs(2.5, false, 1.0),
                cox_obs(3.5, true, 1.0),
                cox_obs(4.5, false, 1.0),
                cox_obs(5.5, true, 1.0),
                cox_obs(6.5, false, 1.0),
            ],
            ties: CoxTiesMethod::Efron,
            strata_keys: Vec::new(),
            cluster_key: None,
            ci_level: 0.95,
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "hazard_ratio"
            && atom.dimensions[0].value == "TRT01A=Drug"
            && matches!(atom.value, AtomValue::Number(value) if value.is_finite() && value > 0.0)));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "hazard_ratio_ci95" && atom.components.len() == 2));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "ph_test"
            && matches!(atom.value, AtomValue::Text(ref value) if value.contains("PH assumption"))));
        assert!(bundle.atoms.iter().any(
            |atom| atom.metric_key == "ph_p_value" && atom.dimensions[0].value == "TRT01A=Drug"
        ));
        assert!(bundle.atoms.iter().any(
            |atom| atom.metric_key == "ph_status" && atom.dimensions[0].value == "TRT01A=Drug"
        ));
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "value"
                && atom.result_family == ResultFamilyKind::ListingValue
                && atom.dimensions.iter().any(|dimension| {
                    dimension.key == "diagnostic" && dimension.value == "schoenfeld_residual"
                })
        }));
    }

    #[test]
    fn cox_ph_reports_complete_case_preflight_on_failure() {
        let bundle = execute_cox_ph(CoxPhFitRequest {
            time: "AVAL".to_string(),
            event: "CNSR".to_string(),
            predictors: vec!["TRT01A=Drug".to_string(), "AGE".to_string()],
            observations: vec![
                CoxObservation {
                    time: Some(1.0),
                    event: Some(true),
                    predictors: vec![Some(0.0), Some(60.0)],
                    strata: Vec::new(),
                    cluster: None,
                },
                CoxObservation {
                    time: None,
                    event: Some(true),
                    predictors: vec![Some(1.0), Some(61.0)],
                    strata: Vec::new(),
                    cluster: None,
                },
                CoxObservation {
                    time: Some(2.0),
                    event: None,
                    predictors: vec![Some(1.0), Some(62.0)],
                    strata: Vec::new(),
                    cluster: None,
                },
                CoxObservation {
                    time: Some(3.0),
                    event: Some(false),
                    predictors: vec![Some(1.0), None],
                    strata: Vec::new(),
                    cluster: None,
                },
            ],
            ties: CoxTiesMethod::Efron,
            strata_keys: Vec::new(),
            cluster_key: None,
            ci_level: 0.95,
            result_contract: None,
        });

        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.cox_complete_case"
                && diagnostic.message.contains("complete observations=1")
                && diagnostic.message.contains("missing/non-finite time=1")
                && diagnostic.message.contains("missing event=1")
                && diagnostic
                    .message
                    .contains("missing/non-finite predictor=1")
        }));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.cox_complete_case_insufficient_complete_cases"
                && diagnostic.severity == report_shared::DiagnosticSeverity::Warning
        }));
    }

    #[test]
    fn cox_ph_supports_ties_strata_cluster_and_interaction_atoms() {
        let observations = vec![
            cox_obs_ext(1.0, true, &[0.0, 0.0, 0.0], "Low", "S1"),
            cox_obs_ext(1.0, true, &[1.0, 0.0, 0.0], "Low", "S1"),
            cox_obs_ext(2.0, false, &[0.0, 1.0, 0.0], "Low", "S2"),
            cox_obs_ext(3.0, true, &[1.0, 1.0, 1.0], "Low", "S2"),
            cox_obs_ext(4.0, false, &[0.0, 0.0, 0.0], "Low", "S3"),
            cox_obs_ext(5.0, true, &[1.0, 0.0, 0.0], "Low", "S3"),
            cox_obs_ext(6.0, false, &[0.0, 1.0, 0.0], "Low", "S4"),
            cox_obs_ext(7.0, true, &[1.0, 1.0, 1.0], "Low", "S4"),
            cox_obs_ext(2.0, true, &[0.0, 0.0, 0.0], "High", "S5"),
            cox_obs_ext(2.0, false, &[1.0, 0.0, 0.0], "High", "S5"),
            cox_obs_ext(4.0, true, &[0.0, 1.0, 0.0], "High", "S6"),
            cox_obs_ext(5.0, false, &[1.0, 1.0, 1.0], "High", "S6"),
            cox_obs_ext(6.0, true, &[0.0, 0.0, 0.0], "High", "S7"),
            cox_obs_ext(7.0, false, &[1.0, 0.0, 0.0], "High", "S7"),
            cox_obs_ext(8.0, true, &[0.0, 1.0, 0.0], "High", "S8"),
            cox_obs_ext(9.0, false, &[1.0, 1.0, 1.0], "High", "S8"),
        ];
        let contract = ExecutionResultContract {
            semantic_unit_id: "cox_with_options".to_string(),
            metrics: vec![
                "hazard_ratio".to_string(),
                "p_value".to_string(),
                "p_interaction".to_string(),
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
        };

        let efron = execute_cox_ph(CoxPhFitRequest {
            time: "AVAL".to_string(),
            event: "CNSR".to_string(),
            predictors: vec![
                "TRT01A=Drug".to_string(),
                "REGION=US".to_string(),
                "TRT01A=Drug:REGION=US".to_string(),
            ],
            observations: observations.clone(),
            ties: CoxTiesMethod::Efron,
            strata_keys: vec!["BSEV".to_string()],
            cluster_key: Some("SITEID".to_string()),
            ci_level: 0.95,
            result_contract: Some(contract.clone()),
        });
        let breslow = execute_cox_ph(CoxPhFitRequest {
            time: "AVAL".to_string(),
            event: "CNSR".to_string(),
            predictors: vec![
                "TRT01A=Drug".to_string(),
                "REGION=US".to_string(),
                "TRT01A=Drug:REGION=US".to_string(),
            ],
            observations,
            ties: CoxTiesMethod::Breslow,
            strata_keys: vec!["BSEV".to_string()],
            cluster_key: Some("SITEID".to_string()),
            ci_level: 0.95,
            result_contract: Some(contract),
        });

        assert_no_error_diagnostics(&efron);
        assert_no_error_diagnostics(&breslow);
        assert!(efron.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.cox_fit_options"
                && diagnostic.message.contains("Efron ties")
                && diagnostic.message.contains("cluster SITEID")
        }));
        assert!(breslow.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.cox_fit_options"
                && diagnostic.message.contains("Breslow ties")
        }));
        assert!(efron.atoms.iter().any(|atom| {
            atom.metric_key == "p_interaction"
                && atom.dimensions[0].key == "interaction"
                && atom.dimensions[0].value == "TRT01A:REGION"
                && component_value(atom, "df_num") == Some(1.0)
                && matches!(atom.value, AtomValue::Number(value) if (0.0..=1.0).contains(&value))
        }));
    }

    #[test]
    fn cox_ph_groups_multi_level_interaction_terms() {
        let predictors = vec![
            "TRT01A=Drug".to_string(),
            "REGION=EU".to_string(),
            "REGION=US".to_string(),
            "TRT01A=Drug:REGION=EU".to_string(),
            "TRT01A=Drug:REGION=US".to_string(),
        ];
        let beta = vec![0.2, 0.1, -0.1, 0.4, -0.3];
        let covariance = vec![
            vec![1.0, 0.0, 0.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0, 0.0, 0.0],
            vec![0.0, 0.0, 1.0, 0.0, 0.0],
            vec![0.0, 0.0, 0.0, 0.25, 0.0],
            vec![0.0, 0.0, 0.0, 0.0, 0.25],
        ];

        let tests = cox_interaction_tests(&predictors, &beta, &covariance);

        assert_eq!(tests.len(), 1);
        assert_eq!(tests[0].interaction, "TRT01A:REGION");
        assert_eq!(tests[0].df, 2);
        assert!(tests[0].statistic > 0.0);
        assert!((0.0..=1.0).contains(&tests[0].p_value));
    }

    fn obs(time: f64, event: bool, group: &str) -> KmObservation {
        KmObservation {
            time: Some(time),
            event: Some(event),
            dimensions: vec![ResultAtomDimension {
                key: "TRT01A".to_string(),
                value: group.to_string(),
            }],
        }
    }

    fn obs_dims(time: f64, event: bool, group: &str, site: &str) -> KmObservation {
        KmObservation {
            time: Some(time),
            event: Some(event),
            dimensions: vec![
                ResultAtomDimension {
                    key: "TRT01A".to_string(),
                    value: group.to_string(),
                },
                ResultAtomDimension {
                    key: "SITEID".to_string(),
                    value: site.to_string(),
                },
            ],
        }
    }

    fn cox_obs(time: f64, event: bool, predictor: f64) -> CoxObservation {
        CoxObservation {
            time: Some(time),
            event: Some(event),
            predictors: vec![Some(predictor)],
            strata: Vec::new(),
            cluster: None,
        }
    }

    #[test]
    fn rmst_contrast_outputs_group_estimates_and_difference() {
        let bundle = execute_rmst_contrast(RmstContrastRequest {
            observations: vec![
                obs(1.0, true, "Placebo"),
                obs(2.0, true, "Placebo"),
                obs(4.0, false, "Placebo"),
                obs(2.0, false, "Drug"),
                obs(3.0, true, "Drug"),
                obs(5.0, false, "Drug"),
            ],
            tau: Some(4.0),
            time_unit: Some("Month".to_string()),
            reference: Some("Placebo".to_string()),
            ci_level: 0.95,
            compare: RmstCompareStrategy::AllVsControl,
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "rmst" && atom.dimensions[0].value == "Drug"));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "rmst_difference"
                && atom.dimensions.iter().any(|dimension| {
                    dimension.key == "comparison" && dimension.value == "Drug vs Placebo"
                })));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "p_value"
            && matches!(atom.value, AtomValue::Number(value) if (0.0..=1.0).contains(&value))));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.rmst_tau_note"
                && diagnostic.message.contains("tau=4 Month")
                && diagnostic
                    .message
                    .contains("RMST difference = comparator - reference")
        }));
    }

    #[test]
    fn rmst_contrast_warns_when_tau_exceeds_group_followup() {
        let bundle = execute_rmst_contrast(RmstContrastRequest {
            observations: vec![
                obs(1.0, true, "Placebo"),
                obs(2.0, false, "Placebo"),
                obs(1.0, true, "Drug"),
                obs(5.0, false, "Drug"),
            ],
            tau: Some(4.0),
            time_unit: Some("Month".to_string()),
            reference: Some("Placebo".to_string()),
            ci_level: 0.95,
            compare: RmstCompareStrategy::AllVsControl,
            result_contract: None,
        });

        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.rmst_tau_exceeds_followup"
                && diagnostic.severity == report_shared::DiagnosticSeverity::Warning
        }));
    }

    #[test]
    fn rmst_regression_outputs_pseudo_value_coefficients() {
        let bundle = execute_rmst_regression(RmstRegressionFitRequest {
            time: "AVAL".to_string(),
            event: "CNSR".to_string(),
            predictors: vec!["TRT01A=Drug".to_string(), "AGE".to_string()],
            observations: vec![
                cox_obs2(1.0, true, &[0.0, 60.0]),
                cox_obs2(2.0, true, &[1.0, 62.0]),
                cox_obs2(3.0, false, &[0.0, 64.0]),
                cox_obs2(4.0, true, &[1.0, 66.0]),
                cox_obs2(5.0, false, &[0.0, 68.0]),
                cox_obs2(6.0, true, &[1.0, 70.0]),
                cox_obs2(7.0, false, &[0.0, 72.0]),
                cox_obs2(8.0, false, &[1.0, 74.0]),
            ],
            tau: Some(6.0),
            time_unit: Some("Month".to_string()),
            ci_level: 0.95,
            result_contract: None,
        });

        assert_no_error_diagnostics(&bundle);
        assert!(
            bundle
                .atoms
                .iter()
                .any(|atom| atom.metric_key == "estimate"
                    && atom.dimensions[0].value == "TRT01A=Drug")
        );
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "wald_p_value"));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "stats.survival.rmst_regression_tau_note"
                && diagnostic.message.contains("tau=6 Month")
        }));
    }

    fn cox_obs2(time: f64, event: bool, predictors: &[f64]) -> CoxObservation {
        CoxObservation {
            time: Some(time),
            event: Some(event),
            predictors: predictors.iter().copied().map(Some).collect(),
            strata: Vec::new(),
            cluster: None,
        }
    }

    fn cox_obs_ext(
        time: f64,
        event: bool,
        predictors: &[f64],
        region: &str,
        site: &str,
    ) -> CoxObservation {
        CoxObservation {
            time: Some(time),
            event: Some(event),
            predictors: predictors.iter().copied().map(Some).collect(),
            strata: vec![ResultAtomDimension {
                key: "BSEV".to_string(),
                value: region.to_string(),
            }],
            cluster: Some(site.to_string()),
        }
    }

    fn component_value(atom: &ResultAtom, key: &str) -> Option<f64> {
        atom.components
            .iter()
            .find(|component| component.key == key)
            .and_then(|component| match component.value {
                AtomValue::Number(value) => Some(value),
                _ => None,
            })
    }

    fn assert_no_error_diagnostics(bundle: &ResultAtomBundle) {
        assert!(
            bundle
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "{:?}",
            bundle.diagnostics
        );
    }
}
