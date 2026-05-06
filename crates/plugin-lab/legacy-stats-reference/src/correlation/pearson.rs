use super::preprocess::preprocess;
use super::types::CorrelationResult;

pub fn pearson(x: &[f64], y: &[f64]) -> Result<CorrelationResult, String> {
    if x.len() != y.len() {
        return Err("x and y must have the same length".to_string());
    }

    let (xi, yi) = preprocess(x, y)?;
    if xi.len() < 2 {
        return Err("need at least 2 valid (finite) pairs".to_string());
    }

    let coefficient = pearson_coefficient(&xi, &yi)?;

    Ok(CorrelationResult {
        n_used: xi.len(),
        coefficient,
        p_value: None,
        ci_low: None,
        ci_high: None,
    })
}

pub fn pearson_coefficient(x: &[f64], y: &[f64]) -> Result<f64, String> {
    if x.len() != y.len() {
        return Err("x and y must have the same length".to_string());
    }
    if x.len() < 2 {
        return Err("need at least 2 elements".to_string());
    }

    let n = x.len() as f64;
    let mut x_avg = 0.0;
    let mut y_avg = 0.0;
    for i in 0..x.len() {
        x_avg += x[i];
        y_avg += y[i];
    }
    x_avg /= n;
    y_avg /= n;

    let mut sxx = 0.0;
    let mut syy = 0.0;
    let mut sxy = 0.0;
    for i in 0..x.len() {
        let dx = x[i] - x_avg;
        let dy = y[i] - y_avg;
        sxx += dx.powi(2);
        syy += dy.powi(2);
        sxy += dx * dy;
    }

    if sxx == 0.0 || syy == 0.0 {
        return Err("correlation undefined when variance is zero".to_string());
    }

    Ok(sxy / (sxx * syy).sqrt())
}