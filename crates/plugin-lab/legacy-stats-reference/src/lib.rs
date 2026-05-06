use js_sys::{Array,Float64Array,Uint32Array};
use serde_wasm_bindgen::{from_value, to_value};
use std::str::FromStr;
use wasm_bindgen::prelude::*;

pub mod data_bridge;
pub mod correlation;
pub mod linear_regression;
pub mod contingency;
pub mod t_test;
pub mod normality;
pub mod logistic_regression;
pub mod cox_regression;
pub mod anova;
pub mod ancova;
pub mod nonparametric;
pub mod data_processing;
pub mod table_one;
pub mod table_two;
pub mod mixed_effects;
pub mod diagnostic;
pub mod survival;
pub mod emax;
pub mod rmst_regression;
pub mod mediation;
pub mod moderation;
pub mod svm;


fn js_error(message: &str) -> JsValue {
  JsValue::from_str(message)
}

fn parse_svm_kernel(kernel_type: Option<String>) -> Result<svm::SvmKernelKind, JsValue> {
  svm::SvmKernelKind::from_str(kernel_type.as_deref().unwrap_or("linear"))
    .map_err(|e| js_error(&e))
}

fn parse_classification_svm_type(svm_type: Option<String>) -> Result<svm::ClassificationSvmKind, JsValue> {
  svm::ClassificationSvmKind::from_str(svm_type.as_deref().unwrap_or("c_svc"))
    .map_err(|e| js_error(&e))
}

fn parse_regression_svm_type(svm_type: Option<String>) -> Result<svm::RegressionSvmKind, JsValue> {
  svm::RegressionSvmKind::from_str(svm_type.as_deref().unwrap_or("epsilon_svr"))
    .map_err(|e| js_error(&e))
}

fn build_classification_svm_config(
  kernel: svm::SvmKernelKind,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  shrinking: Option<bool>,
  probability: Option<bool>,
) -> svm::SvmTrainConfig {
  svm::SvmTrainConfig {
    kernel,
    degree,
    gamma,
    coef0,
    c,
    nu,
    eps,
    p: None,
    shrinking,
    probability,
  }
}

fn build_regression_svm_config(
  kernel: svm::SvmKernelKind,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  p: Option<f64>,
  shrinking: Option<bool>,
) -> svm::SvmTrainConfig {
  svm::SvmTrainConfig {
    kernel,
    degree,
    gamma,
    coef0,
    c,
    nu,
    eps,
    p,
    shrinking,
    probability: None,
  }
}

fn js_array_to_opt_strings(arr: &Array, arg_name: &str) -> Result<Vec<Option<String>>, String> {
  let mut out: Vec<Option<String>> = Vec::with_capacity(arr.length() as usize);
  for (i, v) in arr.iter().enumerate() {
    if v.is_null() || v.is_undefined() {
      out.push(None);
      continue;
    }
    if let Some(s) = v.as_string() {
      let t = s.trim();
      if t.is_empty() {
        out.push(None);
      } else {
        out.push(Some(t.to_string()));
      }
    } else {
      return Err(format!("{arg_name}[{i}] is not a string"));
    }
  }
  Ok(out)
}

