pub use crate::data_bridge::SharedColumnData as ColumnData;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use statrs::distribution::{ContinuousCDF, Normal, StudentsT};
use std::collections::{HashMap, HashSet};

/// 回归模型类型
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ModelType {
    #[serde(rename = "logistic")]
    Logistic,
    #[serde(rename = "cox")]
    Cox,
    #[serde(rename = "poisson")]
    Poisson,
    #[serde(rename = "negative_binomial")]
    NegativeBinomial,
    #[serde(rename = "linear")]
    Linear,
}

/// 变量类型（连续 / 分类）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum VariableType {
    #[serde(rename = "continuous")]
    Continuous,
    #[serde(rename = "categorical")]
    Categorical,
}

/// 分类变量的水平（类别）定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoricalLevel {
    pub level: String,
    pub is_reference: bool,
}

/// 变量定义（名称、类型及分类水平）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableDefinition {
    pub name: String,
    pub var_type: VariableType,
    /// 仅对分类变量有效：列出所有水平，并标记参考水平
    pub levels: Option<Vec<CategoricalLevel>>,
}

/// Table 2 的配置参数
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableTwoConfig {
    /// 结局变量名
    pub outcome: String,
    /// Cox 回归的时间变量名
    pub time_variable: Option<String>,
    /// Cox 回归的事件变量名（通常为 0/1）
    pub event_variable: Option<String>,
    /// 自变量（预测因子）列表
    pub predictors: Vec<VariableDefinition>,
    /// 使用的回归模型类型
    pub model_type: ModelType,
    /// 调整分析所使用的协变量名列表
    pub adjusted_covariates: Vec<String>,
    /// 置信水平（默认 0.95）
    pub ci_level: Option<f64>,
    /// 缺失值处理策略（用于脚注展示）
    pub missing_strategy: Option<String>,
    /// 是否在分类变量中展示参考水平行（默认 true）
    pub show_reference_rows: Option<bool>,
}

/// 单个效应量估计结果（点估计、置信区间与 p 值）
#[derive(Debug, Clone, Serialize)]
pub struct EffectEstimate {
    /// 效应量点估计（OR/HR/IRR/Beta）
    pub estimate: f64,
    /// 置信区间下限
    pub ci_lower: f64,
    /// 置信区间上限
    pub ci_upper: f64,
    /// p 值
    pub p_value: f64,
    /// 展示文本，例如 "2.34 (1.23, 4.56)"
    pub display: String,
    /// p 值展示文本，例如 "< 0.001"
    pub p_display: String,
}

/// 单个变量（或某个分类水平）的输出行
#[derive(Debug, Clone, Serialize)]
pub struct VariableResult {
    pub variable: String,
    /// 分类变量的水平描述（连续变量为 None）
    pub level: Option<String>,
    /// 是否为参考水平
    pub is_reference: bool,
    /// 粗模型（不调整）
    pub crude: Option<EffectEstimate>,
    /// 调整模型（调整协变量）
    pub adjusted: Option<EffectEstimate>,
}

/// Table 2 的最终输出结构
#[derive(Debug, Clone, Serialize)]
pub struct TableTwoOutput {
    pub title: String,
    pub model_type: String,
    pub effect_measure: String, // "OR" / "HR" / "IRR" / "Beta"
    pub results: Vec<VariableResult>,
    pub footnotes: Vec<String>,
    pub n_total: usize,
    pub n_events: Option<usize>, // Cox/Logistic 的事件数
}

/// 将 JSON 值转换为 f64（空值/无法解析返回 None）
fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                trimmed.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

