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
pub struct IndirectEffectEstimate {
    pub estimate: f64,
    pub ci_level: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
    pub bootstrap_samples_requested: usize,
    pub bootstrap_samples_used: usize,
    pub bootstrap_mean: f64,
    pub bootstrap_std_error: f64,
}

#[derive(Serialize)]
pub struct MediationSummary {
    pub sample_size: usize,
    pub covariate_count: usize,
    pub ci_level: f64,
    pub path_a: ScalarEstimate,
    pub path_b: ScalarEstimate,
    pub direct_effect: ScalarEstimate,
    pub total_effect: ScalarEstimate,
    pub indirect_effect: IndirectEffectEstimate,
    pub proportion_mediated: Option<f64>,
    pub indirect_significant: bool,
    pub direct_significant: bool,
    pub total_significant: bool,
    pub effect_direction_consistent: Option<bool>,
    pub mediation_classification: String,
    pub classification_note: String,
    pub mediator_model_r_squared: f64,
    pub outcome_model_r_squared: f64,
    pub total_model_r_squared: f64,
    pub warnings: Vec<String>,
}

pub fn simple_mediation_impl(
    x: Vec<f64>,
    mediator: Vec<f64>,
    y: Vec<f64>,
    covariates: Vec<f64>,
    n: usize,
    covariate_count: usize,
    bootstrap_samples: usize,
    ci_level: f64,
    seed: Option<u64>,
) -> Result<MediationSummary, String> {
    validate_inputs(&x, &mediator, &y, &covariates, n, covariate_count, bootstrap_samples, ci_level)?;

    let mediator_design = build_design_matrix(&x, None, &covariates, n, covariate_count);
    let outcome_design = build_design_matrix(&x, Some(&mediator), &covariates, n, covariate_count);
    let total_design = build_design_matrix(&x, None, &covariates, n, covariate_count);

    let mediator_fit = ols_regression_adv_impl(
        mediator.clone(),
        mediator_design,
        n,
        2 + covariate_count,
        true,
        ci_level,
    )?;
    let outcome_fit = ols_regression_adv_impl(
        y.clone(),
        outcome_design,
        n,
        3 + covariate_count,
        true,
        ci_level,
    )?;
    let total_fit = ols_regression_adv_impl(
        y.clone(),
        total_design,
        n,
        2 + covariate_count,
        true,
        ci_level,
    )?;

    let a = extract_scalar_estimate(&mediator_fit, 1)?;
    let b = extract_scalar_estimate(&outcome_fit, 2)?;
    let direct = extract_scalar_estimate(&outcome_fit, 1)?;
    let total = extract_scalar_estimate(&total_fit, 1)?;

    let indirect_point = a.estimate * b.estimate;
    let (indirect, warnings) = bootstrap_indirect_effect(
        &x,
        &mediator,
        &y,
        &covariates,
        n,
        covariate_count,
        bootstrap_samples,
        ci_level,
        seed,
        indirect_point,
    )?;

    let proportion_mediated = if total.estimate.abs() > 1e-12 {
        Some(indirect.estimate / total.estimate)
    } else {
        None
    };
    let indirect_significant = is_indirect_significant(&indirect);
    let direct_significant = is_scalar_significant(&direct, ci_level);
    let total_significant = is_scalar_significant(&total, ci_level);
    let effect_direction_consistent = if indirect_significant && direct_significant {
        Some(indirect.estimate.signum() == direct.estimate.signum())
    } else {
        None
    };
    let (mediation_classification, classification_note) =
        classify_mediation(indirect_significant, direct_significant, effect_direction_consistent);

    Ok(MediationSummary {
        sample_size: n,
        covariate_count,
        ci_level,
        path_a: a,
        path_b: b,
        direct_effect: direct,
        total_effect: total,
        indirect_effect: indirect,
        proportion_mediated,
        indirect_significant,
        direct_significant,
        total_significant,
        effect_direction_consistent,
        mediation_classification,
        classification_note,
        mediator_model_r_squared: mediator_fit.r_squared,
        outcome_model_r_squared: outcome_fit.r_squared,
        total_model_r_squared: total_fit.r_squared,
        warnings,
    })
}