#[wasm_bindgen]
pub fn perform_ols_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let result = linear_regression::ols_regression_impl(y_vec, x_vec, n, m)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_ols_regression_adv(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  compute_ci: bool,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let ci_level = ci_level.unwrap_or(0.95);
  let result = linear_regression::ols_regression_adv_impl(y_vec, x_vec, n, m, compute_ci, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_simple_mediation(
  x_data: Float64Array,
  mediator_data: Float64Array,
  y_data: Float64Array,
  covariates_data: Float64Array,
  n: usize,
  covariate_count: usize,
  bootstrap_samples: Option<usize>,
  ci_level: Option<f64>,
  seed: Option<u64>,
) -> Result<JsValue, JsValue> {
  let x_vec: Vec<f64> = x_data.to_vec();
  let mediator_vec: Vec<f64> = mediator_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let covariates_vec: Vec<f64> = covariates_data.to_vec();

  let result = mediation::simple_mediation_impl(
    x_vec,
    mediator_vec,
    y_vec,
    covariates_vec,
    n,
    covariate_count,
    bootstrap_samples.unwrap_or(2000),
    ci_level.unwrap_or(0.95),
    seed,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_simple_moderation(
  x_data: Float64Array,
  moderator_data: Float64Array,
  y_data: Float64Array,
  covariates_data: Float64Array,
  n: usize,
  covariate_count: usize,
  ci_level: Option<f64>,
  center_predictor: Option<bool>,
  center_moderator: Option<bool>,
  simple_slope_values_raw: JsValue,
) -> Result<JsValue, JsValue> {
  let x_vec: Vec<f64> = x_data.to_vec();
  let moderator_vec: Vec<f64> = moderator_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let covariates_vec: Vec<f64> = covariates_data.to_vec();
  let simple_slope_values_raw: Option<Vec<f64>> =
    if simple_slope_values_raw.is_null() || simple_slope_values_raw.is_undefined() {
      None
    } else {
      Some(
        from_value(simple_slope_values_raw)
          .map_err(|e| js_error(&format!("perform_simple_moderation: invalid simple_slope_values_raw: {e}")))?,
      )
    };

  let result = moderation::simple_moderation_impl(
    x_vec,
    moderator_vec,
    y_vec,
    covariates_vec,
    n,
    covariate_count,
    ci_level.unwrap_or(0.95),
    center_predictor.unwrap_or(true),
    center_moderator.unwrap_or(true),
    simple_slope_values_raw,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_correlation_adv(
  method: String,
  x_data: Float64Array,
  y_data: Float64Array,
  compute_p_value: bool,
  tail: Option<String>,
  compute_ci: bool,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let method = correlation::CorrelationMethod::from_str(method.as_str())
    .map_err(|e| js_error(&e))?;
  let tail = tail
    .as_deref()
    .unwrap_or("two_sided");
  let tail = correlation::Tail::from_str(tail)
    .map_err(|e| js_error(&e))?;

  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let ci_level = ci_level.unwrap_or(0.95);

  let result = correlation::correlation_adv_impl(
    method,
    &x_vec,
    &y_vec,
    compute_p_value,
    tail,
    compute_ci,
    ci_level,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_correlation(
  method: String,
  x_data: Float64Array,
  y_data: Float64Array,
) -> Result<JsValue, JsValue> {
  let method = correlation::CorrelationMethod::from_str(method.as_str())
    .map_err(|e| js_error(&e))?;
  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();

  let result = correlation::correlation_impl(method, &x_vec, &y_vec)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_ols_prediction(
  x_data: Float64Array,
  x_test_data: Float64Array,
  y_data: Float64Array,
  n: usize,
  m: usize,
) -> Result<JsValue, JsValue> {
  let x_vec: Vec<f64> = x_data.to_vec();
  let x_test_vec: Vec<f64> = x_test_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let result = linear_regression::ols_prediction_impl(x_vec, x_test_vec, y_vec, n, m)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_elastic_net_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  alpha: f64,
  l1_ratio: Option<f64>,
  max_iter: Option<usize>,
  tol: Option<f64>,
  positive: Option<bool>,
  solve_method_str: Option<String>,
  n: usize,
  m: usize,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();

  let solve_method = match solve_method_str {
    Some(s) => Some(
      linear_regression::least_squares::SolveMethod::from_str(s.as_str())
        .map_err(|_| js_error("perform_elastic_net_regression: invalid solve_method"))?,
    ),
    None => None,
  };

  let result = linear_regression::elastic_net_impl(
    y_vec,
    x_vec,
    alpha,
    l1_ratio,
    max_iter,
    tol,
    positive,
    solve_method,
    n,
    m,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_chi_square_independence(
  table_data: Float64Array,
  rows:usize,
  cols:usize,
) -> Result<JsValue,JsValue>{
  let table_vec:Vec<f64>=table_data.to_vec();
  let result=contingency::chi_square_independence_impl(table_vec,rows,cols)
  .map_err(|e|js_error(&e))?;
  to_value(&result).map_err(|e|e.into())
}

#[wasm_bindgen]
pub fn perform_chi_square_independence_from_categories(
  x: Array,
  y: Array,
) -> Result<JsValue, JsValue> {
  let x_vec = js_array_to_opt_strings(&x, "x")
    .map_err(|e| js_error(&e))?;
  let y_vec = js_array_to_opt_strings(&y, "y")
    .map_err(|e| js_error(&e))?;

  let result = contingency::chi_square_from_categories_impl(x_vec, y_vec)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_fisher_exact(
  table_data: Float64Array,
  rows: usize,
  cols: usize,
  alternative: Option<String>,
) -> Result<JsValue, JsValue> {
  let alt = alternative
    .as_deref()
    .unwrap_or("two_sided");
  let alt = contingency::FisherAlternative::from_str(alt)
    .map_err(|e| js_error(&e))?;

  let table_vec: Vec<f64> = table_data.to_vec();
  let result = contingency::fisher_exact_impl(table_vec, rows, cols, alt)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_fisher_exact_from_categories(
  x: Array,
  y: Array,
  alternative: Option<String>,
) -> Result<JsValue, JsValue> {
  let alt = alternative
    .as_deref()
    .unwrap_or("two_sided");
  let alt = contingency::FisherAlternative::from_str(alt)
    .map_err(|e| js_error(&e))?;

  let x_vec = js_array_to_opt_strings(&x, "x")
    .map_err(|e| js_error(&e))?;
  let y_vec = js_array_to_opt_strings(&y, "y")
    .map_err(|e| js_error(&e))?;

  let result = contingency::fisher_from_categories_impl(x_vec, y_vec, alt)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_cramers_v(
  table_data: Float64Array,
  rows: usize,
  cols: usize,
) -> Result<JsValue, JsValue> {
  let table_vec: Vec<f64> = table_data.to_vec();
  let result = contingency::cramers_v_impl(table_vec, rows, cols)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_cramers_v_from_categories(
  x: Array,
  y: Array,
) -> Result<JsValue, JsValue> {
  let x_vec = js_array_to_opt_strings(&x, "x")
    .map_err(|e| js_error(&e))?;
  let y_vec = js_array_to_opt_strings(&y, "y")
    .map_err(|e| js_error(&e))?;

  let result = contingency::cramers_v_from_categories_impl(x_vec, y_vec)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_two_by_two_independent(
  table_data: Float64Array,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let table_vec: Vec<f64> = table_data.to_vec();
  let result = contingency::two_by_two_independent_impl(table_vec, 2, 2, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_two_by_two_independent_from_categories(
  x: Array,
  y: Array,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let x_vec = js_array_to_opt_strings(&x, "x")
    .map_err(|e| js_error(&e))?;
  let y_vec = js_array_to_opt_strings(&y, "y")
    .map_err(|e| js_error(&e))?;

  let result = contingency::two_by_two_independent_from_categories_impl(x_vec, y_vec, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_paired_two_by_two(
  table_data: Float64Array,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let table_vec: Vec<f64> = table_data.to_vec();
  let result = contingency::paired_two_by_two_impl(table_vec, 2, 2, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_paired_two_by_two_from_categories(
  x: Array,
  y: Array,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let x_vec = js_array_to_opt_strings(&x, "x")
    .map_err(|e| js_error(&e))?;
  let y_vec = js_array_to_opt_strings(&y, "y")
    .map_err(|e| js_error(&e))?;

  let result = contingency::paired_two_by_two_from_categories_impl(x_vec, y_vec, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_binary_diagnostic_from_categories(
  predicted: Array,
  reference: Array,
  predicted_positive_label: Option<String>,
  reference_positive_label: Option<String>,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let predicted_vec = js_array_to_opt_strings(&predicted, "predicted")
    .map_err(|e| js_error(&e))?;
  let reference_vec = js_array_to_opt_strings(&reference, "reference")
    .map_err(|e| js_error(&e))?;

  let result = diagnostic::binary_diagnostic_from_categories_impl(
    predicted_vec,
    reference_vec,
    predicted_positive_label,
    reference_positive_label,
    ci_level,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_roc_auc_from_scores_and_categories(
  scores: Float64Array,
  reference: Array,
  positive_label: Option<String>,
  direction: Option<String>,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let scores_vec: Vec<f64> = scores.to_vec();
  let reference_vec = js_array_to_opt_strings(&reference, "reference")
    .map_err(|e| js_error(&e))?;
  let direction = diagnostic::RocDirection::from_str(
    direction.as_deref().unwrap_or("higher"),
  )
  .map_err(|e| js_error(&format!("perform_roc_auc_from_scores_and_categories: {e}")))?;

  let result = diagnostic::roc_auc_from_scores_and_categories_impl(
    scores_vec,
    reference_vec,
    positive_label,
    direction,
    ci_level,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_t_test_one_sample(
  x_data: Float64Array,
  mu: f64,
  tail: Option<String>,
  compute_ci: bool,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let tail = tail.as_deref().unwrap_or("two_sided");
  let tail = t_test::Tail::from_str(tail)
    .map_err(|e| js_error(&e))?;
  let ci_level = ci_level.unwrap_or(0.95);

  let x_vec: Vec<f64> = x_data.to_vec();
  let result = t_test::t_test_one_sample_impl(x_vec, mu, tail, compute_ci, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_t_test_paired(
  x_data: Float64Array,
  y_data: Float64Array,
  mu_diff: f64,
  tail: Option<String>,
  compute_ci: bool,
  ci_level: Option<f64>,
) -> Result<JsValue, JsValue> {
  let tail = tail.as_deref().unwrap_or("two_sided");
  let tail = t_test::Tail::from_str(tail)
    .map_err(|e| js_error(&e))?;
  let ci_level = ci_level.unwrap_or(0.95);

  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let result = t_test::t_test_paired_impl(x_vec, y_vec, mu_diff, tail, compute_ci, ci_level)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_t_test_independent(
  x_data: Float64Array,
  y_data: Float64Array,
  tail: Option<String>,
  compute_ci: bool,
  ci_level: Option<f64>,
  include_levene: bool,
  levene_center: Option<String>,
) -> Result<JsValue, JsValue> {
  let tail = tail.as_deref().unwrap_or("two_sided");
  let tail = t_test::Tail::from_str(tail)
    .map_err(|e| js_error(&e))?;
  let ci_level = ci_level.unwrap_or(0.95);

  let levene_center = levene_center.as_deref().unwrap_or("median");
  let levene_center = t_test::LeveneCenter::from_str(levene_center)
    .map_err(|e| js_error(&e))?;

  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();
  let result = t_test::t_test_independent_impl(
    x_vec,
    y_vec,
    tail,
    compute_ci,
    ci_level,
    include_levene,
    levene_center,
  )
  .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_shapiro_wilk(
  x_data: Float64Array,
  alpha: Option<f64>,
) -> Result<JsValue, JsValue> {
  let alpha = alpha.unwrap_or(0.05);
  let x_vec: Vec<f64> = x_data.to_vec();
  let result = normality::shapiro_wilk_impl(x_vec, alpha)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_ols_variable_selection(
    y_data: &[f64],
    x_data: &[f64],
    n: usize,
    m: usize,
    method: &str,
    alpha_in: f64,
    alpha_out: f64,
    max_iterations: usize,
    variable_names: JsValue,
) -> Result<JsValue, JsValue> {
    use ndarray::{Array1, Array2};
    use linear_regression::variable_selection::{SelectionConfig, SelectionMethod, perform_variable_selection};
    
    // 解析变量名
    let var_names: Option<Vec<String>> = if variable_names.is_null() || variable_names.is_undefined() {
        None
    } else {
        // 尝试将 JsValue 转换为数组
        let arr = js_sys::Array::from(&variable_names);
        let names: Vec<String> = arr.iter()
            .filter_map(|v: JsValue| v.as_string())
            .collect();
        if names.is_empty() {
            None
        } else {
            Some(names)
        }
    };
    
    // 解析筛选方法
    let selection_method = match method.to_lowercase().as_str() {
        "forward" => SelectionMethod::Forward,
        "backward" => SelectionMethod::Backward,
        "stepwise" => SelectionMethod::Stepwise,
        _ => return Err(js_error(&format!("Unknown selection method: {}", method))),
    };
    
    // 构建配置
    let config = SelectionConfig {
        method: selection_method,
        alpha_in,
        alpha_out,
        max_iterations,
    };
    
    // 转换数据为 ndarray
    let y = Array1::from(y_data.to_vec());
    let x_vec: Vec<f64> = x_data.to_vec();
    if x_vec.len() != n * m {
        return Err(js_error(&format!(
            "Invalid x length: expected {}, got {}",
            n * m,
            x_vec.len()
        )));
    }

    let mut x_with_intercept = Array2::<f64>::zeros((n, m + 1));
    for i in 0..n {
        x_with_intercept[[i, 0]] = 1.0;
        for j in 0..m {
            x_with_intercept[[i, j + 1]] = x_vec[i * m + j];
        }
    }
    
    // 执行变量筛选
    let result = perform_variable_selection(
        &y,
        &x_with_intercept,
        &config,
        var_names.as_ref().map(|v: &Vec<String>| v.as_slice()),
    )
    .map_err(|e| js_error(&e))?;
    
    // 序列化结果
    to_value(&result).map_err(|e| e.into())
}


#[wasm_bindgen]
pub fn perform_binary_logistic_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  max_iter: Option<usize>,
  tol: Option<f64>,
  fit_intercept: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  
  let result = logistic_regression::binary_logistic_regression_impl(
    y_vec,
    x_vec,
    n,
    m,
    max_iter,
    tol,
    fit_intercept,
  )
  .map_err(|e: String| js_error(&e))?;
  
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_svm_classification(
  y_data: Uint32Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  shrinking: Option<bool>,
  probability: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<u32> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let svm_type = parse_classification_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_classification_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, shrinking, probability,
  );

  let result = svm::svm_classification_impl(y_vec, x_vec, n, m, svm_type, config)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn predict_svm_classification(
  y_train: Uint32Array,
  x_train: Float64Array,
  x_test: Float64Array,
  n_train: usize,
  n_test: usize,
  m: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  shrinking: Option<bool>,
  probability: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_train_vec: Vec<u32> = y_train.to_vec();
  let x_train_vec: Vec<f64> = x_train.to_vec();
  let x_test_vec: Vec<f64> = x_test.to_vec();
  let svm_type = parse_classification_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_classification_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, shrinking, probability,
  );

  let result = svm::svm_classification_predict_impl(
    y_train_vec,
    x_train_vec,
    x_test_vec,
    n_train,
    n_test,
    m,
    svm_type,
    config,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn cross_validate_svm_classification(
  y_data: Uint32Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  k_folds: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  shrinking: Option<bool>,
  probability: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<u32> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let svm_type = parse_classification_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_classification_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, shrinking, probability,
  );

  let result = svm::svm_classification_cross_validate_impl(
    y_vec,
    x_vec,
    n,
    m,
    k_folds,
    svm_type,
    config,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_svm_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  p: Option<f64>,
  shrinking: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let svm_type = parse_regression_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_regression_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, p, shrinking,
  );

  let result = svm::svm_regression_impl(y_vec, x_vec, n, m, svm_type, config)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn predict_svm_regression(
  y_train: Float64Array,
  x_train: Float64Array,
  x_test: Float64Array,
  n_train: usize,
  n_test: usize,
  m: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  p: Option<f64>,
  shrinking: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_train_vec: Vec<f64> = y_train.to_vec();
  let x_train_vec: Vec<f64> = x_train.to_vec();
  let x_test_vec: Vec<f64> = x_test.to_vec();
  let svm_type = parse_regression_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_regression_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, p, shrinking,
  );

  let result = svm::svm_regression_predict_impl(
    y_train_vec,
    x_train_vec,
    x_test_vec,
    n_train,
    n_test,
    m,
    svm_type,
    config,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn cross_validate_svm_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  k_folds: usize,
  svm_type: Option<String>,
  kernel_type: Option<String>,
  degree: Option<i32>,
  gamma: Option<f64>,
  coef0: Option<f64>,
  c: Option<f64>,
  nu: Option<f64>,
  eps: Option<f64>,
  p: Option<f64>,
  shrinking: Option<bool>,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  let svm_type = parse_regression_svm_type(svm_type)?;
  let kernel = parse_svm_kernel(kernel_type)?;
  let config = build_regression_svm_config(
    kernel, degree, gamma, coef0, c, nu, eps, p, shrinking,
  );

  let result = svm::svm_regression_cross_validate_impl(
    y_vec,
    x_vec,
    n,
    m,
    k_folds,
    svm_type,
    config,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn predict_binary_logistic_regression(
  coefficients: Float64Array,
  x_test_data: Float64Array,
  n_test: usize,
  m: usize,
  fit_intercept: bool,
) -> Result<JsValue, JsValue> {
  let coef_vec: Vec<f64> = coefficients.to_vec();
  let x_test_vec: Vec<f64> = x_test_data.to_vec();
  
  let (probabilities, classes) = logistic_regression::predict_binary_logistic(
    coef_vec,
    x_test_vec,
    n_test,
    m,
    fit_intercept,
  )
  .map_err(|e: String| js_error(&e))?;
  
  // 使用匿名结构体通过 serde 序列化
  #[derive(serde::Serialize)]
  struct PredictionResult {
    predicted_probabilities: Vec<f64>,
    predicted_classes: Vec<usize>,
  }
  
  let result = PredictionResult {
    predicted_probabilities: probabilities,
    predicted_classes: classes,
  };
  
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn predict_multinomial_logistic_regression(
  coefficients: JsValue,
  class_labels: Uint32Array,
  x_test_data: Float64Array,
  n_test: usize,
  m: usize,
  fit_intercept: bool,
) -> Result<JsValue, JsValue> {
  let coef_matrix: Vec<Vec<f64>> = from_value(coefficients)
    .map_err(|e| js_error(&format!("invalid multinomial coefficients: {}", e)))?;
  let class_labels_vec: Vec<usize> = class_labels.to_vec().into_iter().map(|v| v as usize).collect();
  let x_test_vec: Vec<f64> = x_test_data.to_vec();

  let (probabilities, classes) = logistic_regression::predict_multinomial_logistic(
    coef_matrix,
    class_labels_vec,
    x_test_vec,
    n_test,
    m,
    fit_intercept,
  )
  .map_err(|e: String| js_error(&e))?;

  #[derive(serde::Serialize)]
  struct PredictionResult {
    predicted_probabilities: Vec<Vec<f64>>,
    predicted_classes: Vec<usize>,
  }

  let result = PredictionResult {
    predicted_probabilities: probabilities,
    predicted_classes: classes,
  };

  to_value(&result).map_err(|e| e.into())
}


#[wasm_bindgen]
pub fn perform_multinomial_logistic_regression(
  y_data: Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  max_iter: Option<usize>,
  tol: Option<f64>,
  fit_intercept: Option<bool>,
) -> Result<JsValue, JsValue> {
  // 将 JS Array 转换为 Vec<usize>
  let mut y_vec = Vec::with_capacity(n);
  for i in 0..y_data.length() {
    let val = y_data.get(i);
    if let Some(num) = val.as_f64() {
      y_vec.push(num as usize);
    } else {
      return Err(js_error(&format!("y[{}] is not a number", i)));
    }
  }
  
  let x_vec: Vec<f64> = x_data.to_vec();
  
  let result = logistic_regression::multinomial_logistic_regression_impl(
    y_vec,
    x_vec,
    n,
    m,
    max_iter,
    tol,
    fit_intercept,
  )
  .map_err(|e: String| js_error(&e))?;
  
  to_value(&result).map_err(|e| e.into())
}

// ===== 自变量筛选相关函数 =====

#[wasm_bindgen]
pub fn perform_binary_logistic_variable_selection(
  y_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  method: String,
  alpha_in: Option<f64>,
  alpha_out: Option<f64>,
  max_iterations: Option<usize>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use logistic_regression::{
    SelectionMethod, SelectionConfig, BinaryLogisticAdapter,
    perform_variable_selection,
  };
  use ndarray::{Array1, Array2};
  
  // 解析筛选方法
  let selection_method = match method.to_lowercase().as_str() {
    "forward" => SelectionMethod::Forward,
    "backward" => SelectionMethod::Backward,
    "stepwise" => SelectionMethod::Stepwise,
    _ => return Err(js_error("Invalid selection method. Use 'forward', 'backward', or 'stepwise'")),
  };
  
  // 构建配置
  let config = SelectionConfig {
    method: selection_method,
    alpha_in: alpha_in.unwrap_or(0.05),
    alpha_out: alpha_out.unwrap_or(0.10),
    max_iterations: max_iterations.unwrap_or(100),
  };
  
  // 转换数据
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();
  
  let y = Array1::from_vec(y_vec);
  
  // 构建包含截距的 X 矩阵
  let mut x_with_intercept = Array2::<f64>::zeros((n, m + 1));
  for i in 0..n {
    x_with_intercept[[i, 0]] = 1.0; // 截距
  }
  for i in 0..n {
    for j in 0..m {
      x_with_intercept[[i, j + 1]] = x_vec[i * m + j];
    }
  }
  
  // 解析变量名
  let var_names = if let Some(names_arr) = variable_names {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    Some(names)
  } else {
    None
  };
  
  // 创建模型适配器
  let model = BinaryLogisticAdapter::default();
  
  // 执行自变量筛选
  let result = perform_variable_selection(
    &y,
    &x_with_intercept,
    &config,
    &model,
    var_names.as_deref(),
  )
  .map_err(|e| js_error(&e))?;
  
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_multinomial_logistic_variable_selection(
  y_data: Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  method: String,
  alpha_in: Option<f64>,
  alpha_out: Option<f64>,
  max_iterations: Option<usize>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use logistic_regression::{
    SelectionMethod, SelectionConfig, MultinomialLogisticAdapter,
    perform_variable_selection,
  };
  use ndarray::{Array1, Array2};
  
  // 解析筛选方法
  let selection_method = match method.to_lowercase().as_str() {
    "forward" => SelectionMethod::Forward,
    "backward" => SelectionMethod::Backward,
    "stepwise" => SelectionMethod::Stepwise,
    _ => return Err(js_error("Invalid selection method. Use 'forward', 'backward', or 'stepwise'")),
  };
  
  // 构建配置
  let config = SelectionConfig {
    method: selection_method,
    alpha_in: alpha_in.unwrap_or(0.05),
    alpha_out: alpha_out.unwrap_or(0.10),
    max_iterations: max_iterations.unwrap_or(100),
  };
  
  // 转换 y 数据
  let mut y_vec = Vec::with_capacity(n);
  for i in 0..y_data.length() {
    let val = y_data.get(i);
    if let Some(num) = val.as_f64() {
      y_vec.push(num);
    } else {
      return Err(js_error(&format!("y[{}] is not a number", i)));
    }
  }
  
  let y = Array1::from_vec(y_vec);
  
  // 转换 x 数据
  let x_vec: Vec<f64> = x_data.to_vec();
  
  // 构建包含截距的 X 矩阵
  let mut x_with_intercept = Array2::<f64>::zeros((n, m + 1));
  for i in 0..n {
    x_with_intercept[[i, 0]] = 1.0; // 截距
  }
  for i in 0..n {
    for j in 0..m {
      x_with_intercept[[i, j + 1]] = x_vec[i * m + j];
    }
  }
  
  // 解析变量名
  let var_names = if let Some(names_arr) = variable_names {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    Some(names)
  } else {
    None
  };
  
  // 创建模型适配器
  let model = MultinomialLogisticAdapter::default();
  
  // 执行自变量筛选
  let result = perform_variable_selection(
    &y,
    &x_with_intercept,
    &config,
    &model,
    var_names.as_deref(),
  )
  .map_err(|e| js_error(&e))?;
  
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_cox_regression(
  time_data: Float64Array,
  event_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  p: usize,
  max_iter: Option<usize>,
  tol: Option<f64>,
  ties_method: Option<String>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use ndarray::{Array1, Array2};
  
  // 转换时间数据
  let time_vec: Vec<f64> = time_data.to_vec();
  let time = Array1::from_vec(time_vec);
  
  // 转换事件数据（0或1）
  let event_vec: Vec<f64> = event_data.to_vec();
  let event: Array1<usize> = event_vec.iter().map(|&x| x as usize).collect();
  
  // 转换协变量数据
  let x_vec: Vec<f64> = x_data.to_vec();
  let mut covariates = Array2::<f64>::zeros((n, p));
  for i in 0..n {
    for j in 0..p {
      covariates[[i, j]] = x_vec[i * p + j];
    }
  }
  
  // 创建Cox数据
  let cox_data = cox_regression::CoxData::new(time, event, covariates, None)
    .map_err(|e| js_error(&e))?;
  
  // 解析参数
  let max_iter = max_iter.unwrap_or(100);
  let tol = tol.unwrap_or(1e-6);
  
  let ties_method_str = ties_method.as_deref().unwrap_or("efron");
  let ties = cox_regression::TiesMethod::from_str(ties_method_str)
    .map_err(|e| js_error(&e))?;
  
  // 执行Cox回归
  let mut result = cox_regression::fit_cox_regression(
    &cox_data,
    ties,
    max_iter,
    tol,
  )
  .map_err(|e| js_error(&e))?;
  
  // 添加变量名（如果提供）
  if let Some(names_arr) = variable_names {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    result.variable_names = Some(names);
  }
  
  // 返回结果
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_time_varying_cox_regression(
  time_data: Float64Array,
  event_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  p: usize,
  interaction_indices: Uint32Array,
  time_transform: String,
  max_iter: Option<usize>,
  tol: Option<f64>,
  ties_method: Option<String>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use ndarray::{Array1, Array2};

  let time = Array1::from_vec(time_data.to_vec());
  let event_vec: Vec<f64> = event_data.to_vec();
  let event: Array1<usize> = event_vec.iter().map(|&x| x as usize).collect();

  let x_vec: Vec<f64> = x_data.to_vec();
  let mut covariates = Array2::<f64>::zeros((n, p));
  for i in 0..n {
    for j in 0..p {
      covariates[[i, j]] = x_vec[i * p + j];
    }
  }

  let cox_data = cox_regression::CoxData::new(time, event, covariates, None)
    .map_err(|e| js_error(&e))?;

  let interaction_indices_vec: Vec<usize> = interaction_indices
    .to_vec()
    .into_iter()
    .map(|x| x as usize)
    .collect();

  let transform = cox_regression::TimeTransform::from_str(time_transform.as_str())
    .map_err(|e| js_error(&e))?;

  let max_iter = max_iter.unwrap_or(100);
  let tol = tol.unwrap_or(1e-6);
  let ties_method_str = ties_method.as_deref().unwrap_or("efron");
  let ties = cox_regression::TiesMethod::from_str(ties_method_str)
    .map_err(|e| js_error(&e))?;

  let var_names: Option<Vec<String>> = variable_names.map(|names_arr| {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    names
  });

  let result = cox_regression::fit_time_varying_effects_cox(
    &cox_data,
    &interaction_indices_vec,
    transform,
    ties,
    max_iter,
    tol,
    var_names.as_deref(),
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_regularized_regression(
  y_data: Float64Array,
  x_data: Float64Array,
  penalty: String,
  alpha: f64,
  l1_ratio: Option<f64>,
  max_iter: Option<usize>,
  tol: Option<f64>,
  positive: Option<bool>,
  solve_method_str: Option<String>,
  n: usize,
  m: usize,
) -> Result<JsValue, JsValue> {
  let y_vec: Vec<f64> = y_data.to_vec();
  let x_vec: Vec<f64> = x_data.to_vec();

  let penalty = linear_regression::RegularizationPenalty::from_str(penalty.as_str())
    .map_err(|e| js_error(&e))?;

  let solve_method = match solve_method_str {
    Some(s) => Some(
      linear_regression::least_squares::SolveMethod::from_str(s.as_str())
        .map_err(|_| js_error("perform_regularized_regression: invalid solve_method"))?,
    ),
    None => None,
  };

  let result = linear_regression::regularized_regression_impl(
    y_vec,
    x_vec,
    penalty,
    alpha,
    l1_ratio,
    max_iter,
    tol,
    positive,
    solve_method,
    n,
    m,
  )
  .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_start_stop_cox_regression(
  id_data: Uint32Array,
  start_data: Float64Array,
  stop_data: Float64Array,
  event_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  p: usize,
  max_iter: Option<usize>,
  tol: Option<f64>,
  ties_method: Option<String>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use ndarray::{Array1, Array2};

  let id_vec: Vec<usize> = id_data.to_vec().into_iter().map(|x| x as usize).collect();
  let start = Array1::from_vec(start_data.to_vec());
  let stop = Array1::from_vec(stop_data.to_vec());
  let event_vec: Vec<f64> = event_data.to_vec();
  let event: Array1<usize> = event_vec.iter().map(|&x| x as usize).collect();

  let x_vec: Vec<f64> = x_data.to_vec();
  let mut covariates = Array2::<f64>::zeros((n, p));
  for i in 0..n {
    for j in 0..p {
      covariates[[i, j]] = x_vec[i * p + j];
    }
  }

  let cox_data = cox_regression::StartStopCoxData::new(
    Array1::from_vec(id_vec),
    start,
    stop,
    event,
    covariates,
    None,
  )
  .map_err(|e| js_error(&e))?;

  let max_iter = max_iter.unwrap_or(100);
  let tol = tol.unwrap_or(1e-6);
  let ties_method_str = ties_method.as_deref().unwrap_or("efron");
  let ties = cox_regression::TiesMethod::from_str(ties_method_str)
    .map_err(|e| js_error(&e))?;

  let mut result = cox_regression::fit_start_stop_cox_regression(
    &cox_data,
    ties,
    max_iter,
    tol,
  )
  .map_err(|e| js_error(&e))?;

  if let Some(names_arr) = variable_names {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    result.variable_names = Some(names);
  }

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn cox_variable_selection(
  time_data: Float64Array,
  event_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  m: usize,
  method: String,
  alpha_in: f64,
  alpha_out: f64,
  max_iterations: usize,
  cox_max_iter: Option<usize>,
  cox_tol: Option<f64>,
  ties_method: Option<String>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  use ndarray::{Array1, Array2};
  
  // 转换时间数据
  let time_vec: Vec<f64> = time_data.to_vec();
  let time = Array1::from_vec(time_vec);
  
  // 转换事件数据（0或1）
  let event_vec: Vec<f64> = event_data.to_vec();
  let event: Array1<usize> = event_vec.iter().map(|&x| x as usize).collect();
  
  // 转换协变量数据（所有候选变量）
  let x_vec: Vec<f64> = x_data.to_vec();
  let mut covariates_full = Array2::<f64>::zeros((n, m));
  for i in 0..n {
    for j in 0..m {
      covariates_full[[i, j]] = x_vec[i * m + j];
    }
  }
  
  // 解析筛选方法
  let selection_method = match method.to_lowercase().as_str() {
    "forward" => cox_regression::SelectionMethod::Forward,
    "backward" => cox_regression::SelectionMethod::Backward,
    "stepwise" => cox_regression::SelectionMethod::Stepwise,
    _ => return Err(js_error(&format!("未知的筛选方法: {}", method))),
  };
  
  // 解析并列时间处理方法
  let ties_method_str = ties_method.as_deref().unwrap_or("efron");
  let ties = cox_regression::TiesMethod::from_str(ties_method_str)
    .map_err(|e| js_error(&e))?;
  
  // 构建配置
  let config = cox_regression::SelectionConfig {
    method: selection_method,
    alpha_in,
    alpha_out,
    max_iterations,
    cox_max_iter: cox_max_iter.unwrap_or(100),
    cox_tol: cox_tol.unwrap_or(1e-6),
    ties_method: ties,
  };
  
  // 提取变量名
  let var_names: Option<Vec<String>> = variable_names.map(|names_arr| {
    let mut names = Vec::new();
    for i in 0..names_arr.length() {
      if let Some(name) = names_arr.get(i).as_string() {
        names.push(name);
      } else {
        names.push(format!("X{}", i + 1));
      }
    }
    names
  });
  
  // 执行变量筛选
  let result = cox_regression::perform_variable_selection(
    &time,
    &event,
    &covariates_full,
    &config,
    var_names.as_deref(),
  )
  .map_err(|e| js_error(&e))?;
  
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_mann_whitney_u(
  x_data: Float64Array,
  y_data: Float64Array,
  alternative: Option<String>,
  continuity: Option<bool>,
) -> Result<JsValue, JsValue> {
  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();

  let alt_str = alternative.as_deref().unwrap_or("two_sided");
  let alt = nonparametric::Alternative::from_str(alt_str)
    .map_err(|e| js_error(&format!("perform_mann_whitney_u: {e}")))?;

  let continuity = continuity.unwrap_or(true);

  let result = nonparametric::mann_whitney_u_impl(x_vec, y_vec, alt, continuity)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_wilcoxon_signed_rank_one_sample(
    x_data: Float64Array,
    mu0: f64,
    alternative: Option<String>,
    continuity: Option<bool>,
    method: Option<String>,
    exact_n_max: Option<usize>,
) -> Result<JsValue, JsValue> {
    let x_vec: Vec<f64> = x_data.to_vec();

    let alt_str = alternative.as_deref().unwrap_or("two_sided");
    let alt = nonparametric::Alternative::from_str(alt_str)
        .map_err(|e| js_error(&format!("perform_wilcoxon_signed_rank_one_sample: {e}")))?;

    let continuity = continuity.unwrap_or(true);
    let exact_n_max = exact_n_max.unwrap_or(25);

    let result = nonparametric::wilcoxon_signed_rank_one_sample_impl(
        x_vec,
        mu0,
        alt,
        continuity,
        method.as_deref(),
        exact_n_max,
    )
    .map_err(|e| js_error(&e))?;

    to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_wilcoxon_signed_rank_paired(
    x_data: Float64Array,
    y_data: Float64Array,
    alternative: Option<String>,
    continuity: Option<bool>,
    method: Option<String>,
    exact_n_max: Option<usize>,
) -> Result<JsValue, JsValue> {
    let x_vec: Vec<f64> = x_data.to_vec();
    let y_vec: Vec<f64> = y_data.to_vec();

    let alt_str = alternative.as_deref().unwrap_or("two_sided");
    let alt = nonparametric::Alternative::from_str(alt_str)
        .map_err(|e| js_error(&format!("perform_wilcoxon_signed_rank_paired: {e}")))?;

    let continuity = continuity.unwrap_or(true);
    let exact_n_max = exact_n_max.unwrap_or(25);

    let result = nonparametric::wilcoxon_signed_rank_paired_impl(
        x_vec,
        y_vec,
        alt,
        continuity,
        method.as_deref(),
        exact_n_max,
    )
    .map_err(|e| js_error(&e))?;

    to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_kruskal_wallis(
  values: Float64Array,
  groups: Uint32Array,
) -> Result<JsValue, JsValue> {
  let values_vec: Vec<f64> = values.to_vec();
  let groups_vec: Vec<u32> = groups.to_vec();

  let result = nonparametric::kruskal_wallis_impl(values_vec, groups_vec)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_fill_missing(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<data_processing::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("process_fill_missing: invalid columns payload: {e}")))?;
  let parsed_config: data_processing::FillMissingConfig = from_value(config)
    .map_err(|e| js_error(&format!("process_fill_missing: invalid config payload: {e}")))?;

  let result = data_processing::process_fill_missing_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_dataset_operation(
  columns: JsValue,
  request: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<data_processing::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("process_dataset_operation: invalid columns payload: {e}")))?;
  let parsed_request: data_processing::ProcessingRequest = from_value(request)
    .map_err(|e| js_error(&format!("process_dataset_operation: invalid request payload: {e}")))?;

  let result = data_processing::execute_processing_impl(parsed_columns, parsed_request)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_fill_missing_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: data_processing::FillMissingConfig = from_value(config)
    .map_err(|e| js_error(&format!("process_fill_missing_bridged: invalid config payload: {e}")))?;

  let result = data_processing::process_fill_missing_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_dataset_operation_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  request: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_request: data_processing::ProcessingRequest = from_value(request)
    .map_err(|e| js_error(&format!("process_dataset_operation_bridged: invalid request payload: {e}")))?;

  let result = data_processing::execute_processing_impl(parsed_columns, parsed_request)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_dataset_pair_operation(
  left_columns: JsValue,
  right_columns: JsValue,
  request: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_left_columns: Vec<data_processing::ColumnData> = from_value(left_columns)
    .map_err(|e| js_error(&format!("process_dataset_pair_operation: invalid left columns payload: {e}")))?;
  let parsed_right_columns: Vec<data_processing::ColumnData> = from_value(right_columns)
    .map_err(|e| js_error(&format!("process_dataset_pair_operation: invalid right columns payload: {e}")))?;
  let parsed_request: data_processing::ProcessingRequest = from_value(request)
    .map_err(|e| js_error(&format!("process_dataset_pair_operation: invalid request payload: {e}")))?;

  let result = data_processing::execute_pair_processing_impl(parsed_left_columns, parsed_right_columns, parsed_request)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_dataset_pair_operation_bridged(
  left_schema: JsValue,
  left_numeric_columns: Array,
  left_numeric_validity: Array,
  left_string_columns: Array,
  right_schema: JsValue,
  right_numeric_columns: Array,
  right_numeric_validity: Array,
  right_string_columns: Array,
  request: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_left_columns = data_bridge::columns_from_bridged_js(
    left_schema,
    left_numeric_columns,
    left_numeric_validity,
    left_string_columns,
  )?;
  let parsed_right_columns = data_bridge::columns_from_bridged_js(
    right_schema,
    right_numeric_columns,
    right_numeric_validity,
    right_string_columns,
  )?;
  let parsed_request: data_processing::ProcessingRequest = from_value(request)
    .map_err(|e| js_error(&format!("process_dataset_pair_operation_bridged: invalid request payload: {e}")))?;

  let result = data_processing::execute_pair_processing_impl(parsed_left_columns, parsed_right_columns, parsed_request)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_rename_columns(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<data_processing::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("process_rename_columns: invalid columns payload: {e}")))?;
  let parsed_config: data_processing::RenameColumnsConfig = from_value(config)
    .map_err(|e| js_error(&format!("process_rename_columns: invalid config payload: {e}")))?;

  let result = data_processing::process_rename_columns_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn process_rename_columns_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: data_processing::RenameColumnsConfig = from_value(config)
    .map_err(|e| js_error(&format!("process_rename_columns_bridged: invalid config payload: {e}")))?;

  let result = data_processing::process_rename_columns_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_table_one(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<table_one::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("perform_table_one: invalid columns payload: {e}")))?;
  let parsed_config: table_one::TableOneConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_table_one: invalid config payload: {e}")))?;

  let result = table_one::build_table_one_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_table_one_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: table_one::TableOneConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_table_one_bridged: invalid config payload: {e}")))?;

  let result = table_one::build_table_one_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_table_two(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<table_two::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("perform_table_two: invalid columns payload: {e}")))?;
  let parsed_config: table_two::TableTwoConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_table_two: invalid config payload: {e}")))?;

  let result = table_two::build_table_two_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_table_two_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: table_two::TableTwoConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_table_two_bridged: invalid config payload: {e}")))?;

  let result = table_two::build_table_two_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_lmm(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<mixed_effects::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("perform_lmm: invalid columns payload: {e}")))?;
  let parsed_config: mixed_effects::LmmConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_lmm: invalid config payload: {e}")))?;

  let result = mixed_effects::fit_lmm_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_lmm_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: mixed_effects::LmmConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_lmm_bridged: invalid config payload: {e}")))?;

  let result = mixed_effects::fit_lmm_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_mmrm(
  columns: JsValue,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns: Vec<mixed_effects::ColumnData> = from_value(columns)
    .map_err(|e| js_error(&format!("perform_mmrm: invalid columns payload: {e}")))?;
  let parsed_config: mixed_effects::MmrmConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_mmrm: invalid config payload: {e}")))?;

  let result = mixed_effects::fit_mmrm_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_mmrm_bridged(
  schema: JsValue,
  numeric_columns: Array,
  numeric_validity: Array,
  string_columns: Array,
  config: JsValue,
) -> Result<JsValue, JsValue> {
  let parsed_columns = data_bridge::columns_from_bridged_js(
    schema,
    numeric_columns,
    numeric_validity,
    string_columns,
  )?;
  let parsed_config: mixed_effects::MmrmConfig = from_value(config)
    .map_err(|e| js_error(&format!("perform_mmrm_bridged: invalid config payload: {e}")))?;

  let result = mixed_effects::fit_mmrm_impl(parsed_columns, parsed_config)
    .map_err(|e| js_error(&e))?;
  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_survival_analysis(
  time_data: Float64Array,
  event_data: Float64Array,
  group_data: Option<Array>,
  ci_level: Option<f64>,
  tau: Option<f64>,
) -> Result<JsValue, JsValue> {
  let time_vec: Vec<f64> = time_data.to_vec();
  let event_raw: Vec<f64> = event_data.to_vec();
  let event_vec: Vec<usize> = event_raw.iter().map(|&x| x as usize).collect();

  let group_vec: Option<Vec<String>> = if let Some(arr) = group_data {
    let mut out = Vec::new();
    for i in 0..arr.length() {
      if let Some(s) = arr.get(i).as_string() {
        out.push(s);
      } else {
        out.push(String::new());
      }
    }
    Some(out)
  } else {
    None
  };

  let result = survival::perform_survival_analysis_impl(
    &time_vec,
    &event_vec,
    group_vec.as_deref(),
    ci_level.unwrap_or(0.95),
    tau,
  ).map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_rmst_regression(
  time_data: Float64Array,
  event_data: Float64Array,
  x_data: Float64Array,
  n: usize,
  p: usize,
  tau: Option<f64>,
  ci_level: Option<f64>,
  variable_names: Option<Array>,
) -> Result<JsValue, JsValue> {
  let time_vec: Vec<f64> = time_data.to_vec();
  let event_raw: Vec<f64> = event_data.to_vec();
  let event_vec: Vec<usize> = event_raw.iter().map(|&x| x as usize).collect();
  let x_vec: Vec<f64> = x_data.to_vec();
  let variable_names = rmst_regression::array_to_variable_names(variable_names, p)
    .map_err(|e| js_error(&e))?;

  let result = rmst_regression::fit_rmst_regression(
    &time_vec,
    &event_vec,
    &x_vec,
    n,
    p,
    tau,
    ci_level.unwrap_or(0.95),
    variable_names,
  ).map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}

#[wasm_bindgen]
pub fn perform_emax_fit(
  x_data: Float64Array,
  y_data: Float64Array,
  include_e0: bool,
  include_gamma: bool,
) -> Result<JsValue, JsValue> {
  let x_vec: Vec<f64> = x_data.to_vec();
  let y_vec: Vec<f64> = y_data.to_vec();

  let result = emax::fit_emax_impl(x_vec, y_vec, include_e0, include_gamma)
    .map_err(|e| js_error(&e))?;

  to_value(&result).map_err(|e| e.into())
}
