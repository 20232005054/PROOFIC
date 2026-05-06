use crate::linear_regression::{ols_regression_adv_impl, RegressionResults};
use serde::Serialize;

#[derive(Serialize)]
pub struct ScalarEstimate {
    pub estimate: f64,
    pub standard_error: Option<f64>,
    pub t_value: Option<f64>,
    pub p_value: Option<f64>,
    pub ci_lower: Option<f64>,
    pub ci_upper: Option<f64>,
}

#[derive(Serialize)]
pub struct SimpleSlopeEstimate {
    pub moderator_value_raw: f64,
    pub moderator_value_centered: f64,
    pub predictor_slope: ScalarEstimate,
}

#[derive(Serialize)]
pub struct ModerationSummary {
    pub sample_size: usize,
    pub covariate_count: usize,
    pub ci_level: f64,
    pub predictor_centered: bool,
    pub moderator_centered: bool,
    pub predictor_mean_raw: f64,
    pub moderator_mean_raw: f64,
    pub moderator_sd_raw: f64,
    pub predictor_effect: ScalarEstimate,
    pub moderator_effect: ScalarEstimate,
    pub interaction_effect: ScalarEstimate,
    pub covariate_effects: Vec<ScalarEstimate>,
    pub simple_slopes: Vec<SimpleSlopeEstimate>,
    pub interaction_significant: bool,
    pub interaction_supported: bool,
    pub interaction_interpretation: String,
    pub model_r_squared: f64,
    pub model_adj_r_squared: f64,
    pub model_f_statistic: f64,
    pub model_f_df1: usize,
    pub model_f_df2: usize,
    pub model_f_p_value: f64,
    pub residual_std_error: f64,
    pub warnings: Vec<String>,
}