fn validate_inputs(
    x: &[f64],
    mediator: &[f64],
    y: &[f64],
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
    bootstrap_samples: usize,
    ci_level: f64,
) -> Result<(), String> {
    if n < 4 {
        return Err("simple_mediation_impl: need at least 4 observations".to_string());
    }
    if x.len() != n || mediator.len() != n || y.len() != n {
        return Err("simple_mediation_impl: x, mediator, and y lengths must equal n".to_string());
    }
    if covariates.len() != n * covariate_count {
        return Err("simple_mediation_impl: covariates length must equal n * covariate_count".to_string());
    }
    if bootstrap_samples == 0 {
        return Err("simple_mediation_impl: bootstrap_samples must be > 0".to_string());
    }
    if !(ci_level > 0.0 && ci_level < 1.0) {
        return Err("simple_mediation_impl: ci_level must be in (0, 1)".to_string());
    }
    if x.iter().chain(mediator.iter()).chain(y.iter()).any(|v| !v.is_finite()) {
        return Err("simple_mediation_impl: x, mediator, and y must contain only finite values".to_string());
    }
    if covariates.iter().any(|v| !v.is_finite()) {
        return Err("simple_mediation_impl: covariates must contain only finite values".to_string());
    }

    let mediator_params = 2 + covariate_count;
    let outcome_params = 3 + covariate_count;
    if n <= mediator_params || n <= outcome_params {
        return Err(format!(
            "simple_mediation_impl: need n > number of parameters. Got n={}, mediator_params={}, outcome_params={}",
            n, mediator_params, outcome_params
        ));
    }
    Ok(())
}

