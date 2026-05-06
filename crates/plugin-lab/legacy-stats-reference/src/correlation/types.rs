use serde::Serialize;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CorrelationMethod {
    Pearson,
    Spearman,
    Kendall,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
pub struct CorrelationResult {
    pub n_used: usize,
    pub coefficient: f64,
    pub p_value: Option<f64>,
    pub ci_low: Option<f64>,
    pub ci_high: Option<f64>,
}

impl FromStr for CorrelationMethod {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "pearson" => Ok(Self::Pearson),
            "spearman" => Ok(Self::Spearman),
            "kendall" | "kendall_tau" | "kendall_tau_b" | "tau_b" => Ok(Self::Kendall),
            _ => Err(format!("unknown correlation method: {s}")),
        }
    }
}