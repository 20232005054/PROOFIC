use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapiroWilkResult {
    pub n: usize,
    pub w_statistic: f64,
    pub p_value: Option<f64>,
    pub is_normal: Option<bool>,
    pub alpha: f64,
}

/// Shapiro-Wilk test for normality
/// 
/// Returns W statistic and approximate p-value
/// For n < 3, returns error
/// For 3 <= n <= 5000, computes W and approximate p-value
pub fn shapiro_wilk_impl(mut data: Vec<f64>, alpha: f64) -> Result<ShapiroWilkResult, String> {
    // Remove NaN and infinite values
    data.retain(|&x| x.is_finite());
    
    let n = data.len();
    
    if n < 3 {
        return Err("Shapiro-Wilk test requires at least 3 observations".to_string());
    }
    
    if n > 5000 {
        return Err("Shapiro-Wilk test is not recommended for n > 5000".to_string());
    }
    
    // Sort data
    data.sort_by(|a, b| a.partial_cmp(b).unwrap());
    
    // Calculate mean
    let mean: f64 = data.iter().sum::<f64>() / n as f64;
    
    // Calculate sum of squared deviations
    let ss: f64 = data.iter().map(|&x| (x - mean).powi(2)).sum();
    
    if ss == 0.0 {
        return Err("All values are identical, cannot perform Shapiro-Wilk test".to_string());
    }
    
    // Calculate Shapiro-Wilk coefficients (a_i)
    let a = calculate_sw_coefficients(n);
    
    // Calculate W statistic
    let k = n / 2;
    let mut numerator = 0.0;
    
    for i in 0..k {
        numerator += a[i] * (data[n - 1 - i] - data[i]);
    }

    let w = (numerator.powi(2) / ss).max(0.0).min(1.0);
    
    // Approximate p-value using transformation
    let p_value = approximate_p_value(w, n);
    
    let is_normal = p_value.map(|p| p > alpha);
    
    Ok(ShapiroWilkResult {
        n,
        w_statistic: w,
        p_value,
        is_normal,
        alpha,
    })
}

/// Calculate Shapiro-Wilk coefficients using Royston's algorithm
fn calculate_sw_coefficients(n: usize) -> Vec<f64> {
    let mut a = vec![0.0; n / 2];
    let n_f = n as f64;
    
    // Use approximation for coefficients
    // This is a simplified version; full implementation would use more complex formulas
    for i in 0..(n / 2) {
        let i_f = (i + 1) as f64;
        
        // Approximation based on expected values of order statistics from standard normal
        let m = calculate_expected_normal_order_stat(i_f, n_f);
        let m_n_minus_i = calculate_expected_normal_order_stat(n_f - i_f + 1.0, n_f);
        
        a[i] = m_n_minus_i - m;
    }
    
    // Normalize coefficients
    let sum_sq: f64 = a.iter().map(|&x| x * x).sum();
    let norm = sum_sq.sqrt();
    
    if norm > 0.0 {
        for i in 0..a.len() {
            a[i] /= norm;
        }
    }
    
    a
}

/// Approximate expected value of i-th order statistic from standard normal
fn calculate_expected_normal_order_stat(i: f64, n: f64) -> f64 {
    // Use Blom's approximation: Φ^(-1)((i - 3/8) / (n + 1/4))
    let p = (i - 0.375) / (n + 0.25);
    inverse_normal_cdf(p)
}

/// Approximate inverse normal CDF (probit function)
/// Using Beasley-Springer-Moro algorithm
fn inverse_normal_cdf(p: f64) -> f64 {
    if p <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if p >= 1.0 {
        return f64::INFINITY;
    }
    
    // Coefficients for rational approximation
    let a = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.383577518672690e+02,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    
    let b = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    
    let c = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    
    let d = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];
    
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;
    
    if p < p_low {
        // Rational approximation for lower region
        let q = (-2.0 * p.ln()).sqrt();
        return (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0);
    }
    
    if p > p_high {
        // Rational approximation for upper region
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        return -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0);
    }
    
    // Rational approximation for central region
    let q = p - 0.5;
    let r = q * q;
    (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
        / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
}

/// Approximate p-value for Shapiro-Wilk test using Royston's method
fn approximate_p_value(w: f64, n: usize) -> Option<f64> {
    if w < 0.0 || w > 1.0 {
        return None;
    }
    
    let n_f = n as f64;
    let ln_n = n_f.ln();
    
    // Transform W to approximately normal distribution
    // Using Royston (1992) approximation
    let mu: f64;
    let sigma: f64;
    
    if n <= 11 {
        // Royston (1992):
        // y = ln(gamma - ln(1 - W)),  z = (y - mu) / sigma,  p = Phi(z)
        let gamma = 0.459 * n_f - 2.273;
        mu = -0.0006714 * n_f.powi(3) + 0.025054 * n_f.powi(2) - 0.39978 * n_f + 0.5440;
        sigma = (-0.0020322 * n_f.powi(3) + 0.062767 * n_f.powi(2) - 0.77857 * n_f + 1.3822).exp();

        let one_minus_w = (1.0 - w).max(1e-16);
        let y = (gamma - one_minus_w.ln()).ln();
        let z = (y - mu) / sigma;
        let p = normal_cdf(z);
        return Some(p.max(0.0).min(1.0));
    }
    
    // For n > 11
    let ln_w = (1.0 - w).ln();
    
    mu = 0.0038915 * ln_n.powi(3) - 0.083751 * ln_n.powi(2) - 0.31082 * ln_n - 1.5861;
    sigma = (0.0030302 * ln_n.powi(2) - 0.082676 * ln_n - 0.4803).exp();
    
    let z = (ln_w - mu) / sigma;
    
    // Two-tailed p-value
    let p = normal_cdf(z);
    
    Some(p.max(0.0).min(1.0))
}

/// Standard normal CDF
fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

/// Error function approximation
fn erf(x: f64) -> f64 {
    // Abramowitz and Stegun approximation
    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let p = 0.3275911;
    
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    
    let t = 1.0 / (1.0 + p * x);
    let y = 1.0 - (((((a5 * t + a4) * t) + a3) * t + a2) * t + a1) * t * (-x * x).exp();
    
    sign * y
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_shapiro_wilk_normal() {
        // Data from standard normal distribution
        let data = vec![
            -0.626, 0.184, -0.836, 1.595, 0.330,
            -0.820, 0.487, 1.741, 0.241, -1.272,
        ];
        
        let result = shapiro_wilk_impl(data, 0.05).unwrap();
        
        assert!(result.w_statistic > 0.8);
        assert!(result.w_statistic <= 1.0);
        assert!(result.p_value.is_some());
        // Should not reject normality for this data
        assert_eq!(result.is_normal, Some(true));
    }
    
    #[test]
    fn test_shapiro_wilk_non_normal() {
        // Highly skewed data
        let data = vec![1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 100.0];
        
        let result = shapiro_wilk_impl(data, 0.05).unwrap();
        
        assert!(result.w_statistic < 1.0);
        assert!(result.p_value.is_some());
    }
    
    #[test]
    fn test_shapiro_wilk_too_few_observations() {
        let data = vec![1.0, 2.0];
        let result = shapiro_wilk_impl(data, 0.05);
        assert!(result.is_err());
    }
}
