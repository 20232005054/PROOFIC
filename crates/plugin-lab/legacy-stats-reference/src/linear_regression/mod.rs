use self::least_squares::*;
use ndarray::{Array1, Array2};
use serde::Serialize;
use statrs::distribution::{ContinuousCDF, StudentsT};
use std::str::FromStr;

pub mod least_squares;
pub mod variable_selection;
pub use variable_selection::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegularizationPenalty {
    Ridge,
    Lasso,
    ElasticNet,
}

impl FromStr for RegularizationPenalty {
    type Err = String;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match input.trim().to_lowercase().as_str() {
            "ridge" => Ok(Self::Ridge),
            "lasso" => Ok(Self::Lasso),
            "elastic_net" | "elasticnet" | "elastic-net" => Ok(Self::ElasticNet),
            other => Err(format!("Unknown regularization penalty: {other}")),
        }
    }
}


#[derive(Serialize)]
pub struct RegressionResults {
    pub coefficients: Vec<f64>,
    pub standard_errors: Vec<f64>,
    pub t_values: Vec<f64>,
    pub p_values: Vec<f64>,
    pub ci_level: Option<f64>,
    pub ci_lower: Option<Vec<f64>>,
    pub ci_upper: Option<Vec<f64>>,
    pub residual_std_error: f64,
    pub residual_df: usize,
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub f_statistic: f64,
    pub f_df1: usize,
    pub f_df2: usize,
    pub f_p_value: f64,
    // 模型选择指标
    pub aic: Option<f64>,
    pub bic: Option<f64>,
    pub log_likelihood: Option<f64>,
    pub fit_diagnostics: Option<RegressionFitDiagnostics>,
    pub regularization_diagnostics: Option<RegularizationDiagnostics>,
}

#[derive(Serialize)]
pub struct RegressionFitDiagnostics {
    pub sample_size: usize,
    pub parameter_count: usize,
    pub residual_sum_of_squares: f64,
    pub total_sum_of_squares: f64,
    pub explained_sum_of_squares: f64,
    pub mean_squared_error: f64,
    pub root_mean_squared_error: f64,
    pub mean_absolute_error: f64,
}

#[derive(Serialize)]
pub struct RegularizationDiagnostics {
    pub penalty: String,
    pub solver: String,
    pub alpha: f64,
    pub l1_ratio: f64,
    pub lambda_l1_component: f64,
    pub lambda_l2_component: f64,
    pub lambda_max: f64,
    pub lambda_path_length: usize,
    pub objective_value: f64,
    pub intercept_in_design: bool,
    pub standardization_applied: bool,
    pub y_mean_for_centering: f64,
    pub y_scale_for_standardization: f64,
    pub nonzero_coefficient_count: usize,
    pub x_means: Vec<f64>,
    pub x_scales: Vec<f64>,
}

#[derive(Serialize)]
pub struct OLSPredictions {
    pub in_sample_predictions: Vec<f64>,
    pub out_of_sample_predictions: Vec<f64>,
}

pub fn ols_regression_impl(y_vec: Vec<f64>, x_vec: Vec<f64>, n: usize, m: usize) -> Result<RegressionResults, String> {
    ols_regression_adv_impl(y_vec, x_vec, n, m, false, 0.95)
}

