use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};

/// 多项逻辑回归的结果结构
#[derive(Serialize, Deserialize, Debug)]
pub struct MultinomialLogisticRegressionResult {
    /// 模型系数矩阵，形状为 (K-1) × (m+1)
    /// 每一行对应一个非参考类别的系数（包括截距）
    pub coefficients: Vec<Vec<f64>>,
    
    /// 系数的标准误差矩阵，形状与 coefficients 相同
    pub standard_errors: Vec<Vec<f64>>,
    
    /// z 统计量矩阵
    pub z_values: Vec<Vec<f64>>,
    
    /// p 值矩阵
    pub p_values: Vec<Vec<f64>>,
    
    /// 相对风险比（Relative Risk Ratio）矩阵
    /// RRR = exp(β)，表示相对于参考类别的风险比
    pub relative_risk_ratios: Vec<Vec<f64>>,
    
    /// RRR 的 95% 置信区间下限
    pub rrr_ci_lower: Vec<Vec<f64>>,
    
    /// RRR 的 95% 置信区间上限
    pub rrr_ci_upper: Vec<Vec<f64>>,
    
    /// 类别标签（按顺序）
    pub class_labels: Vec<usize>,
    
    /// 参考类别的索引
    pub reference_class: usize,
    
    /// 对数似然值
    pub log_likelihood: f64,
    
    /// 迭代次数
    pub iterations: usize,
    
    /// 是否收敛
    pub converged: bool,
    
    /// 预测的概率矩阵，形状为 n × K
    /// 每一行是一个样本在各个类别上的概率
    pub predicted_probabilities: Vec<Vec<f64>>,
    
    /// 预测的类别
    pub predicted_classes: Vec<usize>,
    
    /// 准确率
    pub accuracy: f64,
    
    /// AIC（赤池信息准则）
    pub aic: f64,
    
    /// BIC（贝叶斯信息准则）
    pub bic: f64,
    
    /// 警告信息（如果有）
    pub warnings: Vec<String>,
}

/// Softmax 函数，计算多分类概率
/// 输入：z_values 是一个向量，包含每个类别的线性组合值
/// 输出：每个类别的概率，和为 1
fn softmax(z_values: &[f64]) -> Vec<f64> {
    // 数值稳定性：减去最大值防止溢出
    let max_z = z_values.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    
    let exp_values: Vec<f64> = z_values.iter().map(|&z| (z - max_z).exp()).collect();
    let sum_exp: f64 = exp_values.iter().sum();
    
    exp_values.iter().map(|&e| e / sum_exp).collect()
}

/// 计算对数似然值
fn log_likelihood(y: &Array1<usize>, probabilities: &Array2<f64>, n_classes: usize) -> f64 {
    let n = y.len();
    let mut ll = 0.0;
    
    for i in 0..n {
        let true_class = y[i];
        let prob = probabilities[[i, true_class]];
        // 防止 log(0)
        let prob_clamped = prob.max(1e-15).min(1.0 - 1e-15);
        ll += prob_clamped.ln();
    }
    
    ll
}

