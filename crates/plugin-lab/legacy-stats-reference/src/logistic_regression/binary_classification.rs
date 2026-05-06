use ndarray::{Array1, Array2};
use serde::{Deserialize, Serialize};

#[derive(Serialize,Deserialize,Debug)]
pub struct BinaryLogisticRegressionResult {
    /// 模型系数（包括截距和各特征的系数）
    pub coefficients: Vec<f64>,
    
    /// 系数的标准误差
    pub standard_errors: Vec<f64>,
    
    /// z 统计量（系数 / 标准误差）
    pub z_values: Vec<f64>,
    
    /// Wald 统计量（z² = (系数 / 标准误差)²）
    pub wald_statistics: Vec<f64>,
    
    /// p 值（每个系数的显著性检验）
    pub p_values: Vec<f64>,
    
    /// Exp(B) - 优势比（Odds Ratio）
    pub odds_ratios: Vec<f64>,
    
    /// 优势比的 95% 置信区间下限
    pub or_ci_lower: Vec<f64>,
    
    /// 优势比的 95% 置信区间上限
    pub or_ci_upper: Vec<f64>,
    
    /// 对数似然值（模型拟合优度的度量）
    pub log_likelihood: f64,
    
    /// 迭代次数
    pub iterations: usize,
    
    /// 是否收敛
    pub converged: bool,
    
    /// 预测的概率值（训练集上的预测）
    pub predicted_probabilities: Vec<f64>,
    
    /// 预测的类别（0 或 1）
    pub predicted_classes: Vec<usize>,
    
    /// 准确率
    pub accuracy: f64,
    
    /// AIC（赤池信息准则，用于模型选择）
    pub aic: f64,
    
    /// BIC（贝叶斯信息准则，用于模型选择）
    pub bic: f64,
}
#[inline]
fn sigmoid(z:f64)->f64{
    if z>20.0 {
        1.0
    }
    else if z< -20.0{
        0.0  // 修复：应该是 0.0 而不是 -1.0
    }
    else{
        1.0/(1.0+(-z).exp())
    }
}

fn log_likelihood(y:&Array1<f64>,probabilities:&Array1<f64>) -> f64{
    let mut ll=0.0;
    for i in 0..y.len(){
        let p=probabilities[i];
        let y_i=y[i];
        let p_clamped=p.max(1e-15).min(1.0-1e-15);
        ll+=y_i*p_clamped.ln()+(1.0-y_i)*(1.0-p_clamped).ln();
    }
    ll
}