pub fn ols_regression_adv_impl(
    y_vec: Vec<f64>,
    x_vec: Vec<f64>,
    n: usize,
    m: usize,
    compute_ci: bool,
    ci_level: f64,
) -> Result<RegressionResults, String> {
    if m == 0 {
        return Err("ols_regression_impl: m must be > 0".to_string());
    }
    if n <= m {
        return Err("ols_regression_impl: need n > m".to_string());
    }
    if y_vec.len() != n {
        return Err("ols_regression_impl: y length must equal n".to_string());
    }
    if x_vec.len() != n * m {
        return Err("ols_regression_impl: x length must equal n*m".to_string());
    }

    let y: Array1<f64> = Array1::from(y_vec);
    let x: Array2<f64> = Array2::from_shape_vec((n, m), x_vec)
        .map_err(|_| "ols_regression_impl: invalid x shape".to_string())?;

    let (coefficients, standard_errors, t_values, residuals) =
        solve_ols(&y, &x, Some(SolveMethod::QR), None);

    let degrees_of_freedom = (n - m) as f64;
    let t_distribution = StudentsT::new(0.0, 1.0, degrees_of_freedom)
        .map_err(|_| "ols_regression_impl: invalid t distribution".to_string())?;
    let p_values: Vec<f64> = t_values
        .iter()
        .map(|&t| {
            if t.is_finite() {
                2.0 * (1.0 - t_distribution.cdf(t.abs()))
            } else {
                f64::NAN
            }
        })
        .collect();

    let (ci_level_out, ci_lower, ci_upper) = if compute_ci {
        if !(ci_level > 0.0 && ci_level < 1.0) {
            return Err("ols_regression_impl: ci_level must be in (0, 1)".to_string());
        }
        let alpha = 1.0 - ci_level;
        let t_crit = t_distribution.inverse_cdf(1.0 - alpha / 2.0);
        let lower: Vec<f64> = coefficients
            .iter()
            .zip(standard_errors.iter())
            .map(|(&b, &se)| b - t_crit * se)
            .collect();
        let upper: Vec<f64> = coefficients
            .iter()
            .zip(standard_errors.iter())
            .map(|(&b, &se)| b + t_crit * se)
            .collect();
        (Some(ci_level), Some(lower), Some(upper))
    } else {
        (None, None, None)
    };

    let (
        residual_std_error,
        residual_df,
        r_squared,
        adj_r_squared,
        f_statistic,
        f_df1,
        f_df2,
        f_p_value,
    ) = calculate_ols_statistics(&y, &x, &coefficients, &residuals);

    // 计算 AIC, BIC, Log-Likelihood
    let n_f64 = n as f64;
    let m_f64 = m as f64;
    let rss: f64 = residuals.iter().map(|r| r * r).sum();
    let y_mean = y.iter().sum::<f64>() / n_f64;
    let tss: f64 = y.iter().map(|value| (*value - y_mean).powi(2)).sum();
    let ess = tss - rss;
    let sigma2 = rss / n_f64;
    
    // Log-Likelihood (假设正态分布误差)
    let log_likelihood = -0.5 * n_f64 * (1.0 + (2.0 * std::f64::consts::PI * sigma2).ln());
    
    // AIC = 2k - 2ln(L)
    let aic = 2.0 * m_f64 - 2.0 * log_likelihood;
    
    // BIC = k*ln(n) - 2ln(L)
    let bic = m_f64 * n_f64.ln() - 2.0 * log_likelihood;

    Ok(RegressionResults {
        coefficients: coefficients.into_raw_vec(),
        standard_errors: standard_errors.into_raw_vec(),
        t_values: t_values.into_raw_vec(),
        p_values,
        ci_level: ci_level_out,
        ci_lower,
        ci_upper,
        residual_std_error,
        residual_df,
        r_squared,
        adj_r_squared,
        f_statistic,
        f_df1,
        f_df2,
        f_p_value,
        aic: Some(aic),
        bic: Some(bic),
        log_likelihood: Some(log_likelihood),
        fit_diagnostics: Some(RegressionFitDiagnostics {
            sample_size: n,
            parameter_count: m,
            residual_sum_of_squares: rss,
            total_sum_of_squares: tss,
            explained_sum_of_squares: ess,
            mean_squared_error: sigma2,
            root_mean_squared_error: sigma2.sqrt(),
            mean_absolute_error: residuals.iter().map(|r| r.abs()).sum::<f64>() / n_f64,
        }),
        regularization_diagnostics: None,
    })
}