/// 使用牛顿-拉夫森法（IRLS）进行多项逻辑回归参数估计
fn fit_newton_raphson(
    y: &Array1<usize>,
    x: &Array2<f64>,
    n_classes: usize,
    max_iter: usize,
    tol: f64,
    lambda: f64, // L2 正则化参数
    fit_intercept: bool, // 是否包含截距
) -> Result<(Array2<f64>, usize, bool), String> {
    let n = x.nrows(); // 样本数
    let p = x.ncols(); // 特征数（包括截距）
    let k = n_classes - 1; // 非参考类别数
    
    // 初始化系数矩阵为 0，形状为 (K-1) × p
    let mut beta = Array2::<f64>::zeros((k, p));
    let mut converged = false;
    let mut iter = 0;
    
    for iteration in 0..max_iter {
        iter = iteration + 1;
        
        // 1. 计算所有类别的线性预测值和概率
        let mut probabilities = Array2::<f64>::zeros((n, n_classes));
        
        for i in 0..n {
            let x_i = x.row(i);
            let mut z_values = vec![0.0; n_classes]; // 最后一个类别（参考类）的 z 固定为 0
            
            // 计算前 K-1 个类别的 z 值
            for class_idx in 0..k {
                let beta_class = beta.row(class_idx);
                z_values[class_idx] = x_i.dot(&beta_class);
            }
            
            // 使用 softmax 计算概率
            let probs = softmax(&z_values);
            for class_idx in 0..n_classes {
                probabilities[[i, class_idx]] = probs[class_idx];
            }
        }
        
        // 2. 构建梯度向量（加入 L2 正则化）
        // 梯度形状为 (K-1) × p，展平为长度为 k*p 的向量
        let mut gradient = vec![0.0; k * p];
        
        for class_idx in 0..k {
            for j in 0..p {
                let mut grad = 0.0;
                for i in 0..n {
                    let indicator = if y[i] == class_idx { 1.0 } else { 0.0 };
                    let residual = indicator - probabilities[[i, class_idx]];
                    grad += residual * x[[i, j]];
                }
                // 添加 L2 正则化项：-lambda * beta (不对截距正则化)
                if j > 0 || !fit_intercept {
                    grad -= lambda * beta[[class_idx, j]];
                }
                gradient[class_idx * p + j] = grad;
            }
        }
        
        // 3. 构建海森矩阵（负的二阶导数矩阵，加入 L2 正则化）
        // 对于多项逻辑回归，海森矩阵 H = -∑ W_i ⊗ x_i x_i^T
        // 我们构建 -H，这样更新时是 β_new = β_old + (-H)^(-1) * gradient
        let hessian_size = k * p;
        let mut hessian = vec![vec![0.0; hessian_size]; hessian_size];
        
        for i in 0..n {
            // 对于每个样本，计算其对海森矩阵的贡献
            for class_a in 0..k {
                for class_b in 0..k {
                    let p_a = probabilities[[i, class_a]];
                    let p_b = probabilities[[i, class_b]];
                    
                    // 权重矩阵 W：对角元素为 p(1-p)，非对角为 -p_a*p_b
                    let weight = if class_a == class_b {
                        p_a * (1.0 - p_a)
                    } else {
                        -p_a * p_b
                    };
                    
                    // 累加到海森矩阵（注意这里是加法，因为我们要 -H）
                    for j in 0..p {
                        for l in 0..p {
                            let row_idx = class_a * p + j;
                            let col_idx = class_b * p + l;
                            hessian[row_idx][col_idx] += weight * x[[i, j]] * x[[i, l]];
                        }
                    }
                }
            }
        }
        
        // 添加 L2 正则化项到海森矩阵对角线（不对截距正则化）
        // 正则化使 -H 变为 -H + λI，增加对角线元素
        for class_idx in 0..k {
            for j in 0..p {
                // 如果是截距（第0列）且 fit_intercept=true，则不正则化
                if j == 0 && fit_intercept {
                    continue;
                }
                let idx = class_idx * p + j;
                hessian[idx][idx] += lambda;
            }
        }
        
        // 4. 求解线性方程组：(-H) * delta = gradient
        // delta = (-H)^(-1) * gradient
        // 使用自适应对角加载确保矩阵可逆
        let hessian_array = Array2::from_shape_fn((hessian_size, hessian_size), |(i, j)| hessian[i][j]);
        let gradient_array = Array1::from_vec(gradient);
        
        // 尝试求逆，如果失败则增加对角加载
        let mut current_lambda = lambda;
        let mut hessian_inv = None;
        let max_attempts = 5;
        
        for attempt in 0..max_attempts {
            // 创建带对角加载的海森矩阵副本
            let mut hessian_regularized = hessian_array.clone();
            
            // 在对角线上额外添加 current_lambda（对角加载，增加稳定性）
            for i in 0..hessian_size {
                hessian_regularized[[i, i]] += current_lambda;
            }
            
            // 尝试求逆
            match invert_matrix(&hessian_regularized) {
                Ok(inv) => {
                    hessian_inv = Some(inv);
                    if attempt > 0 {
                        eprintln!("注意：海森矩阵接近奇异，使用增强正则化 (lambda={:.2e}) 以确保数值稳定性", current_lambda);
                    }
                    break;
                }
                Err(_) => {
                    // 求逆失败，增大正则化强度
                    current_lambda *= 10.0;
                    if attempt == max_attempts - 1 {
                        return Err(format!(
                            "无法求解多项逻辑回归方程：即使使用强正则化 (lambda={:.2e}) 矩阵仍然奇异。\n\
                            可能原因：1) 完全分离（某些变量完美预测结果）2) 严重的多重共线性 3) 样本量不足\n\
                            建议：1) 检查并移除高度相关的变量 2) 增加样本量 3) 减少特征数量",
                            current_lambda
                        ));
                    }
                }
            }
        }
        
        let hessian_inv = hessian_inv.unwrap();
        let delta = hessian_inv.dot(&gradient_array);
        
        // 5. 更新参数
        let mut beta_new = Array2::<f64>::zeros((k, p));
        for class_idx in 0..k {
            for j in 0..p {
                let idx = class_idx * p + j;
                beta_new[[class_idx, j]] = beta[[class_idx, j]] + delta[idx];
            }
        }
        
        // 检查参数是否为 NaN 或 Inf（这些是真正的错误）
        let max_beta = beta_new.iter().map(|x| x.abs()).fold(0.0, f64::max);
        if max_beta.is_nan() || max_beta.is_infinite() {
            return Err(format!(
                "数值计算错误：参数包含 NaN 或 Inf。请检查数据质量。"
            ));
        }
        
        // 如果参数很大，记录警告但继续（不阻止分析）
        if max_beta > 100.0 && iteration == 0 {
            eprintln!("注意：检测到较大的参数值 (max={:.2e})，可能存在完全分离。结果仍然有效，但建议谨慎解释。", max_beta);
        }
        
        // 6. 检查收敛
        let mut max_change = 0.0;
        for class_idx in 0..k {
            for j in 0..p {
                let change = (beta_new[[class_idx, j]] - beta[[class_idx, j]]).abs();
                if change > max_change {
                    max_change = change;
                }
            }
        }
        
        beta = beta_new;
        
        if max_change < tol {
            converged = true;
            break;
        }
    }
    
    Ok((beta, iter, converged))
}

