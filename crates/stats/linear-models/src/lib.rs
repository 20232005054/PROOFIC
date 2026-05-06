use report_shared::{
    AtomValue, ComparisonContract, Diagnostic, DiagnosticSeverity, ExecutionLocation, LoadingHint,
    PluginFamily, PluginManifest, PluginRuntimeKind, ResultAtom, ResultAtomBundle,
    ResultAtomComponent, ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use stats_model_kernel::{
    design_matrix_audit, dot, invert, mat_vec_mul, quadratic_form, solve_ols_qr, LsMeanRequest,
    ModelKernelView, OlsQrSolution,
};
use thiserror::Error;

const LM_FIT_KEY: &str = "lm.fit";
const LOGISTIC_FIT_KEY: &str = "logistic.fit";
const SPLINE_FIT_KEY: &str = "spline.fit";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearModelFitRequest {
    pub response: String,
    pub predictors: Vec<String>,
    pub observations: Vec<LinearModelObservation>,
    #[serde(default = "default_intercept")]
    pub intercept: bool,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    #[serde(default)]
    pub marginal_standardizations: Vec<LogisticMarginalStandardizationRequest>,
    #[serde(default)]
    pub logistic_options: Option<LogisticFitOptions>,
    pub result_contract: Option<LinearModelResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticFitOptions {
    #[serde(default)]
    pub max_iterations: Option<usize>,
    #[serde(default)]
    pub convergence_tolerance: Option<f64>,
    #[serde(default)]
    pub ridge_penalty: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogisticMarginalStandardizationRequest {
    pub standardization_id: String,
    pub effect: String,
    pub reference_rows: Vec<Vec<f64>>,
    pub comparator_rows: Vec<Vec<f64>>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearModelObservation {
    pub response: Option<f64>,
    pub predictors: Vec<Option<f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplineFitRequest {
    pub x: String,
    pub y: String,
    pub observations: Vec<SplineObservation>,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    #[serde(default = "default_spline_df")]
    pub df: usize,
    #[serde(default = "default_grid_points")]
    pub grid_points: usize,
    pub result_contract: Option<LinearModelResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SplineObservation {
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub style: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearModelResultContract {
    pub semantic_unit_id: String,
    pub metrics: Vec<String>,
    #[serde(default)]
    pub comparison: Option<ComparisonContract>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
    #[serde(default)]
    pub lsmeans: Vec<LsMeanRequest>,
    #[serde(default)]
    pub binary_effect: Option<String>,
    #[serde(default)]
    pub binary_standardization: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct CoefficientResult {
    term: String,
    estimate: f64,
    se: f64,
    df: Option<f64>,
    t_value: f64,
    p_value: f64,
    ci_low: f64,
    ci_high: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct LinearModelFit {
    coefficients: Vec<CoefficientResult>,
    kernel: ModelEstimateKernelInput,
    audit_note: String,
    interaction_tests: Vec<InteractionTestResult>,
}

#[derive(Debug, Clone, PartialEq)]
struct LogisticModelFit {
    coefficients: Vec<CoefficientResult>,
    kernel: ModelEstimateKernelInput,
    interaction_tests: Vec<InteractionTestResult>,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
struct InteractionTestResult {
    interaction: String,
    p_value: f64,
    df_num: usize,
    df_den: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelEstimateKernelInput {
    pub beta: Vec<f64>,
    pub covariance: Vec<Vec<f64>>,
    pub df: Option<f64>,
    pub ci_level: f64,
}

#[derive(Debug, Error)]
enum LinearModelError {
    #[error("lm.fit currently requires at least one predictor")]
    NoPredictors,
    #[error("lm.fit requires more complete observations than parameters")]
    NotEnoughRows,
    #[error("lm.fit observation predictor length does not match predictors")]
    PredictorLengthMismatch,
    #[error("lm.fit design matrix is singular{0}")]
    SingularMatrix(String),
    #[error("lm.fit ci_level must be in (0, 1)")]
    InvalidCiLevel,
    #[error("logistic.fit response must be coded as 0/1")]
    NonBinaryResponse,
    #[error("logistic.fit did not converge")]
    DidNotConverge,
    #[error("spline.fit df must be between 3 and 8")]
    InvalidSplineDf,
    #[error("unsupported linear model method: {0}")]
    UnsupportedMethod(String),
}

pub fn manifests() -> Vec<PluginManifest> {
    vec![
        manifest(
            LM_FIT_KEY,
            vec![
                "estimate",
                "difference",
                "se",
                "t_value",
                "p_value",
                "p_interaction",
                "ci95",
            ],
        ),
        manifest(
            LOGISTIC_FIT_KEY,
            vec![
                "estimate",
                "beta",
                "se",
                "z_value",
                "p_value",
                "p_interaction",
                "odds_ratio",
                "odds_ratio_ci95",
                "adjusted_reference_rate",
                "adjusted_comparator_rate",
                "adjusted_risk_difference",
                "adjusted_risk_difference_ci95",
                "adjusted_risk_ratio",
                "adjusted_risk_ratio_ci95",
                "ci95",
            ],
        ),
        manifest(SPLINE_FIT_KEY, vec!["value", "ci95"]),
    ]
}

pub fn execute_method(method_key: &str, request_json: &str) -> ResultAtomBundle {
    if method_key == SPLINE_FIT_KEY {
        let request = match serde_json::from_str::<SplineFitRequest>(request_json) {
            Ok(request) => request,
            Err(error) => {
                return diagnostic_bundle(
                    method_key,
                    "stats.spline_fit.invalid_request",
                    &error.to_string(),
                )
            }
        };
        return match fit_spline_predictions(&request) {
            Ok(bundle) => bundle,
            Err(error) => error_bundle(method_key, error),
        };
    }

    let request = match serde_json::from_str::<LinearModelFitRequest>(request_json) {
        Ok(request) => request,
        Err(error) => {
            return diagnostic_bundle(
                method_key,
                "stats.linear_model.invalid_request",
                &error.to_string(),
            )
        }
    };

    match method_key {
        LM_FIT_KEY => match fit_linear_model(&request) {
            Ok(fit) => atoms_for_coefficients(
                method_key,
                &request,
                &fit.coefficients,
                Some(&fit.kernel),
                Some(&fit.audit_note),
                Some(&fit.interaction_tests),
            ),
            Err(error) => error_bundle(method_key, error),
        },
        LOGISTIC_FIT_KEY => match fit_logistic_model(&request) {
            Ok(fit) => {
                let mut bundle = atoms_for_coefficients(
                    method_key,
                    &request,
                    &fit.coefficients,
                    Some(&fit.kernel),
                    None,
                    Some(&fit.interaction_tests),
                );
                bundle.diagnostics.extend(fit.diagnostics);
                bundle
            }
            Err(error) => error_bundle(method_key, error),
        },
        _ => error_bundle(
            method_key,
            LinearModelError::UnsupportedMethod(method_key.to_string()),
        ),
    }
}

fn manifest(key: &str, output_fields: Vec<&str>) -> PluginManifest {
    PluginManifest {
        key: key.to_string(),
        family: PluginFamily::Regression,
        version: "0.1.0".to_string(),
        input_roles: vec!["response".to_string(), "predictors".to_string()],
        output_fields: output_fields.into_iter().map(ToString::to_string).collect(),
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some("stats-linear-models".to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    }
}

fn fit_linear_model(request: &LinearModelFitRequest) -> Result<LinearModelFit, LinearModelError> {
    if request.predictors.is_empty() {
        return Err(LinearModelError::NoPredictors);
    }
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err(LinearModelError::InvalidCiLevel);
    }

    let mut y = Vec::new();
    let mut x = Vec::new();
    for observation in &request.observations {
        if observation.predictors.len() != request.predictors.len() {
            return Err(LinearModelError::PredictorLengthMismatch);
        }
        let Some(response) = observation.response else {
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
        let mut row = if request.intercept {
            vec![1.0]
        } else {
            Vec::new()
        };
        row.extend(predictors);
        y.push(response);
        x.push(row);
    }

    let n = y.len();
    let p = request.predictors.len() + usize::from(request.intercept);
    if n <= p {
        return Err(LinearModelError::NotEnoughRows);
    }

    let terms = if request.intercept {
        std::iter::once("Intercept".to_string())
            .chain(request.predictors.iter().cloned())
            .collect::<Vec<_>>()
    } else {
        request.predictors.clone()
    };

    let Some(solution) = solve_ols_qr(&x, &y, p) else {
        return Err(LinearModelError::SingularMatrix(singular_matrix_note(
            request.observations.len(),
            n,
            p,
            &terms,
            &x,
        )));
    };
    let residuals = y
        .iter()
        .zip(x.iter())
        .map(|(value, row)| value - dot(row, &solution.beta))
        .collect::<Vec<_>>();
    let df = n - p;
    let rss = residuals.iter().map(|value| value * value).sum::<f64>();
    let mse = rss / df as f64;
    let t_dist = StudentsT::new(0.0, 1.0, df as f64)
        .map_err(|_| LinearModelError::SingularMatrix(String::new()))?;
    let t_crit = t_dist.inverse_cdf(1.0 - (1.0 - request.ci_level) / 2.0);

    let coefficients = terms
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, term)| {
            let se = (mse * solution.covariance_unscaled[index][index]).sqrt();
            let t_value = solution.beta[index] / se;
            let p_value = 2.0 * (1.0 - t_dist.cdf(t_value.abs()));
            CoefficientResult {
                term,
                estimate: solution.beta[index],
                se,
                df: Some(df as f64),
                t_value,
                p_value,
                ci_low: solution.beta[index] - t_crit * se,
                ci_high: solution.beta[index] + t_crit * se,
            }
        })
        .collect();

    Ok(LinearModelFit {
        coefficients,
        audit_note: model_audit_note(request.observations.len(), n, p, df, &terms, &solution),
        interaction_tests: ols_interaction_tests(&terms, &x, &y, rss, df),
        kernel: ModelEstimateKernelInput {
            beta: solution.beta,
            covariance: solution
                .covariance_unscaled
                .into_iter()
                .map(|row| row.into_iter().map(|value| value * mse).collect())
                .collect(),
            df: Some(df as f64),
            ci_level: request.ci_level,
        },
    })
}

fn model_audit_note(
    total_observations: usize,
    complete_observations: usize,
    parameter_count: usize,
    df_residual: usize,
    terms: &[String],
    solution: &OlsQrSolution,
) -> String {
    let dropped = total_observations.saturating_sub(complete_observations);
    let term_summary = terms
        .iter()
        .filter(|term| term.as_str() != "Intercept")
        .take(6)
        .cloned()
        .collect::<Vec<_>>();
    let suffix = if terms.len().saturating_sub(1) > term_summary.len() {
        format!(", +{}", terms.len().saturating_sub(1) - term_summary.len())
    } else {
        String::new()
    };
    let condition = solution
        .condition_estimate
        .map(|value| format!(", condition~{value:.3e}"))
        .unwrap_or_default();
    let scale = solution
        .scale_ratio
        .filter(|value| *value > 1.0e6)
        .map(|value| format!(", scale_ratio~{value:.3e}"))
        .unwrap_or_default();
    format!(
        "lm.fit used solver=qr, complete n={complete_observations}/{total_observations}, missing={dropped}, p={parameter_count}, df={df_residual}, rank={}{}{scale}; terms: {}{}.",
        solution.rank,
        condition,
        term_summary.join(", "),
        suffix
    )
}

fn model_terms(request: &LinearModelFitRequest) -> Vec<String> {
    if request.intercept {
        std::iter::once("Intercept".to_string())
            .chain(request.predictors.iter().cloned())
            .collect()
    } else {
        request.predictors.clone()
    }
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

fn ols_interaction_tests(
    terms: &[String],
    x: &[Vec<f64>],
    y: &[f64],
    full_rss: f64,
    full_df: usize,
) -> Vec<InteractionTestResult> {
    if full_df == 0 {
        return Vec::new();
    }
    interaction_term_groups(terms)
        .into_iter()
        .filter_map(|(interaction, indices)| {
            let q = indices.len();
            if q == 0 || terms.len() <= q || y.len() <= terms.len() - q {
                return None;
            }
            let keep = (0..terms.len())
                .filter(|index| !indices.contains(index))
                .collect::<Vec<_>>();
            let reduced_x = select_columns(x, &keep);
            let reduced = solve_ols_qr(&reduced_x, y, keep.len())?;
            let reduced_rss = y
                .iter()
                .zip(reduced_x.iter())
                .map(|(value, row)| {
                    let residual = value - dot(row, &reduced.beta);
                    residual * residual
                })
                .sum::<f64>();
            let numerator = ((reduced_rss - full_rss).max(0.0)) / q as f64;
            let denominator = full_rss / full_df as f64;
            if denominator <= 0.0 {
                return None;
            }
            let f_value = numerator / denominator;
            let p_value = FisherSnedecor::new(q as f64, full_df as f64)
                .ok()
                .map(|distribution| (1.0 - distribution.cdf(f_value)).clamp(0.0, 1.0))?;
            Some(InteractionTestResult {
                interaction,
                p_value,
                df_num: q,
                df_den: Some(full_df),
            })
        })
        .collect()
}

fn wald_interaction_tests(
    terms: &[String],
    beta: &[f64],
    covariance: &[Vec<f64>],
) -> Vec<InteractionTestResult> {
    interaction_term_groups(terms)
        .into_iter()
        .filter_map(|(interaction, indices)| {
            let q = indices.len();
            if q == 0 {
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
            let p_value = ChiSquared::new(q as f64)
                .ok()
                .map(|distribution| (1.0 - distribution.cdf(statistic)).clamp(0.0, 1.0))?;
            Some(InteractionTestResult {
                interaction,
                p_value,
                df_num: q,
                df_den: None,
            })
        })
        .collect()
}

fn select_columns(x: &[Vec<f64>], keep: &[usize]) -> Vec<Vec<f64>> {
    x.iter()
        .map(|row| keep.iter().map(|index| row[*index]).collect())
        .collect()
}

fn singular_matrix_note(
    total_observations: usize,
    complete_observations: usize,
    parameter_count: usize,
    terms: &[String],
    x: &[Vec<f64>],
) -> String {
    design_matrix_audit(
        total_observations,
        complete_observations,
        parameter_count,
        terms,
        x,
    )
    .compact_singular_note()
}

fn fit_logistic_model(
    request: &LinearModelFitRequest,
) -> Result<LogisticModelFit, LinearModelError> {
    if request.predictors.is_empty() {
        return Err(LinearModelError::NoPredictors);
    }
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err(LinearModelError::InvalidCiLevel);
    }

    let (y, x, p) = complete_case_matrix(request)?;
    if y.iter()
        .any(|value| (*value - 0.0).abs() > 1e-12 && (*value - 1.0).abs() > 1e-12)
    {
        return Err(LinearModelError::NonBinaryResponse);
    }
    if y.len() <= p {
        return Err(LinearModelError::NotEnoughRows);
    }

    let options = resolved_logistic_options(request);
    let terms = model_terms(request);
    let mut diagnostics = logistic_separation_diagnostics(&terms, &y, &x);
    if let Some(ridge_penalty) = options.ridge_penalty.filter(|value| *value > 0.0) {
        diagnostics.push(Diagnostic {
            severity: DiagnosticSeverity::Info,
            code: "stats.logistic.ridge_penalty".to_string(),
            message: format!(
                "logistic.fit used ridge penalty {ridge_penalty:.6}; intercept is not penalized."
            ),
            span: None,
        });
    }

    let mut beta = vec![0.0; p];
    let mut information = vec![vec![0.0; p]; p];
    for _ in 0..options.max_iterations {
        let mut gradient = vec![0.0; p];
        information = vec![vec![0.0; p]; p];

        for (row, response) in x.iter().zip(y.iter()) {
            let mu = logistic(dot(row, &beta));
            let weight = (mu * (1.0 - mu)).max(1e-9);
            let residual = response - mu;
            for i in 0..p {
                gradient[i] += row[i] * residual;
                for j in 0..p {
                    information[i][j] += row[i] * weight * row[j];
                }
            }
        }
        if let Some(ridge_penalty) = options.ridge_penalty.filter(|value| *value > 0.0) {
            for i in usize::from(request.intercept)..p {
                gradient[i] -= ridge_penalty * beta[i];
                information[i][i] += ridge_penalty;
            }
        }

        let Some(information_inv) = invert(information.clone()) else {
            return Err(LinearModelError::SingularMatrix(String::new()));
        };
        let step = mat_vec_mul(&information_inv, &gradient);
        let max_step = step.iter().map(|value| value.abs()).fold(0.0, f64::max);
        for (coefficient, delta) in beta.iter_mut().zip(step.iter()) {
            *coefficient += delta;
        }
        if max_step < options.convergence_tolerance {
            let Some(covariance) = invert(information) else {
                return Err(LinearModelError::SingularMatrix(String::new()));
            };
            return Ok(LogisticModelFit {
                coefficients: logistic_coefficients(request, &beta, &covariance)?,
                interaction_tests: wald_interaction_tests(&terms, &beta, &covariance),
                diagnostics,
                kernel: ModelEstimateKernelInput {
                    beta,
                    covariance,
                    df: None,
                    ci_level: request.ci_level,
                },
            });
        }
    }

    Err(LinearModelError::DidNotConverge)
}

struct ResolvedLogisticOptions {
    max_iterations: usize,
    convergence_tolerance: f64,
    ridge_penalty: Option<f64>,
}

fn resolved_logistic_options(request: &LinearModelFitRequest) -> ResolvedLogisticOptions {
    let options = request.logistic_options.as_ref();
    ResolvedLogisticOptions {
        max_iterations: options
            .and_then(|options| options.max_iterations)
            .unwrap_or(50)
            .clamp(1, 500),
        convergence_tolerance: options
            .and_then(|options| options.convergence_tolerance)
            .filter(|value| value.is_finite() && *value > 0.0)
            .unwrap_or(1.0e-8),
        ridge_penalty: options
            .and_then(|options| options.ridge_penalty)
            .filter(|value| value.is_finite() && *value > 0.0),
    }
}

fn logistic_separation_diagnostics(terms: &[String], y: &[f64], x: &[Vec<f64>]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for col in 0..terms.len() {
        if terms[col] == "Intercept" {
            continue;
        }
        let values = x.iter().map(|row| row[col]).collect::<Vec<_>>();
        if !values
            .iter()
            .all(|value| (*value - 0.0).abs() < 1.0e-12 || (*value - 1.0).abs() < 1.0e-12)
        {
            continue;
        }
        let present = values
            .iter()
            .zip(y.iter())
            .filter_map(|(value, response)| (*value > 0.5).then_some(*response))
            .collect::<Vec<_>>();
        let absent = values
            .iter()
            .zip(y.iter())
            .filter_map(|(value, response)| (*value <= 0.5).then_some(*response))
            .collect::<Vec<_>>();
        if present.is_empty() || absent.is_empty() {
            continue;
        }
        let present_successes = present.iter().filter(|value| **value > 0.5).count();
        let absent_successes = absent.iter().filter(|value| **value > 0.5).count();
        let present_all_one_side = present_successes == 0 || present_successes == present.len();
        let absent_has_other_side = absent_successes > 0 && absent_successes < absent.len();
        let absent_opposite = (present_successes == 0 && absent_successes == absent.len())
            || (present_successes == present.len() && absent_successes == 0);
        if present_all_one_side && (absent_has_other_side || absent_opposite) {
            diagnostics.push(Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "stats.logistic.separation_risk".to_string(),
                message: format!(
                    "logistic.fit separation risk: term `{}` has one outcome class when present (n={}, events={}); consider ridge/Firth or simplifying sparse interactions.",
                    terms[col],
                    present.len(),
                    present_successes
                ),
                span: None,
            });
        }
    }
    diagnostics
}

fn complete_case_matrix(
    request: &LinearModelFitRequest,
) -> Result<(Vec<f64>, Vec<Vec<f64>>, usize), LinearModelError> {
    let mut y = Vec::new();
    let mut x = Vec::new();
    for observation in &request.observations {
        if observation.predictors.len() != request.predictors.len() {
            return Err(LinearModelError::PredictorLengthMismatch);
        }
        let Some(response) = observation.response else {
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
        let mut row = if request.intercept {
            vec![1.0]
        } else {
            Vec::new()
        };
        row.extend(predictors);
        y.push(response);
        x.push(row);
    }

    let p = request.predictors.len() + usize::from(request.intercept);
    Ok((y, x, p))
}

fn logistic_coefficients(
    request: &LinearModelFitRequest,
    beta: &[f64],
    covariance: &[Vec<f64>],
) -> Result<Vec<CoefficientResult>, LinearModelError> {
    let normal =
        Normal::new(0.0, 1.0).map_err(|_| LinearModelError::SingularMatrix(String::new()))?;
    let z_crit = normal.inverse_cdf(1.0 - (1.0 - request.ci_level) / 2.0);
    let terms = model_terms(request);

    Ok(terms
        .into_iter()
        .enumerate()
        .map(|(index, term)| {
            let se = covariance[index][index].max(0.0).sqrt();
            let z_value = beta[index] / se;
            let p_value = 2.0 * (1.0 - normal.cdf(z_value.abs()));
            CoefficientResult {
                term,
                estimate: beta[index],
                se,
                df: None,
                t_value: z_value,
                p_value,
                ci_low: beta[index] - z_crit * se,
                ci_high: beta[index] + z_crit * se,
            }
        })
        .collect())
}

fn logistic(eta: f64) -> f64 {
    let eta = eta.clamp(-30.0, 30.0);
    1.0 / (1.0 + (-eta).exp())
}

fn atoms_for_coefficients(
    method_key: &str,
    request: &LinearModelFitRequest,
    coefficients: &[CoefficientResult],
    kernel: Option<&ModelEstimateKernelInput>,
    audit_note: Option<&str>,
    interaction_tests: Option<&[InteractionTestResult]>,
) -> ResultAtomBundle {
    let contract = request.result_contract.as_ref();
    let semantic_unit_id = contract
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or(&request.response);
    let metrics = contract
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| {
            vec![
                "estimate".to_string(),
                "se".to_string(),
                "t_value".to_string(),
                "p_value".to_string(),
            ]
        });
    let mut atoms = Vec::new();
    let mut diagnostics = Vec::new();
    let comparison = contract.and_then(|contract| contract.comparison.as_ref());
    let contrast_term = comparison
        .map(|comparison| format!("{}={}", comparison.group_variable, comparison.comparator));
    if let (Some(contract), Some(comparison), Some(contrast_term)) =
        (contract, comparison, contrast_term.as_deref())
    {
        atoms.extend(logistic_contrast_descriptive_atoms(
            semantic_unit_id,
            &metrics,
            request,
            comparison,
            contrast_term,
            &contract.dimensions,
        ));
    }

    for coefficient in coefficients {
        if let Some(contrast_term) = contrast_term.as_deref() {
            if coefficient.term != contrast_term {
                continue;
            }
        }
        for metric in &metrics {
            let dimensions = if comparison.is_some() {
                contract
                    .map(|contract| contract.dimensions.clone())
                    .unwrap_or_default()
            } else {
                vec![ResultAtomDimension {
                    key: "model_term".to_string(),
                    value: coefficient.term.clone(),
                }]
            };
            let (value, components) = match metric.as_str() {
                "estimate" => (AtomValue::Number(coefficient.estimate), Vec::new()),
                "difference" => (AtomValue::Number(coefficient.estimate), Vec::new()),
                "beta" => (AtomValue::Number(coefficient.estimate), Vec::new()),
                "se" => (AtomValue::Number(coefficient.se), Vec::new()),
                "t_value" => (AtomValue::Number(coefficient.t_value), Vec::new()),
                "z_value" => (AtomValue::Number(coefficient.t_value), Vec::new()),
                "odds_ratio" => (AtomValue::Number(coefficient.estimate.exp()), Vec::new()),
                "p_value" => (AtomValue::Number(coefficient.p_value), Vec::new()),
                metric if ci_level_from_metric_key(metric).is_some() => (
                    AtomValue::Missing,
                    interval_components_for_metric(
                        metric,
                        coefficient.estimate,
                        coefficient.se,
                        coefficient.df,
                    ),
                ),
                "odds_ratio_ci95" => (
                    AtomValue::Missing,
                    interval_components(coefficient.ci_low.exp(), coefficient.ci_high.exp()),
                ),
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
                dimensions,
                provenance_refs: Vec::new(),
            });
        }
    }

    if metrics.iter().any(|metric| metric == "p_interaction") {
        if let Some(interaction_tests) = interaction_tests {
            atoms.extend(atoms_for_interaction_tests(
                semantic_unit_id,
                contract,
                comparison.is_some(),
                interaction_tests,
            ));
        }
    }

    if method_key == LOGISTIC_FIT_KEY {
        if let Some(kernel) = kernel {
            atoms.extend(atoms_for_marginal_standardizations(
                semantic_unit_id,
                &metrics,
                request,
                kernel,
            ));
        }
    }

    if method_key == LM_FIT_KEY {
        if let (Some(contract), Some(kernel)) = (contract, kernel) {
            let kernel_view = ModelKernelView {
                beta: &kernel.beta,
                covariance: &kernel.covariance,
                ci_level: kernel.ci_level,
            };
            let (lsmean_atoms, lsmean_diagnostics) = stats_model_kernel::atoms_for_lsmeans(
                semantic_unit_id,
                &contract.metrics,
                kernel_view,
                &contract.lsmeans,
                |_| kernel.df,
            );
            atoms.extend(lsmean_atoms);
            diagnostics.extend(lsmean_diagnostics);
        }
        if let Some(audit_note) = audit_note.filter(|note| !note.is_empty()) {
            atoms.push(ResultAtom {
                atom_id: format!("{semantic_unit_id}:model_audit_note"),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: "model_audit_note".to_string(),
                result_family: ResultFamilyKind::ModelEstimate,
                value: AtomValue::Text(audit_note.to_string()),
                components: Vec::new(),
                unit: None,
                dimensions: Vec::new(),
                provenance_refs: Vec::new(),
            });
        }
    }
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms,
        diagnostics,
    }
}

#[derive(Debug, Clone, Copy)]
struct BinaryGroupCount {
    success: usize,
    total: usize,
}

fn logistic_contrast_descriptive_atoms(
    semantic_unit_id: &str,
    metrics: &[String],
    request: &LinearModelFitRequest,
    comparison: &ComparisonContract,
    contrast_term: &str,
    dimensions: &[ResultAtomDimension],
) -> Vec<ResultAtom> {
    let reference = logistic_group_count(request, &comparison.group_variable, None);
    let comparator = logistic_group_count(request, &comparison.group_variable, Some(contrast_term));
    let mut atoms = Vec::new();

    for metric in metrics {
        let value = match metric.as_str() {
            "reference_group" => Some(AtomValue::Text(comparison.reference.clone())),
            "comparator_group" => Some(AtomValue::Text(comparison.comparator.clone())),
            "reference_n" => reference.map(|count| AtomValue::Number(count.total as f64)),
            "comparator_n" => comparator.map(|count| AtomValue::Number(count.total as f64)),
            "reference_event_pct" => reference.map(format_binary_event_pct),
            "comparator_event_pct" => comparator.map(format_binary_event_pct),
            "reference_n_pct" => reference.map(format_binary_n_pct),
            "comparator_n_pct" => comparator.map(format_binary_n_pct),
            _ => None,
        };
        if let Some(value) = value {
            atoms.push(ResultAtom {
                atom_id: atom_id(semantic_unit_id, metric, dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: metric.clone(),
                result_family: ResultFamilyKind::Descriptive,
                value,
                components: Vec::new(),
                unit: None,
                dimensions: dimensions.to_vec(),
                provenance_refs: Vec::new(),
            });
        }
    }

    atoms
}

fn atoms_for_interaction_tests(
    semantic_unit_id: &str,
    contract: Option<&LinearModelResultContract>,
    uses_comparison_dimensions: bool,
    tests: &[InteractionTestResult],
) -> Vec<ResultAtom> {
    tests
        .iter()
        .map(|test| {
            let mut dimensions = if uses_comparison_dimensions {
                contract
                    .map(|contract| contract.dimensions.clone())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            if !uses_comparison_dimensions || tests.len() > 1 {
                dimensions.push(ResultAtomDimension {
                    key: "interaction".to_string(),
                    value: test.interaction.clone(),
                });
            }
            let components = interaction_test_components(test);
            ResultAtom {
                atom_id: atom_id(semantic_unit_id, "p_interaction", &dimensions),
                semantic_unit_id: semantic_unit_id.to_string(),
                metric_key: "p_interaction".to_string(),
                result_family: ResultFamilyKind::ModelEstimate,
                value: AtomValue::Number(test.p_value),
                components,
                unit: None,
                dimensions,
                provenance_refs: Vec::new(),
            }
        })
        .collect()
}

fn interaction_test_components(test: &InteractionTestResult) -> Vec<ResultAtomComponent> {
    let mut components = vec![
        ResultAtomComponent {
            key: "df_num".to_string(),
            value: AtomValue::Number(test.df_num as f64),
            label: None,
        },
        ResultAtomComponent {
            key: "test".to_string(),
            value: AtomValue::Text(if test.df_den.is_some() {
                "partial_f_full_vs_reduced".to_string()
            } else {
                "wald_chi_square".to_string()
            }),
            label: None,
        },
    ];
    if let Some(df_den) = test.df_den {
        components.push(ResultAtomComponent {
            key: "df_den".to_string(),
            value: AtomValue::Number(df_den as f64),
            label: None,
        });
    }
    components
}

fn logistic_group_count(
    request: &LinearModelFitRequest,
    group_variable: &str,
    comparator_term: Option<&str>,
) -> Option<BinaryGroupCount> {
    let group_term_indices = request
        .predictors
        .iter()
        .enumerate()
        .filter_map(|(index, predictor)| {
            predictor
                .starts_with(&format!("{group_variable}="))
                .then_some((index, predictor.as_str()))
        })
        .collect::<Vec<_>>();
    let comparator_index = comparator_term.and_then(|term| {
        request
            .predictors
            .iter()
            .position(|predictor| predictor == term)
    });

    let mut success = 0usize;
    let mut total = 0usize;
    for observation in &request.observations {
        if observation.predictors.iter().any(Option::is_none) {
            continue;
        }
        let in_group = match comparator_index {
            Some(index) => observation.predictors.get(index).and_then(|value| *value) == Some(1.0),
            None => group_term_indices.iter().all(|(index, _)| {
                observation.predictors.get(*index).and_then(|value| *value) == Some(0.0)
            }),
        };
        if !in_group {
            continue;
        }
        let Some(response) = observation.response else {
            continue;
        };
        total += 1;
        if response >= 0.5 {
            success += 1;
        }
    }

    (total > 0).then_some(BinaryGroupCount { success, total })
}

fn format_binary_n_pct(count: BinaryGroupCount) -> AtomValue {
    format_binary_event_pct(count)
}

fn format_binary_event_pct(count: BinaryGroupCount) -> AtomValue {
    let pct = 100.0 * count.success as f64 / count.total as f64;
    AtomValue::Text(format!("{} ({pct:.1}%)", count.success))
}

#[derive(Debug, Clone, Copy)]
struct MarginalStandardizationResult {
    reference_rate: f64,
    comparator_rate: f64,
    estimate: f64,
    ci_low: f64,
    ci_high: f64,
    p_value: f64,
}

fn atoms_for_marginal_standardizations(
    semantic_unit_id: &str,
    metrics: &[String],
    request: &LinearModelFitRequest,
    kernel: &ModelEstimateKernelInput,
) -> Vec<ResultAtom> {
    request
        .marginal_standardizations
        .iter()
        .filter_map(|standardization| {
            estimate_marginal_standardization(standardization, kernel)
                .map(|result| (standardization, result))
        })
        .flat_map(|(standardization, result)| {
            let dimensions = if standardization.dimensions.is_empty() {
                vec![ResultAtomDimension {
                    key: "standardization".to_string(),
                    value: standardization.standardization_id.clone(),
                }]
            } else {
                standardization.dimensions.clone()
            };
            metrics.iter().filter_map(move |metric| {
                let (value, components) = match metric.as_str() {
                    "adjusted_reference_rate" => {
                        (AtomValue::Number(result.reference_rate), Vec::new())
                    }
                    "adjusted_comparator_rate" => {
                        (AtomValue::Number(result.comparator_rate), Vec::new())
                    }
                    "adjusted_risk_difference" if standardization.effect == "risk_difference" => {
                        (AtomValue::Number(result.estimate), Vec::new())
                    }
                    "adjusted_risk_difference_ci95"
                        if standardization.effect == "risk_difference" =>
                    {
                        (
                            AtomValue::Missing,
                            interval_components(result.ci_low, result.ci_high),
                        )
                    }
                    "adjusted_risk_ratio" if standardization.effect == "risk_ratio" => {
                        (AtomValue::Number(result.estimate), Vec::new())
                    }
                    "adjusted_risk_ratio_ci95" if standardization.effect == "risk_ratio" => (
                        AtomValue::Missing,
                        interval_components(result.ci_low, result.ci_high),
                    ),
                    "p_value"
                        if matches!(
                            standardization.effect.as_str(),
                            "risk_difference" | "risk_ratio"
                        ) =>
                    {
                        (AtomValue::Number(result.p_value), Vec::new())
                    }
                    _ => return None,
                };
                Some(ResultAtom {
                    atom_id: atom_id(semantic_unit_id, metric, &dimensions),
                    semantic_unit_id: semantic_unit_id.to_string(),
                    metric_key: metric.clone(),
                    result_family: ResultFamilyKind::ModelEstimate,
                    value,
                    components,
                    unit: None,
                    dimensions: dimensions.clone(),
                    provenance_refs: Vec::new(),
                })
            })
        })
        .collect()
}

fn estimate_marginal_standardization(
    request: &LogisticMarginalStandardizationRequest,
    kernel: &ModelEstimateKernelInput,
) -> Option<MarginalStandardizationResult> {
    if request.reference_rows.is_empty()
        || request.comparator_rows.is_empty()
        || request
            .reference_rows
            .iter()
            .any(|row| row.len() != kernel.beta.len())
        || request
            .comparator_rows
            .iter()
            .any(|row| row.len() != kernel.beta.len())
    {
        return None;
    }
    let (reference_rate, reference_gradient) =
        marginal_rate_and_gradient(&request.reference_rows, kernel);
    let (comparator_rate, comparator_gradient) =
        marginal_rate_and_gradient(&request.comparator_rows, kernel);
    let z = normal_quantile_for_ci(kernel.ci_level)?;
    match request.effect.as_str() {
        "risk_difference" => {
            let gradient = comparator_gradient
                .iter()
                .zip(reference_gradient.iter())
                .map(|(comparator, reference)| comparator - reference)
                .collect::<Vec<_>>();
            let estimate = comparator_rate - reference_rate;
            let se = quadratic_form(&gradient, &kernel.covariance)
                .max(0.0)
                .sqrt();
            let p_value = normal_p_value(estimate, se)?;
            Some(MarginalStandardizationResult {
                reference_rate,
                comparator_rate,
                estimate,
                ci_low: estimate - z * se,
                ci_high: estimate + z * se,
                p_value,
            })
        }
        "risk_ratio" if reference_rate > 0.0 && comparator_rate > 0.0 => {
            let gradient = comparator_gradient
                .iter()
                .zip(reference_gradient.iter())
                .map(|(comparator, reference)| {
                    comparator / comparator_rate - reference / reference_rate
                })
                .collect::<Vec<_>>();
            let log_estimate = (comparator_rate / reference_rate).ln();
            let se = quadratic_form(&gradient, &kernel.covariance)
                .max(0.0)
                .sqrt();
            let p_value = normal_p_value(log_estimate, se)?;
            Some(MarginalStandardizationResult {
                reference_rate,
                comparator_rate,
                estimate: log_estimate.exp(),
                ci_low: (log_estimate - z * se).exp(),
                ci_high: (log_estimate + z * se).exp(),
                p_value,
            })
        }
        _ => None,
    }
}

fn marginal_rate_and_gradient(
    rows: &[Vec<f64>],
    kernel: &ModelEstimateKernelInput,
) -> (f64, Vec<f64>) {
    let mut rate = 0.0;
    let mut gradient = vec![0.0; kernel.beta.len()];
    for row in rows {
        let probability = logistic(dot(row, &kernel.beta));
        rate += probability;
        let weight = probability * (1.0 - probability);
        for (index, value) in row.iter().enumerate() {
            gradient[index] += weight * value;
        }
    }
    let n = rows.len() as f64;
    for value in &mut gradient {
        *value /= n;
    }
    (rate / n, gradient)
}

fn normal_quantile_for_ci(ci_level: f64) -> Option<f64> {
    Normal::new(0.0, 1.0)
        .ok()
        .map(|normal| normal.inverse_cdf(1.0 - (1.0 - ci_level) / 2.0))
}

fn normal_p_value(estimate: f64, se: f64) -> Option<f64> {
    if se <= 0.0 {
        return None;
    }
    Normal::new(0.0, 1.0)
        .ok()
        .map(|normal| (2.0 * (1.0 - normal.cdf((estimate / se).abs()))).clamp(0.0, 1.0))
}

fn fit_spline_predictions(
    request: &SplineFitRequest,
) -> Result<ResultAtomBundle, LinearModelError> {
    if !(request.ci_level > 0.0 && request.ci_level < 1.0) {
        return Err(LinearModelError::InvalidCiLevel);
    }
    if !(3..=8).contains(&request.df) {
        return Err(LinearModelError::InvalidSplineDf);
    }

    let mut grouped: std::collections::BTreeMap<String, Vec<&SplineObservation>> =
        std::collections::BTreeMap::new();
    for observation in &request.observations {
        if observation.x.is_some() && observation.y.is_some() {
            grouped
                .entry(observation.group.clone().unwrap_or_default())
                .or_default()
                .push(observation);
        }
    }

    let semantic_unit_id = request
        .result_contract
        .as_ref()
        .map(|contract| contract.semantic_unit_id.clone())
        .unwrap_or_else(|| "spline_fit".to_string());
    let mut atoms = Vec::new();
    for (group_index, (group, observations)) in grouped.into_iter().enumerate() {
        atoms.extend(spline_atoms_for_group(
            request,
            &semantic_unit_id,
            group_index,
            group.as_str(),
            &observations,
        )?);
    }

    Ok(ResultAtomBundle {
        plugin_key: SPLINE_FIT_KEY.to_string(),
        atoms,
        diagnostics: Vec::new(),
    })
}

fn spline_atoms_for_group(
    request: &SplineFitRequest,
    semantic_unit_id: &str,
    group_index: usize,
    group: &str,
    observations: &[&SplineObservation],
) -> Result<Vec<ResultAtom>, LinearModelError> {
    if observations.len() <= request.df {
        return Ok(Vec::new());
    }
    let mut xy = observations
        .iter()
        .filter_map(|observation| Some((observation.x?, observation.y?)))
        .collect::<Vec<_>>();
    xy.sort_by(|left, right| {
        left.0
            .partial_cmp(&right.0)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let knots = natural_spline_knots(&xy, request.df);
    if knots.len() < 3 {
        return Ok(Vec::new());
    }
    let x = xy
        .iter()
        .map(|(value, _)| natural_spline_row(*value, &knots))
        .collect::<Vec<_>>();
    let y = xy.iter().map(|(_, value)| *value).collect::<Vec<_>>();
    let p = x.first().map(Vec::len).unwrap_or(0);
    if y.len() <= p {
        return Ok(Vec::new());
    }
    let xtx = cross_product(&x, p);
    let xty = cross_product_y(&x, &y, p);
    let Some(xtx_inv) = invert(xtx) else {
        return Err(LinearModelError::SingularMatrix(String::new()));
    };
    let beta = mat_vec_mul(&xtx_inv, &xty);
    let residuals = y
        .iter()
        .zip(x.iter())
        .map(|(value, row)| value - dot(row, &beta))
        .collect::<Vec<_>>();
    let df = y.len() - p;
    let mse = residuals.iter().map(|value| value * value).sum::<f64>() / df as f64;
    let covariance = xtx_inv
        .iter()
        .map(|row| row.iter().map(|value| value * mse).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let t_dist = StudentsT::new(0.0, 1.0, df as f64)
        .map_err(|_| LinearModelError::SingularMatrix(String::new()))?;
    let t_crit = t_dist.inverse_cdf(1.0 - (1.0 - request.ci_level) / 2.0);
    let min_x = xy.first().map(|(value, _)| *value).unwrap_or(0.0);
    let max_x = xy.last().map(|(value, _)| *value).unwrap_or(min_x);
    let grid_points = request.grid_points.clamp(8, 200);
    let style = observations
        .iter()
        .find_map(|observation| observation.style.clone())
        .filter(|value| !value.is_empty());
    let series_key = if group.is_empty() {
        "Fit".to_string()
    } else {
        format!("{group} Fit")
    };
    let style_key = style
        .clone()
        .or_else(|| (!group.is_empty()).then(|| group.to_string()))
        .unwrap_or_else(|| "Fit".to_string());

    let mut atoms = Vec::new();
    for index in 0..grid_points {
        let ratio = if grid_points <= 1 {
            0.0
        } else {
            index as f64 / (grid_points - 1) as f64
        };
        let value_x = min_x + (max_x - min_x) * ratio;
        let row = natural_spline_row(value_x, &knots);
        let fit = dot(&row, &beta);
        let covariance_times_row = mat_vec_mul(&covariance, &row);
        let se = dot(&row, &covariance_times_row).max(0.0).sqrt();
        let mut dimensions = vec![
            ResultAtomDimension {
                key: request.x.clone(),
                value: value_x.to_string(),
            },
            ResultAtomDimension {
                key: "FIGURE_SERIES".to_string(),
                value: series_key.clone(),
            },
            ResultAtomDimension {
                key: "FIGURE_STYLE".to_string(),
                value: style_key.clone(),
            },
        ];
        if !group.is_empty() {
            dimensions.push(ResultAtomDimension {
                key: "GROUP".to_string(),
                value: group.to_string(),
            });
        }
        atoms.push(ResultAtom {
            atom_id: format!("{semantic_unit_id}:{group_index}:{index}:value"),
            semantic_unit_id: semantic_unit_id.to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(fit),
            components: interval_components(fit - t_crit * se, fit + t_crit * se),
            unit: None,
            dimensions,
            provenance_refs: Vec::new(),
        });
    }
    Ok(atoms)
}

fn natural_spline_knots(xy: &[(f64, f64)], df: usize) -> Vec<f64> {
    let mut values = xy.iter().map(|(x, _)| *x).collect::<Vec<_>>();
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    values.dedup_by(|left, right| (*left - *right).abs() < 1e-12);
    if values.len() < 3 {
        return values;
    }
    let knot_count = df.max(3).min(values.len());
    (0..knot_count)
        .map(|index| {
            let position = index as f64 * (values.len() - 1) as f64 / (knot_count - 1) as f64;
            let lower = position.floor() as usize;
            let upper = position.ceil() as usize;
            if lower == upper {
                values[lower]
            } else {
                let weight = position - lower as f64;
                values[lower] * (1.0 - weight) + values[upper] * weight
            }
        })
        .collect()
}

fn natural_spline_row(x: f64, knots: &[f64]) -> Vec<f64> {
    if knots.len() < 3 {
        return vec![1.0, x];
    }
    let last = *knots.last().expect("natural spline has last knot");
    let penultimate = knots[knots.len() - 2];
    let d_penultimate = truncated_cubic_basis(x, penultimate, last);
    let mut row = vec![1.0, x];
    for knot in knots.iter().take(knots.len() - 2) {
        row.push(truncated_cubic_basis(x, *knot, last) - d_penultimate);
    }
    row
}

fn truncated_cubic_basis(x: f64, knot: f64, boundary: f64) -> f64 {
    if (boundary - knot).abs() < 1e-12 {
        return 0.0;
    }
    (positive_cubic(x - knot) - positive_cubic(x - boundary)) / (boundary - knot)
}

fn positive_cubic(value: f64) -> f64 {
    if value > 0.0 {
        value.powi(3)
    } else {
        0.0
    }
}

fn cross_product(x: &[Vec<f64>], p: usize) -> Vec<Vec<f64>> {
    let mut out = vec![vec![0.0; p]; p];
    for row in x {
        for i in 0..p {
            for j in 0..p {
                out[i][j] += row[i] * row[j];
            }
        }
    }
    out
}

fn cross_product_y(x: &[Vec<f64>], y: &[f64], p: usize) -> Vec<f64> {
    let mut out = vec![0.0; p];
    for (row, value) in x.iter().zip(y.iter()) {
        for i in 0..p {
            out[i] += row[i] * value;
        }
    }
    out
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let dimension_key = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join(":");
    format!("{semantic_unit_id}:{dimension_key}:{metric_key}")
}

fn interval_components(lower: f64, upper: f64) -> Vec<ResultAtomComponent> {
    vec![
        ResultAtomComponent {
            key: "lower".to_string(),
            value: AtomValue::Number(lower),
            label: None,
        },
        ResultAtomComponent {
            key: "upper".to_string(),
            value: AtomValue::Number(upper),
            label: None,
        },
    ]
}

fn interval_components_for_metric(
    metric_key: &str,
    estimate: f64,
    se: f64,
    df: Option<f64>,
) -> Vec<ResultAtomComponent> {
    let Some(level) = ci_level_from_metric_key(metric_key) else {
        return Vec::new();
    };
    let critical = if let Some(df) = df {
        StudentsT::new(0.0, 1.0, df)
            .ok()
            .map(|dist| dist.inverse_cdf(1.0 - (1.0 - level) / 2.0))
    } else {
        Normal::new(0.0, 1.0)
            .ok()
            .map(|dist| dist.inverse_cdf(1.0 - (1.0 - level) / 2.0))
    };
    critical
        .map(|critical| interval_components(estimate - critical * se, estimate + critical * se))
        .unwrap_or_default()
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

fn diagnostic_bundle(method_key: &str, code: &str, message: &str) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms: Vec::new(),
        diagnostics: vec![Diagnostic {
            severity: DiagnosticSeverity::Error,
            code: code.to_string(),
            message: message.to_string(),
            span: None,
        }],
    }
}

fn error_bundle(method_key: &str, error: LinearModelError) -> ResultAtomBundle {
    diagnostic_bundle(
        method_key,
        "stats.linear_model.execution_failed",
        &error.to_string(),
    )
}

fn default_intercept() -> bool {
    true
}

fn default_ci_level() -> f64 {
    0.95
}

fn default_spline_df() -> usize {
    4
}

fn default_grid_points() -> usize {
    50
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lm_fit_outputs_coefficient_atoms() {
        let request = LinearModelFitRequest {
            response: "Y".to_string(),
            predictors: vec!["X".to_string()],
            observations: vec![obs(1.0, 0.0), obs(3.0, 1.0), obs(5.0, 2.0), obs(7.0, 3.0)],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "statement:0:target:Y".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "lsmean".to_string(),
                    "reference_group".to_string(),
                    "reference_n".to_string(),
                    "reference_value_ci95".to_string(),
                    "difference".to_string(),
                    "beta".to_string(),
                    "se".to_string(),
                    "df".to_string(),
                    "ci95".to_string(),
                    "p_value".to_string(),
                ],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: vec![
                    LsMeanRequest {
                        lsmean_id: "X=2".to_string(),
                        label: "X=2".to_string(),
                        dimensions: vec![ResultAtomDimension {
                            key: "lsmean".to_string(),
                            value: "X=2".to_string(),
                        }],
                        design_row: vec![1.0, 2.0],
                        output_prefix: None,
                        group_label: None,
                        sample_size: None,
                        provenance_refs: vec!["design_row:X=2".to_string()],
                    },
                    LsMeanRequest {
                        lsmean_id: "X=2:reference".to_string(),
                        label: "X=2".to_string(),
                        dimensions: vec![ResultAtomDimension {
                            key: "lsmean".to_string(),
                            value: "X=2:reference".to_string(),
                        }],
                        design_row: vec![1.0, 2.0],
                        output_prefix: Some("reference".to_string()),
                        group_label: Some("Placebo".to_string()),
                        sample_size: Some(3),
                        provenance_refs: Vec::new(),
                    },
                ],
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "estimate"
            && atom.dimensions[0].value == "X"
            && matches!(atom.value, AtomValue::Number(value) if (value - 2.0).abs() < 1.0e-10)));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "difference"
                && atom.dimensions[0].value == "X"
                && matches!(atom.value, AtomValue::Number(value) if (value - 2.0).abs() < 1.0e-10)));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "ci95"
            && atom.dimensions[0].value == "X"
            && atom.components.len() == 2));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "lsmean"
            && atom.dimensions[0].key == "lsmean"
            && atom.dimensions[0].value == "X=2"
            && atom.provenance_refs == vec!["design_row:X=2".to_string()]
            && matches!(atom.value, AtomValue::Number(value) if (value - 5.0).abs() < 1.0e-10)));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "reference_group"
                && atom.value == AtomValue::Text("Placebo".to_string())));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "reference_n" && atom.value == AtomValue::Number(3.0)));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "reference_value_ci95"
                && atom.value == AtomValue::Number(5.0)
                && atom.components.len() == 2));
        assert!(!bundle.atoms.iter().any(|atom| atom.metric_key == "ci95"
            && atom
                .dimensions
                .iter()
                .any(|dimension| dimension.key == "lsmean" && dimension.value == "X=2:reference")));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "model_audit_note"
                && matches!(&atom.value, AtomValue::Text(value) if value.contains("solver=qr")
                && value.contains("complete n=4/4")
                && value.contains("p=2")
                && value.contains("df=2")
                && value.contains("terms: X"))));
    }

    #[test]
    fn lm_fit_uses_qr_solver_and_records_condition_note() {
        let request = LinearModelFitRequest {
            response: "Y".to_string(),
            predictors: vec!["Large".to_string(), "Small".to_string()],
            observations: (0..8)
                .map(|index| {
                    let large = 1.0e8 + index as f64 * 1.0e5;
                    let small = (index * index) as f64 - 17.5;
                    LinearModelObservation {
                        response: Some(2.0 + 0.000001 * large + 3.0 * small),
                        predictors: vec![Some(large), Some(small)],
                    }
                })
                .collect(),
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: None,
        };

        let bundle = execute_method(LM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(
            bundle.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            bundle.diagnostics
        );
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "model_audit_note"
                && matches!(&atom.value, AtomValue::Text(value) if value.contains("solver=qr")
                && value.contains("condition~")
                && value.contains("scale_ratio~"))));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "estimate"
            && atom
                .dimensions
                .iter()
                .any(|dimension| dimension.key == "model_term" && dimension.value == "Small")
            && matches!(atom.value, AtomValue::Number(value) if (value - 3.0).abs() < 1.0e-6)));
    }

    #[test]
    fn lm_fit_outputs_multi_df_interaction_p_value() {
        let observations = (0..30)
            .map(|index| {
                let treatment = if index % 2 == 0 { 1.0 } else { 0.0 };
                let subgroup = index % 3;
                let subgroup_b = if subgroup == 1 { 1.0 } else { 0.0 };
                let subgroup_c = if subgroup == 2 { 1.0 } else { 0.0 };
                let interaction_b = treatment * subgroup_b;
                let interaction_c = treatment * subgroup_c;
                LinearModelObservation {
                    response: Some(
                        10.0 + 1.5 * treatment + 0.8 * subgroup_b - 0.4 * subgroup_c
                            + 2.0 * interaction_b
                            - 1.2 * interaction_c
                            + (index % 5) as f64 * 0.03,
                    ),
                    predictors: vec![
                        Some(treatment),
                        Some(subgroup_b),
                        Some(subgroup_c),
                        Some(interaction_b),
                        Some(interaction_c),
                    ],
                }
            })
            .collect();
        let request = LinearModelFitRequest {
            response: "Y".to_string(),
            predictors: vec![
                "TRT01A=Drug A".to_string(),
                "REGION=EU".to_string(),
                "REGION=US".to_string(),
                "TRT01A=Drug A:REGION=EU".to_string(),
                "TRT01A=Drug A:REGION=US".to_string(),
            ],
            observations,
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "fig:model".to_string(),
                metrics: vec!["estimate".to_string(), "p_interaction".to_string()],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        let interaction_atom = bundle
            .atoms
            .iter()
            .find(|atom| atom.metric_key == "p_interaction")
            .expect("expected grouped interaction p atom");
        assert!(matches!(interaction_atom.value, AtomValue::Number(value) if value.is_finite()));
        assert!(interaction_atom.dimensions.iter().any(|dimension| {
            dimension.key == "interaction" && dimension.value == "TRT01A:REGION"
        }));
        assert!(interaction_atom.components.iter().any(|component| {
            component.key == "df_num" && component.value == AtomValue::Number(2.0)
        }));
        assert!(interaction_atom.components.iter().any(|component| {
            component.key == "test"
                && component.value == AtomValue::Text("partial_f_full_vs_reduced".to_string())
        }));
    }

    #[test]
    fn lm_fit_reports_lsmean_design_row_mismatch_as_diagnostic() {
        let request = LinearModelFitRequest {
            response: "Y".to_string(),
            predictors: vec!["X".to_string()],
            observations: vec![obs(1.0, 0.0), obs(3.0, 1.0), obs(5.0, 2.0), obs(7.0, 3.0)],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "statement:0:target:Y".to_string(),
                metrics: vec!["lsmean".to_string()],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: vec![LsMeanRequest {
                    lsmean_id: "bad-row".to_string(),
                    label: "Bad row".to_string(),
                    dimensions: Vec::new(),
                    design_row: vec![1.0],
                    output_prefix: None,
                    group_label: None,
                    sample_size: None,
                    provenance_refs: Vec::new(),
                }],
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.atoms.iter().all(|atom| atom.metric_key != "lsmean"));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Warning
                && diagnostic.code == "stats.lsmean.skipped"
                && diagnostic.message.contains("bad-row")
                && diagnostic.message.contains("design_row_len=1")
                && diagnostic.message.contains("beta_len=2")
        }));
    }

    #[test]
    fn lm_fit_singular_error_includes_compact_design_note() {
        let request = LinearModelFitRequest {
            response: "Y".to_string(),
            predictors: vec!["X".to_string(), "X_COPY".to_string(), "ZERO".to_string()],
            observations: vec![
                obs3(1.0, 1.0, 1.0, 0.0),
                obs3(2.0, 2.0, 2.0, 0.0),
                obs3(3.0, 3.0, 3.0, 0.0),
                obs3(4.0, 4.0, 4.0, 0.0),
                obs3(5.0, 5.0, 5.0, 0.0),
                LinearModelObservation {
                    response: Some(6.0),
                    predictors: vec![Some(6.0), None, Some(0.0)],
                },
            ],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: None,
        };

        let bundle = execute_method(LM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.atoms.is_empty());
        let message = &bundle.diagnostics[0].message;
        assert!(message.contains("lm.fit design matrix is singular"));
        assert!(message.contains("complete n=5, p=4, dropped=1, rank=2"));
        assert!(message.contains("constant: ZERO=all_zero"));
        assert!(message.contains("duplicate: X_COPY=X"));
        assert!(message.contains("collinear: X_COPY, ZERO"));
    }

    #[test]
    fn logistic_fit_outputs_wald_atoms() {
        let request = LinearModelFitRequest {
            response: "RESP".to_string(),
            predictors: vec!["BASE".to_string(), "TRT01A=Drug A".to_string()],
            observations: vec![
                obs2(0.0, 10.0, 0.0),
                obs2(0.0, 12.0, 0.0),
                obs2(1.0, 13.0, 0.0),
                obs2(0.0, 11.0, 0.0),
                obs2(1.0, 10.0, 1.0),
                obs2(1.0, 12.0, 1.0),
                obs2(0.0, 14.0, 1.0),
                obs2(1.0, 9.0, 1.0),
                obs2(1.0, 13.0, 1.0),
                obs2(0.0, 11.0, 1.0),
            ],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "statement:0:target:RESP".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "beta".to_string(),
                    "se".to_string(),
                    "z_value".to_string(),
                    "p_value".to_string(),
                    "p_interaction".to_string(),
                    "odds_ratio".to_string(),
                    "odds_ratio_ci95".to_string(),
                ],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LOGISTIC_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "beta"
            && atom.dimensions[0].value == "TRT01A=Drug A"
            && matches!(atom.value, AtomValue::Number(value) if value.is_finite())));
        assert!(bundle.atoms.iter().any(
            |atom| atom.metric_key == "z_value" && atom.dimensions[0].value == "TRT01A=Drug A"
        ));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "odds_ratio"
                && matches!(atom.value, AtomValue::Number(value) if value.is_finite())));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "odds_ratio_ci95"
                && atom.dimensions[0].value == "TRT01A=Drug A"
                && atom.components.len() == 2));
    }

    #[test]
    fn logistic_fit_outputs_marginal_standardized_risk_difference() {
        let request = LinearModelFitRequest {
            response: "RESP".to_string(),
            predictors: vec!["BASE".to_string(), "TRT01A=Drug A".to_string()],
            observations: vec![
                obs2(0.0, 10.0, 0.0),
                obs2(0.0, 12.0, 0.0),
                obs2(1.0, 13.0, 0.0),
                obs2(0.0, 11.0, 0.0),
                obs2(1.0, 10.0, 1.0),
                obs2(1.0, 12.0, 1.0),
                obs2(0.0, 14.0, 1.0),
                obs2(1.0, 9.0, 1.0),
                obs2(1.0, 13.0, 1.0),
                obs2(0.0, 11.0, 1.0),
            ],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: vec![LogisticMarginalStandardizationRequest {
                standardization_id: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
                effect: "risk_difference".to_string(),
                reference_rows: vec![
                    vec![1.0, 10.0, 0.0],
                    vec![1.0, 12.0, 0.0],
                    vec![1.0, 13.0, 0.0],
                    vec![1.0, 11.0, 0.0],
                ],
                comparator_rows: vec![
                    vec![1.0, 10.0, 1.0],
                    vec![1.0, 12.0, 1.0],
                    vec![1.0, 13.0, 1.0],
                    vec![1.0, 11.0, 1.0],
                ],
                dimensions: vec![ResultAtomDimension {
                    key: "comparison_id".to_string(),
                    value: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
                }],
            }],
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "statement:0:target:RESP".to_string(),
                metrics: vec![
                    "adjusted_reference_rate".to_string(),
                    "adjusted_comparator_rate".to_string(),
                    "adjusted_risk_difference".to_string(),
                    "adjusted_risk_difference_ci95".to_string(),
                    "p_value".to_string(),
                ],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: Some("risk_difference".to_string()),
                binary_standardization: Some("marginal".to_string()),
            }),
        };

        let bundle = execute_method(LOGISTIC_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "adjusted_risk_difference"
                && matches!(atom.value, AtomValue::Number(value) if value.is_finite())
        }));
        assert!(bundle.atoms.iter().any(|atom| {
            atom.metric_key == "adjusted_risk_difference_ci95" && atom.components.len() == 2
        }));
    }

    #[test]
    fn logistic_fit_warns_on_separation_risk_and_supports_ridge() {
        let request = LinearModelFitRequest {
            response: "RESP".to_string(),
            predictors: vec!["SUBGROUP=Sparse".to_string()],
            observations: vec![
                obs(0.0, 0.0),
                obs(1.0, 0.0),
                obs(0.0, 0.0),
                obs(1.0, 0.0),
                obs(1.0, 1.0),
                obs(1.0, 1.0),
                obs(1.0, 1.0),
                obs(1.0, 1.0),
            ],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: Some(LogisticFitOptions {
                max_iterations: Some(100),
                convergence_tolerance: Some(1.0e-8),
                ridge_penalty: Some(0.25),
            }),
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "statement:0:target:RESP".to_string(),
                metrics: vec![
                    "beta".to_string(),
                    "se".to_string(),
                    "z_value".to_string(),
                    "p_value".to_string(),
                ],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LOGISTIC_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "beta"
            && atom.dimensions[0].value == "SUBGROUP=Sparse"
            && matches!(atom.value, AtomValue::Number(value) if value.is_finite())));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Warning
                && diagnostic.code == "stats.logistic.separation_risk"
                && diagnostic.message.contains("SUBGROUP=Sparse")
        }));
        assert!(bundle
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "stats.logistic.ridge_penalty"));
    }

    #[test]
    fn logistic_fit_outputs_interaction_p_value_atoms() {
        let request = LinearModelFitRequest {
            response: "RESP".to_string(),
            predictors: vec![
                "TRT01A=Drug A".to_string(),
                "SEX=Female".to_string(),
                "TRT01A=Drug A:SEX=Female".to_string(),
            ],
            observations: vec![
                obs3(0.0, 0.0, 0.0, 0.0),
                obs3(0.0, 0.0, 0.0, 0.0),
                obs3(1.0, 1.0, 0.0, 0.0),
                obs3(0.0, 1.0, 0.0, 0.0),
                obs3(1.0, 0.0, 1.0, 0.0),
                obs3(0.0, 0.0, 1.0, 0.0),
                obs3(1.0, 1.0, 1.0, 1.0),
                obs3(1.0, 1.0, 1.0, 1.0),
                obs3(0.0, 1.0, 1.0, 1.0),
                obs3(1.0, 0.0, 0.0, 0.0),
                obs3(0.0, 0.0, 1.0, 0.0),
                obs3(1.0, 1.0, 0.0, 0.0),
            ],
            intercept: true,
            ci_level: 0.95,
            marginal_standardizations: Vec::new(),
            logistic_options: None,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "fig:model".to_string(),
                metrics: vec![
                    "odds_ratio".to_string(),
                    "odds_ratio_ci95".to_string(),
                    "p_value".to_string(),
                    "p_interaction".to_string(),
                ],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(LOGISTIC_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "p_interaction"
                && atom.dimensions[0].value == "TRT01A:SEX"
                && atom
                    .components
                    .iter()
                    .any(|component| component.key == "df_num"
                        && component.value == AtomValue::Number(1.0))
                && atom
                    .components
                    .iter()
                    .any(|component| component.key == "test"
                        && component.value == AtomValue::Text("wald_chi_square".to_string()))
                && matches!(atom.value, AtomValue::Number(value) if value.is_finite())));
    }

    #[test]
    fn spline_fit_outputs_prediction_grid_atoms() {
        let request = SplineFitRequest {
            x: "BASE".to_string(),
            y: "CHG".to_string(),
            observations: (0..12)
                .map(|index| {
                    let x = index as f64;
                    SplineObservation {
                        x: Some(x),
                        y: Some((x / 2.0).sin() - x * 0.1),
                        group: Some("Drug A".to_string()),
                        style: Some("Drug A".to_string()),
                    }
                })
                .collect(),
            ci_level: 0.95,
            df: 4,
            grid_points: 12,
            result_contract: Some(LinearModelResultContract {
                semantic_unit_id: "fig:spline".to_string(),
                metrics: vec!["value".to_string(), "ci95".to_string()],
                comparison: None,
                dimensions: Vec::new(),
                lsmeans: Vec::new(),
                binary_effect: None,
                binary_standardization: None,
            }),
        };

        let bundle = execute_method(SPLINE_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.diagnostics.is_empty());
        assert_eq!(bundle.plugin_key, SPLINE_FIT_KEY);
        assert_eq!(bundle.atoms.len(), 12);
        assert!(bundle.atoms.iter().all(|atom| {
            atom.result_family == ResultFamilyKind::ListingValue
                && atom.metric_key == "value"
                && atom
                    .components
                    .iter()
                    .any(|component| component.key == "lower")
                && atom.dimensions.iter().any(|dimension| {
                    dimension.key == "FIGURE_SERIES" && dimension.value == "Drug A Fit"
                })
        }));
    }

    fn obs(response: f64, predictor: f64) -> LinearModelObservation {
        LinearModelObservation {
            response: Some(response),
            predictors: vec![Some(predictor)],
        }
    }

    fn obs2(response: f64, first: f64, second: f64) -> LinearModelObservation {
        LinearModelObservation {
            response: Some(response),
            predictors: vec![Some(first), Some(second)],
        }
    }

    fn obs3(response: f64, first: f64, second: f64, third: f64) -> LinearModelObservation {
        LinearModelObservation {
            response: Some(response),
            predictors: vec![Some(first), Some(second), Some(third)],
        }
    }
}
