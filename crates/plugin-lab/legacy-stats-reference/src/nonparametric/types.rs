use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Alternative {
    TwoSided,
    Less,
    Greater,
}

impl FromStr for Alternative {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "two_sided" | "two-sided" | "twosided" => Ok(Alternative::TwoSided),
            "less" => Ok(Alternative::Less),
            "greater" => Ok(Alternative::Greater),
            _ => Err("invalid alternative (use: two_sided | less | greater)".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MannWhitneyUResult {
    pub n1: usize,
    pub n2: usize,

    pub u1: f64,
    pub u2: f64,
    pub u: f64, // 通常报告较小的 U（min(u1, u2)），但这里也给出 u1/u2

    pub mean_u: f64,
    pub sd_u: f64,

    pub z: f64,
    pub p_value: f64,

    pub alternative: String,

    // 常用效应量：rank-biserial correlation (RBC)
    // rbc = 1 - 2U1/(n1*n2)  （当 U1 按“x 相对 y”计算时）
    pub rank_biserial: f64,

    // 可选：A12 / common language effect size
    // a12 = U1 / (n1*n2)
    pub a12: f64,

    // tie 修正是否启用（便于你前端说明）
    pub tie_corrected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WilcoxonSignedRankResult {
    pub n: usize,

    pub w_plus: f64,
    pub w_minus: f64,
    pub t: f64,

    pub z: f64,
    pub p_value: f64,

    pub alternative: String,
    pub method: String,

    pub tie_corrected: bool,
    pub continuity: bool,
    pub exact: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KruskalWallisResult {
    pub k: usize,
    pub n_total: usize,
    pub group_ns: Vec<usize>,

    pub h: f64,
    pub h_corrected: f64,
    pub df: usize,
    pub p_value: f64,

    pub tie_corrected: bool,
    pub correction_factor: f64,
}