fn build_design_matrix(
    x: &[f64],
    mediator: Option<&[f64]>,
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
) -> Vec<f64> {
    let extra = if mediator.is_some() { 1 } else { 0 };
    let m = 2 + covariate_count + extra;
    let mut out = Vec::with_capacity(n * m);

    for i in 0..n {
        out.push(1.0);
        out.push(x[i]);
        if let Some(mediator_col) = mediator {
            out.push(mediator_col[i]);
        }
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

fn bootstrap_indirect_effect(
    x: &[f64],
    mediator: &[f64],
    y: &[f64],
    covariates: &[f64],
    n: usize,
    covariate_count: usize,
    bootstrap_samples: usize,
    ci_level: f64,
    seed: Option<u64>,
    indirect_point: f64,
) -> Result<(IndirectEffectEstimate, Vec<String>), String> {
    let mut rng = XorShift64::new(seed.unwrap_or(0x9E37_79B9_7F4A_7C15));
    let mut draws = Vec::with_capacity(bootstrap_samples);
    let mut warnings = Vec::new();
    let mut failures = 0usize;

    for _ in 0..bootstrap_samples {
        let mut x_boot = Vec::with_capacity(n);
        let mut mediator_boot = Vec::with_capacity(n);
        let mut y_boot = Vec::with_capacity(n);
        let mut covariates_boot = Vec::with_capacity(n * covariate_count);

        for _ in 0..n {
            let idx = rng.next_usize(n);
            x_boot.push(x[idx]);
            mediator_boot.push(mediator[idx]);
            y_boot.push(y[idx]);
            for j in 0..covariate_count {
                covariates_boot.push(covariates[idx * covariate_count + j]);
            }
        }

        let mediator_design = build_design_matrix(&x_boot, None, &covariates_boot, n, covariate_count);
        let outcome_design = build_design_matrix(&x_boot, Some(&mediator_boot), &covariates_boot, n, covariate_count);

        let mediator_fit = match ols_regression_adv_impl(
            mediator_boot,
            mediator_design,
            n,
            2 + covariate_count,
            false,
            ci_level,
        ) {
            Ok(v) => v,
            Err(_) => {
                failures += 1;
                continue;
            }
        };
        let outcome_fit = match ols_regression_adv_impl(
            y_boot,
            outcome_design,
            n,
            3 + covariate_count,
            false,
            ci_level,
        ) {
            Ok(v) => v,
            Err(_) => {
                failures += 1;
                continue;
            }
        };

        let a = mediator_fit.coefficients.get(1).copied();
        let b = outcome_fit.coefficients.get(2).copied();
        if let (Some(a_hat), Some(b_hat)) = (a, b) {
            if a_hat.is_finite() && b_hat.is_finite() {
                draws.push(a_hat * b_hat);
            } else {
                failures += 1;
            }
        } else {
            failures += 1;
        }
    }

    if draws.len() < 100 {
        return Err(format!(
            "simple_mediation_impl: bootstrap produced too few valid resamples ({})",
            draws.len()
        ));
    }

    if failures > 0 {
        warnings.push(format!(
            "{} bootstrap resamples were discarded because the fitted model failed or produced invalid coefficients.",
            failures
        ));
    }

    draws.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let alpha = 1.0 - ci_level;
    let lower = percentile_sorted(&draws, alpha / 2.0);
    let upper = percentile_sorted(&draws, 1.0 - alpha / 2.0);
    let mean = draws.iter().sum::<f64>() / draws.len() as f64;
    let variance = if draws.len() > 1 {
        draws
            .iter()
            .map(|v| {
                let d = *v - mean;
                d * d
            })
            .sum::<f64>()
            / (draws.len() - 1) as f64
    } else {
        0.0
    };

    Ok((
        IndirectEffectEstimate {
            estimate: indirect_point,
            ci_level,
            ci_lower: lower,
            ci_upper: upper,
            bootstrap_samples_requested: bootstrap_samples,
            bootstrap_samples_used: draws.len(),
            bootstrap_mean: mean,
            bootstrap_std_error: variance.sqrt(),
        },
        warnings,
    ))
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let p_clamped = p.clamp(0.0, 1.0);
    let rank = p_clamped * (sorted.len() - 1) as f64;
    let lo = rank.floor() as usize;
    let hi = rank.ceil() as usize;
    if lo == hi {
        sorted[lo]
    } else {
        let w = rank - lo as f64;
        sorted[lo] * (1.0 - w) + sorted[hi] * w
    }
}

fn is_indirect_significant(indirect: &IndirectEffectEstimate) -> bool {
    indirect.ci_lower.is_finite()
        && indirect.ci_upper.is_finite()
        && indirect.ci_lower * indirect.ci_upper > 0.0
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

fn classify_mediation(
    indirect_significant: bool,
    direct_significant: bool,
    effect_direction_consistent: Option<bool>,
) -> (String, String) {
    if !indirect_significant {
        return (
            "no_evidence".to_string(),
            "No clear evidence of mediation because the bootstrap confidence interval for the indirect effect includes 0.".to_string(),
        );
    }

    if !direct_significant {
        return (
            "indirect_only".to_string(),
            "Indirect-only mediation: the indirect effect is supported, while the direct effect is not clearly different from 0. This pattern is often described as full mediation, but should be treated as a diagnostic label rather than definitive proof.".to_string(),
        );
    }

    match effect_direction_consistent {
        Some(true) => (
            "complementary_partial".to_string(),
            "Complementary partial mediation: both indirect and direct effects are supported and they point in the same direction.".to_string(),
        ),
        Some(false) => (
            "competitive_partial".to_string(),
            "Competitive partial mediation: both indirect and direct effects are supported, but they point in opposite directions.".to_string(),
        ),
        None => (
            "indirect_supported".to_string(),
            "The indirect effect is supported, but the direction relationship between indirect and direct effects could not be classified reliably.".to_string(),
        ),
    }
}

struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        let state = if seed == 0 { 0xA076_1D64_78BD_642F } else { seed };
        Self { state }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        (self.next_u64() % upper as u64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::simple_mediation_impl;

    #[test]
    fn simple_mediation_runs_and_returns_ordered_ci() {
        let n = 12usize;
        let x = vec![-2.0, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, 2.0, -1.2, 0.8, 1.8];
        let mediator_noise = [0.05, -0.02, 0.03, -0.04, 0.01, 0.00, -0.03, 0.04, -0.01, 0.02, -0.02, 0.03];
        let outcome_noise = [0.03, -0.01, 0.02, -0.02, 0.00, 0.01, -0.01, 0.02, -0.03, 0.01, -0.02, 0.02];
        let mediator: Vec<f64> = x
            .iter()
            .zip(mediator_noise.iter())
            .map(|(v, e)| 0.7 * v + 0.2 + e)
            .collect();
        let y: Vec<f64> = x
            .iter()
            .zip(mediator.iter())
            .zip(outcome_noise.iter())
            .map(|((xv, mv), e)| 0.3 * xv + 0.6 * mv + 0.1 + e)
            .collect();

        let result = simple_mediation_impl(
            x,
            mediator,
            y,
            vec![],
            n,
            0,
            200,
            0.95,
            Some(123),
        )
        .expect("mediation should fit");

        assert!(result.path_a.estimate.is_finite());
        assert!(result.path_b.estimate.is_finite());
        assert!(result.indirect_effect.ci_lower <= result.indirect_effect.ci_upper);
        assert_eq!(result.sample_size, n);
    }
}
