use super::types::{PairedTTestResult, TTestResult};
use super::utils::{mean, p_value_from_t, preprocess_finite_pairs, sample_sd, t_critical, Tail};

pub fn t_test_paired_impl(
    x: Vec<f64>,
    y: Vec<f64>,
    mu_diff: f64,
    tail: Tail,
    compute_ci: bool,
    ci_level: f64,
) -> Result<PairedTTestResult, String> {
    let (xi, yi) = preprocess_finite_pairs(&x, &y)?;
    if xi.len() < 2 {
        return Err("t_test_paired: need at least 2 finite pairs".to_string());
    }

    let n = xi.len();
    let mean_x = mean(&xi)?;
    let mean_y = mean(&yi)?;

    let mut diffs = Vec::with_capacity(n);
    for i in 0..n {
        diffs.push(xi[i] - yi[i]);
    }

    let mean_diff_raw = mean(&diffs)?;
    let mean_diff = mean_diff_raw - mu_diff;

    let sd_diff = sample_sd(&diffs)?;
    if sd_diff == 0.0 {
        return Err("t_test_paired: variance of differences is zero".to_string());
    }

    let se_diff = sd_diff / (n as f64).sqrt();
    if se_diff == 0.0 || !se_diff.is_finite() {
        return Err("t_test_paired: standard error invalid".to_string());
    }

    let t = mean_diff / se_diff;
    let df = (n as f64) - 1.0;
    let p_value = p_value_from_t(t, df, tail)?;

    let (ci_low, ci_high) = if compute_ci {
        let tcrit = t_critical(df, ci_level)?;
        let lo = mean_diff - tcrit * se_diff;
        let hi = mean_diff + tcrit * se_diff;
        (Some(lo), Some(hi))
    } else {
        (None, None)
    };

    Ok(PairedTTestResult {
        n_used: n,
        mean_x,
        mean_y,
        mean_diff,
        sd_diff,
        se_diff,
        test: TTestResult {
            t,
            df,
            p_value,
            mean_diff,
            se: se_diff,
            ci_low,
            ci_high,
        },
    })
}
