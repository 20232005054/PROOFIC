use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};
use statrs::distribution::{FisherSnedecor, ContinuousCDF};
use super::ols_regression_impl;

/// 自变量筛选方法
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum SelectionMethod {
    Forward,   // 前进法
    Backward,  // 后退法
    Stepwise,  // 逐步法
}

/// 自变量筛选配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionConfig {
    /// 筛选方法
    pub method: SelectionMethod,
    /// 纳入阈值（p值）
    pub alpha_in: f64,
    /// 剔除阈值（p值）
    pub alpha_out: f64,
    /// 最大迭代次数
    pub max_iterations: usize,
}

impl Default for SelectionConfig {
    fn default() -> Self {
        Self {
            method: SelectionMethod::Stepwise,
            alpha_in: 0.05,
            alpha_out: 0.10,
            max_iterations: 300,
        }
    }
}

/// 单步操作记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionStep {
    /// 步骤编号
    pub step: usize,
    /// 操作类型："add" 或 "remove"
    pub action: String,
    /// 变量索引
    pub variable_index: usize,
    /// 变量名（如果提供）
    pub variable_name: Option<String>,
    /// 该变量的 p 值
    pub p_value: f64,
    /// 该变量的系数
    pub coefficient: f64,
    /// 标准误
    pub standard_error: f64,
    /// t 统计量
    pub t_value: f64,
    /// 当前模型中的变量索引列表
    pub current_variables: Vec<usize>,
    /// R²
    pub r_squared: f64,
    /// AIC
    pub aic: f64,
    /// BIC
    pub bic: f64,
}

/// 自变量筛选结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectionResult {
    /// 最终选中的变量索引
    pub selected_variables: Vec<usize>,
    /// 筛选过程的每一步记录
    pub steps: Vec<SelectionStep>,
    /// 最终模型的 AIC
    pub final_aic: f64,
    /// 最终模型的 BIC
    pub final_bic: f64,
    /// 最终模型的 R²
    pub final_r_squared: f64,
    /// 是否完成（未达到最大迭代次数）
    pub completed: bool,
}

/// 线性回归模型拟合结果
#[derive(Debug, Clone)]
pub struct OLSFitResult {
    /// 系数
    pub coefficients: Vec<f64>,
    /// 标准误差
    pub standard_errors: Vec<f64>,
    /// t 值
    pub t_values: Vec<f64>,
    /// p 值
    pub p_values: Vec<f64>,
    /// 残差平方和
    pub residual_sum_squares: f64,
    /// R²
    pub r_squared: f64,
    /// 调整后的 R²
    pub adj_r_squared: f64,
    /// AIC
    pub aic: f64,
    /// BIC
    pub bic: f64,
}

/// 前进法选择
pub fn forward_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = x_full.nrows();
    let m = x_full.ncols() - 1; // 减去截距列
    
    let mut selected: Vec<usize> = Vec::new();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    // 候选变量（不包括截距，索引从1开始）
    let mut candidates: Vec<usize> = (1..=m).collect();
    
    loop {
        if candidates.is_empty() || step_count >= config.max_iterations {
            break;
        }
        
        let mut best_variable: Option<usize> = None;
        let mut best_p_value = f64::INFINITY;
        let mut best_fit: Option<OLSFitResult> = None;
        
        // 构建当前模型（不包含新变量）
        let x_current = if selected.is_empty() {
            Array2::from_shape_fn((n, 1), |(_, _)| 1.0) // 只有截距
        } else {
            build_x_matrix(x_full, &selected)?
        };
        
        // 尝试每个候选变量
        for &var_idx in &candidates {
            let mut test_vars = selected.clone();
            test_vars.push(var_idx);
            test_vars.sort_unstable();
            
            // 构建包含新变量的模型
            let x_with_var = build_x_matrix(x_full, &test_vars)?;
            
            // 使用F test计算p值
            match calculate_f_test_p_value(y, &x_with_var, &x_current) {
                Ok(p_value) => {
                    if p_value < best_p_value {
                        // 拟合完整模型以获取系数等信息
                        match ols_fit(y, &x_with_var) {
                            Ok(fit_result) => {
                                best_p_value = p_value;
                                best_variable = Some(var_idx);
                                best_fit = Some(fit_result);
                            }
                            _ => continue,
                        }
                    }
                }
                Err(_) => continue,
            }
        }
        
        // 判断是否纳入
        if let Some(var_idx) = best_variable {
            if best_p_value < config.alpha_in {
                selected.push(var_idx);
                selected.sort_unstable();
                candidates.retain(|&v| v != var_idx);
                
                let fit = best_fit.unwrap();
                step_count += 1;
                
                // 找到该变量在系数向量中的位置
                let coef_idx = selected.iter().position(|&v| v == var_idx).unwrap();
                
                steps.push(SelectionStep {
                    step: step_count,
                    action: "add".to_string(),
                    variable_index: var_idx,
                    variable_name: variable_names.and_then(|names| names.get(var_idx - 1).cloned()),
                    p_value: best_p_value,
                    coefficient: fit.coefficients[coef_idx + 1],
                    standard_error: fit.standard_errors[coef_idx + 1],
                    t_value: fit.t_values[coef_idx + 1],
                    current_variables: selected.clone(),
                    r_squared: fit.r_squared,
                    aic: fit.aic,
                    bic: fit.bic,
                });
            } else {
                break; // 没有变量满足纳入条件
            }
        } else {
            break; // 没有可纳入的变量
        }
    }
    
    // 获取最终模型统计量
    let (final_r2, final_aic, final_bic) = if selected.is_empty() {
        // 只有截距的模型
        let x_intercept = Array2::from_shape_fn((n, 1), |(_, _)| 1.0);
        let fit = ols_fit(y, &x_intercept)?;
        (fit.r_squared, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.r_squared, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_r_squared: final_r2,
        completed: step_count < config.max_iterations,
    })
}