/// 矩阵求逆辅助函数
fn invert_matrix(matrix: &Array2<f64>) -> Result<Array2<f64>, String> {
    use nalgebra::DMatrix;

    let (nrows, ncols) = matrix.dim();
    if nrows != ncols {
        return Err("Matrix must be square".to_string());
    }

    let slice = matrix
        .as_slice()
        .ok_or("Matrix must be stored in contiguous memory")?;
    let m = DMatrix::<f64>::from_row_slice(nrows, ncols, slice);

    let inv_m = m
        .try_inverse()
        .ok_or("Matrix is singular and cannot be inverted")?;

    let mut out = Vec::with_capacity(nrows * ncols);
    for i in 0..nrows {
        for j in 0..ncols {
            out.push(inv_m[(i, j)]);
        }
    }

    Array2::from_shape_vec((nrows, ncols), out)
        .map_err(|e| format!("Failed to construct ndarray: {}", e))
}

/// 计算标准误差
fn calculate_standard_errors(
    x: &Array2<f64>,
    probabilities: &Array2<f64>,
    n_classes: usize,
    lambda: f64, // 添加正则化参数
) -> Result<Array2<f64>, String> {
    let n = x.nrows();
    let p = x.ncols();
    let k = n_classes - 1;
    
    // 构建海森矩阵（信息矩阵）
    let hessian_size = k * p;
    let mut hessian = vec![vec![0.0; hessian_size]; hessian_size];
    
    for i in 0..n {
        for class_a in 0..k {
            for class_b in 0..k {
                let p_a = probabilities[[i, class_a]];
                let p_b = probabilities[[i, class_b]];
                
                let weight = if class_a == class_b {
                    p_a * (1.0 - p_a)
                } else {
                    -p_a * p_b
                };
                
                for j in 0..p {
                    for l in 0..p {
                        let row_idx = class_a * p + j;
                        let col_idx = class_b * p + l;
                        hessian[row_idx][col_idx] += weight * x[[i, j]] * x[[i, l]];
                    }
                }
            }
        }
    }
    
    // 添加正则化到对角线
    for i in 0..hessian_size {
        hessian[i][i] += lambda;
    }
    
    // 尝试求逆，使用自适应对角加载
    let hessian_array = Array2::from_shape_fn((hessian_size, hessian_size), |(i, j)| hessian[i][j]);
    
    let mut current_lambda = lambda;
    let mut cov_matrix = None;
    
    for attempt in 0..5 {
        let mut hessian_regularized = hessian_array.clone();
        
        // 额外的对角加载
        if attempt > 0 {
            for i in 0..hessian_size {
                hessian_regularized[[i, i]] += current_lambda * (10_f64.powi(attempt as i32));
            }
        }
        
        match invert_matrix(&hessian_regularized) {
            Ok(inv) => {
                cov_matrix = Some(inv);
                break;
            }
            Err(_) => {
                current_lambda *= 10.0;
                if attempt == 4 {
                    return Err("无法计算标准误差：信息矩阵奇异".to_string());
                }
            }
        }
    }
    
    let cov_matrix = cov_matrix.unwrap();
    
    // 提取对角元素并开方，重组为 (K-1) × p 矩阵
    let mut std_errors = Array2::<f64>::zeros((k, p));
    for class_idx in 0..k {
        for j in 0..p {
            let idx = class_idx * p + j;
            std_errors[[class_idx, j]] = cov_matrix[[idx, idx]].max(0.0).sqrt();
        }
    }
    
    Ok(std_errors)
}

