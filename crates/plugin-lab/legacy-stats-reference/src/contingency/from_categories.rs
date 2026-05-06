use serde::Serialize;
use std::collections::HashMap;

use super::chi_square::{chi_square_independence_impl, ChiSquareResult};

#[derive(Serialize)]
pub struct ChiSquareFromCategoriesResult {
    pub row_levels: Vec<String>,
    pub col_levels: Vec<String>,
    pub observed: Vec<f64>,
    pub rows: usize,
    pub cols: usize,
    pub n_used: usize,
    pub test: ChiSquareResult,
}

fn normalize_category(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

pub fn chi_square_from_categories_impl(
    x: Vec<Option<String>>,
    y: Vec<Option<String>>,
) -> Result<ChiSquareFromCategoriesResult, String> {
    if x.len() != y.len() {
        return Err("chi_square_from_categories_impl: x and y must have the same length".to_string());
    }
    if x.is_empty() {
        return Err("chi_square_from_categories_impl: x and y must be non-empty".to_string());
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

        if let (Some(a), Some(b)) = (xi, yi) {
            pairs.push((a, b));
        }
    }

    if pairs.is_empty() {
        return Err("chi_square_from_categories_impl: no valid (non-missing) pairs".to_string());
    }

    let mut row_levels: Vec<String> = Vec::new();
    let mut col_levels: Vec<String> = Vec::new();
    let mut row_index: HashMap<String, usize> = HashMap::new();
    let mut col_index: HashMap<String, usize> = HashMap::new();

    for (a, b) in pairs.iter() {
        if !row_index.contains_key(a) {
            let idx = row_levels.len();
            row_levels.push(a.clone());
            row_index.insert(a.clone(), idx);
        }
        if !col_index.contains_key(b) {
            let idx = col_levels.len();
            col_levels.push(b.clone());
            col_index.insert(b.clone(), idx);
        }
    }

    let rows = row_levels.len();
    let cols = col_levels.len();
    if rows < 2 || cols < 2 {
        return Err("chi_square_from_categories_impl: need at least 2 levels in x and 2 levels in y".to_string());
    }

    let mut observed = vec![0.0f64; rows * cols];
    for (a, b) in pairs.iter() {
        let r = *row_index.get(a).unwrap();
        let c = *col_index.get(b).unwrap();
        observed[r * cols + c] += 1.0;
    }

    let test = chi_square_independence_impl(observed.clone(), rows, cols)?;

    Ok(ChiSquareFromCategoriesResult {
        row_levels,
        col_levels,
        observed,
        rows,
        cols,
        n_used: pairs.len(),
        test,
    })
}