/// 后退法选择
pub fn backward_elimination(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = x_full.nrows();
    let m = x_full.ncols() - 1; // 减去截距列
    
    // 初始包含所有变量
    let mut selected: Vec<usize> = (1..=m).collect();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    loop {
        if selected.is_empty() || step_count >= config.max_iterations {
            break;
        }
        
        // 拟合当前完整模型
        let x_current = build_x_matrix(x_full, &selected)?;
        let fit_current = ols_fit(y, &x_current)?;
        
        // 找出删除后p值最大的变量（即对模型贡献最小的）
        let mut max_p_value = 0.0;
        let mut max_p_idx: Option<usize> = None;
        
        for (i, &_var_idx) in selected.iter().enumerate() {
            // 构建删除该变量后的模型
            let mut test_vars = selected.clone();
            test_vars.remove(i);
            
            let x_without_var = if test_vars.is_empty() {
                Array2::from_shape_fn((n, 1), |(_, _)| 1.0) // 只有截距
            } else {
                build_x_matrix(x_full, &test_vars)?
            };
            
            // 使用F test计算该变量的p值
            match calculate_f_test_p_value(y, &x_current, &x_without_var) {
                Ok(p_value) => {
                    if p_value > max_p_value {
                        max_p_value = p_value;
                        max_p_idx = Some(i);
                    }
                }
                Err(_) => continue,
            }
        }
        
        // 判断是否剔除
        if let Some(idx) = max_p_idx {
            if max_p_value > config.alpha_out {
                let var_idx = selected[idx];
                step_count += 1;
                
                steps.push(SelectionStep {
                    step: step_count,
                    action: "remove".to_string(),
                    variable_index: var_idx,
                    variable_name: variable_names.and_then(|names| names.get(var_idx - 1).cloned()),
                    p_value: max_p_value,
                    coefficient: fit_current.coefficients[idx + 1],
                    standard_error: fit_current.standard_errors[idx + 1],
                    t_value: fit_current.t_values[idx + 1],
                    current_variables: selected.iter().filter(|&&v| v != var_idx).cloned().collect(),
                    r_squared: fit_current.r_squared,
                    aic: fit_current.aic,
                    bic: fit_current.bic,
                });
                
                selected.remove(idx);
            } else {
                break; // 没有变量需要剔除
            }
        } else {
            break;
        }
    }
    
    // 获取最终模型统计量
    let (final_r2, final_aic, final_bic) = if selected.is_empty() {
        let x_intercept = Array2::from_shape_fn((n, 1), |(_, _)| 1.0);
        let fit = ols_fit(y, &x_intercept)?;
        (fit.r_squared, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.r_squared, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_r_squared: final_r2,
        completed: step_count < config.max_iterations,
    })
}

