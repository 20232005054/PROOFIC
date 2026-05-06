pub use crate::data_bridge::SharedColumnData as ColumnData;
use serde::{Deserialize, Serialize};

/// Covariance structure options for MMRM.
/// v1 only supports Un; others are reserved for future versions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CovarianceType {
    Un,
    Cs,
    Ar1,
    Toep,
}

/// Config for LMM (v1: random intercept only).
#[derive(Debug, Clone, Deserialize)]
pub struct LmmConfig {
    pub response: String,
    pub fixed_effects: Vec<String>,
    pub terms: Option<Vec<String>>,
    pub group: String,
    pub random_slope: Option<String>,
    pub reml: Option<bool>,
}

/// Config for MMRM (v1: only Un covariance is implemented).
#[derive(Debug, Clone, Deserialize)]
pub struct MmrmConfig {
    pub response: String,
    pub subject: String,
    pub visit: String,
    pub terms: Option<Vec<String>>,
    pub fixed_effects: Option<Vec<String>>,
    pub covariates: Option<Vec<String>>,
    pub covariance: Option<CovarianceType>,
    pub reml: Option<bool>,
}

/// One fixed-effect coefficient row.
#[derive(Debug, Clone, Serialize)]
pub struct FixedEffectRow {
    pub term: String,
    pub estimate: f64,
    pub std_error: Option<f64>,
    pub df: Option<f64>,
    pub t_value: Option<f64>,
    pub p_value: Option<f64>,
    pub ci_lower: Option<f64>,
    pub ci_upper: Option<f64>,
}

/// One omnibus fixed-effect test row.
#[derive(Debug, Clone, Serialize)]
pub struct EffectTestRow {
    pub effect: String,
    pub num_df: Option<f64>,
    pub den_df: Option<f64>,
    pub f_value: Option<f64>,
    pub p_value: Option<f64>,
}

/// One covariance parameter row (mainly for MMRM output).
#[derive(Debug, Clone, Serialize)]
pub struct CovParamRow {
    pub name: String,
    pub estimate: f64,
}

/// One fit statistic row (AIC/BIC/logLik/etc.).
#[derive(Debug, Clone, Serialize)]
pub struct FitStatRow {
    pub metric: String,
    pub value: f64,
}

/// One covariance matrix display block for frontend rendering.
#[derive(Debug, Clone, Serialize)]
pub struct CovarianceMatrixDisplay {
    pub labels: Vec<String>,
    pub values: Vec<Vec<f64>>,
}

/// Unified model result for both LMM and MMRM.
/// Keep this stable so output.rs/frontend can reuse it.
#[derive(Debug, Clone, Serialize)]
pub struct ModelResult {
    pub model_name: String,
    pub formula: String,
    pub n_obs: usize,
    pub n_subjects: Option<usize>,
    pub fixed_effects: Vec<FixedEffectRow>,
    pub effect_tests: Vec<EffectTestRow>,
    pub covariance_parameters: Vec<CovParamRow>,
    pub covariance_matrix: Option<CovarianceMatrixDisplay>,
    pub fit_statistics: Vec<FitStatRow>,
    pub warnings: Vec<String>,
    pub summary_text: Option<String>,
}
