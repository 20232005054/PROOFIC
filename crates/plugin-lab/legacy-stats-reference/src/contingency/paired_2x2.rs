use serde::Serialize;
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

#[derive(Serialize)]
pub struct PairedRateSummary {
    pub positives: u64,
    pub total: u64,
    pub rate: f64,
}

#[derive(Serialize)]
pub struct KappaResult {
    pub kappa: f64,
    pub observed_agreement: f64,
    pub expected_agreement: f64,
}

#[derive(Serialize)]
pub struct McNemarResult {
    pub statistic: f64,
    pub p_value: f64,
    pub corrected_statistic: f64,
    pub corrected_p_value: f64,
    pub discordant_b: u64,
    pub discordant_c: u64,
}

#[derive(Serialize)]
pub struct PairedTwoByTwoResult {
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
    pub sample1: PairedRateSummary,
    pub sample2: PairedRateSummary,
    pub rate_difference: f64,
    pub rate_difference_ci_lower: f64,
    pub rate_difference_ci_upper: f64,
    pub mcnemar: McNemarResult,
    pub kappa: KappaResult,
}

#[derive(Serialize)]
pub struct PairedTwoByTwoFromCategoriesResult {
    pub row_levels: Vec<String>,
    pub col_levels: Vec<String>,
    pub observed: Vec<u64>,
    pub n_used: usize,
    pub analysis: PairedTwoByTwoResult,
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
        return Err(format!("paired_two_by_two_impl: {name} is not finite"));
    }
    if x < 0.0 {
        return Err(format!("paired_two_by_two_impl: {name} is negative"));
    }
    let rounded = x.round();
    if (x - rounded).abs() > 1e-9 {
        return Err(format!("paired_two_by_two_impl: {name} must be an integer count"));
    }
    if rounded > u64::MAX as f64 {
        return Err(format!("paired_two_by_two_impl: {name} is too large"));
    }
    Ok(rounded as u64)
}

fn z_critical(ci_level: f64) -> Result<f64, String> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("paired_two_by_two_impl: ci_level must be between 0 and 1".to_string());
    }
    let alpha = 1.0 - ci_level;
    let normal = Normal::new(0.0, 1.0)
        .map_err(|e| format!("paired_two_by_two_impl: normal init failed: {e}"))?;
    Ok(normal.inverse_cdf(1.0 - alpha / 2.0))
}

fn chi_square_p_value(stat: f64) -> Result<f64, String> {
    let dist = ChiSquared::new(1.0)
        .map_err(|e| format!("paired_two_by_two_impl: chi-square init failed: {e}"))?;
    Ok(clamp01(1.0 - dist.cdf(stat)))
}

pub fn paired_two_by_two_impl(
    table: Vec<f64>,
    rows: usize,
    cols: usize,
    ci_level: Option<f64>,
) -> Result<PairedTwoByTwoResult, String> {
    if rows != 2 || cols != 2 || table.len() != 4 {
        return Err("paired_two_by_two_impl: requires a 2x2 table".to_string());
    }

    let a = as_count(table[0], "a")?;
    let b = as_count(table[1], "b")?;
    let c = as_count(table[2], "c")?;
    let d = as_count(table[3], "d")?;
    let n = a + b + c + d;
    if n == 0 {
        return Err("paired_two_by_two_impl: total count must be > 0".to_string());
    }

    let ci_level = ci_level.unwrap_or(0.95);
    let z = z_critical(ci_level)?;

    let p1 = (a + b) as f64 / n as f64;
    let p2 = (a + c) as f64 / n as f64;
    let rate_difference = p1 - p2;
    let se_rd = (((b + c) as f64) / (n as f64).powi(2) - rate_difference.powi(2) / n as f64)
        .max(0.0)
        .sqrt();
    let rd_ci_lower = rate_difference - z * se_rd;
    let rd_ci_upper = rate_difference + z * se_rd;

    let discordant = (b + c) as f64;
    let mcnemar_stat = if discordant > 0.0 {
        (b as f64 - c as f64).powi(2) / discordant
    } else {
        0.0
    };
    let mcnemar_corrected = if discordant > 0.0 {
        ((b as f64 - c as f64).abs() - 1.0).max(0.0).powi(2) / discordant
    } else {
        0.0
    };

    let po = (a + d) as f64 / n as f64;
    let p_row_yes = (a + b) as f64 / n as f64;
    let p_row_no = (c + d) as f64 / n as f64;
    let p_col_yes = (a + c) as f64 / n as f64;
    let p_col_no = (b + d) as f64 / n as f64;
    let pe = p_row_yes * p_col_yes + p_row_no * p_col_no;
    let kappa = if (1.0 - pe).abs() < 1e-12 {
        f64::NAN
    } else {
        (po - pe) / (1.0 - pe)
    };

    Ok(PairedTwoByTwoResult {
        a,
        b,
        c,
        d,
        sample1: PairedRateSummary {
            positives: a + b,
            total: n,
            rate: p1,
        },
        sample2: PairedRateSummary {
            positives: a + c,
            total: n,
            rate: p2,
        },
        rate_difference,
        rate_difference_ci_lower: rd_ci_lower,
        rate_difference_ci_upper: rd_ci_upper,
        mcnemar: McNemarResult {
            statistic: mcnemar_stat,
            p_value: chi_square_p_value(mcnemar_stat)?,
            corrected_statistic: mcnemar_corrected,
            corrected_p_value: chi_square_p_value(mcnemar_corrected)?,
            discordant_b: b,
            discordant_c: c,
        },
        kappa: KappaResult {
            kappa,
            observed_agreement: po,
            expected_agreement: pe,
        },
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

pub fn paired_two_by_two_from_categories_impl(
    x: Vec<Option<String>>,
    y: Vec<Option<String>>,
    ci_level: Option<f64>,
) -> Result<PairedTwoByTwoFromCategoriesResult, String> {
    if x.len() != y.len() {
        return Err("paired_two_by_two_from_categories_impl: x and y must have the same length".to_string());
    }
    if x.is_empty() {
        return Err("paired_two_by_two_from_categories_impl: x and y must be non-empty".to_string());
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
        return Err("paired_two_by_two_from_categories_impl: no valid (non-missing) pairs".to_string());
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
        return Err("paired_two_by_two_from_categories_impl: requires exactly 2 row levels and 2 column levels".to_string());
    }

    let mut observed = vec![0u64; 4];
    for (row, col) in &pairs {
        let r = if row == &row_levels[0] { 0 } else { 1 };
        let c = if col == &col_levels[0] { 0 } else { 1 };
        observed[r * 2 + c] += 1;
    }

    let analysis = paired_two_by_two_impl(
        observed.iter().map(|&v| v as f64).collect(),
        2,
        2,
        ci_level,
    )?;

    Ok(PairedTwoByTwoFromCategoriesResult {
        row_levels,
        col_levels,
        observed,
        n_used: pairs.len(),
        analysis,
    })
}
