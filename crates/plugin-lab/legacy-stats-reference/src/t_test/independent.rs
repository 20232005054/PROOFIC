use super::levene::levene_two_groups_impl;
use super::types::{IndependentTTestResult, TTestResult};
use super::utils::{mean, p_value_from_t, preprocess_finite, sample_sd, t_critical, LeveneCenter, Tail};

pub fn t_test_independent_impl(
    x: Vec<f64>,
    y: Vec<f64>,
    tail: Tail,
    compute_ci: bool,
    ci_level: f64,
    include_levene: bool,
    levene_center: LeveneCenter,
) -> Result<IndependentTTestResult, String> {
    let x1 = preprocess_finite(&x);
    let x2 = preprocess_finite(&y);

    if x1.len() < 2 || x2.len() < 2 {
        return Err("t_test_independent: each group needs at least 2 finite values".to_string());
    }

    let n1 = x1.len();
    let n2 = x2.len();
    let mean1 = mean(&x1)?;
    let mean2 = mean(&x2)?;
    let sd1 = sample_sd(&x1)?;
    let sd2 = sample_sd(&x2)?;

    if sd1 == 0.0 || sd2 == 0.0 {
        return Err("t_test_independent: variance is zero in at least one group".to_string());
    }

    let mean_diff = mean1 - mean2;

    // Equal variances (pooled)
    let s1_2 = sd1 * sd1;
    let s2_2 = sd2 * sd2;
    let df_eq = (n1 + n2 - 2) as f64;
    if df_eq <= 0.0 {
        return Err("t_test_independent: invalid df for equal-variance t-test".to_string());
    }

    let sp2 = (((n1 - 1) as f64) * s1_2 + ((n2 - 1) as f64) * s2_2) / df_eq;
    if sp2 <= 0.0 || !sp2.is_finite() {
        return Err("t_test_independent: pooled variance invalid".to_string());
    }

    let se_eq = (sp2 * (1.0 / (n1 as f64) + 1.0 / (n2 as f64))).sqrt();
    if se_eq == 0.0 || !se_eq.is_finite() {
        return Err("t_test_independent: standard error invalid".to_string());
    }

    let t_eq = mean_diff / se_eq;
    let p_eq = p_value_from_t(t_eq, df_eq, tail)?;

    let (ci_low_eq, ci_high_eq) = if compute_ci {
        let tcrit = t_critical(df_eq, ci_level)?;
        (Some(mean_diff - tcrit * se_eq), Some(mean_diff + tcrit * se_eq))
    } else {
        (None, None)
    };

    // Welch (unequal variances)
    let se_w = (s1_2 / (n1 as f64) + s2_2 / (n2 as f64)).sqrt();
    if se_w == 0.0 || !se_w.is_finite() {
        return Err("t_test_independent: Welch standard error invalid".to_string());
    }
    let t_w = mean_diff / se_w;

    let a = s1_2 / (n1 as f64);
    let b = s2_2 / (n2 as f64);
    let num = (a + b) * (a + b);
    let denom = (a * a) / ((n1 - 1) as f64) + (b * b) / ((n2 - 1) as f64);
    if denom == 0.0 || !denom.is_finite() {
        return Err("t_test_independent: Welch df denominator invalid".to_string());
    }
    let df_w = num / denom;
    if !df_w.is_finite() || df_w <= 0.0 {
        return Err("t_test_independent: Welch df invalid".to_string());
    }

    let p_w = p_value_from_t(t_w, df_w, tail)?;

    let (ci_low_w, ci_high_w) = if compute_ci {
        let tcrit = t_critical(df_w, ci_level)?;
        (Some(mean_diff - tcrit * se_w), Some(mean_diff + tcrit * se_w))
    } else {
        (None, None)
    };

    let levene = if include_levene {
        Some(levene_two_groups_impl(x1.clone(), x2.clone(), levene_center)?)
    } else {
        None
    };

    Ok(IndependentTTestResult {
        n1,
        n2,
        mean1,
        mean2,
        sd1,
        sd2,
        levene,
        equal_var: TTestResult {
            t: t_eq,
            df: df_eq,
            p_value: p_eq,
            mean_diff,
            se: se_eq,
            ci_low: ci_low_eq,
            ci_high: ci_high_eq,
        },
        welch: TTestResult {
            t: t_w,
            df: df_w,
            p_value: p_w,
            mean_diff,
            se: se_w,
            ci_low: ci_low_w,
            ci_high: ci_high_w,
        },
    })
}
