use ndarray::{Array1, Array2};
use statrs::distribution::{ChiSquared, ContinuousCDF};

use crate::cox_regression::{CoxData, CoxResult, SortedIndices, TimeTransform, TiesMethod};

#[derive(Debug, Clone)]
struct EventGroup {
    time: f64,
    event_indices: Vec<usize>,
    risk_set_start: usize,
}

fn transform_time_value(time: f64, transform: TimeTransform) -> Result<f64, String> {
    match transform {
        TimeTransform::Time => Ok(time),
        TimeTransform::LogTime => {
            if time <= 0.0 {
                Err(format!("log_time requires positive event time, got {}", time))
            } else {
                Ok(time.ln())
            }
        }
    }
}

fn interaction_name(base_name: &str, transform: TimeTransform) -> String {
    match transform {
        TimeTransform::Time => format!("{} × time", base_name),
        TimeTransform::LogTime => format!("{} × log(time)", base_name),
    }
}

fn build_variable_names(
    p: usize,
    interaction_indices: &[usize],
    transform: TimeTransform,
    variable_names: Option<&[String]>,
) -> Vec<String> {
    let mut names = if let Some(input_names) = variable_names {
        input_names.to_vec()
    } else {
        (0..p).map(|i| format!("X{}", i + 1)).collect()
    };

    for &base_idx in interaction_indices {
        let base_name = names
            .get(base_idx)
            .cloned()
            .unwrap_or_else(|| format!("X{}", base_idx + 1));
        names.push(interaction_name(&base_name, transform));
    }

    names
}

fn group_events(data: &CoxData, sorted: &SortedIndices) -> Vec<EventGroup> {
    let mut groups = Vec::new();
    let n = data.n_samples();

    let mut i = 0usize;
    while i < n {
        let idx = sorted.indices[i];
        if data.event[idx] == 0 {
            i += 1;
            continue;
        }

        let current_time = data.time[idx];
        let mut event_indices = vec![idx];
        let mut j = i + 1;
        while j < n {
            let next_idx = sorted.indices[j];
            if data.event[next_idx] == 1 && (data.time[next_idx] - current_time).abs() < 1e-10 {
                event_indices.push(next_idx);
                j += 1;
            } else {
                break;
            }
        }

        groups.push(EventGroup {
            time: current_time,
            event_indices,
            risk_set_start: i,
        });
        i = j;
    }

    groups
}

fn augmented_covariate_vector(
    data: &CoxData,
    row: usize,
    interaction_indices: &[usize],
    transform_value: f64,
) -> Vec<f64> {
    let p = data.n_covariates();
    let mut values = Vec::with_capacity(p + interaction_indices.len());

    for j in 0..p {
        values.push(data.covariates[[row, j]]);
    }
    for &base_idx in interaction_indices {
        values.push(data.covariates[[row, base_idx]] * transform_value);
    }

    values
}

fn row_linear_predictor(beta: &Array1<f64>, values: &[f64]) -> f64 {
    beta.iter()
        .zip(values.iter())
        .map(|(b, x)| b * x)
        .sum()
}

fn compute_dynamic_risk_set_statistics(
    data: &CoxData,
    beta: &Array1<f64>,
    interaction_indices: &[usize],
    transform_value: f64,
    risk_set: &[usize],
) -> (f64, Array1<f64>, Array2<f64>) {
    let q = beta.len();
    let mut s0 = 0.0;
    let mut s1 = Array1::<f64>::zeros(q);
    let mut s2 = Array2::<f64>::zeros((q, q));

    for &row in risk_set {
        let values = augmented_covariate_vector(data, row, interaction_indices, transform_value);
        let risk = row_linear_predictor(beta, &values).exp();
        s0 += risk;

        for j in 0..q {
            s1[j] += values[j] * risk;
        }
        for j1 in 0..q {
            for j2 in 0..q {
                s2[[j1, j2]] += values[j1] * values[j2] * risk;
            }
        }
    }

    (s0, s1, s2)
}

