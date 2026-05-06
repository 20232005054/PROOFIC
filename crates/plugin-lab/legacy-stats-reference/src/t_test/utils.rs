use std::str::FromStr;

use statrs::distribution::{ContinuousCDF, StudentsT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tail {
    TwoSided,
    Greater,
    Less,
}

impl FromStr for Tail {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "two" | "two_sided" | "two-sided" | "two_tailed" | "two-tailed" | "双尾" => Ok(Self::TwoSided),
            "greater" | ">" | "positive" | "单尾" | "单尾正" => Ok(Self::Greater),
            "less" | "<" | "negative" | "单尾负" => Ok(Self::Less),
            _ => Err(format!("unknown tail: {s}")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeveneCenter {
    Mean,
    Median,
}

impl FromStr for LeveneCenter {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "mean" | "平均" | "均值" => Ok(Self::Mean),
            "median" | "中位" | "中位数" => Ok(Self::Median),
            _ => Err(format!("unknown levene center: {s}")),
        }
    }
}

pub fn preprocess_finite(x: &[f64]) -> Vec<f64> {
    x.iter().copied().filter(|v| v.is_finite()).collect()
}

pub fn preprocess_finite_pairs(x: &[f64], y: &[f64]) -> Result<(Vec<f64>, Vec<f64>), String> {
    if x.len() != y.len() {
        return Err("x and y must have the same length".to_string());
    }
    let mut xi = Vec::with_capacity(x.len());
    let mut yi = Vec::with_capacity(x.len());
    for i in 0..x.len() {
        if x[i].is_finite() && y[i].is_finite() {
            xi.push(x[i]);
            yi.push(y[i]);
        }
    }
    Ok((xi, yi))
}

pub fn mean(x: &[f64]) -> Result<f64, String> {
    if x.is_empty() {
        return Err("mean: empty input".to_string());
    }
    let mut s = 0.0;
    for &v in x {
        s += v;
    }
    Ok(s / (x.len() as f64))
}

pub fn sample_variance(x: &[f64]) -> Result<f64, String> {
    if x.len() < 2 {
        return Err("variance: need at least 2 values".to_string());
    }
    let m = mean(x)?;
    let mut ss = 0.0;
    for &v in x {
        let d = v - m;
        ss += d * d;
    }
    Ok(ss / ((x.len() as f64) - 1.0))
}

pub fn sample_sd(x: &[f64]) -> Result<f64, String> {
    Ok(sample_variance(x)?.sqrt())
}

pub fn median(x: &[f64]) -> Result<f64, String> {
    if x.is_empty() {
        return Err("median: empty input".to_string());
    }
    let mut v = x.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        Ok(v[n / 2])
    } else {
        Ok((v[n / 2 - 1] + v[n / 2]) / 2.0)
    }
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

pub fn p_value_from_t(t: f64, df: f64, tail: Tail) -> Result<f64, String> {
    if !t.is_finite() {
        return Err("p_value_from_t: t must be finite".to_string());
    }
    if !df.is_finite() || df <= 0.0 {
        return Err("p_value_from_t: df must be finite and > 0".to_string());
    }

    let dist = StudentsT::new(0.0, 1.0, df).map_err(|_| "p_value_from_t: invalid t distribution".to_string())?;
    let p = match tail {
        Tail::TwoSided => {
            let p = 1.0 - dist.cdf(t.abs());
            2.0 * p
        }
        Tail::Greater => 1.0 - dist.cdf(t),
        Tail::Less => dist.cdf(t),
    };
    Ok(clamp01(p))
}

pub fn t_critical(df: f64, ci_level: f64) -> Result<f64, String> {
    if !df.is_finite() || df <= 0.0 {
        return Err("t_critical: df must be finite and > 0".to_string());
    }
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("t_critical: ci_level must be in (0,1)".to_string());
    }
    let dist = StudentsT::new(0.0, 1.0, df).map_err(|_| "t_critical: invalid t distribution".to_string())?;
    let alpha = 1.0 - ci_level;
    Ok(dist.inverse_cdf(1.0 - alpha / 2.0))
}
