use serde::{Deserialize, Serialize};
use ndarray::{Array1, Array2};

/// Cox回归的输入数据
/// 
/// # 字段说明
/// - time: 观察时间或删失时间
/// - event: 事件指示变量 (1=事件发生, 0=删失)
/// - covariates: 协变量矩阵 (n × p)
#[derive(Debug, Clone)]
pub struct CoxData {
    pub time: Array1<f64>,
    pub event: Array1<usize>,
    pub covariates: Array2<f64>,
    pub dataset_name:Option<String>,
}

impl CoxData {
    /// 创建新的Cox数据
    pub fn new(time: Array1<f64>, event: Array1<usize>, covariates: Array2<f64>,dataset_name:Option<String>) -> Result<Self, String> {
        let n = time.len();
        
        // 验证数据维度
        if event.len() != n {
            return Err(format!("时间和事件向量长度不匹配: {} vs {}", n, event.len()));
        }
        
        if covariates.nrows() != n {
            return Err(format!("协变量矩阵行数与样本数不匹配: {} vs {}", covariates.nrows(), n));
        }
        
        // 验证时间为正
        for (i, &t) in time.iter().enumerate() {
            if t <= 0.0 {
                return Err(format!("时间必须为正数，但 time[{}] = {}", i, t));
            }
        }
        
        // 验证事件为0或1
        for (i, &e) in event.iter().enumerate() {
            if e != 0 && e != 1 {
                return Err(format!("事件指示变量必须为0或1，但 event[{}] = {}", i, e));
            }
        }
        
        Ok(CoxData {
            time,
            event,
            covariates,
            dataset_name
        })
    }
    
    /// 获取样本数
    pub fn n_samples(&self) -> usize {
        self.time.len()
    }
    
    /// 获取协变量数
    pub fn n_covariates(&self) -> usize {
        self.covariates.ncols()
    }
    
    /// 获取事件数
    pub fn n_events(&self) -> usize {
        self.event.iter().filter(|&&e| e == 1).count()
    }
}

/// Start-stop Cox 输入数据。
///
/// 每一行表示一个受试者在 [start, stop] 区间内的记录，事件发生在 stop 时刻。
#[derive(Debug, Clone)]
pub struct StartStopCoxData {
    pub id: Array1<usize>,
    pub start: Array1<f64>,
    pub stop: Array1<f64>,
    pub event: Array1<usize>,
    pub covariates: Array2<f64>,
    pub dataset_name: Option<String>,
}

impl StartStopCoxData {
    pub fn new(
        id: Array1<usize>,
        start: Array1<f64>,
        stop: Array1<f64>,
        event: Array1<usize>,
        covariates: Array2<f64>,
        dataset_name: Option<String>,
    ) -> Result<Self, String> {
        let n = id.len();

        if start.len() != n || stop.len() != n || event.len() != n {
            return Err(format!(
                "start/stop/event lengths must match id length: id={}, start={}, stop={}, event={}",
                n,
                start.len(),
                stop.len(),
                event.len()
            ));
        }

        if covariates.nrows() != n {
            return Err(format!(
                "covariate row count must match interval count: {} vs {}",
                covariates.nrows(),
                n
            ));
        }

        for i in 0..n {
            let s = start[i];
            let t = stop[i];
            let e = event[i];

            if !s.is_finite() || !t.is_finite() {
                return Err(format!("start/stop must be finite: row {} has start={}, stop={}", i, s, t));
            }

            if s < 0.0 {
                return Err(format!("start must be >= 0: start[{}] = {}", i, s));
            }

            if t <= s {
                return Err(format!("stop must be > start: row {} has start={}, stop={}", i, s, t));
            }

            if e != 0 && e != 1 {
                return Err(format!("event must be 0 or 1: event[{}] = {}", i, e));
            }
        }

        let mut by_subject: Vec<(usize, f64, f64, usize)> = (0..n)
            .map(|i| (id[i], start[i], stop[i], event[i]))
            .collect();
        by_subject.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        });

        let mut current_id: Option<usize> = None;
        let mut previous_stop = 0.0;
        let mut event_count_for_subject = 0usize;
        for (subject_id, start_i, stop_i, event_i) in by_subject {
            if current_id != Some(subject_id) {
                current_id = Some(subject_id);
                event_count_for_subject = 0;
            } else if start_i < previous_stop {
                return Err(format!(
                    "intervals for subject {} overlap: start={} is before previous stop={}",
                    subject_id, start_i, previous_stop
                ));
            }

            if event_i == 1 {
                event_count_for_subject += 1;
                if event_count_for_subject > 1 {
                    return Err(format!(
                        "subject {} has more than one event interval",
                        subject_id
                    ));
                }
            }
            previous_stop = stop_i;
        }

        Ok(Self {
            id,
            start,
            stop,
            event,
            covariates,
            dataset_name,
        })
    }

    pub fn n_intervals(&self) -> usize {
        self.id.len()
    }

    pub fn n_covariates(&self) -> usize {
        self.covariates.ncols()
    }

    pub fn n_events(&self) -> usize {
        self.event.iter().filter(|&&e| e == 1).count()
    }
}

