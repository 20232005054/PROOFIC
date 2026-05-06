use statrs::distribution::{ContinuousCDF, FisherSnedecor};

use super::types::LeveneResult;
use super::utils::{mean, median, preprocess_finite, LeveneCenter};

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

fn center_value(x: &[f64], center: LeveneCenter) -> Result<f64, String> {
    match center {
        LeveneCenter::Mean => mean(x),
        LeveneCenter::Median => median(x),
    }
}

pub fn levene_two_groups_impl(
    g1: Vec<f64>,
    g2: Vec<f64>,
    center: LeveneCenter,
) -> Result<LeveneResult, String> {
    let x1 = preprocess_finite(&g1);
    let x2 = preprocess_finite(&g2);
    if x1.len() < 2 || x2.len() < 2 {
        return Err("levene: each group needs at least 2 finite values".to_string());
    }

    let c1 = center_value(&x1, center)?;
    let c2 = center_value(&x2, center)?;

    let z1: Vec<f64> = x1.iter().map(|&v| (v - c1).abs()).collect();
    let z2: Vec<f64> = x2.iter().map(|&v| (v - c2).abs()).collect();

    let n1 = z1.len();
    let n2 = z2.len();
    let n = n1 + n2;
    let k = 2usize;

    let zbar1 = mean(&z1)?;
    let zbar2 = mean(&z2)?;
    let zbar = (zbar1 * (n1 as f64) + zbar2 * (n2 as f64)) / (n as f64);

    let ss_between = (n1 as f64) * (zbar1 - zbar).powi(2) + (n2 as f64) * (zbar2 - zbar).powi(2);

    let mut ss_within = 0.0;
    for &v in &z1 {
        ss_within += (v - zbar1).powi(2);
    }
    for &v in &z2 {
        ss_within += (v - zbar2).powi(2);
    }

    let df1 = k - 1;
    let df2 = n - k;
    if df2 == 0 {
        return Err("levene: df2 is zero".to_string());
    }

    let ms_between = ss_between / (df1 as f64);
    let ms_within = ss_within / (df2 as f64);
    if ms_within == 0.0 {
        return Err("levene: within-group variance is zero".to_string());
    }

    let f = ms_between / ms_within;

    let dist = FisherSnedecor::new(df1 as f64, df2 as f64)
        .map_err(|_| "levene: invalid F distribution".to_string())?;
    let p = 1.0 - dist.cdf(f);

    Ok(LeveneResult {
        statistic: f,
        df1,
        df2,
        p_value: clamp01(p),
        center: match center {
            LeveneCenter::Mean => "mean".to_string(),
            LeveneCenter::Median => "median".to_string(),
        },
    })
}
