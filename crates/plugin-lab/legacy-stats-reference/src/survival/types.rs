use serde::Serialize;

#[derive(Debug, Clone)]
pub struct SurvivalRecord {
    pub time: f64,
    pub event: usize,
    pub group: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct KMStep {
    pub time: f64,
    pub n_risk: usize,
    pub n_event: usize,
    pub n_censor: usize,
    pub survival: f64,
    pub std_error: Option<f64>,
    pub ci_lower: Option<f64>,
    pub ci_upper: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct KMGroupResult {
    pub group: String,
    pub n: usize,
    pub n_event: usize,
    pub n_censor: usize,
    pub tau: f64,
    pub rmst: f64,
    pub rmst_var: f64,
    pub rmst_se: f64,
    pub rmst_ci_lower: f64,
    pub rmst_ci_upper: f64,
    pub rmtl: f64,
    pub rmtl_var: f64,
    pub rmtl_se: f64,
    pub rmtl_ci_lower: f64,
    pub rmtl_ci_upper: f64,
    pub median_survival: Option<f64>,
    pub median_survival_ci_lower: Option<f64>,
    pub median_survival_ci_upper: Option<f64>,
    pub steps: Vec<KMStep>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogRankGroupStat {
    pub group: String,
    pub n: usize,
    pub observed: f64,
    pub expected: f64,
    pub oe: f64,
    pub oe_square_div_e: Option<f64>,
    pub oe_square_div_v: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogRankResult {
    pub chi_square: f64,
    pub df: usize,
    pub p_value: f64,
    pub group_stats: Vec<LogRankGroupStat>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SurvivalAnalysisResult {
    pub tau: f64,
    pub groups: Vec<KMGroupResult>,
    pub log_rank: Option<LogRankResult>,
}