pub fn ols_prediction_impl(
    x_vec: Vec<f64>,
    x_test_vec: Vec<f64>,
    y_vec: Vec<f64>,
    n: usize,
    m: usize,
) -> Result<OLSPredictions, String> {
    if m == 0 {
        return Err("ols_prediction_impl: m must be > 0".to_string());
    }
    if n <= m {
        return Err("ols_prediction_impl: need n > m".to_string());
    }
    if y_vec.len() != n {
        return Err("ols_prediction_impl: y length must equal n".to_string());
    }
    if x_vec.len() != n * m {
        return Err("ols_prediction_impl: x length must equal n*m".to_string());
    }
    if x_test_vec.len() % m != 0 {
        return Err("ols_prediction_impl: x_test length must be a multiple of m".to_string());
    }

    let n_test = x_test_vec.len() / m;

    let x: Array2<f64> = Array2::from_shape_vec((n, m), x_vec)
        .map_err(|_| "ols_prediction_impl: invalid x shape".to_string())?;
    let x_test: Array2<f64> = Array2::from_shape_vec((n_test, m), x_test_vec)
        .map_err(|_| "ols_prediction_impl: invalid x_test shape".to_string())?;
    let y: Array1<f64> = Array1::from(y_vec);

    let (coefficients, _standard_errors, _t_values, _residuals) =
        solve_ols(&y, &x, Some(SolveMethod::QR), None);

    let out_of_sample_predictions = x_test.dot(&coefficients);
    let in_sample_predictions = x.dot(&coefficients);

    Ok(OLSPredictions {
        in_sample_predictions: in_sample_predictions.into_raw_vec(),
        out_of_sample_predictions: out_of_sample_predictions.into_raw_vec(),
    })
}

pub fn elastic_net_impl(
    y_vec: Vec<f64>,
    x_vec: Vec<f64>,
    alpha: f64,
    l1_ratio: Option<f64>,
    max_iter: Option<usize>,
    tol: Option<f64>,
    positive: Option<bool>,
    solve_method: Option<SolveMethod>,
    n: usize,
    m: usize,
) -> Result<RegressionResults, String> {
    regularized_regression_impl(
        y_vec,
        x_vec,
        RegularizationPenalty::ElasticNet,
        alpha,
        l1_ratio,
        max_iter,
        tol,
        positive,
        solve_method,
        n,
        m,
    )
}
fn has_explicit_intercept_column(x: &Array2<f64>) -> bool {
    if x.ncols() == 0 {
        return false;
    }
    x.column(0).iter().all(|v| (*v - 1.0).abs() < 1e-12)
}

struct PreparedRegularizedProblem {
    x_working: Array2<f64>,
    y_working: Array1<f64>,
    x_means: Vec<f64>,
    x_scales: Vec<f64>,
    y_mean: f64,
    y_scale: f64,
    fit_intercept: bool,
    explicit_intercept_column: bool,
}

fn standardize_regularized_design(
    x: &Array2<f64>,
    explicit_intercept_column: bool,
) -> Result<(Array2<f64>, Vec<f64>, Vec<f64>), String> {
    let start_col = if explicit_intercept_column { 1 } else { 0 };
    let feature_count = x.ncols().saturating_sub(start_col);
    let mut standardized = Array2::<f64>::zeros((x.nrows(), feature_count));
    let mut means = Vec::with_capacity(feature_count);
    let mut scales = Vec::with_capacity(feature_count);

    for local_idx in 0..feature_count {
        let col_idx = start_col + local_idx;
        let column = x.column(col_idx);
        let mean = column.iter().sum::<f64>() / x.nrows() as f64;
        let variance = column
            .iter()
            .map(|value| {
                let centered = *value - mean;
                centered * centered
            })
            .sum::<f64>()
            / x.nrows() as f64;
        let scale = variance.sqrt();
        if !scale.is_finite() || scale <= 0.0 {
            return Err(format!(
                "regularized_regression_impl: predictor column {} has zero variance",
                col_idx + 1
            ));
        }

        means.push(mean);
        scales.push(scale);

        for row_idx in 0..x.nrows() {
            standardized[(row_idx, local_idx)] = (x[(row_idx, col_idx)] - mean) / scale;
        }
    }

    Ok((standardized, means, scales))
}

