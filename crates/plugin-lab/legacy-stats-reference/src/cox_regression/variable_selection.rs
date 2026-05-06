use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF};
use crate::cox_regression::{CoxData, CoxResult, TiesMethod, fit_cox_regression};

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
    /// Cox回归的最大迭代次数
    pub cox_max_iter: usize,
    /// Cox回归的收敛容差
    pub cox_tol: f64,
    /// 并列时间处理方法
    pub ties_method: TiesMethod,
}

impl Default for SelectionConfig {
    fn default() -> Self {
        Self {
            method: SelectionMethod::Stepwise,
            alpha_in: 0.05,
            alpha_out: 0.10,
            max_iterations: 100,
            cox_max_iter: 100,
            cox_tol: 0.000001,
            ties_method: TiesMethod::Efron,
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
    /// 该变量的 p 值（LR test）
    pub p_value: f64,
    /// 该变量的系数
    pub coefficient: f64,
    /// 标准误
    pub standard_error: f64,
    /// z 统计量
    pub z_value: f64,
    /// 风险比 (Hazard Ratio)
    pub hazard_ratio: f64,
    /// 当前模型中的变量索引列表
    pub current_variables: Vec<usize>,
    /// 对数似然
    pub log_likelihood: f64,
    /// AIC
    pub aic: f64,
    /// BIC
    pub bic: f64,
    /// C-index
    pub concordance_index: f64,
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
    /// 最终模型的 C-index
    pub final_concordance_index: f64,
    /// 是否完成（未达到最大迭代次数）
    pub completed: bool,
}


/// 前进法选择
pub fn forward_selection(
    time: &Array1<f64>,
    event: &Array1<usize>,
    covariates_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = covariates_full.nrows();
    let m = covariates_full.ncols(); // 所有协变量
    
    let mut selected: Vec<usize> = Vec::new();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    // 候选变量（索引从0开始）
    let mut candidates: Vec<usize> = (0..m).collect();
    
    loop {
        if candidates.is_empty() || step_count >= config.max_iterations {
            break;
        }
        
        let mut best_variable: Option<usize> = None;
        let mut best_p_value = f64::INFINITY;
        let mut best_result: Option<CoxResult> = None;
        
        // 构建当前模型（不包含新变量）
        let cox_current = if selected.is_empty() {
            // 零模型：没有协变量
            None
        } else {
            let cov_current = build_covariate_matrix(covariates_full, &selected)?;
            let data_current = CoxData::new(time.clone(), event.clone(), cov_current, None)?;
            Some(fit_cox_regression(&data_current, config.ties_method, config.cox_max_iter, config.cox_tol)?)
        };
        
        // 尝试每个候选变量
        for &var_idx in &candidates {
            let mut test_vars = selected.clone();
            test_vars.push(var_idx);
            test_vars.sort_unstable();
            
            // 构建包含新变量的模型
            let cov_with_var = build_covariate_matrix(covariates_full, &test_vars)?;
            let data_with_var = CoxData::new(time.clone(), event.clone(), cov_with_var, None)?;
            
            // 拟合模型
            match fit_cox_regression(&data_with_var, config.ties_method, config.cox_max_iter, config.cox_tol) {
                Ok(result_with) if result_with.converged => {
                    // 使用LR test计算p值
                    let p_value = if let Some(ref result_current) = cox_current {
                        calculate_lr_test_p_value(
                            result_with.log_likelihood,
                            result_current.log_likelihood,
                            1, // 增加1个变量
                        )?
                    } else {
                        // 与零模型比较
                        calculate_lr_test_p_value(
                            result_with.log_likelihood,
                            result_with.log_likelihood_null,
                            1,
                        )?
                    };
                    
                    if p_value < best_p_value {
                        best_p_value = p_value;
                        best_variable = Some(var_idx);
                        best_result = Some(result_with);
                    }
                }
                _ => continue,
            }
        }
        
        // 判断是否纳入
        if let Some(var_idx) = best_variable {
            if best_p_value < config.alpha_in {
                selected.push(var_idx);
                selected.sort_unstable();
                candidates.retain(|&v| v != var_idx);
                
                let result = best_result.unwrap();
                step_count += 1;
                
                // 找到该变量在系数向量中的位置
                let coef_idx = selected.iter().position(|&v| v == var_idx).unwrap();
                
                steps.push(SelectionStep {
                    step: step_count,
                    action: "add".to_string(),
                    variable_index: var_idx + 1, // 转换为1-based索引
                    variable_name: variable_names.and_then(|names| names.get(var_idx).cloned()),
                    p_value: best_p_value,
                    coefficient: result.coefficients[coef_idx],
                    standard_error: result.std_errors[coef_idx],
                    z_value: result.z_values[coef_idx],
                    hazard_ratio: result.hazard_ratios[coef_idx],
                    current_variables: selected.iter().map(|&v| v + 1).collect(),
                    log_likelihood: result.log_likelihood,
                    aic: result.aic,
                    bic: result.bic,
                    concordance_index: result.concordance_index,
                });
            } else {
                break; // 没有变量满足纳入条件
            }
        } else {
            break; // 没有可纳入的变量
        }
    }
    
    // 获取最终模型统计量
    let (final_ll, final_aic, final_bic, final_c_index) = if selected.is_empty() {
        // 零模型
        (0.0, 0.0, 0.0, 0.5)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic, last_step.concordance_index)
    };
    
    Ok(SelectionResult {
        selected_variables: selected.iter().map(|&v| v + 1).collect(), // 转换为1-based
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        final_concordance_index: final_c_index,
        completed: step_count < config.max_iterations,
    })
}


/// 后退法选择
pub fn backward_elimination(
    time: &Array1<f64>,
    event: &Array1<usize>,
    covariates_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = covariates_full.nrows();
    let m = covariates_full.ncols();
    
    // 初始包含所有变量
    let mut selected: Vec<usize> = (0..m).collect();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    loop {
        if selected.is_empty() || step_count >= config.max_iterations {
            break;
        }
        
        // 拟合当前完整模型
        let cov_current = build_covariate_matrix(covariates_full, &selected)?;
        let data_current = CoxData::new(time.clone(), event.clone(), cov_current, None)?;
        let result_current = fit_cox_regression(&data_current, config.ties_method, config.cox_max_iter, config.cox_tol)?;
        
        if !result_current.converged {
            return Err("模型未收敛".to_string());
        }
        
        // 找出删除后p值最大的变量（即对模型贡献最小的）
        let mut max_p_value = 0.0;
        let mut max_p_idx: Option<usize> = None;
        
        for (i, &_var_idx) in selected.iter().enumerate() {
            // 构建删除该变量后的模型
            let mut test_vars = selected.clone();
            test_vars.remove(i);
            
            if test_vars.is_empty() {
                // 与零模型比较
                let p_value = calculate_lr_test_p_value(
                    result_current.log_likelihood,
                    result_current.log_likelihood_null,
                    1,
                )?;
                
                if p_value > max_p_value {
                    max_p_value = p_value;
                    max_p_idx = Some(i);
                }
            } else {
                let cov_without = build_covariate_matrix(covariates_full, &test_vars)?;
                let data_without = CoxData::new(time.clone(), event.clone(), cov_without, None)?;
                
                match fit_cox_regression(&data_without, config.ties_method, config.cox_max_iter, config.cox_tol) {
                    Ok(result_without) if result_without.converged => {
                        // 使用LR test计算该变量的p值
                        let p_value = calculate_lr_test_p_value(
                            result_current.log_likelihood,
                            result_without.log_likelihood,
                            1,
                        )?;
                        
                        if p_value > max_p_value {
                            max_p_value = p_value;
                            max_p_idx = Some(i);
                        }
                    }
                    _ => continue,
                }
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
                    variable_index: var_idx + 1,
                    variable_name: variable_names.and_then(|names| names.get(var_idx).cloned()),
                    p_value: max_p_value,
                    coefficient: result_current.coefficients[idx],
                    standard_error: result_current.std_errors[idx],
                    z_value: result_current.z_values[idx],
                    hazard_ratio: result_current.hazard_ratios[idx],
                    current_variables: selected.iter().filter(|&&v| v != var_idx).map(|&v| v + 1).collect(),
                    log_likelihood: result_current.log_likelihood,
                    aic: result_current.aic,
                    bic: result_current.bic,
                    concordance_index: result_current.concordance_index,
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
    let (final_ll, final_aic, final_bic, final_c_index) = if selected.is_empty() {
        (0.0, 0.0, 0.0, 0.5)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic, last_step.concordance_index)
    };
    
    Ok(SelectionResult {
        selected_variables: selected.iter().map(|&v| v + 1).collect(),
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        final_concordance_index: final_c_index,
        completed: step_count < config.max_iterations,
    })
}


/// 逐步法选择
pub fn stepwise_selection(
    time: &Array1<f64>,
    event: &Array1<usize>,
    covariates_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    let n = covariates_full.nrows();
    let m = covariates_full.ncols();
    
    let mut selected: Vec<usize> = Vec::new();
    let mut steps: Vec<SelectionStep> = Vec::new();
    let mut step_count = 0;
    
    // 候选变量
    let mut candidates: Vec<usize> = (0..m).collect();
    
    loop {
        if step_count >= config.max_iterations {
            break;
        }
        
        let mut changed = false;
        
        // ===== 前进步骤：尝试纳入新变量 =====
        if !candidates.is_empty() {
            let mut best_variable: Option<usize> = None;
            let mut best_p_value = f64::INFINITY;
            let mut best_result: Option<CoxResult> = None;
            
            // 构建当前模型
            let cox_current = if selected.is_empty() {
                None
            } else {
                let cov_current = build_covariate_matrix(covariates_full, &selected)?;
                let data_current = CoxData::new(time.clone(), event.clone(), cov_current, None)?;
                Some(fit_cox_regression(&data_current, config.ties_method, config.cox_max_iter, config.cox_tol)?)
            };
            
            for &var_idx in &candidates {
                let mut test_vars = selected.clone();
                test_vars.push(var_idx);
                test_vars.sort_unstable();
                
                let cov_with_var = build_covariate_matrix(covariates_full, &test_vars)?;
                let data_with_var = CoxData::new(time.clone(), event.clone(), cov_with_var, None)?;
                
                match fit_cox_regression(&data_with_var, config.ties_method, config.cox_max_iter, config.cox_tol) {
                    Ok(result_with) if result_with.converged => {
                        let p_value = if let Some(ref result_current) = cox_current {
                            calculate_lr_test_p_value(
                                result_with.log_likelihood,
                                result_current.log_likelihood,
                                1,
                            )?
                        } else {
                            calculate_lr_test_p_value(
                                result_with.log_likelihood,
                                result_with.log_likelihood_null,
                                1,
                            )?
                        };
                        
                        if p_value < best_p_value {
                            best_p_value = p_value;
                            best_variable = Some(var_idx);
                            best_result = Some(result_with);
                        }
                    }
                    _ => continue,
                }
            }
            
            // 判断是否纳入
            if let Some(var_idx) = best_variable {
                if best_p_value < config.alpha_in {
                    selected.push(var_idx);
                    selected.sort_unstable();
                    candidates.retain(|&v| v != var_idx);
                    
                    let result = best_result.unwrap();
                    step_count += 1;
                    changed = true;
                    
                    let coef_idx = selected.iter().position(|&v| v == var_idx).unwrap();
                    
                    steps.push(SelectionStep {
                        step: step_count,
                        action: "add".to_string(),
                        variable_index: var_idx + 1,
                        variable_name: variable_names.and_then(|names| names.get(var_idx).cloned()),
                        p_value: best_p_value,
                        coefficient: result.coefficients[coef_idx],
                        standard_error: result.std_errors[coef_idx],
                        z_value: result.z_values[coef_idx],
                        hazard_ratio: result.hazard_ratios[coef_idx],
                        current_variables: selected.iter().map(|&v| v + 1).collect(),
                        log_likelihood: result.log_likelihood,
                        aic: result.aic,
                        bic: result.bic,
                        concordance_index: result.concordance_index,
                    });
                }
            }
        }
        
        // ===== 后退步骤：检查是否需要剔除变量 =====
        if !selected.is_empty() {
            loop {
                let cov_current = build_covariate_matrix(covariates_full, &selected)?;
                let data_current = CoxData::new(time.clone(), event.clone(), cov_current, None)?;
                let result_current = fit_cox_regression(&data_current, config.ties_method, config.cox_max_iter, config.cox_tol)?;
                
                if !result_current.converged {
                    break;
                }
                
                // 找出删除后p值最大的变量
                let mut max_p_value = 0.0;
                let mut max_p_idx: Option<usize> = None;
                
                for (i, &_var_idx) in selected.iter().enumerate() {
                    let mut test_vars = selected.clone();
                    test_vars.remove(i);
                    
                    let p_value = if test_vars.is_empty() {
                        calculate_lr_test_p_value(
                            result_current.log_likelihood,
                            result_current.log_likelihood_null,
                            1,
                        )?
                    } else {
                        let cov_without = build_covariate_matrix(covariates_full, &test_vars)?;
                        let data_without = CoxData::new(time.clone(), event.clone(), cov_without, None)?;
                        
                        match fit_cox_regression(&data_without, config.ties_method, config.cox_max_iter, config.cox_tol) {
                            Ok(result_without) if result_without.converged => {
                                calculate_lr_test_p_value(
                                    result_current.log_likelihood,
                                    result_without.log_likelihood,
                                    1,
                                )?
                            }
                            _ => continue,
                        }
                    };
                    
                    if p_value > max_p_value {
                        max_p_value = p_value;
                        max_p_idx = Some(i);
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
                            .map(|&v| v + 1)
                            .collect();
                        
                        steps.push(SelectionStep {
                            step: step_count,
                            action: "remove".to_string(),
                            variable_index: var_idx + 1,
                            variable_name: variable_names.and_then(|names| names.get(var_idx).cloned()),
                            p_value: max_p_value,
                            coefficient: result_current.coefficients[idx],
                            standard_error: result_current.std_errors[idx],
                            z_value: result_current.z_values[idx],
                            hazard_ratio: result_current.hazard_ratios[idx],
                            current_variables: removed_vars.clone(),
                            log_likelihood: result_current.log_likelihood,
                            aic: result_current.aic,
                            bic: result_current.bic,
                            concordance_index: result_current.concordance_index,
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
    let (final_ll, final_aic, final_bic, final_c_index) = if selected.is_empty() {
        (0.0, 0.0, 0.0, 0.5)
    } else {
        let last_step = steps.last().unwrap();
        (last_step.log_likelihood, last_step.aic, last_step.bic, last_step.concordance_index)
    };
    
    Ok(SelectionResult {
        selected_variables: selected.iter().map(|&v| v + 1).collect(),
        steps,
        final_aic,
        final_bic,
        final_log_likelihood: final_ll,
        final_concordance_index: final_c_index,
        completed: step_count < config.max_iterations,
    })
}

/// 统一的自变量筛选入口函数
pub fn perform_variable_selection(
    time: &Array1<f64>,
    event: &Array1<usize>,
    covariates_full: &Array2<f64>,
    config: &SelectionConfig,
    variable_names: Option<&[String]>,
) -> Result<SelectionResult, String> {
    match config.method {
        SelectionMethod::Forward => forward_selection(time, event, covariates_full, config, variable_names),
        SelectionMethod::Backward => backward_elimination(time, event, covariates_full, config, variable_names),
        SelectionMethod::Stepwise => stepwise_selection(time, event, covariates_full, config, variable_names),
    }
}

/// 辅助函数：根据选中的变量索引构建协变量矩阵
/// selected_vars: 变量索引列表（从0开始）
fn build_covariate_matrix(covariates_full: &Array2<f64>, selected_vars: &[usize]) -> Result<Array2<f64>, String> {
    let n = covariates_full.nrows();
    let n_vars = selected_vars.len();
    
    if n_vars == 0 {
        return Ok(Array2::<f64>::zeros((n, 0)));
    }
    
    // 构建包含选中变量的矩阵
    let mut cov_subset = Array2::<f64>::zeros((n, n_vars));
    
    // 复制选中的变量
    for (j, &var_idx) in selected_vars.iter().enumerate() {
        if var_idx >= covariates_full.ncols() {
            return Err(format!("变量索引 {} 超出范围", var_idx));
        }
        for i in 0..n {
            cov_subset[[i, j]] = covariates_full[[i, var_idx]];
        }
    }
    
    Ok(cov_subset)
}

/// 计算Likelihood Ratio Test的p值
/// 比较包含某个变量的模型 vs 不包含该变量的模型
fn calculate_lr_test_p_value(
    log_lik_full: f64,
    log_lik_reduced: f64,
    df_diff: usize,
) -> Result<f64, String> {
    // LR统计量 = -2 * (log L_reduced - log L_full)
    let lr_stat = -2.0 * (log_lik_reduced - log_lik_full);
    
    // 计算p值（卡方分布的右尾概率）
    if lr_stat < 0.0 {
        // 理论上不应该出现，但数值误差可能导致
        return Ok(1.0);
    }
    
    let chi_dist = ChiSquared::new(df_diff as f64)
        .map_err(|_| "无法创建卡方分布".to_string())?;
    
    let p_value = 1.0 - chi_dist.cdf(lr_stat);
    
    // 确保p值在[0, 1]范围内
    Ok(p_value.max(0.0).min(1.0))
}
