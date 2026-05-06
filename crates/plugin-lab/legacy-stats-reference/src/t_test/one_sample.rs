use super::types::{OneSampleTTestResult, TTestResult};
use super::utils::{mean, p_value_from_t, preprocess_finite, sample_sd, t_critical, Tail};

pub fn t_test_one_sample_impl(
    x: Vec<f64>,
    mu: f64,
    tail: Tail,
    compute_ci: bool,
    ci_level: f64,
) -> Result<OneSampleTTestResult, String> {
    let xi = preprocess_finite(&x);
    if xi.len() < 2 {
        return Err("t_test_one_sample: need at least 2 finite values".to_string());
    }

    let n = xi.len();
    let m = mean(&xi)?;
    let sd = sample_sd(&xi)?;
    if sd == 0.0 {
        return Err("t_test_one_sample: variance is zero".to_string());
    }

    let se = sd / (n as f64).sqrt();
    if se == 0.0 || !se.is_finite() {
        return Err("t_test_one_sample: standard error invalid".to_string());
    }

    let mean_diff = m - mu;
    let t = mean_diff / se;
    let df = (n as f64) - 1.0;
    let p_value = p_value_from_t(t, df, tail)?;

    let (ci_low, ci_high) = if compute_ci {
        let tcrit = t_critical(df, ci_level)?;
        let lo = mean_diff - tcrit * se;
        let hi = mean_diff + tcrit * se;
        (Some(lo), Some(hi))
    } else {
        (None, None)
    };

    Ok(OneSampleTTestResult {
        n_used: n,
        mean: m,
        sd,
        se,
        mu,
        test: TTestResult {
            t,
            df,
            p_value,
            mean_diff,
            se,
            ci_low,
            ci_high,
        },
    })
}