/// 逐步法选择
pub fn stepwise_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = x_full.nrows();
    let m = x_full.ncols() - 1; // 减去截距列
    
    let mut selected: Vec<usize> = Vec::new();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    // 候选变量
    let mut candidates: Vec<usize> = (1..=m).collect();
    
    loop {
        if step_count >= config.max_iterations {
            break;
        }
        
        let mut changed = false;
        
        // ===== 前进步骤：尝试纳入新变量 =====
        if !candidates.is_empty() {
            let mut best_variable: Option<usize> = None;
            let mut best_p_value = f64::INFINITY;
            let mut best_fit: Option<OLSFitResult> = None;
            
            // 构建当前模型
            let x_current = if selected.is_empty() {
                Array2::from_shape_fn((n, 1), |(_, _)| 1.0)
            } else {
                build_x_matrix(x_full, &selected)?
            };
            
            for &var_idx in &candidates {
                let mut test_vars = selected.clone();
                test_vars.push(var_idx);
                test_vars.sort_unstable();
                
                let x_with_var = build_x_matrix(x_full, &test_vars)?;
                
                // 使用F test计算p值
                match calculate_f_test_p_value(y, &x_with_var, &x_current) {
                    Ok(p_value) => {
                        if p_value < best_p_value {
                            // 拟合完整模型以获取系数等信息
                            match ols_fit(y, &x_with_var) {
                                Ok(fit_result) => {
                                    best_p_value = p_value;
                                    best_variable = Some(var_idx);
                                    best_fit = Some(fit_result);
                                }
                                _ => continue,
                            }
                        }
                    }
                    Err(_) => continue,
                }
            }
            
            // 判断是否纳入
            if let Some(var_idx) = best_variable {
                if best_p_value < config.alpha_in {
                    selected.push(var_idx);
                    selected.sort_unstable();
                    candidates.retain(|&v| v != var_idx);
                    
                    let fit = best_fit.unwrap();
                    step_count += 1;
                    changed = true;
                    
                    let coef_idx = selected.iter().position(|&v| v == var_idx).unwrap();
                    
                    steps.push(SelectionStep {
                        step: step_count,
                        action: "add".to_string(),
                        variable_index: var_idx,
                        variable_name: variable_names.and_then(|names| names.get(var_idx - 1).cloned()),
                        p_value: best_p_value,
                        coefficient: fit.coefficients[coef_idx + 1],
                        standard_error: fit.standard_errors[coef_idx + 1],
                        t_value: fit.t_values[coef_idx + 1],
                        current_variables: selected.clone(),
                        r_squared: fit.r_squared,
                        aic: fit.aic,
                        bic: fit.bic,
                    });
                }
            }
        }
        
        // ===== 后退步骤：检查是否需要剔除变量 =====
        if !selected.is_empty() {
            loop {
                let x_current = build_x_matrix(x_full, &selected)?;
                let fit_current = ols_fit(y, &x_current)?;
                
                // 找出删除后p值最大的变量
                let mut max_p_value = 0.0;
                let mut max_p_idx: Option<usize> = None;
                
                for (i, &_var_idx) in selected.iter().enumerate() {
                    let mut test_vars = selected.clone();
                    test_vars.remove(i);
                    
                    let x_without_var = if test_vars.is_empty() {
                        Array2::from_shape_fn((n, 1), |(_, _)| 1.0)
                    } else {
                        build_x_matrix(x_full, &test_vars)?
                    };
                    
                    // 使用F test计算p值
                    match calculate_f_test_p_value(y, &x_current, &x_without_var) {
                        Ok(p_value) => {
                            if p_value > max_p_value {
                                max_p_value = p_value;
                                max_p_idx = Some(i);
                            }
                        }
                        Err(_) => continue,
                    }
                }
                
                // 判断是否剔除
                if let Some(idx) = max_p_idx {
                    if max_p_value > config.alpha_out {
                        let var_idx = selected[idx];
                        step_count += 1;
                        changed = true;
                        
                        let removed_vars: Vec<usize> = selected.iter()
                            .filter(|&&v| v != var_idx)
                            .cloned()
                            .collect();
                        
                        steps.push(SelectionStep {
                            step: step_count,
                            action: "remove".to_string(),
                            variable_index: var_idx,
                            variable_name: variable_names.and_then(|names| names.get(var_idx - 1).cloned()),
                            p_value: max_p_value,
                            coefficient: fit_current.coefficients[idx + 1],
                            standard_error: fit_current.standard_errors[idx + 1],
                            t_value: fit_current.t_values[idx + 1],
                            current_variables: removed_vars.clone(),
                            r_squared: fit_current.r_squared,
                            aic: fit_current.aic,
                            bic: fit_current.bic,
                        });
                        
                        selected.remove(idx);
                        candidates.push(var_idx);
                        candidates.sort_unstable();
                    } else {
                        break; // 没有变量需要剔除
                    }
                } else {
                    break;
                }
            }
        }
        
        // 如果本轮没有任何变化，结束
        if !changed {
            break;
        }
    }
    
    // 获取最终模型统计量
    let (final_r2, final_aic, final_bic) = if selected.is_empty() {
        let x_intercept = Array2::from_shape_fn((n, 1), |(_, _)| 1.0);
        let fit = ols_fit(y, &x_intercept)?;
        (fit.r_squared, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.r_squared, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_r_squared: final_r2,
        completed: step_count < config.max_iterations,
    })
}

