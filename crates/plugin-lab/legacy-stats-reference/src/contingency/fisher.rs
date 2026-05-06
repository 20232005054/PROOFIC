use serde::Serialize;
use statrs::function::gamma::ln_gamma;
use std::str::FromStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FisherAlternative {
    TwoSided,
    Greater,
    Less,
}

impl FromStr for FisherAlternative {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "two" | "two_sided" | "two-sided" | "two_tailed" | "two-tailed" | "双尾" => Ok(Self::TwoSided),
            "greater" | "right" | ">" | "单尾" | "右尾" => Ok(Self::Greater),
            "less" | "left" | "<" | "单尾负" | "左尾" => Ok(Self::Less),
            _ => Err(format!("unknown alternative: {s}")),
        }
    }
}

#[derive(Serialize)]
pub struct FisherExactResult {
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
    pub odds_ratio: Option<f64>,
    pub odds_ratio_ci_lower: Option<f64>,
    pub odds_ratio_ci_upper: Option<f64>,
    pub p_left: f64,
    pub p_right: f64,
    pub p_two_sided: f64,
    pub p_value: f64,
}

#[derive(Serialize)]
pub struct FisherFromCategoriesResult {
    pub row_levels: Vec<String>,
    pub col_levels: Vec<String>,
    pub observed: Vec<u64>,
    pub rows: usize,
    pub cols: usize,
    pub n_used: usize,
    pub test: FisherExactResult,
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
        return Err(format!("fisher_exact_impl: {name} is not finite"));
    }
    if x < 0.0 {
        return Err(format!("fisher_exact_impl: {name} is negative"));
    }
    let r = x.round();
    if (x - r).abs() > 1e-9 {
        return Err(format!("fisher_exact_impl: {name} must be an integer count"));
    }
    if r > (u64::MAX as f64) {
        return Err(format!("fisher_exact_impl: {name} is too large"));
    }
    Ok(r as u64)
}

fn ln_factorial(n: u64) -> f64 {
    ln_gamma(n as f64 + 1.0)
}

fn ln_choose(n: u64, k: u64) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    ln_factorial(n) - ln_factorial(k) - ln_factorial(n - k)
}

// p(a') = (r1 choose a') * (r2 choose c1-a') / (n choose c1)
fn ln_hypergeom_p(a: u64, r1: u64, r2: u64, c1: u64, n: u64) -> f64 {
    ln_choose(r1, a) + ln_choose(r2, c1 - a) - ln_choose(n, c1)
}

fn odds_ratio(a: u64, b: u64, c: u64, d: u64) -> Option<f64> {
    if b == 0 || c == 0 {
        if a == 0 || d == 0 {
            None
        } else {
            Some(f64::INFINITY)
        }
    } else {
        Some((a as f64 * d as f64) / (b as f64 * c as f64))
    }
}