pub fn simple_moderation_impl(
    x_raw: Vec<f64>,
    moderator_raw: Vec<f64>,
    y: Vec<f64>,
    covariates: Vec<f64>,
    n: usize,
    covariate_count: usize,
    ci_level: f64,
    center_predictor: bool,
    center_moderator: bool,
    simple_slope_values_raw: Option<Vec<f64>>,
) -> Result<ModerationSummary, String> {
    validate_inputs(
        &x_raw,
        &moderator_raw,
        &y,
        &covariates,
        n,
        covariate_count,
        ci_level,
    )?;

    let predictor_mean_raw = mean(&x_raw);
    let moderator_mean_raw = mean(&moderator_raw);
    let moderator_sd_raw = sample_standard_deviation(&moderator_raw);

    let x = maybe_center(&x_raw, predictor_mean_raw, center_predictor);
    let moderator = maybe_center(&moderator_raw, moderator_mean_raw, center_moderator);

    let design = build_design_matrix(&x, &moderator, &covariates, n, covariate_count);
    let fit = ols_regression_adv_impl(y.clone(), design, n, 4 + covariate_count, true, ci_level)?;

    let predictor_effect = extract_scalar_estimate(&fit, 1)?;
    let moderator_effect = extract_scalar_estimate(&fit, 2)?;
    let interaction_effect = extract_scalar_estimate(&fit, 3)?;

    let mut covariate_effects = Vec::with_capacity(covariate_count);
    for idx in 0..covariate_count {
        covariate_effects.push(extract_scalar_estimate(&fit, 4 + idx)?);
    }

    let requested_simple_slopes_raw = normalize_simple_slope_values(
        simple_slope_values_raw,
        moderator_mean_raw,
        moderator_sd_raw,
    );
    let simple_slopes = requested_simple_slopes_raw
        .iter()
        .map(|raw_value| {
            compute_simple_slope(
                &x,
                &moderator,
                &y,
                &covariates,
                n,
                covariate_count,
                ci_level,
                center_moderator,
                *raw_value,
                moderator_mean_raw,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    let interaction_significant = is_scalar_significant(&interaction_effect, ci_level);
    let interaction_interpretation =
        build_interaction_interpretation(interaction_significant, interaction_effect.estimate);

    Ok(ModerationSummary {
        sample_size: n,
        covariate_count,
        ci_level,
        predictor_centered: center_predictor,
        moderator_centered: center_moderator,
        predictor_mean_raw,
        moderator_mean_raw,
        moderator_sd_raw,
        predictor_effect,
        moderator_effect,
        interaction_effect,
        covariate_effects,
        simple_slopes,
        interaction_significant,
        interaction_supported: interaction_significant,
        interaction_interpretation,
        model_r_squared: fit.r_squared,
        model_adj_r_squared: fit.adj_r_squared,
        model_f_statistic: fit.f_statistic,
        model_f_df1: fit.f_df1,
        model_f_df2: fit.f_df2,
        model_f_p_value: fit.f_p_value,
        residual_std_error: fit.residual_std_error,
        warnings: Vec::new(),
    })
}

fn validate_inputs(
    x: &[f64],
    moderator: &[f64],
    y: &[f64],
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
    ci_level: f64,
) -> Result<(), String> {
    if n < 5 {
        return Err("simple_moderation_impl: need at least 5 observations".to_string());
    }
    if x.len() != n || moderator.len() != n || y.len() != n {
        return Err("simple_moderation_impl: x, moderator, and y lengths must equal n".to_string());
    }
    if covariates.len() != n * covariate_count {
        return Err("simple_moderation_impl: covariates length must equal n * covariate_count".to_string());
    }
    if !(ci_level > 0.0 && ci_level < 1.0) {
        return Err("simple_moderation_impl: ci_level must be in (0, 1)".to_string());
    }
    if x.iter().chain(moderator.iter()).chain(y.iter()).any(|v| !v.is_finite()) {
        return Err("simple_moderation_impl: x, moderator, and y must contain only finite values".to_string());
    }
    if covariates.iter().any(|v| !v.is_finite()) {
        return Err("simple_moderation_impl: covariates must contain only finite values".to_string());
    }
    if sample_standard_deviation(x) <= 0.0 {
        return Err("simple_moderation_impl: predictor must vary".to_string());
    }
    if sample_standard_deviation(moderator) <= 0.0 {
        return Err("simple_moderation_impl: moderator must vary".to_string());
    }

    let params = 4 + covariate_count;
    if n <= params {
        return Err(format!(
            "simple_moderation_impl: need n > number of parameters. Got n={}, params={}",
            n, params
        ));
    }
    Ok(())
}

fn build_design_matrix(
    x: &[f64],
    moderator: &[f64],
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
) -> Vec<f64> {
    let m = 4 + covariate_count;
    let mut out = Vec::with_capacity(n * m);

    for i in 0..n {
        out.push(1.0);
        out.push(x[i]);
        out.push(moderator[i]);
        out.push(x[i] * moderator[i]);
        for j in 0..covariate_count {
            out.push(covariates[i * covariate_count + j]);
        }
    }

    out
}

fn extract_scalar_estimate(fit: &RegressionResults, index: usize) -> Result<ScalarEstimate, String> {
    let estimate = *fit
        .coefficients
        .get(index)
        .ok_or_else(|| format!("extract_scalar_estimate: coefficient index {} out of bounds", index))?;
    let standard_error = fit.standard_errors.get(index).copied();
    let t_value = fit.t_values.get(index).copied();
    let p_value = fit.p_values.get(index).copied();
    let ci_lower = fit.ci_lower.as_ref().and_then(|vals| vals.get(index).copied());
    let ci_upper = fit.ci_upper.as_ref().and_then(|vals| vals.get(index).copied());

    Ok(ScalarEstimate {
        estimate,
        standard_error,
        t_value,
        p_value,
        ci_lower,
        ci_upper,
    })
}

fn compute_simple_slope(
    x: &[f64],
    moderator: &[f64],
    y: &[f64],
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
    ci_level: f64,
    center_moderator: bool,
    moderator_value_raw: f64,
    moderator_mean_raw: f64,
) -> Result<SimpleSlopeEstimate, String> {
    let moderator_value_centered = if center_moderator {
        moderator_value_raw - moderator_mean_raw
    } else {
        moderator_value_raw
    };

    let shifted_moderator: Vec<f64> = moderator
        .iter()
        .map(|v| *v - moderator_value_centered)
        .collect();

    let design = build_design_matrix(x, &shifted_moderator, covariates, n, covariate_count);
    let fit = ols_regression_adv_impl(y.to_vec(), design, n, 4 + covariate_count, true, ci_level)?;

    Ok(SimpleSlopeEstimate {
        moderator_value_raw,
        moderator_value_centered,
        predictor_slope: extract_scalar_estimate(&fit, 1)?,
    })
}

fn normalize_simple_slope_values(
    values: Option<Vec<f64>>,
    moderator_mean_raw: f64,
    moderator_sd_raw: f64,
) -> Vec<f64> {
    let mut out = if let Some(values) = values {
        values.into_iter().filter(|v| v.is_finite()).collect::<Vec<_>>()
    } else if moderator_sd_raw > 0.0 {
        vec![
            moderator_mean_raw - moderator_sd_raw,
            moderator_mean_raw,
            moderator_mean_raw + moderator_sd_raw,
        ]
    } else {
        vec![moderator_mean_raw]
    };

    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    out
}

fn maybe_center(values: &[f64], mean: f64, center: bool) -> Vec<f64> {
    if center {
        values.iter().map(|v| *v - mean).collect()
    } else {
        values.to_vec()
    }
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn sample_standard_deviation(values: &[f64]) -> f64 {
    if values.len() <= 1 {
        return 0.0;
    }
    let mu = mean(values);
    let var = values
        .iter()
        .map(|v| {
            let d = *v - mu;
            d * d
        })
        .sum::<f64>()
        / (values.len() - 1) as f64;
    var.sqrt()
}

fn is_scalar_significant(effect: &ScalarEstimate, ci_level: f64) -> bool {
    if let Some(p) = effect.p_value {
        return p.is_finite() && p < (1.0 - ci_level);
    }
    match (effect.ci_lower, effect.ci_upper) {
        (Some(lo), Some(hi)) if lo.is_finite() && hi.is_finite() => lo * hi > 0.0,
        _ => false,
    }
}

fn build_interaction_interpretation(significant: bool, estimate: f64) -> String {
    if !significant {
        return "No clear evidence of moderation because the interaction term is not statistically supported.".to_string();
    }
    if estimate > 0.0 {
        "Positive moderation: the effect of X on Y becomes stronger as the moderator increases.".to_string()
    } else if estimate < 0.0 {
        "Negative moderation: the effect of X on Y becomes weaker as the moderator increases.".to_string()
    } else {
        "The interaction term is statistically supported, but its estimate is approximately 0.".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::simple_moderation_impl;

    #[test]
    fn simple_moderation_runs_and_returns_simple_slopes() {
        let x = vec![-2.0, -1.0, -0.5, 0.0, 0.8, 1.1, 1.7, 2.1, -1.7, 0.3, 1.5, -0.8];
        let moderator = vec![-1.8, -1.1, -0.7, -0.2, 0.1, 0.4, 0.9, 1.4, 1.8, -1.4, 1.2, 0.6];
        let y: Vec<f64> = x
            .iter()
            .zip(moderator.iter())
            .enumerate()
            .map(|(i, (xv, wv))| 1.0 + 0.5 * xv + 0.3 * wv + 0.8 * xv * wv + (i as f64 * 0.01 - 0.05))
            .collect();

        let result = simple_moderation_impl(
            x,
            moderator,
            y,
            vec![],
            12,
            0,
            0.95,
            true,
            true,
            None,
        )
        .expect("moderation should fit");

        assert!(result.interaction_effect.estimate.is_finite());
        assert_eq!(result.simple_slopes.len(), 3);
        assert!(result.simple_slopes.iter().all(|s| s.predictor_slope.estimate.is_finite()));
    }
}
