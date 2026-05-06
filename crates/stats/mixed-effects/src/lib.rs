mod mixed_effects;

use mixed_effects::inference;
use mixed_effects::types::EstimandDfWorkspace;
use mixed_effects::{ColumnData, CovarianceType, MmrmConfig};
use nalgebra::DMatrix;
use report_shared::{
    AtomValue, Diagnostic, DiagnosticSeverity, ExecutionLocation, LoadingHint, PluginFamily,
    PluginManifest, PluginRuntimeKind, ResultAtom, ResultAtomBundle, ResultAtomComponent,
    ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use statrs::distribution::{ContinuousCDF, StudentsT};
use stats_model_kernel::{LsMeanRequest, ModelKernelView};

const MMRM_FIT_KEY: &str = "mmrm.fit";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MmrmFitRequest {
    pub response: String,
    pub subject: String,
    pub visit: String,
    pub terms: Vec<String>,
    pub fixed_effects: Vec<String>,
    pub observations: Vec<MmrmObservation>,
    #[serde(default)]
    pub covariance: Option<CovarianceType>,
    #[serde(default)]
    pub reml: Option<bool>,
    #[serde(default = "default_ci_level")]
    pub ci_level: f64,
    pub result_contract: Option<MmrmResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MmrmObservation {
    pub response: Option<f64>,
    pub subject: Option<String>,
    pub visit: Option<String>,
    pub predictors: Vec<MmrmPredictorValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MmrmPredictorValue {
    Numeric { value: Option<f64> },
    Categorical { value: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MmrmResultContract {
    pub semantic_unit_id: String,
    pub metrics: Vec<String>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
    #[serde(default)]
    pub lsmeans: Vec<LsMeanRequest>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelEstimateKernelInput {
    pub beta: Vec<f64>,
    pub covariance: Vec<Vec<f64>>,
    pub df: Vec<f64>,
    pub estimand_df_workspace: Option<EstimandDfWorkspace>,
    pub ci_level: f64,
}

pub fn manifests() -> Vec<PluginManifest> {
    vec![PluginManifest {
        key: MMRM_FIT_KEY.to_string(),
        family: PluginFamily::MixedEffects,
        version: "0.1.0".to_string(),
        input_roles: vec![
            "response".to_string(),
            "subject".to_string(),
            "visit".to_string(),
            "fixed_effects".to_string(),
        ],
        output_fields: vec![
            "estimate".to_string(),
            "se".to_string(),
            "df".to_string(),
            "t_value".to_string(),
            "ci95".to_string(),
            "p_value".to_string(),
        ],
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some("stats-mixed-effects".to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    }]
}

pub fn execute_method(method_key: &str, request_json: &str) -> ResultAtomBundle {
    if method_key != MMRM_FIT_KEY {
        return diagnostic_bundle(
            method_key,
            "stats.mixed_effects.unsupported_method",
            &format!("unsupported mixed-effects method: {method_key}"),
        );
    }
    let request = match serde_json::from_str::<MmrmFitRequest>(request_json) {
        Ok(request) => request,
        Err(error) => {
            return diagnostic_bundle(
                method_key,
                "stats.mixed_effects.invalid_request",
                &error.to_string(),
            )
        }
    };

    match execute_mmrm(&request) {
        Ok(bundle) => bundle,
        Err(error) => diagnostic_bundle(method_key, "stats.mmrm.fit_failed", &error),
    }
}

fn execute_mmrm(request: &MmrmFitRequest) -> Result<ResultAtomBundle, String> {
    let columns = columns_for_request(request);
    let config = MmrmConfig {
        response: request.response.clone(),
        subject: request.subject.clone(),
        visit: request.visit.clone(),
        terms: Some(request.terms.clone()),
        fixed_effects: None,
        covariates: None,
        covariance: request.covariance.clone(),
        reml: request.reml,
    };
    let result = mixed_effects::fit_mmrm_impl(columns, config)?;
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
                "df".to_string(),
                "t_value".to_string(),
                "ci95".to_string(),
                "p_value".to_string(),
            ]
        });
    let mut atoms = Vec::new();
    for effect in &result.fixed_effects {
        let model_term = normalize_model_term(&effect.term);
        for metric in &metrics {
            let dimensions = vec![ResultAtomDimension {
                key: "model_term".to_string(),
                value: model_term.clone(),
            }];
            let (value, components) = match metric.as_str() {
                "estimate" => (AtomValue::Number(effect.estimate), Vec::new()),
                "se" => optional_number(effect.std_error),
                "df" => optional_number(effect.df),
                "t_value" => optional_number(effect.t_value),
                "p_value" => optional_number(effect.p_value),
                metric if ci_level_from_metric_key(metric).is_some() => (
                    AtomValue::Missing,
                    interval_components_for_metric(
                        metric,
                        effect.estimate,
                        effect.std_error,
                        effect.df,
                    ),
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
    if let Some(contract) = contract {
        let kernel = ModelEstimateKernelInput {
            beta: result.fixed_effect_beta.clone(),
            covariance: result.fixed_effect_covariance.clone(),
            df: result.fixed_effect_df.clone(),
            estimand_df_workspace: result.estimand_df_workspace.clone(),
            ci_level: request.ci_level,
        };
        let kernel_view = ModelKernelView {
            beta: &kernel.beta,
            covariance: &kernel.covariance,
            ci_level: kernel.ci_level,
        };
        let (lsmean_atoms, lsmean_diagnostics) = stats_model_kernel::atoms_for_lsmeans(
            semantic_unit_id,
            &metrics,
            kernel_view,
            &contract.lsmeans,
            |design_row| estimand_df(&kernel, design_row),
        );
        atoms.extend(lsmean_atoms);
        let mut diagnostics = result
            .warnings
            .iter()
            .map(|warning| Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "stats.mmrm.warning".to_string(),
                message: warning.clone(),
                span: None,
            })
            .collect::<Vec<_>>();
        diagnostics.extend(lsmean_diagnostics);
        return Ok(ResultAtomBundle {
            plugin_key: MMRM_FIT_KEY.to_string(),
            atoms,
            diagnostics,
        });
    }

    Ok(ResultAtomBundle {
        plugin_key: MMRM_FIT_KEY.to_string(),
        atoms,
        diagnostics: result
            .warnings
            .iter()
            .map(|warning| Diagnostic {
                severity: DiagnosticSeverity::Warning,
                code: "stats.mmrm.warning".to_string(),
                message: warning.clone(),
                span: None,
            })
            .collect(),
    })
}

fn estimand_df(kernel: &ModelEstimateKernelInput, design_row: &[f64]) -> Option<f64> {
    let fallback_df = kernel.df.first().copied().map(|df| df.max(1.0));
    let Some(workspace) = kernel.estimand_df_workspace.as_ref() else {
        return fallback_df;
    };
    let Some(beta_covariance) = dmatrix_from_rows(&kernel.covariance) else {
        return fallback_df;
    };
    let Some(parameter_covariance) = dmatrix_from_rows(&workspace.parameter_covariance) else {
        return fallback_df;
    };
    let Some(beta_covariance_gradients) = workspace
        .beta_covariance_gradients
        .iter()
        .map(|matrix| dmatrix_from_rows(matrix))
        .collect::<Option<Vec<_>>>()
    else {
        return fallback_df;
    };
    let satterthwaite_workspace = inference::SatterthwaiteWorkspace {
        parameter_covariance,
        beta_covariance_gradients,
        residual_df: workspace.residual_df,
    };
    inference::compute_estimand_satterthwaite_df(
        design_row,
        &beta_covariance,
        &satterthwaite_workspace,
    )
    .or(fallback_df)
}

fn dmatrix_from_rows(rows: &[Vec<f64>]) -> Option<DMatrix<f64>> {
    let row_count = rows.len();
    let column_count = rows.first().map(Vec::len).unwrap_or(0);
    if row_count == 0 || column_count == 0 || rows.iter().any(|row| row.len() != column_count) {
        return None;
    }
    Some(DMatrix::from_row_iterator(
        row_count,
        column_count,
        rows.iter().flat_map(|row| row.iter().copied()),
    ))
}

fn normalize_model_term(term: &str) -> String {
    term.replace('[', "=").replace(']', "")
}

fn columns_for_request(request: &MmrmFitRequest) -> Vec<ColumnData> {
    let mut columns = vec![
        ColumnData {
            id: Value::from(request.response.clone()),
            name: request.response.clone(),
            col_type: "numeric".to_string(),
            values: request
                .observations
                .iter()
                .map(|observation| value_or_null(observation.response))
                .collect(),
        },
        ColumnData {
            id: Value::from(request.subject.clone()),
            name: request.subject.clone(),
            col_type: "string".to_string(),
            values: request
                .observations
                .iter()
                .map(|observation| string_value_or_null(observation.subject.as_deref()))
                .collect(),
        },
        ColumnData {
            id: Value::from(request.visit.clone()),
            name: request.visit.clone(),
            col_type: "string".to_string(),
            values: request
                .observations
                .iter()
                .map(|observation| string_value_or_null(observation.visit.as_deref()))
                .collect(),
        },
    ];

    for (index, term) in request.fixed_effects.iter().enumerate() {
        let values = request
            .observations
            .iter()
            .map(|observation| observation.predictors.get(index))
            .collect::<Vec<_>>();
        let is_numeric = values
            .iter()
            .any(|value| matches!(value, Some(MmrmPredictorValue::Numeric { .. })));
        columns.push(ColumnData {
            id: Value::from(term.clone()),
            name: term.clone(),
            col_type: if is_numeric { "numeric" } else { "string" }.to_string(),
            values: values
                .into_iter()
                .map(|value| match value {
                    Some(MmrmPredictorValue::Numeric { value }) => value_or_null(*value),
                    Some(MmrmPredictorValue::Categorical { value }) => {
                        string_value_or_null(value.as_deref())
                    }
                    None => Value::Null,
                })
                .collect(),
        });
    }

    columns
}

fn optional_number(value: Option<f64>) -> (AtomValue, Vec<ResultAtomComponent>) {
    match value {
        Some(value) => (AtomValue::Number(value), Vec::new()),
        None => (AtomValue::Missing, Vec::new()),
    }
}

fn interval_components(lower: Option<f64>, upper: Option<f64>) -> Vec<ResultAtomComponent> {
    match (lower, upper) {
        (Some(lower), Some(upper)) => vec![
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
        ],
        _ => Vec::new(),
    }
}

fn interval_components_for_metric(
    metric_key: &str,
    estimate: f64,
    se: Option<f64>,
    df: Option<f64>,
) -> Vec<ResultAtomComponent> {
    let (Some(level), Some(se), Some(df)) = (ci_level_from_metric_key(metric_key), se, df) else {
        return Vec::new();
    };
    let Some(critical) = StudentsT::new(0.0, 1.0, df)
        .ok()
        .map(|dist| dist.inverse_cdf(1.0 - (1.0 - level) / 2.0))
    else {
        return Vec::new();
    };
    interval_components(
        Some(estimate - critical * se),
        Some(estimate + critical * se),
    )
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

fn value_or_null(value: Option<f64>) -> Value {
    value.map(Value::from).unwrap_or(Value::Null)
}

fn string_value_or_null(value: Option<&str>) -> Value {
    value.map(Value::from).unwrap_or(Value::Null)
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let dimension_key = dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|");
    format!("{semantic_unit_id}:{dimension_key}:{metric_key}")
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

fn default_ci_level() -> f64 {
    0.95
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmrm_fit_outputs_fixed_effect_atoms() {
        let request = MmrmFitRequest {
            response: "CHG".to_string(),
            subject: "USUBJID".to_string(),
            visit: "AVISIT".to_string(),
            terms: vec![
                "TRT01A".to_string(),
                "AVISIT".to_string(),
                "TRT01A:AVISIT".to_string(),
                "BASE".to_string(),
            ],
            fixed_effects: vec!["TRT01A".to_string(), "BASE".to_string()],
            observations: vec![
                obs(-1.0, "P01", "Week 4", "Placebo", 10.0),
                obs(-1.5, "P01", "Week 8", "Placebo", 10.0),
                obs(-0.8, "P02", "Week 4", "Placebo", 12.0),
                obs(-1.2, "P02", "Week 8", "Placebo", 12.0),
                obs(-2.0, "A01", "Week 4", "Drug A", 10.0),
                obs(-2.8, "A01", "Week 8", "Drug A", 10.0),
                obs(-1.9, "A02", "Week 4", "Drug A", 12.0),
                obs(-2.6, "A02", "Week 8", "Drug A", 12.0),
            ],
            covariance: Some(CovarianceType::Cs),
            reml: Some(true),
            ci_level: 0.95,
            result_contract: Some(MmrmResultContract {
                semantic_unit_id: "statement:0:target:CHG".to_string(),
                metrics: vec![
                    "estimate".to_string(),
                    "lsmean".to_string(),
                    "difference".to_string(),
                    "se".to_string(),
                    "df".to_string(),
                    "ci95".to_string(),
                    "p_value".to_string(),
                ],
                dimensions: Vec::new(),
                lsmeans: vec![
                    LsMeanRequest {
                        lsmean_id: "TRT01A=Drug A:AVISIT=Week 8".to_string(),
                        label: "Drug A / Week 8".to_string(),
                        dimensions: vec![ResultAtomDimension {
                            key: "lsmean".to_string(),
                            value: "TRT01A=Drug A:AVISIT=Week 8".to_string(),
                        }],
                        design_row: vec![1.0, 1.0, 1.0, 1.0, 10.0],
                        output_prefix: None,
                        group_label: None,
                        sample_size: None,
                        provenance_refs: Vec::new(),
                    },
                    LsMeanRequest {
                        lsmean_id: "DrugA_vs_Placebo_Week8".to_string(),
                        label: "Drug A - Placebo / Week 8".to_string(),
                        dimensions: vec![ResultAtomDimension {
                            key: "comparison_id".to_string(),
                            value: "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8".to_string(),
                        }],
                        design_row: vec![0.0, 1.0, 0.0, 1.0, 0.0],
                        output_prefix: Some("contrast".to_string()),
                        group_label: None,
                        sample_size: None,
                        provenance_refs: Vec::new(),
                    },
                ],
            }),
        };

        let bundle = execute_method(MMRM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(
            bundle
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            bundle.diagnostics
        );
        assert!(
            bundle
                .atoms
                .iter()
                .any(|atom| atom.metric_key == "estimate"
                    && atom.dimensions[0].value == "TRT01A=Drug A"),
            "atoms: {:?}",
            bundle
                .atoms
                .iter()
                .map(|atom| (&atom.metric_key, atom.dimensions[0].value.as_str()))
                .collect::<Vec<_>>()
        );
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "ci95" && atom.dimensions[0].value == "TRT01A=Drug A"));
        assert!(
            bundle.atoms.iter().any(|atom| atom.metric_key == "estimate"
                && atom.dimensions[0].value == "TRT01A=Drug A:AVISIT=Week 8"),
            "atoms: {:?}",
            bundle
                .atoms
                .iter()
                .map(|atom| (&atom.metric_key, atom.dimensions[0].value.as_str()))
                .collect::<Vec<_>>()
        );
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "lsmean"
            && atom.dimensions[0].key == "lsmean"
            && atom.dimensions[0].value == "TRT01A=Drug A:AVISIT=Week 8"));
        assert!(bundle
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "difference"
                && atom.dimensions[0].key == "comparison_id"
                && atom.dimensions[0].value
                    == "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8"));
        assert!(bundle.atoms.iter().any(|atom| atom.metric_key == "ci95"
            && atom.dimensions[0].key == "comparison_id"
            && atom.dimensions[0].value == "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8"));

        let treatment_df = number_atom(&bundle, "df", "model_term", "TRT01A=Drug A");
        let interaction_df =
            number_atom(&bundle, "df", "model_term", "TRT01A=Drug A:AVISIT=Week 8");
        let contrast_df = number_atom(
            &bundle,
            "df",
            "comparison_id",
            "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8",
        );
        let old_weighted_df = (treatment_df + interaction_df) / 2.0;
        assert!(
            (contrast_df - old_weighted_df).abs() > 1e-6,
            "contrast df should use estimand-level Satterthwaite, not design-row weighted coefficient df"
        );
    }

    #[test]
    fn mmrm_fit_reports_lsmean_design_row_mismatch_as_diagnostic() {
        let request = MmrmFitRequest {
            response: "CHG".to_string(),
            subject: "USUBJID".to_string(),
            visit: "AVISIT".to_string(),
            terms: vec![
                "TRT01A".to_string(),
                "AVISIT".to_string(),
                "TRT01A:AVISIT".to_string(),
                "BASE".to_string(),
            ],
            fixed_effects: vec!["TRT01A".to_string(), "BASE".to_string()],
            observations: vec![
                obs(-1.0, "P01", "Week 4", "Placebo", 10.0),
                obs(-1.5, "P01", "Week 8", "Placebo", 10.0),
                obs(-0.8, "P02", "Week 4", "Placebo", 12.0),
                obs(-1.2, "P02", "Week 8", "Placebo", 12.0),
                obs(-2.0, "A01", "Week 4", "Drug A", 10.0),
                obs(-2.8, "A01", "Week 8", "Drug A", 10.0),
                obs(-1.9, "A02", "Week 4", "Drug A", 12.0),
                obs(-2.6, "A02", "Week 8", "Drug A", 12.0),
            ],
            covariance: Some(CovarianceType::Cs),
            reml: Some(true),
            ci_level: 0.95,
            result_contract: Some(MmrmResultContract {
                semantic_unit_id: "statement:0:target:CHG".to_string(),
                metrics: vec!["lsmean".to_string()],
                dimensions: Vec::new(),
                lsmeans: vec![LsMeanRequest {
                    lsmean_id: "bad-mmrm-row".to_string(),
                    label: "Bad MMRM row".to_string(),
                    dimensions: Vec::new(),
                    design_row: vec![1.0],
                    output_prefix: None,
                    group_label: None,
                    sample_size: None,
                    provenance_refs: Vec::new(),
                }],
            }),
        };

        let bundle = execute_method(MMRM_FIT_KEY, &serde_json::to_string(&request).unwrap());

        assert!(bundle.atoms.iter().all(|atom| atom.metric_key != "lsmean"));
        assert!(bundle.diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Warning
                && diagnostic.code == "stats.lsmean.skipped"
                && diagnostic.message.contains("bad-mmrm-row")
                && diagnostic.message.contains("design_row_len=1")
                && diagnostic.message.contains("beta_len=")
        }));
    }

    fn number_atom(
        bundle: &ResultAtomBundle,
        metric_key: &str,
        dimension_key: &str,
        dimension_value: &str,
    ) -> f64 {
        bundle
            .atoms
            .iter()
            .find_map(|atom| {
                let dimension = atom.dimensions.first()?;
                if atom.metric_key == metric_key
                    && dimension.key == dimension_key
                    && dimension.value == dimension_value
                {
                    match atom.value {
                        AtomValue::Number(value) => Some(value),
                        _ => None,
                    }
                } else {
                    None
                }
            })
            .unwrap_or_else(|| {
                panic!("missing numeric atom metric={metric_key} {dimension_key}={dimension_value}")
            })
    }

    fn obs(
        response: f64,
        subject: &str,
        visit: &str,
        treatment: &str,
        base: f64,
    ) -> MmrmObservation {
        MmrmObservation {
            response: Some(response),
            subject: Some(subject.to_string()),
            visit: Some(visit.to_string()),
            predictors: vec![
                MmrmPredictorValue::Categorical {
                    value: Some(treatment.to_string()),
                },
                MmrmPredictorValue::Numeric { value: Some(base) },
            ],
        }
    }
}