pub fn fisher_exact_impl(
    table: Vec<f64>,
    rows: usize,
    cols: usize,
    alternative: FisherAlternative,
) -> Result<FisherExactResult, String> {
    if rows != 2 || cols != 2 {
        return Err("fisher_exact_impl: only supports 2x2 tables".to_string());
    }
    if table.len() != 4 {
        return Err("fisher_exact_impl: table length must be 4 for 2x2".to_string());
    }

    let a = as_count(table[0], "a")?;
    let b = as_count(table[1], "b")?;
    let c = as_count(table[2], "c")?;
    let d = as_count(table[3], "d")?;

    let r1 = a + b;
    let r2 = c + d;
    let c1 = a + c;
    let n = r1 + r2;
    if n == 0 {
        return Err("fisher_exact_impl: total count must be > 0".to_string());
    }

    let a_min = std::cmp::max(0i64, c1 as i64 - r2 as i64) as u64;
    let a_max = std::cmp::min(r1, c1);

    let mut grid_a: Vec<u64> = Vec::new();
    let mut logp: Vec<f64> = Vec::new();
    for aa in a_min..=a_max {
        grid_a.push(aa);
        logp.push(ln_hypergeom_p(aa, r1, r2, c1, n));
    }

    let max_log = logp
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, |m, v| if v > m { v } else { m });

    let mut w: Vec<f64> = logp.iter().map(|&lp| (lp - max_log).exp()).collect();
    let z: f64 = w.iter().sum();
    if !(z > 0.0) {
        return Err("fisher_exact_impl: failed to normalize probabilities".to_string());
    }
    for wi in w.iter_mut() {
        *wi /= z;
    }

    let mut idx_obs: Option<usize> = None;
    for (i, &aa) in grid_a.iter().enumerate() {
        if aa == a {
            idx_obs = Some(i);
            break;
        }
    }
    let idx_obs = idx_obs.ok_or("fisher_exact_impl: observed table is out of feasible range")?;
    let p_obs = w[idx_obs];

    let mut p_left = 0.0f64;
    let mut p_right = 0.0f64;
    let mut p_two = 0.0f64;

    let eps = 1e-12;
    for (i, &aa) in grid_a.iter().enumerate() {
        let p = w[i];
        if aa <= a {
            p_left += p;
        }
        if aa >= a {
            p_right += p;
        }
        if p <= p_obs + eps {
            p_two += p;
        }
    }

    p_left = clamp01(p_left);
    p_right = clamp01(p_right);
    p_two = clamp01(p_two);

    let p_value = match alternative {
        FisherAlternative::TwoSided => p_two,
        FisherAlternative::Greater => p_right,
        FisherAlternative::Less => p_left,
    };

    // 计算odds ratio的95%置信区间（使用Woolf方法的近似）
    let or = odds_ratio(a, b, c, d);
    let (or_ci_lower, or_ci_upper) = if let Some(or_val) = or {
        if or_val.is_finite() && or_val > 0.0 && a > 0 && b > 0 && c > 0 && d > 0 {
            let ln_or = or_val.ln();
            let se_ln_or = (1.0 / (a as f64) + 1.0 / (b as f64) + 1.0 / (c as f64) + 1.0 / (d as f64)).sqrt();
            let z = 1.96; // 95% CI
            let lower = (ln_or - z * se_ln_or).exp();
            let upper = (ln_or + z * se_ln_or).exp();
            (Some(lower), Some(upper))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    Ok(FisherExactResult {
        a,
        b,
        c,
        d,
        odds_ratio: or,
        odds_ratio_ci_lower: or_ci_lower,
        odds_ratio_ci_upper: or_ci_upper,
        p_left,
        p_right,
        p_two_sided: p_two,
        p_value,
    })
}

fn normalize_category(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

pub fn fisher_from_categories_impl(
    x: Vec<Option<String>>,
    y: Vec<Option<String>>,
    alternative: FisherAlternative,
) -> Result<FisherFromCategoriesResult, String> {
    if x.len() != y.len() {
        return Err("fisher_from_categories_impl: x and y must have the same length".to_string());
    }
    if x.is_empty() {
        return Err("fisher_from_categories_impl: x and y must be non-empty".to_string());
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
        return Err("fisher_from_categories_impl: no valid (non-missing) pairs".to_string());
    }

    let mut row_levels: Vec<String> = Vec::new();
    let mut col_levels: Vec<String> = Vec::new();

    for (a, b) in pairs.iter() {
        if !row_levels.iter().any(|v| v == a) {
            row_levels.push(a.clone());
        }
        if !col_levels.iter().any(|v| v == b) {
            col_levels.push(b.clone());
        }
    }

    let rows = row_levels.len();
    let cols = col_levels.len();
    if rows != 2 || cols != 2 {
        return Err("fisher_from_categories_impl: Fisher exact currently requires exactly 2 levels in x and 2 levels in y".to_string());
    }

    let mut observed = vec![0u64; 4];
    for (a, b) in pairs.iter() {
        let r = if a == &row_levels[0] { 0 } else { 1 };
        let c = if b == &col_levels[0] { 0 } else { 1 };
        observed[r * 2 + c] += 1;
    }

    let table_f64: Vec<f64> = observed.iter().map(|&v| v as f64).collect();
    let test = fisher_exact_impl(table_f64, 2, 2, alternative)?;

    Ok(FisherFromCategoriesResult {
        row_levels,
        col_levels,
        observed,
        rows,
        cols,
        n_used: pairs.len(),
        test,
    })
}