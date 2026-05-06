use serde::Serialize;

use super::chi_square::{chi_square_independence_impl, ChiSquareResult};
use super::from_categories::{chi_square_from_categories_impl, ChiSquareFromCategoriesResult};

#[derive(Serialize)]
pub struct CramersVResult {
    pub v: f64,
    pub chi2: f64,
    pub df: usize,
    pub p_value: f64,
    pub n: f64,
    pub rows: usize,
    pub cols: usize,
}

#[derive(Serialize)]
pub struct CramersVFromCategoriesResult {
    pub row_levels: Vec<String>,
    pub col_levels: Vec<String>,
    pub observed: Vec<f64>,
    pub rows: usize,
    pub cols: usize,
    pub n_used: usize,
    pub test: CramersVResult,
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

fn compute_cramers_v(chi2: f64, n: f64, rows: usize, cols: usize) -> Result<f64, String> {
    if rows < 2 || cols < 2 {
        return Err("compute_cramers_v: need at least 2 rows and 2 cols".to_string());
    }
    if !chi2.is_finite() || chi2 < 0.0 {
        return Err("compute_cramers_v: chi2 must be finite and >= 0".to_string());
    }
    if !n.is_finite() || n <= 0.0 {
        return Err("compute_cramers_v: n must be finite and > 0".to_string());
    }

    let k = (rows - 1).min(cols - 1) as f64;
    if k <= 0.0 {
        return Err("compute_cramers_v: min(rows-1, cols-1) must be > 0".to_string());
    }

    let denom = n * k;
    let v = (chi2 / denom).sqrt();
    Ok(clamp01(v))
}

fn cramers_v_from_chi_square(cs: &ChiSquareResult, rows: usize, cols: usize) -> Result<CramersVResult, String> {
    let v = compute_cramers_v(cs.chi2, cs.n, rows, cols)?;
    Ok(CramersVResult {
        v,
        chi2: cs.chi2,
        df: cs.df,
        p_value: cs.p_value,
        n: cs.n,
        rows,
        cols,
    })
}

pub fn cramers_v_impl(table: Vec<f64>, rows: usize, cols: usize) -> Result<CramersVResult, String> {
    let cs = chi_square_independence_impl(table, rows, cols)?;
    cramers_v_from_chi_square(&cs, rows, cols)
}

pub fn cramers_v_from_categories_impl(
    x: Vec<Option<String>>,
    y: Vec<Option<String>>,
) -> Result<CramersVFromCategoriesResult, String> {
    let agg: ChiSquareFromCategoriesResult = chi_square_from_categories_impl(x, y)?;
    let test = cramers_v_from_chi_square(&agg.test, agg.rows, agg.cols)?;

    Ok(CramersVFromCategoriesResult {
        row_levels: agg.row_levels,
        col_levels: agg.col_levels,
        observed: agg.observed,
        rows: agg.rows,
        cols: agg.cols,
        n_used: agg.n_used,
        test,
    })
}