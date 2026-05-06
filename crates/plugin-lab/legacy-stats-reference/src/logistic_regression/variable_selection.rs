use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF};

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
            max_iterations: 100,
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
    /// z 统计量
    pub z_value: f64,
    /// 当前模型中的变量索引列表
    pub current_variables: Vec<usize>,
    /// 对数似然
    pub log_likelihood: f64,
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
    /// 最终模型的对数似然
    pub final_log_likelihood: f64,
    /// 是否完成（未达到最大迭代次数）
    pub completed: bool,
}

/// 模型拟合结果的抽象接口
/// 用于统一处理二分类和多分类逻辑回归
pub trait LogisticModel {
    /// 拟合模型
    fn fit(&self, y: &Array1<f64>, x: &Array2<f64>) -> Result<ModelFitResult, String>;
}

/// 模型拟合结果
#[derive(Debug, Clone)]
pub struct ModelFitResult {
    /// 系数（对于多分类，这是展平的所有类别的系数）
    pub coefficients: Vec<f64>,
    /// 标准误差
    pub standard_errors: Vec<f64>,
    /// p 值
    pub p_values: Vec<f64>,
    /// 对数似然
    pub log_likelihood: f64,
    /// AIC
    pub aic: f64,
    /// BIC
    pub bic: f64,
    /// 是否收敛
    pub converged: bool,
}

