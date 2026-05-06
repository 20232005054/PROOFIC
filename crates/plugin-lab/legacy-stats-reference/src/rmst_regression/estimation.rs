use js_sys::Array;
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

use crate::survival;

use super::types::RMSTRegressionResult;

fn z_value(ci_level: f64) -> Result<f64, String> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("ci_level must be in (0, 1)".to_string());
    }
    let alpha = 1.0 - ci_level;
    Ok(Normal::new(0.0, 1.0)
        .map_err(|_| "failed to construct normal distribution".to_string())?
        .inverse_cdf(1.0 - alpha / 2.0))
}

fn compute_rmst(time: &[f64], event: &[usize], tau: Option<f64>) -> Result<(f64, f64), String> {
    let result = survival::perform_survival_analysis_impl(time, event, None, 0.95, tau)?;
    let group = result
        .groups
        .first()
        .ok_or_else(|| "survival analysis returned no groups".to_string())?;
    Ok((result.tau, group.rmst))
}

fn pseudo_values(time: &[f64], event: &[usize], tau: f64) -> Result<(f64, Vec<f64>), String> {
    let n = time.len();
    if n < 2 {
        return Err("rmst regression requires at least 2 observations".to_string());
    }

    let (_, full_rmst) = compute_rmst(time, event, Some(tau))?;
    let mut pseudo = Vec::with_capacity(n);

    for leave_out in 0..n {
        let mut loo_time = Vec::with_capacity(n - 1);
        let mut loo_event = Vec::with_capacity(n - 1);
        for i in 0..n {
            if i == leave_out {
                continue;
            }
            loo_time.push(time[i]);
            loo_event.push(event[i]);
        }

        let (_, loo_rmst) = compute_rmst(&loo_time, &loo_event, Some(tau))?;
        pseudo.push((n as f64) * full_rmst - ((n - 1) as f64) * loo_rmst);
    }

    Ok((full_rmst, pseudo))
}

fn build_design_matrix(x: &[f64], n: usize, p: usize) -> Result<DMatrix<f64>, String> {
    if x.len() != n * p {
        return Err("x length must equal n * p".to_string());
    }

    let k = p + 1;
    let mut data = Vec::with_capacity(n * k);
    for i in 0..n {
        data.push(1.0);
        for j in 0..p {
            data.push(x[i * p + j]);
        }
    }

    Ok(DMatrix::from_row_slice(n, k, &data))
}

fn invert_with_ridge(mut xtx: DMatrix<f64>) -> Result<DMatrix<f64>, String> {
    let size = xtx.nrows();
    let ridges = [0.0, 1e-10, 1e-8, 1e-6, 1e-4];

    for ridge in ridges {
        if ridge > 0.0 {
            for i in 0..size {
                xtx[(i, i)] += ridge;
            }
        }
        if let Some(inv) = xtx.clone().try_inverse() {
            return Ok(inv);
        }
        if let Some(inv) = xtx.clone().lu().try_inverse() {
            return Ok(inv);
        }
    }

    Err("design matrix is singular; remove collinear covariates".to_string())
}

fn wald_test(
    beta: &DVector<f64>,
    robust_cov: &DMatrix<f64>,
) -> Result<(Option<f64>, usize, Option<f64>), String> {
    if beta.nrows() <= 1 {
        return Ok((None, 0, None));
    }

    let q = beta.nrows() - 1;
    let beta_sub = beta.rows(1, q).into_owned();
    let cov_sub = robust_cov.view((1, 1), (q, q)).into_owned();
    let cov_inv = match cov_sub.clone().try_inverse().or_else(|| cov_sub.lu().try_inverse()) {
        Some(value) => value,
        None => return Ok((None, q, None)),
    };

    let chi_square = (beta_sub.transpose() * cov_inv * beta_sub)[(0, 0)];
    let p_value = 1.0
        - ChiSquared::new(q as f64)
            .map_err(|_| "failed to construct chi-squared distribution".to_string())?
            .cdf(chi_square);
    Ok((Some(chi_square), q, Some(p_value)))
}