/// 将 JSON 值转换为字符串（空值/空白返回 None）
fn as_string(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// 格式化 p 值显示
fn format_p_value(p: f64) -> String {
    if !p.is_finite() || p < 0.0 {
        return "NA".to_string();
    }
    if p < 0.001 {
        "< 0.001".to_string()
    } else {
        format!("{:.3}", p)
    }
}

fn z_quantile(ci_level: f64) -> f64 {
    let alpha = 1.0 - ci_level;
    let normal = Normal::new(0.0, 1.0).expect("Normal(0,1) should be valid");
    normal.inverse_cdf(1.0 - alpha / 2.0)
}

fn t_quantile(ci_level: f64, df: usize) -> f64 {
    if df == 0 {
        return z_quantile(ci_level);
    }
    let alpha = 1.0 - ci_level;
    match StudentsT::new(0.0, 1.0, df as f64) {
        Ok(dist) => dist.inverse_cdf(1.0 - alpha / 2.0),
        Err(_) => z_quantile(ci_level),
    }
}

/// 根据回归系数与标准误计算效应量、置信区间与展示文本
fn calculate_effect_estimate(
    beta: f64,
    se: f64,
    p_value: f64,
    model_type: ModelType,
    ci_level: f64,
    df: Option<usize>,
) -> EffectEstimate {
    let z = match model_type {
        ModelType::Linear => match df {
            Some(d) => t_quantile(ci_level, d),
            None => {
                eprintln!(
                    "Warning: Linear regression CI requested without df, falling back to z"
                );
                z_quantile(ci_level)
            }
        },
        _ => z_quantile(ci_level),
    };

    let (estimate, ci_lower, ci_upper, display) = match model_type {
        ModelType::Linear => {
            // 线性回归：直接使用 beta 作为效应量，CI 为 beta ± z * se。
            let ci_lower = beta - z * se;
            let ci_upper = beta + z * se;
            let display = format!("{:.2} ({:.2}, {:.2})", beta, ci_lower, ci_upper);
            (beta, ci_lower, ci_upper, display)
        }
        _ => {
            // Logistic/Cox/Poisson：对 beta 取 exp 得到 OR/HR/IRR。
            let estimate = beta.exp();
            let ci_lower = (beta - z * se).exp();
            let ci_upper = (beta + z * se).exp();
            let display = format!("{:.2} ({:.2}, {:.2})", estimate, ci_lower, ci_upper);
            (estimate, ci_lower, ci_upper, display)
        }
    };

    EffectEstimate {
        estimate,
        ci_lower,
        ci_upper,
        p_value,
        display,
        p_display: format_p_value(p_value),
    }
}

/// 判断效应量估计是否有效（beta、标准误、p 值均为有限数）
fn is_valid_estimate(beta: f64, se: f64, p_value: f64) -> bool {
    beta.is_finite()
        && se.is_finite()
        && se > 0.0
        && p_value.is_finite()
        && p_value >= 0.0
        && p_value <= 1.0
        && beta.abs() < 20.0
        && se < 10.0
}

/// 拟合单一自变量的粗模型（不调整），返回 beta / se / p
fn fit_crude_model(
    outcome_data: &[f64],
    predictor_data: &[f64],
    model_type: ModelType,
    time_data: Option<&[f64]>,
    event_data: Option<&[f64]>,
) -> Result<(f64, f64, f64), String> {
    use ndarray::{Array1, Array2};

    let n = outcome_data.len();
    if n == 0 {
        return Err("Empty data".to_string());
    }

    match model_type {
        ModelType::Logistic => {
            // Logistic 回归（包含截距）
            let y = outcome_data.to_vec();
            let x = predictor_data.to_vec();
            
            let result = crate::logistic_regression::binary_logistic_regression_impl(
                y,
                x,
                n,
                1, // 单一自变量
                Some(100),
                Some(1e-6),
                Some(true), // 包含截距
            )?;

            // 取系数向量中的第 1 个（第 0 个为截距）
            if result.coefficients.len() < 2 {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[1];
            let se = result.standard_errors.get(1).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(1).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Cox => {
            // Cox 比例风险模型
            let time = time_data.ok_or("Cox regression requires time data")?;
            let event = event_data.ok_or("Cox regression requires event data")?;

            let time_arr = Array1::from_vec(time.to_vec());
            let event_arr: Array1<usize> = event.iter().map(|&x| x as usize).collect();
            let mut covariates = Array2::<f64>::zeros((n, 1));
            
            for i in 0..n {
                covariates[[i, 0]] = predictor_data[i];
            }

            let cox_data = crate::cox_regression::CoxData::new(
                time_arr,
                event_arr,
                covariates,
                None,
            )?;

            let result = crate::cox_regression::fit_cox_regression(
                &cox_data,
                crate::cox_regression::TiesMethod::Efron,
                100,
                1e-6,
            )?;

            if result.coefficients.is_empty() {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[0];
            let se = result.std_errors.get(0).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(0).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Linear => {
            // 线性回归（OLS）
            let y = outcome_data.to_vec();
            let x = predictor_data.to_vec();

            let result = crate::linear_regression::ols_regression_adv_impl(
                y,
                x,
                n,
                1,
                true,
                0.95,
            )?;

            // ols_regression_adv_impl 不会自动添加截距项；单一自变量时系数位于 index 0
            if result.coefficients.is_empty() {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[0];
            let se = result.standard_errors.get(0).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(0).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Poisson | ModelType::NegativeBinomial => {
            Err("Poisson/Negative Binomial regression not yet implemented".to_string())
        }
    }
}

/// 拟合“单一自变量 + 协变量”的调整模型，返回该自变量的 beta / se / p
fn fit_adjusted_model(
    outcome_data: &[f64],
    predictor_data: &[f64],
    covariate_data: &[Vec<f64>],
    model_type: ModelType,
    time_data: Option<&[f64]>,
    event_data: Option<&[f64]>,
    predictor_index: usize,
) -> Result<(f64, f64, f64), String> {
    use ndarray::{Array1, Array2};

    let n = outcome_data.len();
    if n == 0 {
        return Err("Empty data".to_string());
    }

    let n_covariates = covariate_data.len();
    let total_predictors = 1 + n_covariates; // predictor + covariates

    match model_type {
        ModelType::Logistic => {
            let y = outcome_data.to_vec();
            let mut x = Vec::with_capacity(n * total_predictors);
            
            for i in 0..n {
                x.push(predictor_data[i]);
                for cov in covariate_data {
                    x.push(cov[i]);
                }
            }

            let result = crate::logistic_regression::binary_logistic_regression_impl(
                y,
                x,
                n,
                total_predictors,
                Some(100),
                Some(1e-6),
                Some(true),
            )?;

            // binary_logistic_regression_impl(intercept=true) 的系数布局为：
            // [0]=截距，[1..] 为各预测变量。
            if result.coefficients.len() < 2 {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[1];
            let se = result.standard_errors.get(1).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(1).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Cox => {
            let time = time_data.ok_or("Cox regression requires time data")?;
            let event = event_data.ok_or("Cox regression requires event data")?;

            let time_arr = Array1::from_vec(time.to_vec());
            let event_arr: Array1<usize> = event.iter().map(|&x| x as usize).collect();
            let mut covariates = Array2::<f64>::zeros((n, total_predictors));
            
            for i in 0..n {
                covariates[[i, 0]] = predictor_data[i];
                for (j, cov) in covariate_data.iter().enumerate() {
                    covariates[[i, j + 1]] = cov[i];
                }
            }

            let cox_data = crate::cox_regression::CoxData::new(
                time_arr,
                event_arr,
                covariates,
                None,
            )?;

            let result = crate::cox_regression::fit_cox_regression(
                &cox_data,
                crate::cox_regression::TiesMethod::Efron,
                100,
                1e-6,
            )?;

            if result.coefficients.is_empty() {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[0];
            let se = result.std_errors.get(0).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(0).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Linear => {
            let y = outcome_data.to_vec();
            let mut x = Vec::with_capacity(n * total_predictors);
            
            for i in 0..n {
                x.push(predictor_data[i]);
                for cov in covariate_data {
                    x.push(cov[i]);
                }
            }

            let result = crate::linear_regression::ols_regression_adv_impl(
                y,
                x,
                n,
                total_predictors,
                true,
                0.95,
            )?;

            // ols_regression_adv_impl 不会自动添加截距项；第 0 个系数对应 predictor_data
            if result.coefficients.is_empty() {
                return Err("Insufficient coefficients".to_string());
            }
            let beta = result.coefficients[0];
            let se = result.standard_errors.get(0).copied()
                .ok_or("Missing standard error")?;
            let p_value = result.p_values.get(0).copied()
                .ok_or("Missing p-value")?;

            Ok((beta, se, p_value))
        }
        ModelType::Poisson | ModelType::NegativeBinomial => {
            Err("Poisson/Negative Binomial regression not yet implemented".to_string())
        }
    }
}

/// 拟合“多自变量”的粗模型（不调整），返回每个自变量的 beta / se / p
fn fit_crude_model_multi(
    outcome_data: &[f64],
    x_data: &[f64],
    n: usize,
    m: usize,
    model_type: ModelType,
    time_data: Option<&[f64]>,
    event_data: Option<&[f64]>,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>), String> {
    use ndarray::{Array1, Array2};

    if n == 0 {
        return Err("Empty data".to_string());
    }
    if m == 0 {
        return Err("No predictors".to_string());
    }
    if outcome_data.len() != n {
        return Err("Outcome length mismatch".to_string());
    }
    if x_data.len() != n * m {
        return Err("Predictor matrix length mismatch".to_string());
    }

    match model_type {
        ModelType::Logistic => {
            let y = outcome_data.to_vec();
            let x = x_data.to_vec();
            
            let result = crate::logistic_regression::binary_logistic_regression_impl(
                y,
                x,
                n,
                m,
                Some(100),
                Some(1e-6),
                Some(true),
            )?;

            // binary_logistic_regression_impl(intercept=true) 的系数布局为：
            // [0]=截距，[1..] 为各预测变量。
            if result.coefficients.len() < m + 1 {
                return Err("Insufficient coefficients".to_string());
            }
            if result.standard_errors.len() < m + 1 {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < m + 1 {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[1..=m].to_vec(),
                result.standard_errors[1..=m].to_vec(),
                result.p_values[1..=m].to_vec(),
            ))
        }
        ModelType::Cox => {
            let time = time_data.ok_or("Cox regression requires time data")?;
            let event = event_data.ok_or("Cox regression requires event data")?;

            let time_arr = Array1::from_vec(time.to_vec());
            let event_arr: Array1<usize> = event.iter().map(|&x| x as usize).collect();
            let covariates = Array2::from_shape_vec((n, m), x_data.to_vec())
                .map_err(|_| "Invalid covariates matrix".to_string())?;

            let cox_data = crate::cox_regression::CoxData::new(
                time_arr,
                event_arr,
                covariates,
                None,
            )?;

            let result = crate::cox_regression::fit_cox_regression(
                &cox_data,
                crate::cox_regression::TiesMethod::Efron,
                100,
                1e-6,
            )?;

            if result.coefficients.len() < m {
                return Err("Insufficient coefficients".to_string());
            }
            if result.std_errors.len() < m {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < m {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[0..m].to_vec(),
                result.std_errors[0..m].to_vec(),
                result.p_values[0..m].to_vec(),
            ))
        }
        ModelType::Linear => {
            let y = outcome_data.to_vec();
            let x = x_data.to_vec();

            let result = crate::linear_regression::ols_regression_adv_impl(
                y,
                x,
                n,
                m,
                true,
                0.95,
            )?;

            // ols_regression_adv_impl 不会自动添加截距项；系数布局为 [0..m)
            if result.coefficients.len() < m {
                return Err("Insufficient coefficients".to_string());
            }
            if result.standard_errors.len() < m {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < m {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[0..m].to_vec(),
                result.standard_errors[0..m].to_vec(),
                result.p_values[0..m].to_vec(),
            ))
        }
        ModelType::Poisson | ModelType::NegativeBinomial => {
            Err("Poisson/Negative Binomial regression not yet implemented".to_string())
        }
    }
}

/// 拟合“多自变量（如分类变量的虚拟变量） + 协变量”的调整模型，返回前 m 个自变量（目标虚拟变量）的 beta / se / p
fn fit_adjusted_model_multi(
    outcome_data: &[f64],
    x_data: &[f64],
    n: usize,
    m: usize,
    covariate_data: &[Vec<f64>],
    model_type: ModelType,
    time_data: Option<&[f64]>,
    event_data: Option<&[f64]>,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>), String> {
    use ndarray::{Array1, Array2};

    if n == 0 {
        return Err("Empty data".to_string());
    }
    if m == 0 {
        return Err("No predictors".to_string());
    }
    if outcome_data.len() != n {
        return Err("Outcome length mismatch".to_string());
    }
    if x_data.len() != n * m {
        return Err("Predictor matrix length mismatch".to_string());
    }

    let n_covariates = covariate_data.len();
    for (idx, cov) in covariate_data.iter().enumerate() {
        if cov.len() != n {
            return Err(format!("Covariate length mismatch at index {idx}"));
        }
    }
    let total_predictors = m + n_covariates;

    match model_type {
        ModelType::Logistic => {
            let y = outcome_data.to_vec();
            let mut x = Vec::with_capacity(n * total_predictors);

            // 先放 m 个虚拟变量，再放协变量，保持系数顺序可预测
            for i in 0..n {
                let row_start = i * m;
                x.extend_from_slice(&x_data[row_start..row_start + m]);
                for cov in covariate_data {
                    x.push(cov[i]);
                }
            }

            let result = crate::logistic_regression::binary_logistic_regression_impl(
                y,
                x,
                n,
                total_predictors,
                Some(100),
                Some(1e-6),
                Some(true),
            )?;

            // intercept=true: [0]=截距，[1..] 为各预测变量（顺序同输入矩阵列）
            if result.coefficients.len() < total_predictors + 1 {
                return Err("Insufficient coefficients".to_string());
            }
            if result.standard_errors.len() < total_predictors + 1 {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < total_predictors + 1 {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[1..=m].to_vec(),
                result.standard_errors[1..=m].to_vec(),
                result.p_values[1..=m].to_vec(),
            ))
        }
        ModelType::Cox => {
            let time = time_data.ok_or("Cox regression requires time data")?;
            let event = event_data.ok_or("Cox regression requires event data")?;

            let time_arr = Array1::from_vec(time.to_vec());
            let event_arr: Array1<usize> = event.iter().map(|&x| x as usize).collect();
            let mut covariates = Array2::<f64>::zeros((n, total_predictors));

            for i in 0..n {
                let row_start = i * m;
                for j in 0..m {
                    covariates[[i, j]] = x_data[row_start + j];
                }
                for (k, cov) in covariate_data.iter().enumerate() {
                    covariates[[i, m + k]] = cov[i];
                }
            }

            let cox_data = crate::cox_regression::CoxData::new(
                time_arr,
                event_arr,
                covariates,
                None,
            )?;

            let result = crate::cox_regression::fit_cox_regression(
                &cox_data,
                crate::cox_regression::TiesMethod::Efron,
                100,
                1e-6,
            )?;

            if result.coefficients.len() < total_predictors {
                return Err("Insufficient coefficients".to_string());
            }
            if result.std_errors.len() < total_predictors {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < total_predictors {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[0..m].to_vec(),
                result.std_errors[0..m].to_vec(),
                result.p_values[0..m].to_vec(),
            ))
        }
        ModelType::Linear => {
            let y = outcome_data.to_vec();
            let mut x = Vec::with_capacity(n * total_predictors);

            for i in 0..n {
                let row_start = i * m;
                x.extend_from_slice(&x_data[row_start..row_start + m]);
                for cov in covariate_data {
                    x.push(cov[i]);
                }
            }

            let result = crate::linear_regression::ols_regression_adv_impl(
                y,
                x,
                n,
                total_predictors,
                true,
                0.95,
            )?;

            // ols_regression_adv_impl 不会自动添加截距项；前 m 个系数对应 x_data 的 m 个虚拟变量
            if result.coefficients.len() < total_predictors {
                return Err("Insufficient coefficients".to_string());
            }
            if result.standard_errors.len() < total_predictors {
                return Err("Missing standard errors".to_string());
            }
            if result.p_values.len() < total_predictors {
                return Err("Missing p-values".to_string());
            }

            Ok((
                result.coefficients[0..m].to_vec(),
                result.standard_errors[0..m].to_vec(),
                result.p_values[0..m].to_vec(),
            ))
        }
        ModelType::Poisson | ModelType::NegativeBinomial => {
            Err("Poisson/Negative Binomial regression not yet implemented".to_string())
        }
    }
}

/// 构造 Table 2 的输出
pub fn build_table_two_impl(
    columns: Vec<ColumnData>,
    config: TableTwoConfig,
) -> Result<TableTwoOutput, String> {
    let ci_level = match config.ci_level {
        Some(v) if v > 0.0 && v < 1.0 => v,
        _ => 0.95,
    };
    let show_reference = config.show_reference_rows.unwrap_or(true);

    // 1. 构造列名到列数据的映射
    let col_map: HashMap<String, ColumnData> = columns
        .into_iter()
        .map(|c| (c.name.clone(), c))
        .collect();

    // 2. 过滤掉缺失值（complete-case）
    let mut valid_indices: Vec<usize> = Vec::new();
    let (mut outcome_data, mut time_data, mut event_data) = if config.model_type == ModelType::Cox {
        // Cox 回归：需要时间和事件数据
        let time_var = config
            .time_variable
            .as_ref()
            .ok_or("Cox regression requires time_variable")?;
        let event_var = config
            .event_variable
            .as_ref()
            .ok_or("Cox regression requires event_variable")?;

        let time_col = col_map
            .get(time_var)
            .ok_or_else(|| format!("Time variable not found: {}", time_var))?;
        let event_col = col_map
            .get(event_var)
            .ok_or_else(|| format!("Event variable not found: {}", event_var))?;

        let n_rows = time_col.values.len();
        if event_col.values.len() != n_rows {
            return Err("Time/event length mismatch".to_string());
        }

        let time_raw: Vec<Option<f64>> = time_col.values.iter().map(as_f64).collect();
        let event_raw: Vec<Option<f64>> = event_col.values.iter().map(as_f64).collect();

        for i in 0..n_rows {
            if time_raw[i].is_some() && event_raw[i].is_some() {
                valid_indices.push(i);
            }
        }

        if valid_indices.is_empty() {
            return Err("No complete cases available for Cox regression after removing missing values".to_string());
        }

        let time_valid: Vec<f64> = valid_indices
            .iter()
            .filter_map(|&i| time_raw.get(i).and_then(|&x| x))
            .collect();
        let event_valid: Vec<f64> = valid_indices
            .iter()
            .filter_map(|&i| event_raw.get(i).and_then(|&x| x))
            .collect();

        // Cox 模型内部用 event(0/1) 作为“结局”向量；time/event 另行传入
        (event_valid.clone(), Some(time_valid), Some(event_valid))
    } else {
        // 非 Cox：只要求 outcome 不缺失
        let outcome_col = col_map
            .get(&config.outcome)
            .ok_or_else(|| format!("Outcome variable not found: {}", config.outcome))?;

        let n_rows = outcome_col.values.len();
        let outcome_data_raw: Vec<Option<f64>> = outcome_col.values.iter().map(as_f64).collect();

        for i in 0..n_rows {
            if outcome_data_raw[i].is_some() {
                valid_indices.push(i);
            }
        }

        if valid_indices.is_empty() {
            return Err("Outcome variable has no valid data".to_string());
        }

        let outcome_data: Vec<f64> = valid_indices
            .iter()
            .filter_map(|&i| outcome_data_raw.get(i).and_then(|&x| x))
            .collect();

        (outcome_data, None, None)
    };

    let mut excluded_covariates: Vec<String> = Vec::new();

    if !config.adjusted_covariates.is_empty() {
        let mut keep_mask = vec![true; valid_indices.len()];

        for cov_name in &config.adjusted_covariates {
            let cov_col = match col_map.get(cov_name) {
                Some(c) => c,
                None => {
                    eprintln!("Warning: Covariate {} not found in columns", cov_name);
                    excluded_covariates.push(cov_name.clone());
                    continue;
                }
            };

            let cov_raw: Vec<Option<f64>> = cov_col.values.iter().map(as_f64).collect();
            for (pos, &row_idx) in valid_indices.iter().enumerate() {
                if keep_mask[pos] && cov_raw.get(row_idx).and_then(|&x| x).is_none() {
                    keep_mask[pos] = false;
                }
            }
        }

        if keep_mask.iter().any(|&k| !k) {
            let mut new_valid_indices = Vec::with_capacity(valid_indices.len());
            let mut new_outcome_data = Vec::with_capacity(outcome_data.len());
            for (pos, &row_idx) in valid_indices.iter().enumerate() {
                if keep_mask[pos] {
                    new_valid_indices.push(row_idx);
                    new_outcome_data.push(outcome_data[pos]);
                }
            }

            let new_time_data = time_data.as_ref().map(|t| {
                t.iter()
                    .enumerate()
                    .filter_map(|(pos, &v)| if keep_mask[pos] { Some(v) } else { None })
                    .collect()
            });
            let new_event_data = event_data.as_ref().map(|e| {
                e.iter()
                    .enumerate()
                    .filter_map(|(pos, &v)| if keep_mask[pos] { Some(v) } else { None })
                    .collect()
            });

            valid_indices = new_valid_indices;
            outcome_data = new_outcome_data;
            time_data = new_time_data;
            event_data = new_event_data;
        }
    }

    let adjusted_covariate_names: Vec<String> = config
        .adjusted_covariates
        .iter()
        .filter(|name| !excluded_covariates.contains(*name))
        .cloned()
        .collect();

    let mut covariate_data_list: Vec<Vec<f64>> = Vec::new();
    for cov_name in &adjusted_covariate_names {
        let cov_col = col_map
            .get(cov_name)
            .ok_or_else(|| format!("Adjusted covariate not found: {}", cov_name))?;
        let cov_raw: Vec<Option<f64>> = cov_col.values.iter().map(as_f64).collect();
        let cov_data: Vec<f64> = valid_indices
            .iter()
            .map(|&i| {
                cov_raw
                    .get(i)
                    .and_then(|&x| x)
                    .ok_or_else(|| format!("Adjusted covariate {} has missing data after filtering", cov_name))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        covariate_data_list.push(cov_data);
    }

    let n_total = outcome_data.len();
    
    if n_total == 0 {
        return Err("No complete cases available after removing missing values".to_string());
    }

    let n_events = match config.model_type {
        ModelType::Cox => event_data
            .as_ref()
            .map(|e| e.iter().filter(|&&x| x == 1.0).count()),
        ModelType::Logistic => Some(outcome_data.iter().filter(|&&x| x == 1.0).count()),
        _ => None,
    };

    // 4. 逐个预测因子拟合粗模型与调整模型，并整理输出行
    let mut results: Vec<VariableResult> = Vec::new();

    for predictor_def in &config.predictors {
        let pred_col = col_map
            .get(&predictor_def.name)
            .ok_or_else(|| format!("Predictor not found: {}", predictor_def.name))?;

        match predictor_def.var_type {
            VariableType::Continuous => {
                let pred_raw: Vec<Option<f64>> = pred_col.values.iter().map(as_f64).collect();
                let pred_opt: Vec<Option<f64>> = valid_indices
                    .iter()
                    .map(|&i| pred_raw.get(i).and_then(|&x| x))
                    .collect();

                let keep_rows: Vec<usize> = pred_opt
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| if v.is_some() { Some(i) } else { None })
                    .collect();

                if keep_rows.is_empty() {
                    eprintln!(
                        "Warning: Predictor {} has no valid data after removing missing values, skipping",
                        predictor_def.name
                    );
                    continue;
                }

                let pred_data: Vec<f64> = keep_rows.iter().map(|&i| pred_opt[i].unwrap()).collect();
                let outcome_sub: Vec<f64> = keep_rows.iter().map(|&i| outcome_data[i]).collect();
                let time_sub: Option<Vec<f64>> = time_data
                    .as_ref()
                    .map(|t| keep_rows.iter().map(|&i| t[i]).collect());
                let event_sub: Option<Vec<f64>> = event_data
                    .as_ref()
                    .map(|e| keep_rows.iter().map(|&i| e[i]).collect());
                let covariates_sub_list: Vec<Vec<f64>> = covariate_data_list
                    .iter()
                    .map(|cov| keep_rows.iter().map(|&i| cov[i]).collect())
                    .collect();
                let n_sub = outcome_sub.len();

                let crude = match fit_crude_model(
                    &outcome_sub,
                    &pred_data,
                    config.model_type,
                    time_sub.as_deref(),
                    event_sub.as_deref(),
                ) {
                    Ok((beta, se, p)) => {
                        let df_crude = if config.model_type == ModelType::Linear {
                            Some(n_sub.saturating_sub(2))
                        } else {
                            None
                        };
                        if config.model_type == ModelType::Logistic && !is_valid_estimate(beta, se, p) {
                            eprintln!(
                                "Warning: Unstable estimate for {} (beta={:.4}, se={:.4}), possible separation. Result suppressed.",
                                predictor_def.name,
                                beta,
                                se
                            );
                            None
                        } else {
                            Some(calculate_effect_estimate(
                                beta,
                                se,
                                p,
                                config.model_type,
                                ci_level,
                                df_crude,
                            ))
                        }
                    }
                    Err(e) => {
                        eprintln!("Warning: Crude model failed for {}: {}", predictor_def.name, e);
                        None
                    }
                };

                let adjusted = if !adjusted_covariate_names.is_empty() {
                    match fit_adjusted_model(
                        &outcome_sub,
                        &pred_data,
                        &covariates_sub_list,
                        config.model_type,
                        time_sub.as_deref(),
                        event_sub.as_deref(),
                        0,
                    ) {
                        Ok((beta, se, p)) => {
                            let df_adjusted = if config.model_type == ModelType::Linear {
                                let n_adj_predictors = 1 + covariates_sub_list.len();
                                Some(n_sub.saturating_sub(n_adj_predictors + 1))
                            } else {
                                None
                            };
                            if config.model_type == ModelType::Logistic && !is_valid_estimate(beta, se, p) {
                                eprintln!(
                                    "Warning: Unstable estimate for {} (beta={:.4}, se={:.4}), possible separation. Result suppressed.",
                                    predictor_def.name,
                                    beta,
                                    se
                                );
                                None
                            } else {
                                Some(calculate_effect_estimate(
                                    beta,
                                    se,
                                    p,
                                    config.model_type,
                                    ci_level,
                                    df_adjusted,
                                ))
                            }
                        }
                        Err(e) => {
                            eprintln!("Warning: Adjusted model failed for {}: {}", predictor_def.name, e);
                            None
                        }
                    }
                } else {
                    None
                };

                results.push(VariableResult {
                    variable: predictor_def.name.clone(),
                    level: None,
                    is_reference: false,
                    crude,
                    adjusted,
                });
            }
            VariableType::Categorical => {
                // 分类变量：对每个非参考水平构造虚拟变量（one-hot，不含参考水平）并进行联合拟合
                let levels = predictor_def.levels.as_ref()
                    .ok_or("Categorical variable must have levels defined")?;

                let pred_strings_raw: Vec<Option<String>> = pred_col
                    .values
                    .iter()
                    .map(as_string)
                    .collect();
                
                // 将该列在 valid_indices 对应的行转成字符串值（用于分类水平匹配）
                let pred_strings: Vec<Option<String>> = valid_indices
                    .iter()
                    .map(|&i| pred_strings_raw.get(i).and_then(|x| x.clone()))
                    .collect();

                // 找到参考水平（reference level）
                let reference_level = levels
                    .iter()
                    .find(|l| l.is_reference)
                    .ok_or("Categorical variable must have a reference level")?;

                // 对该预测因子再次做 complete-case：分类变量自身缺失的行需要剔除
                let mut keep_rows: Vec<usize> = Vec::new();
                for i in 0..pred_strings.len() {
                    if pred_strings[i].is_some() {
                        keep_rows.push(i);
                    }
                }

                if keep_rows.is_empty() {
                    eprintln!("Warning: Categorical predictor {} has no valid data after removing missing values, skipping", predictor_def.name);
                    continue;
                }

                let observed_levels: HashSet<String> = keep_rows
                    .iter()
                    .filter_map(|&i| pred_strings[i].clone())
                    .collect();
                let non_ref_levels: Vec<&CategoricalLevel> = levels
                    .iter()
                    .filter(|l| !l.is_reference && observed_levels.contains(&l.level))
                    .collect();
                let m_dummies = non_ref_levels.len();

                if m_dummies == 0 {
                    if show_reference {
                        results.push(VariableResult {
                            variable: predictor_def.name.clone(),
                            level: Some(reference_level.level.clone()),
                            is_reference: true,
                            crude: None,
                            adjusted: None,
                        });
                    }
                    continue;
                }


                let outcome_sub: Vec<f64> = keep_rows.iter().map(|&i| outcome_data[i]).collect();
                let time_sub: Option<Vec<f64>> = time_data.as_ref().map(|t| keep_rows.iter().map(|&i| t[i]).collect());
                let event_sub: Option<Vec<f64>> = event_data.as_ref().map(|e| keep_rows.iter().map(|&i| e[i]).collect());

                let mut covariates_sub_list: Vec<Vec<f64>> = Vec::new();
                if !adjusted_covariate_names.is_empty() {
                    for cov in &covariate_data_list {
                        covariates_sub_list.push(keep_rows.iter().map(|&i| cov[i]).collect());
                    }
                }

                // 构造分类变量的虚拟变量设计矩阵（按行展开为一维向量）
                let n_sub = outcome_sub.len();
                let mut x_flat: Vec<f64> = Vec::with_capacity(n_sub * m_dummies);
                for &row_idx in &keep_rows {
                    let val = pred_strings[row_idx].as_ref().unwrap();
                    for lvl in &non_ref_levels {
                        x_flat.push(if val == &lvl.level { 1.0 } else { 0.0 });
                    }
                }

                // 拟合粗模型：所有虚拟变量一起进入模型（联合检验/联合估计）
                let crude_multi = match fit_crude_model_multi(
                    &outcome_sub,
                    &x_flat,
                    n_sub,
                    m_dummies,
                    config.model_type,
                    time_sub.as_deref(),
                    event_sub.as_deref(),
                ) {
                    Ok((betas, ses, ps)) => Some((betas, ses, ps)),
                    Err(e) => {
                        eprintln!("Warning: Crude model failed for {}: {}", predictor_def.name, e);
                        None
                    }
                };

                // 拟合调整模型：虚拟变量 + 协变量
                let adjusted_multi = if !adjusted_covariate_names.is_empty() {
                    match fit_adjusted_model_multi(
                        &outcome_sub,
                        &x_flat,
                        n_sub,
                        m_dummies,
                        &covariates_sub_list,
                        config.model_type,
                        time_sub.as_deref(),
                        event_sub.as_deref(),
                    ) {
                        Ok((betas, ses, ps)) => Some((betas, ses, ps)),
                        Err(e) => {
                            eprintln!("Warning: Adjusted model failed for {}: {}", predictor_def.name, e);
                            None
                        }
                    }
                } else {
                    None
                };

                // 参考水平行：作为基准，不计算效应量
                if show_reference {
                    results.push(VariableResult {
                        variable: predictor_def.name.clone(),
                        level: Some(reference_level.level.clone()),
                        is_reference: true,
                        crude: None,
                        adjusted: None,
                    });
                }

                // 逐个非参考水平输出（相对于参考水平）
                for (j, level_def) in non_ref_levels.iter().enumerate() {
                    let crude = crude_multi.as_ref().and_then(|(betas, ses, ps)| {
                        betas.get(j)
                            .zip(ses.get(j))
                            .zip(ps.get(j))
                            .and_then(|((&b, &se), &p)| {
                                let df_crude = if config.model_type == ModelType::Linear {
                                    Some(n_sub.saturating_sub(m_dummies + 1))
                                } else {
                                    None
                                };
                                if config.model_type == ModelType::Logistic && !is_valid_estimate(b, se, p) {
                                    eprintln!(
                                        "Warning: Unstable estimate for {} level {} (beta={:.4}, se={:.4}), possible separation. Result suppressed.",
                                        predictor_def.name,
                                        level_def.level,
                                        b,
                                        se
                                    );
                                    None
                                } else {
                                    Some(calculate_effect_estimate(
                                        b,
                                        se,
                                        p,
                                        config.model_type,
                                        ci_level,
                                        df_crude,
                                    ))
                                }
                            })
                    });

                    let adjusted = adjusted_multi.as_ref().and_then(|(betas, ses, ps)| {
                        betas.get(j)
                            .zip(ses.get(j))
                            .zip(ps.get(j))
                            .and_then(|((&b, &se), &p)| {
                                let df_adjusted = if config.model_type == ModelType::Linear {
                                    let n_adj_predictors = m_dummies + covariates_sub_list.len();
                                    Some(n_sub.saturating_sub(n_adj_predictors + 1))
                                } else {
                                    None
                                };
                                if config.model_type == ModelType::Logistic && !is_valid_estimate(b, se, p) {
                                    eprintln!(
                                        "Warning: Unstable estimate for {} level {} (beta={:.4}, se={:.4}), possible separation. Result suppressed.",
                                        predictor_def.name,
                                        level_def.level,
                                        b,
                                        se
                                    );
                                    None
                                } else {
                                    Some(calculate_effect_estimate(
                                        b,
                                        se,
                                        p,
                                        config.model_type,
                                        ci_level,
                                        df_adjusted,
                                    ))
                                }
                            })
                    });

                    results.push(VariableResult {
                        variable: predictor_def.name.clone(),
                        level: Some(format!("{} vs {}", level_def.level, reference_level.level)),
                        is_reference: false,
                        crude,
                        adjusted,
                    });
                }
            }
        }
    }

    // 6. 生成脚注与标题
    let mut footnotes = Vec::new();
    
    let effect_measure = match config.model_type {
        ModelType::Logistic => "OR",
        ModelType::Cox => "HR",
        ModelType::Poisson | ModelType::NegativeBinomial => "IRR",
        ModelType::Linear => "Beta",
    };

    footnotes.push(format!(
        "Effect estimates are presented as {} with {}% confidence intervals.",
        effect_measure,
        (ci_level * 100.0) as u8
    ));

    let actually_used = adjusted_covariate_names.join(", ");
    let adjusted_desc = if actually_used.is_empty() {
        "no covariates".to_string()
    } else {
        actually_used
    };

    footnotes.push(format!(
        "Crude: Unadjusted model with single predictor. Adjusted: Model adjusted for {}.",
        adjusted_desc
    ));

    if !excluded_covariates.is_empty() {
        footnotes.push(format!(
            "Note: The following covariates were excluded from adjusted analysis due to missing data: {}.",
            excluded_covariates.join(", ")
        ));
    }

    if let Some(strategy) = &config.missing_strategy {
        footnotes.push(format!("Missing data handling: {}", strategy));
    } else {
        footnotes.push("Missing data handling: Complete-case analysis (listwise deletion).".to_string());
    }

    let outcome_label = if config.model_type == ModelType::Cox {
        config
            .event_variable
            .clone()
            .unwrap_or_else(|| config.outcome.clone())
    } else {
        config.outcome.clone()
    };

    let title = format!(
        "Table 2. Association between predictors and {} ({})",
        outcome_label,
        match config.model_type {
            ModelType::Logistic => "Logistic Regression",
            ModelType::Cox => "Cox Proportional Hazards Model",
            ModelType::Poisson => "Poisson Regression",
            ModelType::NegativeBinomial => "Negative Binomial Regression",
            ModelType::Linear => "Linear Regression",
        }
    );

    Ok(TableTwoOutput {
        title,
        model_type: format!("{:?}", config.model_type),
        effect_measure: effect_measure.to_string(),
        results,
        footnotes,
        n_total,
        n_events,
    })
}
