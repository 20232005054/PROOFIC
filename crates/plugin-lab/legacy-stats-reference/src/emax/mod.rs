use levenberg_marquardt::{LeastSquaresProblem, LevenbergMarquardt};
use nalgebra::{Dyn, OMatrix, OVector, Owned};
use serde::Serialize;
use statrs::distribution::{ContinuousCDF, StudentsT};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct EmaxParameters {
    pub e0: f64,
    pub emax: f64,
    pub ed50: f64,
    pub gamma: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EmaxParameterInference {
    pub name: String,
    pub estimate: f64,
    pub std_error: f64,
    pub statistic: f64,
    pub p_value: f64,
    pub ci_lower: f64,
    pub ci_upper: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EmaxFitResult {
    pub include_e0: bool,
    pub include_gamma: bool,
    pub converged: bool,
    pub objective_function: f64,
    pub parameters: EmaxParameters,
    pub fitted_values: Vec<f64>,
    pub residuals: Vec<f64>,
    pub rss: f64,
    pub rmse: f64,
    pub r_squared: f64,
    pub residual_df: usize,
    pub parameter_inference: Vec<EmaxParameterInference>,
}

#[derive(Clone)]
struct EmaxProblem {
    x: Vec<f64>,
    y: Vec<f64>,
    include_e0: bool,
    include_gamma: bool,
    params: OVector<f64, Dyn>,
}

impl EmaxProblem {
    fn actual_parameters(&self) -> EmaxParameters {
        decode_parameters(&self.params, self.include_e0, self.include_gamma)
    }
}

impl LeastSquaresProblem<f64, Dyn, Dyn> for EmaxProblem {
    type ParameterStorage = Owned<f64, Dyn>;
    type ResidualStorage = Owned<f64, Dyn>;
    type JacobianStorage = Owned<f64, Dyn, Dyn>;

    fn set_params(&mut self, params: &OVector<f64, Dyn>) {
        self.params = params.clone();
    }

    fn params(&self) -> OVector<f64, Dyn> {
        self.params.clone()
    }

    fn residuals(&self) -> Option<OVector<f64, Dyn>> {
        let p = self.actual_parameters();
        let residuals = self
            .x
            .iter()
            .zip(self.y.iter())
            .map(|(&x, &y)| y - predict_emax(x, p.e0, p.emax, p.ed50, p.gamma))
            .collect::<Vec<_>>();
        Some(OVector::<f64, Dyn>::from_vec(residuals))
    }

    fn jacobian(&self) -> Option<OMatrix<f64, Dyn, Dyn>> {
        let p = self.actual_parameters();
        let rows = self.x.len();
        let cols = self.params.len();
        let mut jacobian = OMatrix::<f64, Dyn, Dyn>::zeros(rows, cols);

        for (i, &x) in self.x.iter().enumerate() {
            let curve_fraction = hill_fraction(x, p.ed50, p.gamma);

            let mut col = 0usize;

            if self.include_e0 {
                jacobian[(i, col)] = -1.0;
                col += 1;
            }

            jacobian[(i, col)] = -curve_fraction;
            col += 1;

            let d_fraction_d_log_ed50 = hill_fraction_d_log_ed50(x, p.ed50, p.gamma);
            jacobian[(i, col)] = -(p.emax * d_fraction_d_log_ed50);
            col += 1;

            if self.include_gamma {
                let d_fraction_d_log_gamma = hill_fraction_d_log_gamma(x, p.ed50, p.gamma);
                jacobian[(i, col)] = -(p.emax * d_fraction_d_log_gamma);
            }
        }

        Some(jacobian)
    }
}

pub fn fit_emax_impl(
    x: Vec<f64>,
    y: Vec<f64>,
    include_e0: bool,
    include_gamma: bool,
) -> Result<EmaxFitResult, String> {
    validate_inputs(&x, &y, include_e0, include_gamma)?;

    let initial = initial_guess(&x, &y, include_e0, include_gamma);
    let problem = EmaxProblem {
        x: x.clone(),
        y: y.clone(),
        include_e0,
        include_gamma,
        params: initial,
    };

    let (problem, report) = LevenbergMarquardt::new().minimize(problem);
    let fitted_parameters = problem.actual_parameters();

    let fitted_values = x
        .iter()
        .map(|&dose| {
            predict_emax(
                dose,
                fitted_parameters.e0,
                fitted_parameters.emax,
                fitted_parameters.ed50,
                fitted_parameters.gamma,
            )
        })
        .collect::<Vec<_>>();
    let residuals = y
        .iter()
        .zip(fitted_values.iter())
        .map(|(&obs, &fit)| obs - fit)
        .collect::<Vec<_>>();

    let rss = residuals.iter().map(|r| r * r).sum::<f64>();
    let rmse = (rss / y.len() as f64).sqrt();
    let parameter_count = problem.params.len();
    let residual_df = y.len().saturating_sub(parameter_count);
    let mean_y = y.iter().sum::<f64>() / y.len() as f64;
    let tss = y.iter().map(|value| (value - mean_y).powi(2)).sum::<f64>();
    let r_squared = if tss.abs() <= f64::EPSILON {
        1.0
    } else {
        1.0 - rss / tss
    };
    let parameter_inference = compute_parameter_inference(
        &problem,
        &fitted_parameters,
        rss,
        residual_df,
    );

    Ok(EmaxFitResult {
        include_e0,
        include_gamma,
        converged: report.termination.was_successful(),
        objective_function: report.objective_function,
        parameters: fitted_parameters,
        fitted_values,
        residuals,
        rss,
        rmse,
        r_squared,
        residual_df,
        parameter_inference,
    })
}

fn compute_parameter_inference(
    problem: &EmaxProblem,
    fitted_parameters: &EmaxParameters,
    rss: f64,
    residual_df: usize,
) -> Vec<EmaxParameterInference> {
    let Some(jacobian) = problem.jacobian() else {
        return fallback_parameter_inference(problem, fitted_parameters);
    };

    let sigma2 = if residual_df > 0 {
        rss / residual_df as f64
    } else {
        f64::NAN
    };
    if !sigma2.is_finite() {
        return fallback_parameter_inference(problem, fitted_parameters);
    }

    let jtj = jacobian.transpose() * jacobian;
    let Some(cov_transformed) = jtj.try_inverse().map(|inv| inv * sigma2) else {
        return fallback_parameter_inference(problem, fitted_parameters);
    };

    let mut rows = Vec::with_capacity(problem.params.len());
    let maybe_t = if residual_df > 0 {
        StudentsT::new(0.0, 1.0, residual_df as f64).ok()
    } else {
        None
    };
    let crit = maybe_t
        .as_ref()
        .map(|dist| dist.inverse_cdf(0.975))
        .filter(|value| value.is_finite())
        .unwrap_or(1.959963984540054);

    let mut idx = 0usize;
    if problem.include_e0 {
        rows.push(build_inference_row(
            "E0",
            fitted_parameters.e0,
            cov_transformed[(idx, idx)],
            crit,
            maybe_t.as_ref(),
        ));
        idx += 1;
    }

    rows.push(build_inference_row(
        "Emax",
        fitted_parameters.emax,
        cov_transformed[(idx, idx)],
        crit,
        maybe_t.as_ref(),
    ));
    idx += 1;

    rows.push(build_positive_scale_inference_row(
        "ED50",
        fitted_parameters.ed50,
        cov_transformed[(idx, idx)],
        crit,
        maybe_t.as_ref(),
    ));
    idx += 1;

    if problem.include_gamma {
        rows.push(build_positive_scale_inference_row(
            "Gamma",
            fitted_parameters.gamma,
            cov_transformed[(idx, idx)],
            crit,
            maybe_t.as_ref(),
        ));
    }

    rows
}

fn fallback_parameter_inference(
    problem: &EmaxProblem,
    fitted_parameters: &EmaxParameters,
) -> Vec<EmaxParameterInference> {
    let mut rows = Vec::with_capacity(problem.params.len());
    if problem.include_e0 {
        rows.push(empty_inference_row("E0", fitted_parameters.e0));
    }
    rows.push(empty_inference_row("Emax", fitted_parameters.emax));
    rows.push(empty_inference_row("ED50", fitted_parameters.ed50));
    if problem.include_gamma {
        rows.push(empty_inference_row("Gamma", fitted_parameters.gamma));
    }
    rows
}

fn empty_inference_row(name: &str, estimate: f64) -> EmaxParameterInference {
    EmaxParameterInference {
        name: name.to_string(),
        estimate,
        std_error: f64::NAN,
        statistic: f64::NAN,
        p_value: f64::NAN,
        ci_lower: f64::NAN,
        ci_upper: f64::NAN,
    }
}

fn build_inference_row(
    name: &str,
    estimate: f64,
    variance: f64,
    crit: f64,
    t_dist: Option<&StudentsT>,
) -> EmaxParameterInference {
    let std_error = variance.max(0.0).sqrt();
    let statistic = if std_error > 0.0 { estimate / std_error } else { f64::NAN };
    let p_value = two_sided_p_value(statistic, t_dist);
    let margin = crit * std_error;

    EmaxParameterInference {
        name: name.to_string(),
        estimate,
        std_error,
        statistic,
        p_value,
        ci_lower: estimate - margin,
        ci_upper: estimate + margin,
    }
}

fn build_positive_scale_inference_row(
    name: &str,
    estimate: f64,
    log_variance: f64,
    crit: f64,
    t_dist: Option<&StudentsT>,
) -> EmaxParameterInference {
    let log_se = log_variance.max(0.0).sqrt();
    let std_error = estimate.abs() * log_se;
    let statistic = if std_error > 0.0 { estimate / std_error } else { f64::NAN };
    let p_value = two_sided_p_value(statistic, t_dist);
    let ci_lower = (estimate.ln() - crit * log_se).exp();
    let ci_upper = (estimate.ln() + crit * log_se).exp();

    EmaxParameterInference {
        name: name.to_string(),
        estimate,
        std_error,
        statistic,
        p_value,
        ci_lower,
        ci_upper,
    }
}

fn two_sided_p_value(statistic: f64, t_dist: Option<&StudentsT>) -> f64 {
    if !statistic.is_finite() {
        return f64::NAN;
    }
    match t_dist {
        Some(dist) => 2.0 * (1.0 - dist.cdf(statistic.abs())),
        None => f64::NAN,
    }
}

fn validate_inputs(
    x: &[f64],
    y: &[f64],
    include_e0: bool,
    include_gamma: bool,
) -> Result<(), String> {
    if x.len() != y.len() {
        return Err("fit_emax_impl: x and y must have the same length".to_string());
    }
    if x.is_empty() {
        return Err("fit_emax_impl: x and y must not be empty".to_string());
    }

    let parameter_count = 2 + usize::from(include_e0) + usize::from(include_gamma);
    if x.len() <= parameter_count {
        return Err(format!(
            "fit_emax_impl: need more observations than free parameters (n={}, p={parameter_count})",
            x.len()
        ));
    }

    if x.iter().any(|value| !value.is_finite()) || y.iter().any(|value| !value.is_finite()) {
        return Err("fit_emax_impl: x and y must contain only finite values".to_string());
    }
    if x.iter().any(|&value| value < 0.0) {
        return Err("fit_emax_impl: dose values must be >= 0".to_string());
    }
    if x.iter().all(|&value| value <= 0.0) {
        return Err("fit_emax_impl: at least one dose must be > 0".to_string());
    }

    Ok(())
}

fn initial_guess(
    x: &[f64],
    y: &[f64],
    include_e0: bool,
    include_gamma: bool,
) -> OVector<f64, Dyn> {
    let min_x = x
        .iter()
        .copied()
        .fold(f64::INFINITY, |acc, value| acc.min(value));
    let max_x = x
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, |acc, value| acc.max(value));
    let min_y = y
        .iter()
        .copied()
        .fold(f64::INFINITY, |acc, value| acc.min(value));
    let max_y = y
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, |acc, value| acc.max(value));

    let e0_guess = if include_e0 {
        x.iter()
            .zip(y.iter())
            .filter_map(|(&dose, &response)| {
                if (dose - min_x).abs() <= 1e-12 {
                    Some(response)
                } else {
                    None
                }
            })
            .reduce(|acc, value| acc + value)
            .map(|sum| {
                let count = x.iter().filter(|&&dose| (dose - min_x).abs() <= 1e-12).count().max(1);
                sum / count as f64
            })
            .unwrap_or(min_y)
    } else {
        0.0
    };

    let range = max_y - min_y;
    let emax_guess = {
        let base = max_y - e0_guess;
        if base.abs() > 1e-8 {
            base
        } else if range.abs() > 1e-8 {
            range
        } else {
            1.0
        }
    };

    let positive_x = x
        .iter()
        .copied()
        .filter(|value| *value > 0.0)
        .collect::<Vec<_>>();
    let ed50_guess = if positive_x.is_empty() {
        1.0
    } else {
        let mut sorted = positive_x;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        sorted[sorted.len() / 2].max(1e-6)
    };

    let mut values = Vec::with_capacity(2 + usize::from(include_e0) + usize::from(include_gamma));
    if include_e0 {
        values.push(e0_guess);
    }
    values.push(emax_guess);
    values.push(ed50_guess.ln());
    if include_gamma {
        values.push(0.0);
    }

    if max_x <= min_x && include_gamma {
        let last = values.len() - 1;
        values[last] = 0.0;
    }

    OVector::<f64, Dyn>::from_vec(values)
}

