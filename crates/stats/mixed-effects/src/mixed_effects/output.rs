use crate::mixed_effects::types::ModelResult;

pub fn missing_rows_warning(n_total_rows: usize, n_used_rows: usize) -> Option<String> {
    if n_used_rows < n_total_rows {
        Some(format!(
            "{} rows were dropped during preprocessing because of missing values",
            n_total_rows - n_used_rows
        ))
    } else {
        None
    }
}

pub fn build_lmm_result(
    formula: String,
    n_obs: usize,
    n_subjects: usize,
    fixed_effects: Vec<crate::mixed_effects::types::FixedEffectRow>,
    effect_tests: Vec<crate::mixed_effects::types::EffectTestRow>,
    covariance_parameters: Vec<crate::mixed_effects::types::CovParamRow>,
    fit_statistics: Vec<crate::mixed_effects::types::FitStatRow>,
    warnings: Vec<String>,
    summary_text: Option<String>,
) -> ModelResult {
    ModelResult {
        model_name: "lmm".to_string(),
        formula,
        n_obs,
        n_subjects: Some(n_subjects),
        fixed_effects,
        fixed_effect_terms: Vec::new(),
        fixed_effect_beta: Vec::new(),
        fixed_effect_covariance: Vec::new(),
        fixed_effect_df: Vec::new(),
        estimand_df_workspace: None,
        effect_tests,
        covariance_parameters,
        covariance_matrix: None,
        fit_statistics,
        warnings,
        summary_text,
    }
}

pub fn unsupported_feature_warning(feature: &str) -> String {
    format!("{feature} is not fully implemented yet; a simplified fallback was used")
}

pub fn build_mmrm_result(
    formula: String,
    n_obs: usize,
    n_subjects: usize,
    fixed_effects: Vec<crate::mixed_effects::types::FixedEffectRow>,
    effect_tests: Vec<crate::mixed_effects::types::EffectTestRow>,
    covariance_parameters: Vec<crate::mixed_effects::types::CovParamRow>,
    covariance_matrix: Option<crate::mixed_effects::types::CovarianceMatrixDisplay>,
    fixed_effect_terms: Vec<String>,
    fixed_effect_beta: Vec<f64>,
    fixed_effect_covariance: Vec<Vec<f64>>,
    fixed_effect_df: Vec<f64>,
    estimand_df_workspace: Option<crate::mixed_effects::types::EstimandDfWorkspace>,
    fit_statistics: Vec<crate::mixed_effects::types::FitStatRow>,
    warnings: Vec<String>,
    summary_text: Option<String>,
) -> ModelResult {
    ModelResult {
        model_name: "mmrm".to_string(),
        formula,
        n_obs,
        n_subjects: Some(n_subjects),
        fixed_effects,
        fixed_effect_terms,
        fixed_effect_beta,
        fixed_effect_covariance,
        fixed_effect_df,
        estimand_df_workspace,
        effect_tests,
        covariance_parameters,
        covariance_matrix,
        fit_statistics,
        warnings,
        summary_text,
    }
}