/// 统一的自变量筛选入口函数
pub fn perform_variable_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    match config.method {
        SelectionMethod::Forward => forward_selection(y, x_full, config, variable_names),
        SelectionMethod::Backward => backward_elimination(y, x_full, config, variable_names),
        SelectionMethod::Stepwise => stepwise_selection(y, x_full, config, variable_names),
    }
}

/// 辅助函数：根据选中的变量索引构建 X 矩阵
/// selected_vars: 变量索引列表（不包括截距，从1开始）
fn build_x_matrix(x_full: &Array2<f64>, selected_vars: &[usize]) -> Result<Array2<f64>, String> {
    let n = x_full.nrows();
    let n_vars = selected_vars.len();
    
    // 构建包含截距和选中变量的矩阵
    let mut x_subset = Array2::<f64>::zeros((n, n_vars + 1));
    
    // 第一列是截距
    for i in 0..n {
        x_subset[[i, 0]] = 1.0;
    }
    
    // 复制选中的变量
    for (j, &var_idx) in selected_vars.iter().enumerate() {
        if var_idx >= x_full.ncols() {
            return Err(format!("变量索引 {} 超出范围", var_idx));
        }
        for i in 0..n {
            x_subset[[i, j + 1]] = x_full[[i, var_idx]];
        }
    }
    
    Ok(x_subset)
}

/// 辅助函数：OLS 拟合
fn ols_fit(y: &Array1<f64>, x: &Array2<f64>) -> Result<OLSFitResult, String> {
    let y_vec = y.to_vec();
    let x_vec = x.iter().cloned().collect::<Vec<f64>>();
    let n = x.nrows();
    let m = x.ncols();
    
    // 调用现有的 OLS 实现
    let result = ols_regression_impl(y_vec, x_vec, n, m)?;
    
    Ok(OLSFitResult {
        coefficients: result.coefficients,
        standard_errors: result.standard_errors,
        t_values: result.t_values,
        p_values: result.p_values,
        residual_sum_squares: result.residual_std_error.powi(2) * result.residual_df as f64,
        r_squared: result.r_squared,
        adj_r_squared: result.adj_r_squared,
        aic: result.aic.unwrap_or(0.0),
        bic: result.bic.unwrap_or(0.0),
    })
}

/// 计算F统计量的p值
/// 比较包含某个变量的模型 vs 不包含该变量的模型
fn calculate_f_test_p_value(
    y: &Array1<f64>,
    x_with_var: &Array2<f64>,
    x_without_var: &Array2<f64>,
) -> Result<f64, String> {
    // 拟合两个模型
    let fit_full = ols_fit(y, x_with_var)?;
    let fit_reduced = ols_fit(y, x_without_var)?;
    
    // 计算F统计量
    let rss_reduced = fit_reduced.residual_sum_squares;
    let rss_full = fit_full.residual_sum_squares;
    let df_diff = (x_with_var.ncols() - x_without_var.ncols()) as f64;
    let df_full = (y.len() - x_with_var.ncols()) as f64;
    
    if df_full <= 0.0 || df_diff <= 0.0 {
        return Err("自由度无效".to_string());
    }
    
    if rss_full <= 0.0 {
        return Err("残差平方和无效".to_string());
    }
    
    let f_stat = ((rss_reduced - rss_full) / df_diff) / (rss_full / df_full);
    
    // 如果F统计量为负或接近0，说明新变量没有改善模型
    if f_stat <= 0.0 {
        return Ok(1.0);
    }
    
    // 计算p值
    let f_dist = FisherSnedecor::new(df_diff, df_full)
        .map_err(|_| "无法创建F分布".to_string())?;
    
    let p_value = 1.0 - f_dist.cdf(f_stat);
    
    // 确保p值在[0, 1]范围内
    Ok(p_value.max(0.0).min(1.0))
}