fn decode_parameters(params: &OVector<f64, Dyn>, include_e0: bool, include_gamma: bool) -> EmaxParameters {
    let mut idx = 0usize;
    let e0 = if include_e0 {
        let value = params[idx];
        idx += 1;
        value
    } else {
        0.0
    };

    let emax = params[idx];
    idx += 1;

    let ed50 = params[idx].exp().max(1e-12);
    idx += 1;

    let gamma = if include_gamma {
        params[idx].exp().max(1e-12)
    } else {
        1.0
    };

    EmaxParameters {
        e0,
        emax,
        ed50,
        gamma,
    }
}

fn predict_emax(x: f64, e0: f64, emax: f64, ed50: f64, gamma: f64) -> f64 {
    e0 + emax * hill_fraction(x, ed50, gamma)
}

fn hill_fraction(x: f64, ed50: f64, gamma: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }

    let x_pow = x.powf(gamma);
    let ed50_pow = ed50.powf(gamma);
    x_pow / (ed50_pow + x_pow)
}

fn hill_fraction_d_log_ed50(x: f64, ed50: f64, gamma: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }

    let x_pow = x.powf(gamma);
    let ed50_pow = ed50.powf(gamma);
    let denom = (ed50_pow + x_pow).powi(2);
    -(gamma * ed50_pow * x_pow) / denom
}