/// 前进法选择
pub fn forward_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    model: &dyn LogisticModel,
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
        let mut best_fit: Option<ModelFitResult> = None;
        
        // 构建当前模型（不包含新变量）
        let x_current = if selected.is_empty() {
            Array2::from_shape_fn((n, 1), |(i, _)| 1.0) // 只有截距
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
            
            // 使用LR test计算p值
            match calculate_lr_test_p_value(y, &x_with_var, &x_current, model) {
                Ok(p_value) => {
                    if p_value < best_p_value {
                        // 拟合完整模型以获取系数等信息
                        match model.fit(y, &x_with_var) {
                            Ok(fit_result) if fit_result.converged => {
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
                    p_value: best_p_value, // 现在是LR test的p值
                    coefficient: fit.coefficients[coef_idx + 1],
                    standard_error: fit.standard_errors[coef_idx + 1],
                    z_value: fit.coefficients[coef_idx + 1] / fit.standard_errors[coef_idx + 1],
                    current_variables: selected.clone(),
                    log_likelihood: fit.log_likelihood,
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
    let (final_ll, final_aic, final_bic) = if selected.is_empty() {
        // 只有截距的模型
        let x_intercept = Array2::from_shape_fn((n, 1), |(i, _)| 1.0);
        let fit = model.fit(y, &x_intercept)?;
        (fit.log_likelihood, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        completed: step_count < config.max_iterations,
    })
}

/// 后退法选择
pub fn backward_elimination(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    model: &dyn LogisticModel,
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
        let fit_current = model.fit(y, &x_current)?;
        
        if !fit_current.converged {
            return Err("模型未收敛".to_string());
        }
        
        // 找出删除后p值最大的变量（即对模型贡献最小的）
        let mut max_p_value = 0.0;
        let mut max_p_idx: Option<usize> = None;
        
        for (i, &var_idx) in selected.iter().enumerate() {
            // 构建删除该变量后的模型
            let mut test_vars = selected.clone();
            test_vars.remove(i);
            
            let x_without_var = if test_vars.is_empty() {
                Array2::from_shape_fn((n, 1), |(i, _)| 1.0) // 只有截距
            } else {
                build_x_matrix(x_full, &test_vars)?
            };
            
            // 使用LR test计算该变量的p值
            match calculate_lr_test_p_value(y, &x_current, &x_without_var, model) {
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
                    p_value: max_p_value, // 现在是LR test的p值
                    coefficient: fit_current.coefficients[idx + 1],
                    standard_error: fit_current.standard_errors[idx + 1],
                    z_value: fit_current.coefficients[idx + 1] / fit_current.standard_errors[idx + 1],
                    current_variables: selected.iter().filter(|&&v| v != var_idx).cloned().collect(),
                    log_likelihood: fit_current.log_likelihood,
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
    let (final_ll, final_aic, final_bic) = if selected.is_empty() {
        let x_intercept = Array2::from_shape_fn((n, 1), |(i, _)| 1.0);
        let fit = model.fit(y, &x_intercept)?;
        (fit.log_likelihood, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        completed: step_count < config.max_iterations,
    })
}

/// 逐步法选择
pub fn stepwise_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    model: &dyn LogisticModel,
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
            let mut best_fit: Option<ModelFitResult> = None;
            
            // 构建当前模型
            let x_current = if selected.is_empty() {
                Array2::from_shape_fn((n, 1), |(i, _)| 1.0)
            } else {
                build_x_matrix(x_full, &selected)?
            };
            
            for &var_idx in &candidates {
                let mut test_vars = selected.clone();
                test_vars.push(var_idx);
                test_vars.sort_unstable();
                
                let x_with_var = build_x_matrix(x_full, &test_vars)?;
                
                // 使用LR test计算p值
                match calculate_lr_test_p_value(y, &x_with_var, &x_current, model) {
                    Ok(p_value) => {
                        if p_value < best_p_value {
                            // 拟合完整模型以获取系数等信息
                            match model.fit(y, &x_with_var) {
                                Ok(fit_result) if fit_result.converged => {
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
                        p_value: best_p_value, // LR test p值
                        coefficient: fit.coefficients[coef_idx + 1],
                        standard_error: fit.standard_errors[coef_idx + 1],
                        z_value: fit.coefficients[coef_idx + 1] / fit.standard_errors[coef_idx + 1],
                        current_variables: selected.clone(),
                        log_likelihood: fit.log_likelihood,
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
                let fit_current = model.fit(y, &x_current)?;
                
                if !fit_current.converged {
                    break;
                }
                
                // 找出删除后p值最大的变量
                let mut max_p_value = 0.0;
                let mut max_p_idx: Option<usize> = None;
                
                for (i, &var_idx) in selected.iter().enumerate() {
                    let mut test_vars = selected.clone();
                    test_vars.remove(i);
                    
                    let x_without_var = if test_vars.is_empty() {
                        Array2::from_shape_fn((n, 1), |(i, _)| 1.0)
                    } else {
                        build_x_matrix(x_full, &test_vars)?
                    };
                    
                    // 使用LR test计算p值
                    match calculate_lr_test_p_value(y, &x_current, &x_without_var, model) {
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
                            p_value: max_p_value, // LR test p值
                            coefficient: fit_current.coefficients[idx + 1],
                            standard_error: fit_current.standard_errors[idx + 1],
                            z_value: fit_current.coefficients[idx + 1] / fit_current.standard_errors[idx + 1],
                            current_variables: removed_vars.clone(),
                            log_likelihood: fit_current.log_likelihood,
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
    let (final_ll, final_aic, final_bic) = if selected.is_empty() {
        let x_intercept = Array2::from_shape_fn((n, 1), |(i, _)| 1.0);
        let fit = model.fit(y, &x_intercept)?;
        (fit.log_likelihood, fit.aic, fit.bic)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic)
    };
    
    Ok(SelectionResult {
        selected_variables: selected,
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        completed: step_count < config.max_iterations,
    })
}

/// 统一的自变量筛选入口函数
pub fn perform_variable_selection(
    y: &Array1<f64>,
    x_full: &Array2<f64>,
    config: &SelectionConfig,
    model: &dyn LogisticModel,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    match config.method {
        SelectionMethod::Forward => forward_selection(y, x_full, config, model, variable_names),
        SelectionMethod::Backward => backward_elimination(y, x_full, config, model, variable_names),
        SelectionMethod::Stepwise => stepwise_selection(y, x_full, config, model, variable_names),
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

/// 计算Likelihood Ratio Test的p值
/// 比较包含某个变量的模型 vs 不包含该变量的模型
fn calculate_lr_test_p_value(
    y: &Array1<f64>,
    x_with_var: &Array2<f64>,
    x_without_var: &Array2<f64>,
    model: &dyn LogisticModel,
) -> Result<f64, String> {
    // 拟合包含该变量的模型
    let fit_with = model.fit(y, x_with_var)?;
    if !fit_with.converged {
        return Err("包含变量的模型未收敛".to_string());
    }
    
    // 拟合不包含该变量的模型
    let fit_without = model.fit(y, x_without_var)?;
    if !fit_without.converged {
        return Err("不包含变量的模型未收敛".to_string());
    }
    
    // LR统计量 = -2 * (log L_reduced - log L_full)
    let lr_stat = -2.0 * (fit_without.log_likelihood - fit_with.log_likelihood);
    
    // 自由度 = 参数个数的差异
    let df = (x_with_var.ncols() - x_without_var.ncols()) as f64;
    
    // 计算p值（卡方分布的右尾概率）
    if lr_stat < 0.0 {
        // 理论上不应该出现，但数值误差可能导致
        return Ok(1.0);
    }
    
    let chi_dist = ChiSquared::new(df)
        .map_err(|_| "无法创建卡方分布".to_string())?;
    
    let p_value = 1.0 - chi_dist.cdf(lr_stat);
    
    // 确保p值在[0, 1]范围内
    Ok(p_value.max(0.0).min(1.0))
}


