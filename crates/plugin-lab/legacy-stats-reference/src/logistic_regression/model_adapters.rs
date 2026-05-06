use ndarray::{Array1, Array2};
use super::variable_selection::{LogisticModel, ModelFitResult};
use super::binary_classification::binary_logistic_regression_impl;
use super::multinomial_classification::multinomial_logistic_regression_impl;

/// 二分类逻辑回归模型适配器
pub struct BinaryLogisticAdapter {
    pub max_iter: usize,
    pub tol: f64,
}

impl Default for BinaryLogisticAdapter {
    fn default() -> Self {
        Self {
            max_iter: 100,
            tol: 1e-6,
        }
    }
}

impl LogisticModel for BinaryLogisticAdapter {
    fn fit(&self, y: &Array1<f64>, x: &Array2<f64>) -> Result<ModelFitResult, String> {
        let n = x.nrows();
        let m = x.ncols() - 1; // 减去截距列（已经包含在 x 中）
        
        // 提取 x 的数据（不包括截距列，因为 binary_logistic_regression_impl 会自动添加）
        let mut x_vec = Vec::with_capacity(n * m);
        for i in 0..n {
            for j in 1..x.ncols() {
                x_vec.push(x[[i, j]]);
            }
        }
        
        let y_vec = y.to_vec();
        
        // 调用二分类逻辑回归
        let result = binary_logistic_regression_impl(
            y_vec,
            x_vec,
            n,
            m,
            Some(self.max_iter),
            Some(self.tol),
            Some(true), // fit_intercept = true
        )?;
        
        Ok(ModelFitResult {
            coefficients: result.coefficients,
            standard_errors: result.standard_errors,
            p_values: result.p_values,
            log_likelihood: result.log_likelihood,
            aic: result.aic,
            bic: result.bic,
            converged: result.converged,
        })
    }
}

/// 多分类逻辑回归模型适配器
pub struct MultinomialLogisticAdapter {
    pub max_iter: usize,
    pub tol: f64,
}

impl Default for MultinomialLogisticAdapter {
    fn default() -> Self {
        Self {
            max_iter: 100,
            tol: 1e-6,
        }
    }
}

impl LogisticModel for MultinomialLogisticAdapter {
    fn fit(&self, y: &Array1<f64>, x: &Array2<f64>) -> Result<ModelFitResult, String> {
        let n = x.nrows();
        let m = x.ncols() - 1; // 减去截距列
        
        // 将 y 转换为 usize（多分类需要）
        let y_usize: Vec<usize> = y.iter().map(|&v| v as usize).collect();
        
        // 提取 x 的数据（不包括截距列）
        let mut x_vec = Vec::with_capacity(n * m);
        for i in 0..n {
            for j in 1..x.ncols() {
                x_vec.push(x[[i, j]]);
            }
        }
        
        // 调用多分类逻辑回归
        let result = multinomial_logistic_regression_impl(
            y_usize,
            x_vec,
            n,
            m,
            Some(self.max_iter),
            Some(self.tol),
            Some(true), // fit_intercept = true
        )?;
        
        // 多分类返回的是矩阵形式的系数，需要展平
        // 结构：coefficients[class_idx][feature_idx]
        // 我们需要为每个特征计算一个综合的 p 值
        
        let n_classes = result.coefficients.len() + 1; // K-1 个非参考类 + 1 个参考类
        let n_features = if result.coefficients.is_empty() {
            0
        } else {
            result.coefficients[0].len()
        };
        
        // 对于多分类，我们使用 Wald 卡方检验来计算每个特征的综合 p 值
        // 这里简化处理：取所有类别中该特征的最小 p 值
        let mut feature_p_values = vec![1.0; n_features];
        let mut feature_coefficients = vec![0.0; n_features];
        let mut feature_std_errors = vec![0.0; n_features];
        
        for feature_idx in 0..n_features {
            let mut min_p = 1.0;
            for class_idx in 0..result.p_values.len() {
                let p = result.p_values[class_idx][feature_idx];
                if p < min_p {
                    min_p = p;
                    feature_coefficients[feature_idx] = result.coefficients[class_idx][feature_idx];
                    feature_std_errors[feature_idx] = result.standard_errors[class_idx][feature_idx];
                }
            }
            feature_p_values[feature_idx] = min_p;
        }
        
        Ok(ModelFitResult {
            coefficients: feature_coefficients,
            standard_errors: feature_std_errors,
            p_values: feature_p_values,
            log_likelihood: result.log_likelihood,
            aic: result.aic,
            bic: result.bic,
            converged: result.converged,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_binary_adapter_creation() {
        let adapter = BinaryLogisticAdapter::default();
        assert_eq!(adapter.max_iter, 100);
        assert_eq!(adapter.tol, 1e-6);
    }
    
    #[test]
    fn test_multinomial_adapter_creation() {
        let adapter = MultinomialLogisticAdapter::default();
        assert_eq!(adapter.max_iter, 100);
        assert_eq!(adapter.tol, 1e-6);
    }
}
