use serde::Serialize;

#[derive(Serialize)]
pub struct TTestResult {
    pub t: f64,
    pub df: f64,
    pub p_value: f64,
    pub mean_diff: f64,
    pub se: f64,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
}

#[derive(Serialize)]
pub struct OneSampleTTestResult {
    pub n_used: usize,
    pub mean: f64,
    pub sd: f64,
    pub se: f64,
    pub mu: f64,
    pub test: TTestResult,
}

#[derive(Serialize)]
pub struct PairedTTestResult {
    pub n_used: usize,
    pub mean_x: f64,
    pub mean_y: f64,
    pub mean_diff: f64,
    pub sd_diff: f64,
    pub se_diff: f64,
    pub test: TTestResult,
}

#[derive(Serialize)]
pub struct LeveneResult {
    pub statistic: f64,
    pub df1: usize,
    pub df2: usize,
    pub p_value: f64,
    pub center: String,
}

#[derive(Serialize)]
pub struct IndependentTTestResult {
    pub n1: usize,
    pub n2: usize,
    pub mean1: f64,
    pub mean2: f64,
    pub sd1: f64,
    pub sd2: f64,
    pub levene: Option<LeveneResult>,
    pub equal_var: TTestResult,
    pub welch: TTestResult,
}