fn compute_dynamic_event_statistics(
    data: &CoxData,
    beta: &Array1<f64>,
    interaction_indices: &[usize],
    transform_value: f64,
    event_indices: &[usize],
) -> (f64, Array1<f64>) {
    let q = beta.len();
    let mut d0 = 0.0;
    let mut d1 = Array1::<f64>::zeros(q);

    for &row in event_indices {
        let values = augmented_covariate_vector(data, row, interaction_indices, transform_value);
        let risk = row_linear_predictor(beta, &values).exp();
        d0 += risk;
        for j in 0..q {
            d1[j] += values[j] * risk;
        }
    }

    (d0, d1)
}

fn compute_dynamic_breslow_contribution(
    data: &CoxData,
    beta: &Array1<f64>,
    interaction_indices: &[usize],
    event_group: &EventGroup,
    sorted: &SortedIndices,
    n: usize,
    transform: TimeTransform,
) -> Result<(Array1<f64>, Array2<f64>, f64), String> {
    let q = beta.len();
    let transform_value = transform_time_value(event_group.time, transform)?;
    let risk_set: Vec<usize> = (event_group.risk_set_start..n).map(|j| sorted.indices[j]).collect();
    let (s0, s1, s2) =
        compute_dynamic_risk_set_statistics(data, beta, interaction_indices, transform_value, &risk_set);

    if s0 <= 0.0 {
        return Err(format!("non-positive risk set sum at event time {}", event_group.time));
    }

    let mut gradient = Array1::<f64>::zeros(q);
    let mut hessian = Array2::<f64>::zeros((q, q));
    let mut log_likelihood = 0.0;

    for &event_idx in &event_group.event_indices {
        let event_values = augmented_covariate_vector(data, event_idx, interaction_indices, transform_value);
        let event_lp = row_linear_predictor(beta, &event_values);

        for j in 0..q {
            gradient[j] += event_values[j] - s1[j] / s0;
        }
        log_likelihood += event_lp - s0.ln();
    }

    let d = event_group.event_indices.len() as f64;
    for j1 in 0..q {
        for j2 in 0..q {
            let term = s2[[j1, j2]] / s0 - (s1[j1] / s0) * (s1[j2] / s0);
            hessian[[j1, j2]] -= d * term;
        }
    }

    Ok((gradient, hessian, log_likelihood))
}

fn compute_dynamic_efron_contribution(
    data: &CoxData,
    beta: &Array1<f64>,
    interaction_indices: &[usize],
    event_group: &EventGroup,
    sorted: &SortedIndices,
    n: usize,
    transform: TimeTransform,
) -> Result<(Array1<f64>, Array2<f64>, f64), String> {
    let q = beta.len();
    let transform_value = transform_time_value(event_group.time, transform)?;
    let risk_set: Vec<usize> = (event_group.risk_set_start..n).map(|j| sorted.indices[j]).collect();
    let (s0, s1, s2) =
        compute_dynamic_risk_set_statistics(data, beta, interaction_indices, transform_value, &risk_set);
    let (d0, d1) = compute_dynamic_event_statistics(
        data,
        beta,
        interaction_indices,
        transform_value,
        &event_group.event_indices,
    );

    if s0 <= 0.0 {
        return Err(format!("non-positive risk set sum at event time {}", event_group.time));
    }
    if d0 <= 0.0 {
        return Err(format!("non-positive event risk sum at event time {}", event_group.time));
    }

    let d = event_group.event_indices.len() as f64;
    let mut gradient = Array1::<f64>::zeros(q);
    let mut hessian = Array2::<f64>::zeros((q, q));
    let mut log_likelihood = 0.0;

    for k in 0..(d as usize) {
        let k_f64 = k as f64;
        let s0_adj = s0 - (k_f64 / d) * d0;
        if s0_adj <= 0.0 {
            return Err(format!("non-positive adjusted risk sum at event time {}", event_group.time));
        }

        let mut s1_adj = s1.clone();
        for j in 0..q {
            s1_adj[j] -= (k_f64 / d) * d1[j];
        }

        let event_idx = event_group.event_indices[k];
        let event_values = augmented_covariate_vector(data, event_idx, interaction_indices, transform_value);
        let event_lp = row_linear_predictor(beta, &event_values);

        for j in 0..q {
            gradient[j] += event_values[j] - s1_adj[j] / s0_adj;
        }
        log_likelihood += event_lp - s0_adj.ln();

        if k == (d as usize) / 2 {
            let mid_k = (d - 1.0) / 2.0;
            let s0_mid = s0 - (mid_k / d) * d0;
            if s0_mid <= 0.0 {
                return Err(format!("non-positive midpoint risk sum at event time {}", event_group.time));
            }

            let mut s1_mid = s1.clone();
            let mut s2_mid = s2.clone();
            for j in 0..q {
                s1_mid[j] -= (mid_k / d) * d1[j];
            }
            for j1 in 0..q {
                for j2 in 0..q {
                    let d2_term = d1[j1] * d1[j2] / d0;
                    s2_mid[[j1, j2]] -= (mid_k / d) * d2_term;
                }
            }

            for j1 in 0..q {
                for j2 in 0..q {
                    let term = s2_mid[[j1, j2]] / s0_mid - (s1_mid[j1] / s0_mid) * (s1_mid[j2] / s0_mid);
                    hessian[[j1, j2]] -= d * term;
                }
            }
        }
    }

    Ok((gradient, hessian, log_likelihood))
}