fn hill_fraction_d_log_gamma(x: f64, ed50: f64, gamma: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }

    let ln_x = x.ln();
    let ln_ed50 = ed50.ln();
    let x_pow = x.powf(gamma);
    let ed50_pow = ed50.powf(gamma);
    let denom = (ed50_pow + x_pow).powi(2);
    gamma * x_pow * ed50_pow * (ln_x - ln_ed50) / denom
}

#[cfg(test)]
mod tests {
    use super::fit_emax_impl;

    #[test]
    fn fits_emax_without_e0_or_gamma() {
        let x = vec![0.0, 1.0, 2.0, 4.0, 8.0, 16.0];
        let y = x
            .iter()
            .map(|&dose| 10.0 * dose / (4.0 + dose))
            .collect::<Vec<_>>();

        let result = fit_emax_impl(x, y, false, false).unwrap();

        assert!(result.converged);
        assert!((result.parameters.e0 - 0.0).abs() < 1e-8);
        assert!((result.parameters.emax - 10.0).abs() < 1e-4);
        assert!((result.parameters.ed50 - 4.0).abs() < 1e-4);
        assert!((result.parameters.gamma - 1.0).abs() < 1e-8);
    }

    #[test]
    fn fits_sigmoid_emax_with_e0_and_gamma() {
        let x: Vec<f64> = vec![0.0, 0.5, 1.0, 2.0, 4.0, 8.0, 12.0];
        let y = x
            .iter()
            .map(|&dose| {
                let gamma = 2.0_f64;
                let x_pow = if dose <= 0.0 { 0.0 } else { dose.powf(gamma) };
                let ed50_pow = 3.0f64.powf(gamma);
                2.5 + 8.0 * x_pow / (ed50_pow + x_pow)
            })
            .collect::<Vec<_>>();

        let result = fit_emax_impl(x, y, true, true).unwrap();

        assert!(result.converged);
        assert!((result.parameters.e0 - 2.5).abs() < 1e-3);
        assert!((result.parameters.emax - 8.0).abs() < 1e-3);
        assert!((result.parameters.ed50 - 3.0).abs() < 1e-3);
        assert!((result.parameters.gamma - 2.0).abs() < 1e-3);
    }

    #[test]
    fn rejects_negative_dose() {
        let x = vec![0.0, -1.0, 2.0, 4.0];
        let y = vec![0.0, 1.0, 2.0, 3.0];

        let err = fit_emax_impl(x, y, false, false).unwrap_err();
        assert!(err.contains("dose values must be >= 0"));
    }
}