/// 排序后的数据索引
/// 
/// 按时间升序排列，用于构建风险集
#[derive(Debug, Clone)]
pub struct SortedIndices {
    pub indices: Vec<usize>,
}

impl SortedIndices {
    /// 根据时间对数据进行排序
    pub fn from_time(time: &Array1<f64>) -> Self {
        let mut indices: Vec<usize> = (0..time.len()).collect();
        indices.sort_by(|&i, &j| {
            time[i].partial_cmp(&time[j]).unwrap_or(std::cmp::Ordering::Equal)
        });
        
        SortedIndices { indices }
    }
}

/// Cox回归的估计结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoxResult {
    /// 回归系数
    pub coefficients: Vec<f64>,
    
    /// 标准误
    pub std_errors: Vec<f64>,
    
    /// z统计量
    pub z_values: Vec<f64>,
    
    /// p值
    pub p_values: Vec<f64>,
    
    /// 风险比 (Hazard Ratio)
    pub hazard_ratios: Vec<f64>,
    
    /// 风险比的95%置信区间下界
    pub hr_ci_lower: Vec<f64>,
    
    /// 风险比的95%置信区间上界
    pub hr_ci_upper: Vec<f64>,
    
    /// 对数似然值
    pub log_likelihood: f64,
    
    /// 迭代次数
    pub iterations: usize,
    
    /// 是否收敛
    pub converged: bool,
    
    /// 协变量名称（可选）
    pub variable_names: Option<Vec<String>>,

    pub likelihood_ratio_test: f64,
    /// 似然比检验 p 值
    pub lr_test_p_value: f64,
    
    /// Wald 检验统计量
    pub wald_test: f64,
    /// Wald 检验 p 值
    pub wald_test_p_value: f64,
    
    /// Score 检验统计量
    pub score_test: f64,
    /// Score 检验 p 值
    pub score_test_p_value: f64,
    
    /// AIC (Akaike Information Criterion)
    pub aic: f64,
    /// BIC (Bayesian Information Criterion)
    pub bic: f64,
    
    /// Concordance Index (C-index)
    pub concordance_index: f64,
    
    /// Nagelkerke's R²
    pub r_squared_nagelkerke: f64,
    
    /// Cox & Snell's R²
    pub r_squared_cox_snell: f64,
    
    // === 新增字段：零模型对数似然 ===
    /// 零模型的对数似然（用于计算 LRT 和 R²）
    pub log_likelihood_null: f64,
}

/// 模型诊断结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoxDiagnostics {
    /// 一致性指数 (C-index)
    pub concordance_index: f64,
    
    /// 似然比检验统计量
    pub likelihood_ratio_test: f64,
    
    /// 似然比检验p值
    pub lr_test_p_value: f64,
    
    /// Wald检验统计量
    pub wald_test: f64,
    
    /// Wald检验p值
    pub wald_test_p_value: f64,
    
    /// Score检验统计量
    pub score_test: f64,
    
    /// Score检验p值
    pub score_test_p_value: f64,
}

/// 基线风险估计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineHazard {
    /// 事件时间点
    pub time_points: Vec<f64>,
    
    /// 累积基线风险
    pub cumulative_hazard: Vec<f64>,
    
    /// 基线生存函数
    pub survival_function: Vec<f64>,
}

/// 并列时间处理方法
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TiesMethod {
    /// Breslow方法（默认，计算简单但有偏）
    Breslow,
    
    /// Efron方法（更准确）
    Efron,
}

impl Default for TiesMethod {
    fn default() -> Self {
        TiesMethod::Efron
    }
}

impl std::str::FromStr for TiesMethod {
    type Err = String;
    
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "breslow" => Ok(TiesMethod::Breslow),
            "efron" => Ok(TiesMethod::Efron),
            _ => Err(format!("未知的并列时间处理方法: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum TimeTransform {
    Time,
    LogTime,
}

impl std::str::FromStr for TimeTransform {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "time" | "linear_time" => Ok(TimeTransform::Time),
            "log_time" | "logt" | "log(t)" => Ok(TimeTransform::LogTime),
            _ => Err(format!("Unknown time transform: {}", s)),
        }
    }
}