fn prepare_regularized_problem(
    x: &Array2<f64>,
    y: &Array1<f64>,
    fit_intercept: bool,
    explicit_intercept_column: bool,
) -> Result<PreparedRegularizedProblem, String> {
    let n = y.len() as f64;
    let y_mean = if fit_intercept {
        y.iter().sum::<f64>() / y.len() as f64
    } else {
        0.0
    };
    let y_scale = if fit_intercept {
        let variance = y
            .iter()
            .map(|value| {
                let centered = *value - y_mean;
                centered * centered
            })
            .sum::<f64>()
            / n;
        let scale = variance.sqrt();
        if !scale.is_finite() || scale <= 0.0 {
            return Err("regularized_regression_impl: response has zero variance".to_string());
        }
        scale
    } else {
        1.0
    };
    let y_working = if fit_intercept {
        y.mapv(|value| (value - y_mean) / y_scale)
    } else {
        y.clone()
    };
    let (x_working, x_means, x_scales) =
        standardize_regularized_design(x, explicit_intercept_column)?;

    Ok(PreparedRegularizedProblem {
        x_working,
        y_working,
        x_means,
        x_scales,
        y_mean,
        y_scale,
        fit_intercept,
        explicit_intercept_column,
    })
}

fn restore_regularized_coefficients(
    beta_standardized: &Array1<f64>,
    means: &[f64],
    scales: &[f64],
    y_mean: f64,
    y_scale: f64,
    fit_intercept: bool,
) -> Array1<f64> {
    let feature_coefs: Vec<f64> = beta_standardized
        .iter()
        .zip(scales.iter())
        .map(|(coef, scale)| *coef * y_scale / *scale)
        .collect();

    if fit_intercept {
        let intercept = y_mean
            - feature_coefs
                .iter()
                .zip(means.iter())
                .map(|(coef, mean)| coef * mean)
                .sum::<f64>();

        let mut coefficients = Vec::with_capacity(feature_coefs.len() + 1);
        coefficients.push(intercept);
        coefficients.extend(feature_coefs);
        Array1::from(coefficients)
    } else {
        Array1::from(feature_coefs)
    }
}

fn build_regularized_design_matrix(
    x: &Array2<f64>,
    fit_intercept: bool,
    explicit_intercept_column: bool,
) -> Array2<f64> {
    if explicit_intercept_column || !fit_intercept {
        return x.clone();
    }

    let n = x.nrows();
    let p = x.ncols();
    let mut design = Array2::<f64>::zeros((n, p + 1));
    for i in 0..n {
        design[(i, 0)] = 1.0;
        for j in 0..p {
            design[(i, j + 1)] = x[(i, j)];
        }
    }
    design
}