/// 计算 p 值
fn calculate_p_values(z_values: &Array2<f64>) -> Array2<f64> {
    use statrs::distribution::{Normal, ContinuousCDF};
    
    let normal = Normal::new(0.0, 1.0).unwrap();
    let (k, p) = z_values.dim();
    let mut p_values = Array2::<f64>::zeros((k, p));
    
    for class_idx in 0..k {
        for j in 0..p {
            let z = z_values[[class_idx, j]].abs();
            // 双侧检验
            p_values[[class_idx, j]] = 2.0 * (1.0 - normal.cdf(z));
        }
    }
    
    p_values
}

pub fn multinomial_logistic_regression_impl(
    y_vec: Vec<usize>,
    x_vec: Vec<f64>,
    n: usize,
    m: usize,
    max_iter: Option<usize>,
    tol: Option<f64>,
    fit_intercept: Option<bool>,
) -> Result<MultinomialLogisticRegressionResult, String> {
    // 参数验证
    if y_vec.len() != n {
        return Err(format!("y 的长度 {} 与 n {} 不匹配", y_vec.len(), n));
    }
    if x_vec.len() != n * m {
        return Err(format!("x 的长度 {} 与 n*m {} 不匹配", x_vec.len(), n * m));
    }
    
    let max_iter = max_iter.unwrap_or(100);
    let tol = tol.unwrap_or(1e-6);
    let fit_intercept = fit_intercept.unwrap_or(true);
    
    // L2 正则化参数（Ridge），用于防止完全分离问题
    // 对于未标准化的数据，使用更强的正则化
    let lambda = 1.0; // 增大正则化强度
    
    // 确定类别数和类别标签
    let mut class_labels: Vec<usize> = y_vec.iter().cloned().collect();
    class_labels.sort_unstable();
    class_labels.dedup();
    let n_classes = class_labels.len();
    
    if n_classes < 3 {
        return Err(format!("多项逻辑回归需要至少 3 个类别，当前只有 {} 个", n_classes));
    }
    
    // 参考类别是最后一个类别
    let reference_class = class_labels[n_classes - 1];
    
    // 将 y 转换为 0, 1, 2, ... 的索引
    let y_indexed: Vec<usize> = y_vec.iter().map(|&label| {
        class_labels.iter().position(|&l| l == label).unwrap()
    }).collect();
    let y = Array1::from_vec(y_indexed);
    
    // 构建 X 矩阵
    let x_original = Array2::from_shape_vec((n, m), x_vec)
        .map_err(|e| format!("无法构建 X 矩阵: {}", e))?;
    
    let x = if fit_intercept {
        let mut x_with_intercept = Array2::<f64>::zeros((n, m + 1));
        for i in 0..n {
            x_with_intercept[[i, 0]] = 1.0;
        }
        for i in 0..n {
            for j in 0..m {
                x_with_intercept[[i, j + 1]] = x_original[[i, j]];
            }
        }
        x_with_intercept
    } else {
        x_original
    };
    
    let p = x.ncols();
    let k = n_classes - 1;
    
    // 使用牛顿-拉夫森法拟合模型
    let (beta, iterations, converged) = fit_newton_raphson(&y, &x, n_classes, max_iter, tol, lambda, fit_intercept)?;
    
    // 计算预测概率
    let mut predicted_probabilities_matrix = Array2::<f64>::zeros((n, n_classes));
    for i in 0..n {
        let x_i = x.row(i);
        let mut z_values = vec![0.0; n_classes];
        
        for class_idx in 0..k {
            let beta_class = beta.row(class_idx);
            z_values[class_idx] = x_i.dot(&beta_class);
        }
        
        let probs = softmax(&z_values);
        for class_idx in 0..n_classes {
            predicted_probabilities_matrix[[i, class_idx]] = probs[class_idx];
        }
    }
    
    // 预测类别
    let predicted_classes: Vec<usize> = (0..n)
        .map(|i| {
            let mut max_prob = 0.0;
            let mut max_class = 0;
            for class_idx in 0..n_classes {
                let prob = predicted_probabilities_matrix[[i, class_idx]];
                if prob > max_prob {
                    max_prob = prob;
                    max_class = class_idx;
                }
            }
            class_labels[max_class]
        })
        .collect();
    
    // 计算准确率
    let correct = y_vec.iter().zip(predicted_classes.iter())
        .filter(|(&true_label, &pred_label)| true_label == pred_label)
        .count();
    let accuracy = correct as f64 / n as f64;
    
    // 计算对数似然
    let ll = log_likelihood(&y, &predicted_probabilities_matrix, n_classes);
    
    // 计算 AIC 和 BIC
    let n_params = k * p;
    let aic = -2.0 * ll + 2.0 * n_params as f64;
    let bic = -2.0 * ll + n_params as f64 * (n as f64).ln();
    
    // 计算标准误差
    let standard_errors = calculate_standard_errors(&x, &predicted_probabilities_matrix, n_classes, lambda)?;
    
    // 计算 z 统计量
    let mut z_values = Array2::<f64>::zeros((k, p));
    for class_idx in 0..k {
        for j in 0..p {
            z_values[[class_idx, j]] = beta[[class_idx, j]] / standard_errors[[class_idx, j]];
        }
    }
    
    // 计算 p 值
    let p_values = calculate_p_values(&z_values);
    
    // 计算相对风险比（RRR）
    let mut rrr = Array2::<f64>::zeros((k, p));
    for class_idx in 0..k {
        for j in 0..p {
            rrr[[class_idx, j]] = beta[[class_idx, j]].exp();
        }
    }
    
    // 计算 RRR 的 95% 置信区间
    let z_critical = 1.96;
    let mut rrr_ci_lower = Array2::<f64>::zeros((k, p));
    let mut rrr_ci_upper = Array2::<f64>::zeros((k, p));
    for class_idx in 0..k {
        for j in 0..p {
            let margin = z_critical * standard_errors[[class_idx, j]];
            rrr_ci_lower[[class_idx, j]] = (beta[[class_idx, j]] - margin).exp();
            rrr_ci_upper[[class_idx, j]] = (beta[[class_idx, j]] + margin).exp();
        }
    }
    
    // 转换为嵌套 Vec 格式
    let coefficients: Vec<Vec<f64>> = (0..k).map(|i| beta.row(i).to_vec()).collect();
    let standard_errors_vec: Vec<Vec<f64>> = (0..k).map(|i| standard_errors.row(i).to_vec()).collect();
    let z_values_vec: Vec<Vec<f64>> = (0..k).map(|i| z_values.row(i).to_vec()).collect();
    let p_values_vec: Vec<Vec<f64>> = (0..k).map(|i| p_values.row(i).to_vec()).collect();
    let rrr_vec: Vec<Vec<f64>> = (0..k).map(|i| rrr.row(i).to_vec()).collect();
    let rrr_ci_lower_vec: Vec<Vec<f64>> = (0..k).map(|i| rrr_ci_lower.row(i).to_vec()).collect();
    let rrr_ci_upper_vec: Vec<Vec<f64>> = (0..k).map(|i| rrr_ci_upper.row(i).to_vec()).collect();
    
    let predicted_probabilities: Vec<Vec<f64>> = (0..n)
        .map(|i| predicted_probabilities_matrix.row(i).to_vec())
        .collect();
    
    // 检测潜在问题并生成警告
    let mut warnings = Vec::new();
    
    // 检查参数大小
    let max_coef = beta.iter().map(|x| x.abs()).fold(0.0, f64::max);
    if max_coef > 100.0 {
        warnings.push(format!(
            "检测到较大的系数值 (max={:.2e})。这可能表明完全分离或准完全分离。结果仍然有效，但建议：1) 检查是否有变量完美预测结果 2) 考虑使用标准化 3) 谨慎解释系数",
            max_coef
        ));
    }
    
    // 检查标准误
    let max_se = standard_errors.iter().map(|x| x.abs()).fold(0.0, f64::max);
    if max_se > 1000.0 {
        warnings.push(format!(
            "检测到极大的标准误 (max={:.2e})。这通常表明模型不稳定或存在完全分离。",
            max_se
        ));
    }
    
    // 检查收敛性
    if !converged {
        warnings.push(format!(
            "模型在 {} 次迭代后未收敛。结果可能不可靠，建议增加最大迭代次数。",
            iterations
        ));
    }
    
    Ok(MultinomialLogisticRegressionResult {
        coefficients,
        standard_errors: standard_errors_vec,
        z_values: z_values_vec,
        p_values: p_values_vec,
        relative_risk_ratios: rrr_vec,
        rrr_ci_lower: rrr_ci_lower_vec,
        rrr_ci_upper: rrr_ci_upper_vec,
        class_labels,
        reference_class,
        log_likelihood: ll,
        iterations,
        converged,
        predicted_probabilities,
        predicted_classes,
        accuracy,
        aic,
        bic,
        warnings,
    })
}