/// 使用牛顿-拉夫森法（IRLS）进行参数估计
/// 这是逻辑回归的标准算法，与R的glm()使用相同的方法
fn fit_newton_raphson(
    y: &Array1<f64>,
    x: &Array2<f64>,
    max_iter: usize,
    tol: f64,
) -> Result<(Array1<f64>, usize, bool), String> {
    let n = x.nrows();
    let p = x.ncols();
    
    // 初始化系数为0
    let mut beta = Array1::<f64>::zeros(p);
    let mut converged = false;
    let mut iter = 0;
    
    for iteration in 0..max_iter {
        iter = iteration + 1;
        
        // 计算线性预测值 z = Xβ
        let z = x.dot(&beta);
        
        // 计算预测概率 p = sigmoid(z)
        let mut probabilities = Array1::<f64>::zeros(n);
        for i in 0..n {
            probabilities[i] = sigmoid(z[i]);
        }
        
        // 计算权重 W = p(1-p)
        let mut weights = Array1::<f64>::zeros(n);
        for i in 0..n {
            let p = probabilities[i];
            weights[i] = p * (1.0 - p);
            // 防止权重过小导致数值不稳定
            if weights[i] < 1e-8 {
                weights[i] = 1e-8;
            }
        }
        
        // 计算工作响应变量 z_tilde = z + (y - p) / w
        let mut z_tilde = Array1::<f64>::zeros(n);
        for i in 0..n {
            let residual = y[i] - probabilities[i];
            z_tilde[i] = z[i] + residual / weights[i];
        }
        
        // 计算加权最小二乘：(X^T W X) β = X^T W z_tilde
        // 先计算 X^T W X
        let mut xtwx = Array2::<f64>::zeros((p, p));
        for i in 0..n {
            let w = weights[i];
            for j in 0..p {
                for k in 0..p {
                    xtwx[[j, k]] += w * x[[i, j]] * x[[i, k]];
                }
            }
        }
        
        // 计算 X^T W z_tilde
        let mut xtwz = Array1::<f64>::zeros(p);
        for j in 0..p {
            for i in 0..n {
                xtwz[j] += weights[i] * x[[i, j]] * z_tilde[i];
            }
        }
        
        // 求解线性方程组得到新的 beta
        let xtwx_inv = invert_matrix(&xtwx)
            .map_err(|e| format!("无法求解IRLS方程: {}. 数据可能存在完全分离或多重共线性", e))?;
        
        let beta_new = xtwx_inv.dot(&xtwz);
        
        // 检查参数是否异常
        let max_beta = beta_new.iter().map(|x| x.abs()).fold(0.0, f64::max);
        if max_beta > 50.0 || max_beta.is_nan() || max_beta.is_infinite() {
            return Err(format!(
                "参数值异常 (max={:.2e})，可能存在完全分离问题。建议检查数据。",
                max_beta
            ));
        }
        
        // 检查收敛：参数变化
        let mut max_change = 0.0;
        for i in 0..p {
            let change = (beta_new[i] - beta[i]).abs();
            if change > max_change {
                max_change = change;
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

fn calculate_standard_errors(
    x: &Array2<f64>,
    probabilities: &Array1<f64>,
) -> Result<Array1<f64>, String> {
    let n = x.nrows();
    let p = x.ncols();
    
    // 计算权重
    let mut weights = Array1::<f64>::zeros(n);
    for i in 0..n {
        let prob = probabilities[i];
        weights[i] = prob * (1.0 - prob);
        if weights[i] < 1e-8 {
            weights[i] = 1e-8;
        }
    }
    
    // 计算信息矩阵 I = X^T W X（注意：这里是正的）
    let mut info_matrix = Array2::<f64>::zeros((p, p));
    for i in 0..n {
        let w = weights[i];
        for j in 0..p {
            for k in 0..p {
                info_matrix[[j, k]] += w * x[[i, j]] * x[[i, k]];
            }
        }
    }
    
    // 求逆得到协方差矩阵
    let cov_matrix = invert_matrix(&info_matrix)
        .map_err(|e| format!("无法计算标准误差: {}", e))?;
    
    // 提取对角元素并开方
    let mut std_errors = Array1::<f64>::zeros(p);
    for i in 0..p {
        std_errors[i] = cov_matrix[[i, i]].max(0.0).sqrt();
    }
    
    Ok(std_errors)
}

fn calculate_p_values(z_values: &Array1<f64>) -> Array1<f64> {
    use statrs::distribution::{Normal, ContinuousCDF};
    
    let normal = Normal::new(0.0, 1.0).unwrap();
    let mut p_values = Array1::<f64>::zeros(z_values.len());
    
    for i in 0..z_values.len() {
        let z = z_values[i].abs();
        // 双侧检验：p = 2 * (1 - Φ(|z|))
        p_values[i] = 2.0 * (1.0 - normal.cdf(z));
    }
    
    p_values
}

pub fn binary_logistic_regression_impl(
    y_vec:Vec<f64>,
    x_vec:Vec<f64>,
    n:usize,
    m:usize,
    max_iter:Option<usize>,
    tol:Option<f64>,
    fit_intercept:Option<bool>,
) -> Result<BinaryLogisticRegressionResult,String> {
    // 参数验证
    if y_vec.len() != n {
        return Err(format!("y 的长度 {} 与 n {} 不匹配", y_vec.len(), n));
    }
    if x_vec.len() != n * m {
        return Err(format!("x 的长度 {} 与 n*m {} 不匹配", x_vec.len(), n * m));
    }
    
    // 检查 y 的取值是否为 0 或 1
    for &y_i in &y_vec {
        if y_i != 0.0 && y_i != 1.0 {
            return Err(format!("y must contain 0 or 1,find: {}", y_i));
        }
    }
    let max_iter=max_iter.unwrap_or(100);
    let tol=tol.unwrap_or(1e-6);
    let fit_intercept=fit_intercept.unwrap_or(true);

    let y=Array1::from_vec(y_vec.clone());

    let x_original = Array2::from_shape_vec((n, m), x_vec)
        .map_err(|e| format!("无法构建 X 矩阵: {}", e))?;

    // 如果需要截距，添加全 1 列
    let x = if fit_intercept {
        let mut x_with_intercept = Array2::<f64>::zeros((n, m + 1));
        // 第一列为截距（全 1）
        for i in 0..n {
            x_with_intercept[[i, 0]] = 1.0;
        }
        // 复制原始特征
        for i in 0..n {
            for j in 0..m {
                x_with_intercept[[i, j + 1]] = x_original[[i, j]];
            }
        }
        x_with_intercept
    } else {
        x_original
    };
    
    let p = x.ncols();  // 总特征数（包括截距）
    
    // 使用牛顿-拉夫森法（IRLS）拟合模型，与R的glm()使用相同算法
    let (beta, iterations, converged) = fit_newton_raphson(&y, &x, max_iter, tol)?;
    
    // 计算预测概率
    let z = x.dot(&beta);
    let mut predicted_probabilities = Vec::with_capacity(n);
    for i in 0..n {
        predicted_probabilities.push(sigmoid(z[i]));
    }
    let prob_array = Array1::from_vec(predicted_probabilities.clone());
    
    // 计算预测类别（阈值 0.5）
    let predicted_classes: Vec<usize> = predicted_probabilities
        .iter()
        .map(|&p| if p >= 0.5 { 1 } else { 0 })
        .collect();
    
    // 计算准确率
    let correct = y_vec
        .iter()
        .zip(predicted_classes.iter())
        .filter(|(&y_i, &pred)| y_i as usize == pred)
        .count();
    let accuracy = correct as f64 / n as f64;
    
    // 计算对数似然
    let ll = log_likelihood(&y, &prob_array);
    
    // 计算 AIC 和 BIC
    // AIC = -2 * LL + 2 * k（k 是参数个数）
    // BIC = -2 * LL + k * ln(n)
    let aic = -2.0 * ll + 2.0 * p as f64;
    let bic = -2.0 * ll + p as f64 * (n as f64).ln();
    
    // 计算标准误差
    let standard_errors = calculate_standard_errors(&x, &prob_array)?;
    
    // 计算 z 统计量
    let mut z_values = Array1::<f64>::zeros(p);
    for i in 0..p {
        z_values[i] = beta[i] / standard_errors[i];
    }
    
    // 计算 p 值
    let p_values = calculate_p_values(&z_values);
    
    // 计算 Wald 统计量：Wald = z²
    let mut wald_statistics = Array1::<f64>::zeros(p);
    for i in 0..p {
        wald_statistics[i] = z_values[i] * z_values[i];
    }
    
    // 计算优势比（Odds Ratio）：OR = e^β
    let mut odds_ratios = Array1::<f64>::zeros(p);
    for i in 0..p {
        odds_ratios[i] = beta[i].exp();
    }
    
    // 计算优势比的 95% 置信区间
    // CI_lower = e^(β - 1.96 × SE)
    // CI_upper = e^(β + 1.96 × SE)
    let z_critical = 1.96; // 95% 置信水平的 z 值
    let mut or_ci_lower = Array1::<f64>::zeros(p);
    let mut or_ci_upper = Array1::<f64>::zeros(p);
    for i in 0..p {
        let margin = z_critical * standard_errors[i];
        or_ci_lower[i] = (beta[i] - margin).exp();
        or_ci_upper[i] = (beta[i] + margin).exp();
    }
    
    // 构建结果
    Ok(BinaryLogisticRegressionResult {
        coefficients: beta.to_vec(),
        standard_errors: standard_errors.to_vec(),
        z_values: z_values.to_vec(),
        wald_statistics: wald_statistics.to_vec(),
        p_values: p_values.to_vec(),
        odds_ratios: odds_ratios.to_vec(),
        or_ci_lower: or_ci_lower.to_vec(),
        or_ci_upper: or_ci_upper.to_vec(),
        log_likelihood: ll,
        iterations,
        converged,
        predicted_probabilities,
        predicted_classes,
        accuracy,
        aic,
        bic,
    })

}

pub fn predict_binary_logistic(
    coefficients: Vec<f64>,
    x_test_vec: Vec<f64>,
    n_test: usize,
    m: usize,
    fit_intercept: bool,
) -> Result<(Vec<f64>, Vec<usize>), String> {
    // 参数验证
    if x_test_vec.len() != n_test * m {
        return Err(format!(
            "x_test 的长度 {} 与 n_test*m {} 不匹配",
            x_test_vec.len(),
            n_test * m
        ));
    }
    
    let expected_coef_len = if fit_intercept { m + 1 } else { m };
    if coefficients.len() != expected_coef_len {
        return Err(format!(
            "系数长度 {} 与预期 {} 不匹配",
            coefficients.len(),
            expected_coef_len
        ));
    }
    
    // 构建测试集矩阵
    let x_test_original = Array2::from_shape_vec((n_test, m), x_test_vec)
        .map_err(|e| format!("无法构建测试集矩阵: {}", e))?;
    
    // 添加截距列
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
    
    let beta = Array1::from_vec(coefficients);
    
    // 计算预测概率
    let z = x_test.dot(&beta);
    let mut predicted_probabilities = Vec::with_capacity(n_test);
    for i in 0..n_test {
        predicted_probabilities.push(sigmoid(z[i]));
    }
    
    // 计算预测类别
    let predicted_classes: Vec<usize> = predicted_probabilities
        .iter()
        .map(|&p| if p >= 0.5 { 1 } else { 0 })
        .collect();
    
    Ok((predicted_probabilities, predicted_classes))
}