pub fn fit_rmst_regression(
    time: &[f64],
    event: &[usize],
    x: &[f64],
    n: usize,
    p: usize,
    tau: Option<f64>,
    ci_level: f64,
    variable_names: Option<Vec<String>>,
) -> Result<RMSTRegressionResult, String> {
    if n == 0 {
        return Err("n must be > 0".to_string());
    }
    if p == 0 {
        return Err("p must be > 0".to_string());
    }
    if time.len() != n {
        return Err("time length must equal n".to_string());
    }
    if event.len() != n {
        return Err("event length must equal n".to_string());
    }
    if x.len() != n * p {
        return Err("x length must equal n * p".to_string());
    }
    if n <= p + 1 {
        return Err("rmst regression requires n > p + 1".to_string());
    }
    for (i, &value) in event.iter().enumerate() {
        if value != 0 && value != 1 {
            return Err(format!("event[{i}] must be 0 or 1"));
        }
    }
    if let Some(ref names) = variable_names {
        if names.len() != p {
            return Err("variable_names length must equal p".to_string());
        }
    }

    let tau = match tau {
        Some(value) => value,
        None => compute_rmst(time, event, None)?.0,
    };
    if !tau.is_finite() || tau < 0.0 {
        return Err("tau must be a finite number greater than or equal to 0".to_string());
    }

    let (rmst_full_sample, pseudo) = pseudo_values(time, event, tau)?;
    let y = DVector::from_vec(pseudo.clone());
    let x_mat = build_design_matrix(x, n, p)?;
    let xtx = x_mat.transpose() * &x_mat;
    let xtx_inv = invert_with_ridge(xtx)?;
    let beta = &xtx_inv * x_mat.transpose() * &y;
    let fitted = &x_mat * &beta;
    let residuals = &y - fitted;

    let rss = residuals.dot(&residuals);
    let y_mean = y.iter().sum::<f64>() / n as f64;
    let tss = y.iter().map(|value| (value - y_mean).powi(2)).sum::<f64>();
    let residual_df = n - (p + 1);
    let residual_std_error = (rss / residual_df as f64).sqrt();
    let r_squared = if tss > 0.0 { 1.0 - rss / tss } else { 1.0 };
    let adj_r_squared = if residual_df > 0 && n > 1 {
        1.0 - (1.0 - r_squared) * ((n - 1) as f64 / residual_df as f64)
    } else {
        f64::NAN
    };

    let mut meat = DMatrix::<f64>::zeros(p + 1, p + 1);
    for i in 0..n {
        let row = x_mat.row(i).transpose();
        let scale = residuals[i] * residuals[i];
        meat += (&row * row.transpose()) * scale;
    }
    let hc1_scale = n as f64 / residual_df as f64;
    let robust_cov = &xtx_inv * meat * &xtx_inv * hc1_scale;

    let z = z_value(ci_level)?;
    let normal = Normal::new(0.0, 1.0)
        .map_err(|_| "failed to construct normal distribution".to_string())?;

    let mut coefficients = Vec::with_capacity(p + 1);
    let mut standard_errors = Vec::with_capacity(p + 1);
    let mut z_values = Vec::with_capacity(p + 1);
    let mut p_values = Vec::with_capacity(p + 1);
    let mut ci_lower = Vec::with_capacity(p + 1);
    let mut ci_upper = Vec::with_capacity(p + 1);

    for i in 0..(p + 1) {
        let coef = beta[i];
        let var = robust_cov[(i, i)].max(0.0);
        let se = var.sqrt();
        let z_stat = if se > 0.0 { coef / se } else { f64::NAN };
        let p_value = if z_stat.is_finite() {
            2.0 * (1.0 - normal.cdf(z_stat.abs()))
        } else {
            f64::NAN
        };

        coefficients.push(coef);
        standard_errors.push(se);
        z_values.push(z_stat);
        p_values.push(p_value);
        ci_lower.push(coef - z * se);
        ci_upper.push(coef + z * se);
    }

    let coefficient_names = {
        let mut names = Vec::with_capacity(p + 1);
        names.push("Intercept".to_string());
        if let Some(ref base_names) = variable_names {
            names.extend(base_names.iter().cloned());
        } else {
            names.extend((1..=p).map(|idx| format!("X{idx}")));
        }
        names
    };

    let (wald_chi_square, wald_df, wald_p_value) = wald_test(&beta, &robust_cov)?;

    Ok(RMSTRegressionResult {
        tau,
        ci_level,
        n_total: n,
        n_used: n,
        p,
        intercept_included: true,
        rmst_full_sample,
        pseudo_values: pseudo,
        coefficient_names,
        variable_names,
        coefficients,
        standard_errors,
        z_values,
        p_values,
        ci_lower,
        ci_upper,
        residuals: residuals.iter().copied().collect(),
        residual_df,
        residual_std_error,
        rss,
        tss,
        r_squared,
        adj_r_squared,
        wald_chi_square,
        wald_df,
        wald_p_value,
    })
}

pub fn array_to_variable_names(variable_names: Option<Array>, p: usize) -> Result<Option<Vec<String>>, String> {
    let Some(names_arr) = variable_names else {
        return Ok(None);
    };

    let mut names = Vec::with_capacity(names_arr.length() as usize);
    for i in 0..names_arr.length() {
        if let Some(name) = names_arr.get(i).as_string() {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                names.push(format!("X{}", i + 1));
            } else {
                names.push(trimmed.to_string());
            }
        } else {
            names.push(format!("X{}", i + 1));
        }
    }

    if names.len() != p {
        return Err("variable_names length must equal p".to_string());
    }

    Ok(Some(names))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_basic_rmst_regression() {
        let time = vec![1.0, 2.0, 3.0, 4.0, 2.5, 3.5];
        let event = vec![1, 1, 0, 0, 1, 0];
        let x = vec![0.0, 20.0, 1.0, 22.0, 0.0, 21.0, 1.0, 23.0, 0.0, 24.0, 1.0, 25.0];

        let result = fit_rmst_regression(
            &time,
            &event,
            &x,
            6,
            2,
            Some(3.0),
            0.95,
            Some(vec!["trt".to_string(), "age".to_string()]),
        )
        .unwrap();

        assert_eq!(result.n_used, 6);
        assert_eq!(result.coefficients.len(), 3);
        assert_eq!(result.coefficient_names[0], "Intercept");
        assert_eq!(result.coefficient_names[1], "trt");
        assert!(result.rmst_full_sample >= 0.0);
        assert_eq!(result.pseudo_values.len(), 6);
    }
}