fn chi_square_p_value(chi_square: f64, df: usize) -> f64 {
    if chi_square < 0.0 || df == 0 {
        return 1.0;
    }
    match ChiSquared::new(df as f64) {
        Ok(dist) => 1.0 - dist.cdf(chi_square),
        Err(_) => 1.0,
    }
}

fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

fn erf(x: f64) -> f64 {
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

fn compute_inference(
    beta: &Array1<f64>,
    hessian: &Array2<f64>,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>), String> {
    let q = beta.len();
    let hessian_na = nalgebra::DMatrix::from_iterator(q, q, hessian.iter().cloned());
    let cov_matrix = match hessian_na.try_inverse() {
        Some(inv) => -inv,
        None => return Err("Failed to invert Hessian for inference".to_string()),
    };

    let mut std_errors = Vec::with_capacity(q);
    let mut z_values = Vec::with_capacity(q);
    let mut p_values = Vec::with_capacity(q);
    let mut hazard_ratios = Vec::with_capacity(q);
    let mut hr_ci_lower = Vec::with_capacity(q);
    let mut hr_ci_upper = Vec::with_capacity(q);

    for i in 0..q {
        let se = cov_matrix[(i, i)].sqrt();
        std_errors.push(se);

        let z = beta[i] / se;
        z_values.push(z);
        p_values.push(2.0 * (1.0 - normal_cdf(z.abs())));

        let hr = beta[i].exp();
        hazard_ratios.push(hr);
        hr_ci_lower.push((beta[i] - 1.96 * se).exp());
        hr_ci_upper.push((beta[i] + 1.96 * se).exp());
    }

    Ok((std_errors, z_values, p_values, hazard_ratios, hr_ci_lower, hr_ci_upper))
}

fn compute_null_log_likelihood(data: &CoxData, sorted: &SortedIndices) -> f64 {
    let mut log_lik = 0.0;
    for i in 0..data.n_samples() {
        let idx = sorted.indices[i];
        if data.event[idx] == 0 {
            continue;
        }
        log_lik += -((data.n_samples() - i) as f64).ln();
    }
    log_lik
}

fn compute_score_test(
    data: &CoxData,
    sorted: &SortedIndices,
    interaction_indices: &[usize],
    transform: TimeTransform,
) -> Result<(f64, f64), String> {
    let q = data.n_covariates() + interaction_indices.len();
    let event_groups = group_events(data, sorted);
    let zero_beta = Array1::<f64>::zeros(q);
    let mut score = Array1::<f64>::zeros(q);
    let mut information = Array2::<f64>::zeros((q, q));
    let n = data.n_samples();

    for event_group in &event_groups {
        let transform_value = transform_time_value(event_group.time, transform)?;
        let risk_set: Vec<usize> = (event_group.risk_set_start..n).map(|j| sorted.indices[j]).collect();
        let (s0, s1, s2) =
            compute_dynamic_risk_set_statistics(data, &zero_beta, interaction_indices, transform_value, &risk_set);
        if s0 <= 0.0 {
            return Err(format!("non-positive risk set sum at event time {}", event_group.time));
        }

        for &event_idx in &event_group.event_indices {
            let event_values = augmented_covariate_vector(data, event_idx, interaction_indices, transform_value);
            for j in 0..q {
                score[j] += event_values[j] - s1[j] / s0;
            }
        }

        let d = event_group.event_indices.len() as f64;
        for j1 in 0..q {
            for j2 in 0..q {
                let term = s2[[j1, j2]] / s0 - (s1[j1] / s0) * (s1[j2] / s0);
                information[[j1, j2]] += d * term;
            }
        }
    }

    let info_na = nalgebra::DMatrix::from_iterator(q, q, information.iter().cloned());
    let info_inv = match info_na.try_inverse() {
        Some(inv) => inv,
        None => return Err("Score test information matrix is singular".to_string()),
    };
    let score_na = nalgebra::DVector::from_iterator(q, score.iter().cloned());
    let score_stat = score_na.dot(&(info_inv * &score_na));
    Ok((score_stat, chi_square_p_value(score_stat, q)))
}

fn compute_concordance_index(
    data: &CoxData,
    beta: &Array1<f64>,
    interaction_indices: &[usize],
    transform: TimeTransform,
) -> Result<f64, String> {
    let n = data.n_samples();
    let mut concordant = 0.0;
    let mut discordant = 0.0;
    let mut tied = 0.0;

    for i in 0..n {
        if data.event[i] == 0 {
            continue;
        }

        let transform_value = transform_time_value(data.time[i], transform)?;
        let values_i = augmented_covariate_vector(data, i, interaction_indices, transform_value);
        let risk_i = row_linear_predictor(beta, &values_i);

        for j in 0..n {
            if i == j || data.time[j] < data.time[i] {
                continue;
            }

            let values_j = augmented_covariate_vector(data, j, interaction_indices, transform_value);
            let risk_j = row_linear_predictor(beta, &values_j);
            if risk_i > risk_j {
                concordant += 1.0;
            } else if risk_i < risk_j {
                discordant += 1.0;
            } else {
                tied += 0.5;
            }
        }
    }

    let total = concordant + discordant + tied;
    if total == 0.0 {
        Ok(0.5)
    } else {
        Ok((concordant + tied) / total)
    }
}

pub fn fit_time_varying_effects_cox(
    data: &CoxData,
    interaction_indices: &[usize],
    transform: TimeTransform,
    ties_method: TiesMethod,
    max_iter: usize,
    tol: f64,
    variable_names: Option<&[String]>,
) -> Result<CoxResult, String> {
    let n = data.n_samples();
    let p = data.n_covariates();
    let q = p + interaction_indices.len();

    if n < 2 {
        return Err("Sample size must > 2.".to_string());
    }
    if p == 0 {
        return Err("At least one covariate is required.".to_string());
    }
    if interaction_indices.is_empty() {
        return Err("At least one time-varying effect variable is required.".to_string());
    }
    for &idx in interaction_indices {
        if idx >= p {
            return Err(format!("Interaction variable index {} is out of bounds for {} covariates", idx, p));
        }
    }
    if data.n_events() == 0 {
        return Err("At least one event is required.".to_string());
    }

    let sorted = SortedIndices::from_time(&data.time);
    let event_groups = group_events(data, &sorted);
    let mut beta = Array1::<f64>::zeros(q);
    let mut converged = false;
    let mut iteration = 0usize;

    while !converged && iteration < max_iter {
        iteration += 1;
        let mut gradient = Array1::<f64>::zeros(q);
        let mut hessian = Array2::<f64>::zeros((q, q));

        for event_group in &event_groups {
            let (grad_contrib, hess_contrib, _) = match ties_method {
                TiesMethod::Breslow => compute_dynamic_breslow_contribution(
                    data,
                    &beta,
                    interaction_indices,
                    event_group,
                    &sorted,
                    n,
                    transform,
                )?,
                TiesMethod::Efron => compute_dynamic_efron_contribution(
                    data,
                    &beta,
                    interaction_indices,
                    event_group,
                    &sorted,
                    n,
                    transform,
                )?,
            };
            gradient = gradient + grad_contrib;
            hessian = hessian + hess_contrib;
        }

        let hessian_na = nalgebra::DMatrix::from_iterator(q, q, hessian.iter().cloned());
        let gradient_na = nalgebra::DVector::from_iterator(q, gradient.iter().cloned());
        let decomp = hessian_na.lu();
        let delta_na = match decomp.solve(&gradient_na) {
            Some(d) => d,
            None => return Err("Time-varying effect Cox Hessian is singular.".to_string()),
        };

        let mut beta_new = beta.clone();
        for i in 0..q {
            beta_new[i] -= delta_na[i];
        }

        let mut max_change: f64 = 0.0;
        for i in 0..q {
            max_change = max_change.max((beta_new[i] - beta[i]).abs());
        }
        beta = beta_new;
        if max_change < tol {
            converged = true;
        }
    }

    if !converged {
        return Err("Time-varying effect Cox regression did not converge.".to_string());
    }

    let mut final_hessian = Array2::<f64>::zeros((q, q));
    let mut log_likelihood = 0.0;
    for event_group in &event_groups {
        let (_, hess_contrib, ll_contrib) = match ties_method {
            TiesMethod::Breslow => compute_dynamic_breslow_contribution(
                data,
                &beta,
                interaction_indices,
                event_group,
                &sorted,
                n,
                transform,
            )?,
            TiesMethod::Efron => compute_dynamic_efron_contribution(
                data,
                &beta,
                interaction_indices,
                event_group,
                &sorted,
                n,
                transform,
            )?,
        };
        final_hessian = final_hessian + hess_contrib;
        log_likelihood += ll_contrib;
    }

    let (std_errors, z_values, p_values, hazard_ratios, hr_ci_lower, hr_ci_upper) =
        compute_inference(&beta, &final_hessian)?;

    let log_likelihood_null = compute_null_log_likelihood(data, &sorted);
    let lr_test = -2.0 * (log_likelihood_null - log_likelihood);
    let lr_test_p_value = chi_square_p_value(lr_test, q);

    let beta_na = nalgebra::DVector::from_iterator(q, beta.iter().cloned());
    let final_hessian_na = nalgebra::DMatrix::from_iterator(q, q, final_hessian.iter().cloned());
    let cov_matrix_na = match final_hessian_na.try_inverse() {
        Some(inv) => -inv,
        None => return Err("Unable to invert covariance matrix for Wald test.".to_string()),
    };
    let wald_test = beta_na.dot(&(cov_matrix_na.try_inverse().unwrap() * &beta_na));
    let wald_test_p_value = chi_square_p_value(wald_test, q);

    let (score_test, score_test_p_value) =
        compute_score_test(data, &sorted, interaction_indices, transform)?;
    let aic = -2.0 * log_likelihood + 2.0 * (q as f64);
    let bic = -2.0 * log_likelihood + (q as f64) * (n as f64).ln();
    let concordance_index = compute_concordance_index(data, &beta, interaction_indices, transform)?;

    Ok(CoxResult {
        coefficients: beta.to_vec(),
        std_errors,
        z_values,
        p_values,
        hazard_ratios,
        hr_ci_lower,
        hr_ci_upper,
        log_likelihood,
        iterations: iteration,
        converged: true,
        variable_names: Some(build_variable_names(p, interaction_indices, transform, variable_names)),
        likelihood_ratio_test: lr_test,
        lr_test_p_value,
        wald_test,
        wald_test_p_value,
        score_test,
        score_test_p_value,
        aic,
        bic,
        concordance_index,
        r_squared_nagelkerke: 0.0,
        r_squared_cox_snell: 0.0,
        log_likelihood_null,
    })
}

#[cfg(test)]
mod tests {
    use ndarray::{array, Array2};

    use super::*;

    #[test]
    fn builds_time_varying_names() {
        let names = build_variable_names(
            2,
            &[0],
            TimeTransform::LogTime,
            Some(&["age".to_string(), "score".to_string()]),
        );
        assert_eq!(names, vec!["age", "score", "age × log(time)"]);
    }

    #[test]
    fn dynamic_interaction_uses_event_time() {
        let data = CoxData::new(
            array![2.0, 5.0],
            array![1usize, 0],
            Array2::from_shape_vec((2, 1), vec![10.0, 20.0]).unwrap(),
            None,
        )
        .unwrap();

        let at_event_two = augmented_covariate_vector(&data, 1, &[0], 2.0_f64.ln());
        let at_event_five = augmented_covariate_vector(&data, 1, &[0], 5.0_f64.ln());

        assert!((at_event_two[1] - 20.0 * 2.0_f64.ln()).abs() < 1e-10);
        assert!((at_event_five[1] - 20.0 * 5.0_f64.ln()).abs() < 1e-10);
    }
}