#[allow(clippy::too_many_arguments)]
pub fn regularized_regression_impl(
    y_vec: Vec<f64>,
    x_vec: Vec<f64>,
    penalty: RegularizationPenalty,
    alpha: f64,
    l1_ratio: Option<f64>,
    max_iter: Option<usize>,
    tol: Option<f64>,
    positive: Option<bool>,
    solve_method: Option<SolveMethod>,
    n: usize,
    m: usize,
) -> Result<RegressionResults, String> {
    if m == 0 {
        return Err("regularized_regression_impl: m must be > 0".to_string());
    }
    if n <= m {
        return Err("regularized_regression_impl: need n > m".to_string());
    }
    if y_vec.len() != n {
        return Err("regularized_regression_impl: y length must equal n".to_string());
    }
    if x_vec.len() != n * m {
        return Err("regularized_regression_impl: x length must equal n*m".to_string());
    }
    if !alpha.is_finite() || alpha < 0.0 {
        return Err("regularized_regression_impl: alpha must be a non-negative number".to_string());
    }

    let y = Array1::from(y_vec);
    let x = Array2::from_shape_vec((n, m), x_vec)
        .map_err(|_| "regularized_regression_impl: invalid x shape".to_string())?;

    let effective_l1_ratio = match penalty {
        RegularizationPenalty::Ridge => 0.0,
        RegularizationPenalty::Lasso => 1.0,
        RegularizationPenalty::ElasticNet => l1_ratio.unwrap_or(0.5),
    };

    if !(0.0..=1.0).contains(&effective_l1_ratio) {
        return Err("regularized_regression_impl: l1_ratio must be in [0, 1]".to_string());
    }

    let fit_intercept = true;
    let explicit_intercept_column = has_explicit_intercept_column(&x);
    let prepared = prepare_regularized_problem(&x, &y, fit_intercept, explicit_intercept_column)?;

    let solver_used = if penalty == RegularizationPenalty::Ridge {
        solve_method.unwrap_or(SolveMethod::Cholesky)
    } else {
        solve_method.unwrap_or(SolveMethod::CD)
    };

    if penalty == RegularizationPenalty::Ridge {
        if !matches!(solver_used, SolveMethod::Cholesky | SolveMethod::LU) {
            return Err(format!(
                "regularized_regression_impl: {:?} solver is not supported for ridge",
                solver_used
            ));
        }
    } else if !matches!(solver_used, SolveMethod::CD | SolveMethod::CDActiveSet) {
        return Err(format!(
            "regularized_regression_impl: {:?} solver is not supported for {:?}",
            solver_used, penalty
        ));
    }

    let beta_working = if penalty == RegularizationPenalty::Ridge {
        solve_ridge(
            &prepared.y_working,
            &prepared.x_working,
            alpha,
            Some(solver_used),
            None,
        )
    } else {
        solve_elastic_net(
            &prepared.y_working,
            &prepared.x_working,
            alpha,
            Some(effective_l1_ratio),
            max_iter,
            tol,
            positive,
            Some(solver_used),
        )
    };

    let lambda_max = if penalty == RegularizationPenalty::Ridge {
        0.0
    } else {
        compute_lambda_max(&prepared.y_working, &prepared.x_working, effective_l1_ratio)
    };
    let lambda_path_length = if penalty == RegularizationPenalty::Ridge {
        1
    } else {
        build_lambda_path(alpha, lambda_max, 64).len()
    };
    let objective_value = if penalty == RegularizationPenalty::Ridge {
        let residuals_working = &prepared.y_working - prepared.x_working.dot(&beta_working);
        let n_working = prepared.x_working.nrows() as f64;
        let rss_working = residuals_working.iter().map(|value| value * value).sum::<f64>();
        let l2_norm = beta_working.iter().map(|value| value * value).sum::<f64>();
        rss_working / (2.0 * n_working) + alpha * 0.5 * l2_norm
    } else {
        elastic_net_objective(
            &prepared.y_working,
            &prepared.x_working,
            &beta_working,
            alpha,
            effective_l1_ratio,
        )
    };

    let coefficients = restore_regularized_coefficients(
        &beta_working,
        &prepared.x_means,
        &prepared.x_scales,
        prepared.y_mean,
        prepared.y_scale,
        prepared.fit_intercept,
    );

    let output_design =
        build_regularized_design_matrix(&x, prepared.fit_intercept, prepared.explicit_intercept_column);
    let residuals = &y - output_design.dot(&coefficients);
    let (standard_errors, t_values) = calculate_regularized_stats(
        &output_design,
        &coefficients,
        &residuals,
        alpha,
        effective_l1_ratio,
        prepared.fit_intercept,
    );

    let degrees_of_freedom = n
        .saturating_sub(output_design.ncols())
        .max(1) as f64;
    let t_distribution = StudentsT::new(0.0, 1.0, degrees_of_freedom)
        .map_err(|_| "regularized_regression_impl: invalid t distribution".to_string())?;
    let p_values: Vec<f64> = t_values
        .iter()
        .map(|&t| {
            if t.is_finite() {
                2.0 * (1.0 - t_distribution.cdf(t.abs()))
            } else {
                f64::NAN
            }
        })
        .collect();

    let (
        residual_std_error,
        residual_df,
        r_squared,
        adj_r_squared,
        f_statistic,
        f_df1,
        f_df2,
        f_p_value,
    ) = calculate_regression_statistics(&y, &output_design, &coefficients, &residuals);

    let n_f64 = n as f64;
    let parameter_count = coefficients.len();
    let k = parameter_count as f64 + 1.0;
    let rss: f64 = residuals.iter().map(|r| r * r).sum();
    let y_mean = y.iter().sum::<f64>() / n_f64;
    let tss: f64 = y.iter().map(|value| (*value - y_mean).powi(2)).sum();
    let ess = tss - rss;
    let sigma2 = rss / n_f64;
    let log_likelihood = -0.5 * n_f64 * (1.0 + (2.0 * std::f64::consts::PI * sigma2).ln());
    let aic = 2.0 * k - 2.0 * log_likelihood;
    let bic = k * n_f64.ln() - 2.0 * log_likelihood;
    let nonzero_threshold = 1e-10;
    let nonzero_coefficient_count = coefficients
        .iter()
        .enumerate()
        .filter(|(idx, coef)| {
            if prepared.fit_intercept && *idx == 0 {
                false
            } else {
                coef.abs() > nonzero_threshold
            }
        })
        .count();
    let penalty_name = match penalty {
        RegularizationPenalty::Ridge => "ridge",
        RegularizationPenalty::Lasso => "lasso",
        RegularizationPenalty::ElasticNet => "elastic_net",
    };

    Ok(RegressionResults {
        coefficients: coefficients.to_vec(),
        standard_errors: standard_errors.to_vec(),
        t_values: t_values.to_vec(),
        p_values,
        ci_level: None,
        ci_lower: None,
        ci_upper: None,
        residual_std_error,
        residual_df,
        r_squared,
        adj_r_squared,
        f_statistic,
        f_df1,
        f_df2,
        f_p_value,
        aic: Some(aic),
        bic: Some(bic),
        log_likelihood: Some(log_likelihood),
        fit_diagnostics: Some(RegressionFitDiagnostics {
            sample_size: n,
            parameter_count,
            residual_sum_of_squares: rss,
            total_sum_of_squares: tss,
            explained_sum_of_squares: ess,
            mean_squared_error: sigma2,
            root_mean_squared_error: sigma2.sqrt(),
            mean_absolute_error: residuals.iter().map(|r| r.abs()).sum::<f64>() / n_f64,
        }),
        regularization_diagnostics: Some(RegularizationDiagnostics {
            penalty: penalty_name.to_string(),
            solver: format!("{solver_used:?}").to_lowercase(),
            alpha,
            l1_ratio: effective_l1_ratio,
            lambda_l1_component: alpha * effective_l1_ratio,
            lambda_l2_component: alpha * (1.0 - effective_l1_ratio),
            lambda_max,
            lambda_path_length,
            objective_value,
            intercept_in_design: prepared.fit_intercept,
            standardization_applied: !prepared.x_scales.is_empty(),
            y_mean_for_centering: prepared.y_mean,
            y_scale_for_standardization: prepared.y_scale,
            nonzero_coefficient_count,
            x_means: prepared.x_means.clone(),
            x_scales: prepared.x_scales.clone(),
        }),
    })
}