pub fn predict_multinomial_logistic(
    coefficients: Vec<Vec<f64>>,
    class_labels: Vec<usize>,
    x_test_vec: Vec<f64>,
    n_test: usize,
    m: usize,
    fit_intercept: bool,
) -> Result<(Vec<Vec<f64>>, Vec<usize>), String> {
    if class_labels.len() < 3 {
        return Err("multinomial prediction requires at least 3 classes".to_string());
    }
    if x_test_vec.len() != n_test * m {
        return Err(format!(
            "x_test length {} does not match n_test*m {}",
            x_test_vec.len(),
            n_test * m
        ));
    }

    let n_classes = class_labels.len();
    let k = n_classes - 1;
    if coefficients.len() != k {
        return Err(format!(
            "coefficient row count {} does not match expected K-1 {}",
            coefficients.len(),
            k
        ));
    }

    let expected_coef_len = if fit_intercept { m + 1 } else { m };
    for (idx, row) in coefficients.iter().enumerate() {
        if row.len() != expected_coef_len {
            return Err(format!(
                "coefficient row {} length {} does not match expected {}",
                idx,
                row.len(),
                expected_coef_len
            ));
        }
    }

    let x_test_original = Array2::from_shape_vec((n_test, m), x_test_vec)
        .map_err(|e| format!("failed to reshape x_test: {}", e))?;

    let x_test = if fit_intercept {
        let mut x_with_intercept = Array2::<f64>::zeros((n_test, m + 1));
        for i in 0..n_test {
            x_with_intercept[[i, 0]] = 1.0;
        }
        for i in 0..n_test {
            for j in 0..m {
                x_with_intercept[[i, j + 1]] = x_test_original[[i, j]];
            }
        }
        x_with_intercept
    } else {
        x_test_original
    };

    let beta = Array2::from_shape_vec(
        (k, expected_coef_len),
        coefficients.into_iter().flatten().collect(),
    )
    .map_err(|e| format!("failed to reshape coefficient matrix: {}", e))?;

    let mut predicted_probabilities_matrix = Array2::<f64>::zeros((n_test, n_classes));
    for i in 0..n_test {
        let x_i = x_test.row(i);
        let mut z_values = vec![0.0; n_classes];

        for class_idx in 0..k {
            let beta_class = beta.row(class_idx);
            z_values[class_idx] = x_i.dot(&beta_class);
        }

        let probs = softmax(&z_values);
        for class_idx in 0..n_classes {
            predicted_probabilities_matrix[[i, class_idx]] = probs[class_idx];
        }
    }

    let predicted_classes: Vec<usize> = (0..n_test)
        .map(|i| {
            let mut max_prob = f64::NEG_INFINITY;
            let mut max_class = 0;
            for class_idx in 0..n_classes {
                let prob = predicted_probabilities_matrix[[i, class_idx]];
                if prob > max_prob {
                    max_prob = prob;
                    max_class = class_idx;
                }
            }
            class_labels[max_class]
        })
        .collect();

    let predicted_probabilities: Vec<Vec<f64>> = (0..n_test)
        .map(|i| predicted_probabilities_matrix.row(i).to_vec())
        .collect();

    Ok((predicted_probabilities, predicted_classes))
}
