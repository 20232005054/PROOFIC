use serde::Serialize;
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

use super::fisher::{fisher_exact_impl, FisherAlternative, FisherExactResult};

#[derive(Serialize)]
pub struct RateSummary {
    pub events: u64,
    pub total: u64,
    pub rate: f64,
}

#[derive(Serialize)]
pub struct TwoByTwoIndependentResult {
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
    pub group1: RateSummary,
    pub group2: RateSummary,
    pub rate_difference: f64,
    pub rate_difference_ci_lower: f64,
    pub rate_difference_ci_upper: f64,
    pub chi_square: f64,
    pub chi_square_p_value: f64,
    pub yates_chi_square: f64,
    pub yates_chi_square_p_value: f64,
    pub fisher: FisherExactResult,
}

#[derive(Serialize)]
pub struct TwoByTwoIndependentFromCategoriesResult {
    pub row_levels: Vec<String>,
    pub col_levels: Vec<String>,
    pub observed: Vec<u64>,
    pub n_used: usize,
    pub analysis: TwoByTwoIndependentResult,
}

fn clamp01(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}

fn as_count(x: f64, name: &str) -> Result<u64, String> {
    if !x.is_finite() {
        return Err(format!("two_by_two_independent_impl: {name} is not finite"));
    }
    if x < 0.0 {
        return Err(format!("two_by_two_independent_impl: {name} is negative"));
    }
    let rounded = x.round();
    if (x - rounded).abs() > 1e-9 {
        return Err(format!("two_by_two_independent_impl: {name} must be an integer count"));
    }
    if rounded > u64::MAX as f64 {
        return Err(format!("two_by_two_independent_impl: {name} is too large"));
    }
    Ok(rounded as u64)
}

fn z_critical(ci_level: f64) -> Result<f64, String> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("two_by_two_independent_impl: ci_level must be between 0 and 1".to_string());
    }
    let alpha = 1.0 - ci_level;
    let normal = Normal::new(0.0, 1.0)
        .map_err(|e| format!("two_by_two_independent_impl: normal init failed: {e}"))?;
    Ok(normal.inverse_cdf(1.0 - alpha / 2.0))
}

fn chi_square_p_value(stat: f64) -> Result<f64, String> {
    let dist = ChiSquared::new(1.0)
        .map_err(|e| format!("two_by_two_independent_impl: chi-square init failed: {e}"))?;
    Ok(clamp01(1.0 - dist.cdf(stat)))
}

fn pearson_2x2(a: f64, b: f64, c: f64, d: f64, yates: bool) -> f64 {
    let n = a + b + c + d;
    let numerator = (a * d - b * c).abs();
    if n <= 0.0 {
        return f64::NAN;
    }
    let correction = if yates { n / 2.0 } else { 0.0 };
    let adjusted = (numerator - correction).max(0.0);
    n * adjusted.powi(2) / ((a + b) * (c + d) * (a + c) * (b + d))
}

pub fn two_by_two_independent_impl(
    table: Vec<f64>,
    rows: usize,
    cols: usize,
    ci_level: Option<f64>,
) -> Result<TwoByTwoIndependentResult, String> {
    if rows != 2 || cols != 2 || table.len() != 4 {
        return Err("two_by_two_independent_impl: requires a 2x2 table".to_string());
    }

    let a = as_count(table[0], "a")?;
    let b = as_count(table[1], "b")?;
    let c = as_count(table[2], "c")?;
    let d = as_count(table[3], "d")?;

    let n1 = a + b;
    let n2 = c + d;
    if n1 == 0 || n2 == 0 {
        return Err("two_by_two_independent_impl: each row total must be > 0".to_string());
    }

    let ci_level = ci_level.unwrap_or(0.95);
    let z = z_critical(ci_level)?;

    let p1 = a as f64 / n1 as f64;
    let p2 = c as f64 / n2 as f64;
    let rate_difference = p1 - p2;
    let se_rd = (p1 * (1.0 - p1) / n1 as f64 + p2 * (1.0 - p2) / n2 as f64).sqrt();
    let rd_ci_lower = rate_difference - z * se_rd;
    let rd_ci_upper = rate_difference + z * se_rd;

    let pearson = pearson_2x2(a as f64, b as f64, c as f64, d as f64, false);
    let yates = pearson_2x2(a as f64, b as f64, c as f64, d as f64, true);
    let fisher = fisher_exact_impl(vec![a as f64, b as f64, c as f64, d as f64], 2, 2, FisherAlternative::TwoSided)?;

    Ok(TwoByTwoIndependentResult {
        a,
        b,
        c,
        d,
        group1: RateSummary {
            events: a,
            total: n1,
            rate: p1,
        },
        group2: RateSummary {
            events: c,
            total: n2,
            rate: p2,
        },
        rate_difference,
        rate_difference_ci_lower: rd_ci_lower,
        rate_difference_ci_upper: rd_ci_upper,
        chi_square: pearson,
        chi_square_p_value: chi_square_p_value(pearson)?,
        yates_chi_square: yates,
        yates_chi_square_p_value: chi_square_p_value(yates)?,
        fisher,
    })
}

fn normalize_category(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn two_by_two_independent_from_categories_impl(
    x: Vec<Option<String>>,
    y: Vec<Option<String>>,
    ci_level: Option<f64>,
) -> Result<TwoByTwoIndependentFromCategoriesResult, String> {
    if x.len() != y.len() {
        return Err("two_by_two_independent_from_categories_impl: x and y must have the same length".to_string());
    }
    if x.is_empty() {
        return Err("two_by_two_independent_from_categories_impl: x and y must be non-empty".to_string());
    }

    let mut pairs: Vec<(String, String)> = Vec::new();
    for i in 0..x.len() {
        let xi = match &x[i] {
            Some(v) => normalize_category(v),
            None => None,
        };
        let yi = match &y[i] {
            Some(v) => normalize_category(v),
            None => None,
        };
        if let (Some(row), Some(col)) = (xi, yi) {
            pairs.push((row, col));
        }
    }

    if pairs.is_empty() {
        return Err("two_by_two_independent_from_categories_impl: no valid (non-missing) pairs".to_string());
    }

    let mut row_levels: Vec<String> = Vec::new();
    let mut col_levels: Vec<String> = Vec::new();
    for (row, col) in &pairs {
        if !row_levels.iter().any(|v| v == row) {
            row_levels.push(row.clone());
        }
        if !col_levels.iter().any(|v| v == col) {
            col_levels.push(col.clone());
        }
    }

    if row_levels.len() != 2 || col_levels.len() != 2 {
        return Err("two_by_two_independent_from_categories_impl: requires exactly 2 row levels and 2 column levels".to_string());
    }

    let mut observed = vec![0u64; 4];
    for (row, col) in &pairs {
        let r = if row == &row_levels[0] { 0 } else { 1 };
        let c = if col == &col_levels[0] { 0 } else { 1 };
        observed[r * 2 + c] += 1;
    }

    let analysis = two_by_two_independent_impl(
        observed.iter().map(|&v| v as f64).collect(),
        2,
        2,
        ci_level,
    )?;

    Ok(TwoByTwoIndependentFromCategoriesResult {
        row_levels,
        col_levels,
        observed,
        n_used: pairs.len(),
        analysis,
    })
}
