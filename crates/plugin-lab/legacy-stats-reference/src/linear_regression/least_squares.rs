use std::str::FromStr;

use nalgebra::DMatrix;

#[allow(unused_imports)]
use ndarray::{
    array, s, Array, Array1, Array2, ArrayBase, ArrayView1, Axis, Dim, Dimension, Ix2, NewAxis,
    OwnedRepr,
};

// Enums and their implementations
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SolveMethod {//枚举
    QR,//QR分解
    SVD,//奇异值分解
    Cholesky,//Cholesky分解
    LU,//LU分解
    CD,          // coordinate-descent for elastic net problem
    CDActiveSet, // coordinate-descent w/ active set
}

impl FromStr for SolveMethod {
    type Err = ();

    fn from_str(input: &str) -> Result<SolveMethod, Self::Err> {
        match input {
            "qr" => Ok(SolveMethod::QR),
            "svd" => Ok(SolveMethod::SVD),
            "chol" => Ok(SolveMethod::Cholesky),
            "lu" => Ok(SolveMethod::LU),
            "cd" => Ok(SolveMethod::CD),
            "cd_active_set" => Ok(SolveMethod::CDActiveSet),
            _ => Err(()),
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum NullPolicy {
    Zero,
    Drop,
    Ignore,
    DropZero,
    DropYZeroX,
    DropWindow,
}

impl FromStr for NullPolicy {
    type Err = ();

    fn from_str(input: &str) -> Result<NullPolicy, Self::Err> {
        match input {
            "zero" => Ok(NullPolicy::Zero),
            "drop" => Ok(NullPolicy::Drop),
            "drop_window" => Ok(NullPolicy::DropWindow),
            "ignore" => Ok(NullPolicy::Ignore),
            "drop_y_zero_x" => Ok(NullPolicy::DropYZeroX),
            "drop_zero" => Ok(NullPolicy::DropZero),
            _ => Err(()),
        }
    }
}

// Helper functions
#[inline]
fn soft_threshold(x: &f64, alpha: f64, positive: bool) -> f64 {//软阈值函数
    let mut result = x.signum() * (x.abs() - alpha).max(0.0);
    if positive {
        result = result.max(0.0);
    }
    result
}

// Matrix operations
#[inline]
pub fn inv(array: &Array2<f64>, use_cholesky: bool) -> Array2<f64> {//矩阵求逆
    let (nrows, ncols) = array.dim();
    let slice = array
        .as_slice()
        .expect("inv: input array must be contiguous");

    let m = DMatrix::<f64>::from_row_slice(nrows, ncols, slice);

    let inv_m = if use_cholesky {
        m.clone()
            .cholesky()
            .map(|c| c.inverse())
            .or_else(|| m.clone().try_inverse())
    } else {
        m.clone().try_inverse()
    }
    .or_else(|| m.clone().lu().try_inverse())
    .expect("inv: matrix inversion failed");

    let mut out = Vec::with_capacity(nrows * ncols);
    for i in 0..nrows {
        for j in 0..ncols {
            out.push(inv_m[(i, j)]);
        }
    }

    Array2::from_shape_vec((nrows, ncols), out).expect("inv: output shape construction failed")
}

// Least Squares Solvers
#[inline]
pub fn lstsq_solver1(_x: (), _y: ()) -> Array2<f64> {//最小二乘求解器
    unimplemented!("lstsq_solver1 is not available in this WASM build")
}

#[inline]
fn solve_ols_qr(y: &Array1<f64>, x: &Array2<f64>) -> Array1<f64> {//QR分解求解最小二乘
    let xtx = x.t().dot(x);
    let xty = x.t().dot(y);
    solve_normal_equations(&xtx, &xty, Some(SolveMethod::Cholesky), Some(SolveMethod::LU))
}

#[inline]
fn solve_ols_lu(y: &Array1<f64>, x: &Array2<f64>) -> Array1<f64> {//LU分解求解最小二乘
    let xtx = x.t().dot(x);
    let xty = x.t().dot(y);
    solve_normal_equations(&xtx, &xty, Some(SolveMethod::LU), None)
}

// Ridge Regression
#[inline]
fn solve_ridge_svd<I>(
    y: &ArrayBase<OwnedRepr<f64>, I>,
    x: &Array2<f64>,
    alpha: f64,
    rcond: Option<f64>,
) -> ArrayBase<OwnedRepr<f64>, I>
where
    I: Dimension,
{
    let _ = rcond;

    if y.ndim() == 1 {
        let y1 = y.clone().into_dimensionality::<Dim<[usize; 1]>>().unwrap();
        let beta = solve_ridge(&y1, x, alpha, Some(SolveMethod::Cholesky), None);
        beta.into_shape(y.raw_dim()).unwrap()
    } else {
        let y2 = y.clone().into_dimensionality::<Ix2>().unwrap();
        let n_targets = y2.ncols();
        let mut out = Array2::<f64>::zeros((x.ncols(), n_targets));
        for j in 0..n_targets {
            let yj = y2.column(j).to_owned();
            let bj = solve_ridge(&yj, x, alpha, Some(SolveMethod::Cholesky), None);
            out.column_mut(j).assign(&bj);
        }
        out.into_dimensionality::<I>().unwrap()
    }
}

// OLS Solvers
pub fn solve_ols(
    y: &Array1<f64>,
    x: &Array2<f64>,
    solve_method: Option<SolveMethod>,
    rcond: Option<f64>,
) -> (Array1<f64>, Array1<f64>, Array1<f64>, Array1<f64>) {
    let _ = rcond;

    let coefficients = match solve_method.unwrap_or(SolveMethod::QR) {
        SolveMethod::QR => solve_ols_qr(y, x),
        SolveMethod::LU => solve_ols_lu(y, x),
        SolveMethod::Cholesky => {
            let xtx = x.t().dot(x);
            let xty = x.t().dot(y);
            solve_normal_equations(&xtx, &xty, Some(SolveMethod::Cholesky), Some(SolveMethod::LU))
        }
        _ => unimplemented!("Selected solve_method is not implemented in this build"),
    };

    let residuals = y - x.dot(&coefficients);

    let n = y.len();
    let p = x.ncols();
    let degrees_of_freedom = n.checked_sub(p).unwrap_or(0);

    // Calculate the mean squared error
    let rss = residuals.iter().map(|&r| r * r).sum::<f64>();
    let mse = if degrees_of_freedom > 0 {
        rss / degrees_of_freedom as f64
    } else {
        f64::NAN
    };

    // Calculate the diagonal elements of (X^T X)^(-1)
    let xtx_inv = inv(&(x.t().dot(x)), true);
    let var_coef = xtx_inv.diag().to_owned();

    // Calculate standard errors
    let standard_errors: Array1<f64> = var_coef.iter().map(|&v| (v * mse).sqrt()).collect();

    // Calculate t-values
    let t_values: Array1<f64> = coefficients
        .iter()
        .zip(standard_errors.iter())
        .map(|(&coef, &se)| coef / se)
        .collect();

    (coefficients, standard_errors, t_values, residuals)
}

// Normal Equations Solver
#[inline]
fn solve_normal_equations(
    xtx: &Array2<f64>,
    xty: &Array1<f64>,
    solve_method: Option<SolveMethod>,
    fallback_solve_method: Option<SolveMethod>,
) -> Array1<f64> {
    let method = solve_method.unwrap_or(SolveMethod::Cholesky);
    match method {
        SolveMethod::Cholesky => {
            let xtx_inv = inv(xtx, true);
            xtx_inv.dot(xty)
        }
        SolveMethod::LU => {
            let xtx_inv = inv(xtx, false);
            xtx_inv.dot(xty)
        }
        _ => {
            if let Some(fallback) = fallback_solve_method {
                solve_normal_equations(xtx, xty, Some(fallback), None)
            } else {
                unimplemented!("solve_normal_equations: unsupported method")
            }
        }
    }
}

// Ridge Regression Solver
#[inline]
pub fn solve_ridge(
    y: &Array1<f64>,
    x: &Array2<f64>,
    lambda: f64,
    solve_method: Option<SolveMethod>,
    rcond: Option<f64>,
) -> Array1<f64> {
    let _ = rcond;
    let p = x.ncols();
    let n = x.nrows() as f64;
    let xtx = x.t().dot(x);
    let xty = x.t().dot(y);

    let mut a = xtx;
    for i in 0..p {
        a[(i, i)] += n * lambda;
    }

    solve_normal_equations(&a, &xty, solve_method, Some(SolveMethod::LU))
}

pub(crate) fn elastic_net_objective(
    y: &Array1<f64>,
    x: &Array2<f64>,
    beta: &Array1<f64>,
    lambda: f64,
    alpha_mix: f64,
) -> f64 {
    let n = x.nrows() as f64;
    let residuals = y - &x.dot(beta);
    let rss = residuals.iter().map(|value| value * value).sum::<f64>();
    let l1_norm = beta.iter().map(|value| value.abs()).sum::<f64>();
    let l2_norm = beta.iter().map(|value| value * value).sum::<f64>();
    rss / (2.0 * n) + lambda * (alpha_mix * l1_norm + 0.5 * (1.0 - alpha_mix) * l2_norm)
}

pub(crate) fn compute_lambda_max(y: &Array1<f64>, x: &Array2<f64>, alpha_mix: f64) -> f64 {
    if alpha_mix <= 0.0 {
        return 0.0;
    }

    let n = x.nrows() as f64;
    x.columns()
        .into_iter()
        .map(|column| {
            column
                .iter()
                .zip(y.iter())
                .map(|(xij, yi)| xij * yi)
                .sum::<f64>()
                .abs()
                / (n * alpha_mix)
        })
        .fold(0.0_f64, f64::max)
}

pub(crate) fn build_lambda_path(lambda_target: f64, lambda_max: f64, steps: usize) -> Vec<f64> {
    let capped_target = lambda_target.max(0.0);
    let start = lambda_max.max(capped_target);

    if start <= 0.0 || steps <= 1 || (start - capped_target).abs() < f64::EPSILON {
        return vec![capped_target];
    }

    let end = capped_target.max(start * 1e-4);
    let log_start = start.ln();
    let log_end = end.ln();

    let mut path = Vec::with_capacity(steps + 1);
    for i in 0..steps {
        let t = i as f64 / (steps - 1) as f64;
        path.push(((1.0 - t) * log_start + t * log_end).exp());
    }

    if path.last().copied().unwrap_or(capped_target) != capped_target {
        path.push(capped_target);
    } else if let Some(last) = path.last_mut() {
        *last = capped_target;
    }

    path
}

#[allow(clippy::too_many_arguments)]
fn solve_elastic_net_with_init(
    y: &Array1<f64>,
    x: &Array2<f64>,
    lambda: f64,
    alpha_mix: Option<f64>,
    max_iter: Option<usize>,
    tol: Option<f64>,
    positive: Option<bool>,
    solve_method: Option<SolveMethod>,
    initial_beta: Option<Array1<f64>>,
) -> Array1<f64> {
    let method = solve_method.unwrap_or(SolveMethod::CD);
    match method {
        SolveMethod::CD | SolveMethod::CDActiveSet => {}
        _ => unimplemented!("Elastic net only supports coordinate descent in this build"),
    }

    let alpha_mix = alpha_mix.unwrap_or(0.5);
    let max_iter = max_iter.unwrap_or(10000);
    let tol = tol.unwrap_or(1e-7);
    let positive = positive.unwrap_or(false);

    let n = x.nrows() as f64;
    let p = x.ncols();

    let l1 = lambda * alpha_mix;
    let l2 = lambda * (1.0 - alpha_mix);

    let mut col_norm2 = vec![0.0; p];
    for j in 0..p {
        let xj = x.column(j);
        col_norm2[j] = xj.iter().map(|v| v * v).sum::<f64>() / n;
    }

    let mut beta = initial_beta.unwrap_or_else(|| Array1::<f64>::zeros(p));
    let mut residual = y - &x.dot(&beta);
    let mut active_set: Vec<usize> = (0..p).collect();

    for _it in 0..max_iter {
        let mut max_update: f64 = 0.0;
        let sweep_indices: Vec<usize> = match method {
            SolveMethod::CDActiveSet => active_set.clone(),
            _ => (0..p).collect(),
        };

        for j in sweep_indices {
            let old = beta[j];
            let xj = x.column(j);

            if old != 0.0 {
                for i in 0..x.nrows() {
                    residual[i] += xj[i] * old;
                }
            }

            let rho = xj
                .iter()
                .zip(residual.iter())
                .map(|(xij, ri)| xij * ri)
                .sum::<f64>()
                / n;

            let z = col_norm2[j] + l2;
            let new = soft_threshold(&rho, l1, positive) / z;
            beta[j] = new;

            if new != 0.0 {
                for i in 0..x.nrows() {
                    residual[i] -= xj[i] * new;
                }
            }

            max_update = max_update.max((new - old).abs());
        }

        if method == SolveMethod::CDActiveSet {
            active_set = beta
                .iter()
                .enumerate()
                .filter_map(|(index, value)| if value.abs() > 0.0 { Some(index) } else { None })
                .collect();
            if active_set.is_empty() {
                active_set = (0..p).collect();
            }
        }

        if max_update <= tol {
            break;
        }
    }

    beta
}

// Elastic Net Solver
#[allow(clippy::too_many_arguments)]
pub fn solve_elastic_net(
    y: &Array1<f64>,
    x: &Array2<f64>,
    lambda: f64,
    alpha_mix: Option<f64>,
    max_iter: Option<usize>,
    tol: Option<f64>,
    positive: Option<bool>,
    solve_method: Option<SolveMethod>,
) -> Array1<f64> {
    let alpha_mix_value = alpha_mix.unwrap_or(0.5);
    let lambda_max = compute_lambda_max(y, x, alpha_mix_value);
    let lambda_path = build_lambda_path(lambda, lambda_max, 64);

    let mut beta = Array1::<f64>::zeros(x.ncols());
    for lambda_step in lambda_path {
        beta = solve_elastic_net_with_init(
            y,
            x,
            lambda_step,
            Some(alpha_mix_value),
            max_iter,
            tol,
            positive,
            solve_method,
            Some(beta),
        );
    }

    beta
}

use statrs::distribution::{ContinuousCDF, FisherSnedecor};

pub fn calculate_ols_statistics(
    y: &Array1<f64>,
    x: &Array2<f64>,
    _coefficients: &Array1<f64>,
    residuals: &Array1<f64>,
) -> (f64, usize, f64, f64, f64, usize, usize, f64) {
    let n = y.len();
    let p = x.ncols();
    let df = n.checked_sub(p).unwrap_or(0);

    // Residual standard error
    let rss: f64 = residuals.iter().map(|&r| r * r).sum();
    let residual_std_error = if df > 0 {
        (rss / df as f64).sqrt()
    } else {
        f64::NAN
    };

    // Total sum of squares
    let y_mean = y.mean().unwrap();
    let tss: f64 = y.iter().map(|&yi| (yi - y_mean).powi(2)).sum();

    // R-squared
    let r_squared = 1.0 - (rss / tss);

    // Adjusted R-squared
    let adj_r_squared = if df > 0 {
        1.0 - ((1.0 - r_squared) * (n - 1) as f64 / df as f64)
    } else {
        f64::NAN
    };

    // F-statistic
    let f_statistic = if p > 1 && df > 0 {
        let msm = (tss - rss) / (p - 1) as f64;
        let mse = rss / df as f64;
        msm / mse
    } else {
        f64::NAN
    };

    // F-statistic p-value
    let f_p_value = if p > 1 && df > 0 && f_statistic.is_finite() {
        let f_distribution = FisherSnedecor::new((p - 1) as f64, df as f64).unwrap();
        1.0 - f_distribution.cdf(f_statistic)
    } else {
        f64::NAN
    };

    (
        residual_std_error,
        df,
        r_squared,
        adj_r_squared,
        f_statistic,
        p - 1,
        df,
        f_p_value,
    )
}

pub fn calculate_regularized_stats(
    x: &Array2<f64>,
    coefficients: &Array1<f64>,
    residuals: &Array1<f64>,
    lambda: f64,
    alpha_mix: f64,
    fit_intercept: bool,
) -> (Array1<f64>, Array1<f64>) {
    let n = x.nrows();
    let p = x.ncols();
    let degrees_of_freedom = n.checked_sub(p).unwrap_or(0);

    // Calculate the mean squared error
    let rss = residuals.iter().map(|&r| r * r).sum::<f64>();
    let mse = if degrees_of_freedom > 0 {
        rss / degrees_of_freedom as f64
    } else {
        f64::NAN
    };

    let mut standard_errors = Array1::<f64>::from_elem(coefficients.len(), f64::NAN);
    let nonzero_threshold = 1e-10;
    let active_indices: Vec<usize> = coefficients
        .iter()
        .enumerate()
        .filter_map(|(idx, coef)| {
            if fit_intercept && idx == 0 {
                Some(idx)
            } else if alpha_mix == 0.0 || coef.abs() > nonzero_threshold {
                Some(idx)
            } else {
                None
            }
        })
        .collect();

    if !active_indices.is_empty() && mse.is_finite() {
        let active_len = active_indices.len();
        let mut x_active = Array2::<f64>::zeros((n, active_len));
        for (local_idx, &global_idx) in active_indices.iter().enumerate() {
            x_active.column_mut(local_idx).assign(&x.column(global_idx));
        }

        let xtx = x_active.t().dot(&x_active);
        let mut penalized = xtx.clone();
        let ridge_weight = lambda * (1.0 - alpha_mix);
        let stabilizer = 1e-12;
        for (local_idx, &global_idx) in active_indices.iter().enumerate() {
            let penalty = if fit_intercept && global_idx == 0 {
                stabilizer
            } else {
                n as f64 * ridge_weight + stabilizer
            };
            penalized[(local_idx, local_idx)] += penalty;
        }

        let penalized_inv = inv(&penalized, true);
        let covariance = penalized_inv.dot(&xtx).dot(&penalized_inv);
        for (local_idx, &global_idx) in active_indices.iter().enumerate() {
            let variance = (covariance[(local_idx, local_idx)] * mse).max(0.0);
            standard_errors[global_idx] = variance.sqrt();
        }
    }

    let t_values = coefficients
        .iter()
        .zip(standard_errors.iter())
        .map(|(&coef, &se)| {
            if se.is_finite() && se > 0.0 {
                coef / se
            } else {
                f64::NAN
            }
        })
        .collect();

    (standard_errors, t_values)
}

pub fn calculate_regression_statistics(
    y: &Array1<f64>,
    x: &Array2<f64>,
    _coefficients: &Array1<f64>,
    residuals: &Array1<f64>,
) -> (f64, usize, f64, f64, f64, usize, usize, f64) {
    let n = y.len();
    let p = x.ncols();
    let df = n.checked_sub(p).unwrap_or(0);

    // Residual standard error
    let rss: f64 = residuals.iter().map(|&r| r * r).sum();
    let residual_std_error = if df > 0 {
        (rss / df as f64).sqrt()
    } else {
        f64::NAN
    };

    // Total sum of squares
    let y_mean = y.mean().unwrap();
    let tss: f64 = y.iter().map(|&yi| (yi - y_mean).powi(2)).sum();

    // R-squared
    let r_squared = 1.0 - (rss / tss);

    // Adjusted R-squared
    let adj_r_squared = if df > 0 {
        1.0 - ((1.0 - r_squared) * (n - 1) as f64 / df as f64)
    } else {
        f64::NAN
    };

    // F-statistic
    let f_statistic = if p > 1 && df > 0 {
        let msm = (tss - rss) / (p - 1) as f64;
        let mse = rss / df as f64;
        msm / mse
    } else {
        f64::NAN
    };

    // F-statistic p-value
    let f_p_value = if p > 1 && df > 0 && f_statistic.is_finite() {
        let f_distribution = FisherSnedecor::new((p - 1) as f64, df as f64).unwrap();
        1.0 - f_distribution.cdf(f_statistic)
    } else {
        f64::NAN
    };

    (
        residual_std_error,
        df,
        r_squared,
        adj_r_squared,
        f_statistic,
        p - 1,
        df,
        f_p_value,
    )
}
