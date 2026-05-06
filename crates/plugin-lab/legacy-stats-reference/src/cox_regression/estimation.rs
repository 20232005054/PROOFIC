use ndarray::{Array1, Array2};
use statrs::distribution::{ChiSquared, ContinuousCDF};
use crate::cox_regression::{CoxData, CoxResult, SortedIndices, StartStopCoxData, TiesMethod};

/// 事件组结构：表示在同一时间点发生的所有事件
#[derive(Debug, Clone)]
struct EventGroup {
    /// 事件发生时间
    time: f64,
    /// 在此时间发生事件的个体索引
    event_indices: Vec<usize>,
    /// 风险集的起始位置（在排序后的索引中）
    risk_set_start: usize,
}

#[derive(Debug, Clone)]
struct StartStopEventGroup {
    time: f64,
    event_indices: Vec<usize>,
}

/// 将排序后的数据按事件时间分组，识别并列时间（ties）
fn group_events(data: &CoxData, sorted: &SortedIndices) -> Vec<EventGroup> {
    let mut groups = Vec::new();
    let n = data.n_samples();
    
    let mut i = 0;
    while i < n {
        let idx = sorted.indices[i];
        
        // 跳过删失的观测
        if data.event[idx] == 0 {
            i += 1;
            continue;
        }
        
        // 找到所有在同一时间发生事件的个体
        let current_time = data.time[idx];
        let mut event_indices = vec![idx];
        
        let mut j = i + 1;
        while j < n {
            let next_idx = sorted.indices[j];
            // 检查是否是事件且时间相同（考虑浮点数精度）
            if data.event[next_idx] == 1 && 
               (data.time[next_idx] - current_time).abs() < 1e-10 {
                event_indices.push(next_idx);
                j += 1;
            } else {
                break;
            }
        }
        
        groups.push(EventGroup {
            time: current_time,
            event_indices,
            risk_set_start: i,
        });
        
        i = j;
    }
    
    groups
}

/// 计算卡方检验的 p 值
fn chi_square_p_value(chi_square: f64, df: usize) -> f64 {
    if chi_square < 0.0 || df == 0 {
        return 1.0;
    }
    
    // 使用 statrs 库计算卡方分布的 p 值
    match ChiSquared::new(df as f64) {
        Ok(dist) => 1.0 - dist.cdf(chi_square),
        Err(_) => 1.0,
    }
}

/// 计算零模型（没有协变量）的对数似然
/// 在零模型中，所有个体的风险相同
fn compute_null_log_likelihood(data: &CoxData, sorted: &SortedIndices) -> f64 {
    let n = data.n_samples();
    let mut log_lik = 0.0;
    
    // 在零模型中，所有个体的风险分数都是 1.0
    // 因此 S0 = 风险集中的个体数
    
    for i in 0..n {
        let idx = sorted.indices[i];
        
        // 只处理事件
        if data.event[idx] == 0 {
            continue;
        }
        
        // 风险集大小 = 从当前位置到末尾的个体数
        let risk_set_size = (n - i) as f64;
        
        // 对数似然贡献：0 - ln(risk_set_size)
        // （因为 exp(β'X) = exp(0) = 1）
        log_lik += -risk_set_size.ln();
    }
    
    log_lik
}

/// 计算 Score Test（在 β=0 时）
/// 返回 (score_statistic, p_value)
fn compute_score_test(data: &CoxData, sorted: &SortedIndices) -> Result<(f64, f64), String> {
    let n = data.n_samples();
    let p = data.n_covariates();
    
    // 在 β=0 时，所有风险分数都是 1.0
    let risk_scores = Array1::<f64>::ones(n);
    
    // 计算得分向量 U(0) 和信息矩阵 I(0)
    let mut score = Array1::<f64>::zeros(p);
    let mut information = Array2::<f64>::zeros((p, p));
    
    for i in 0..n {
        let idx = sorted.indices[i];
        
        if data.event[idx] == 0 {
            continue;
        }
        
        // 构建风险集
        let mut risk_set = Vec::new();
        for j in i..n {
            risk_set.push(sorted.indices[j]);
        }
        
        let (s0, s1, s2) = compute_risk_set_statistics(
            &risk_scores,
            &data.covariates,
            &risk_set,
        );
        
        // 更新得分向量
        for k in 0..p {
            score[k] += data.covariates[[idx, k]] - s1[k] / s0;
        }
        
        // 更新信息矩阵
        for k1 in 0..p {
            for k2 in 0..p {
                let term = s2[[k1, k2]] / s0 - (s1[k1] / s0) * (s1[k2] / s0);
                information[[k1, k2]] += term;
            }
        }
    }
    
    // 计算 Score 统计量 = U' × I⁻¹ × U
    let info_na = nalgebra::DMatrix::from_iterator(
        p, p,
        information.iter().cloned(),
    );
    
    let info_inv = match info_na.try_inverse() {
        Some(inv) => inv,
        None => return Err("无法计算信息矩阵的逆".to_string()),
    };
    
    let score_na = nalgebra::DVector::from_iterator(
        p,
        score.iter().cloned(),
    );
    
    let score_stat = score_na.dot(&(info_inv * &score_na));
    let p_value = chi_square_p_value(score_stat, p);
    
    Ok((score_stat, p_value))
}

/// 计算 Concordance Index (C-index)
/// 衡量模型的预测能力
fn compute_concordance_index(
    data: &CoxData,
    risk_scores: &Array1<f64>,
) -> f64 {
    let n = data.n_samples();
    let mut concordant = 0.0;
    let mut discordant = 0.0;
    let mut tied = 0.0;
    
    // 遍历所有可比较的观测对
    for i in 0..n {
        // 只考虑发生事件的个体
        if data.event[i] == 0 {
            continue;
        }
        
        for j in 0..n {
            if i == j {
                continue;
            }
            
            // 只有当 j 的时间 >= i 的时间时，这对才是可比较的
            if data.time[j] < data.time[i] {
                continue;
            }
            
            // 比较风险分数
            // 如果 i 的风险分数更高（因为 i 先发生事件），则一致
            if risk_scores[i] > risk_scores[j] {
                concordant += 1.0;
            } else if risk_scores[i] < risk_scores[j] {
                discordant += 1.0;
            } else {
                tied += 0.5;  // 并列的情况算 0.5
            }
        }
    }
    
    let total = concordant + discordant + tied;
    if total == 0.0 {
        return 0.5;  // 没有可比较的对，返回 0.5
    }
    
    (concordant + tied) / total
}

fn compute_start_stop_concordance_index(
    data: &StartStopCoxData,
    risk_scores: &Array1<f64>,
) -> f64 {
    let n = data.n_intervals();
    let mut concordant = 0.0;
    let mut discordant = 0.0;
    let mut tied = 0.0;

    for i in 0..n {
        if data.event[i] == 0 {
            continue;
        }

        let event_time = data.stop[i];
        for j in 0..n {
            if i == j {
                continue;
            }
            if !(data.start[j] < event_time && data.stop[j] >= event_time) {
                continue;
            }
            if data.id[i] == data.id[j] {
                continue;
            }

            if risk_scores[i] > risk_scores[j] {
                concordant += 1.0;
            } else if risk_scores[i] < risk_scores[j] {
                discordant += 1.0;
            } else {
                tied += 0.5;
            }
        }
    }

    let total = concordant + discordant + tied;
    if total == 0.0 {
        return 0.5;
    }

    (concordant + tied) / total
}

/// 计算风险集的统计量 S0, S1, S2
/// S0 = Σ exp(β'X_j)
/// S1 = Σ X_j * exp(β'X_j)
/// S2 = Σ X_j * X_j' * exp(β'X_j)
fn compute_risk_set_statistics(
    risk_scores: &Array1<f64>,
    covariates: &Array2<f64>,
    risk_set: &[usize],
) -> (f64, Array1<f64>, Array2<f64>) {
    let p = covariates.ncols();

    let mut s0 = 0.0;
    let mut s1 = Array1::<f64>::zeros(p);
    let mut s2 = Array2::<f64>::zeros((p, p));

    for &j in risk_set {
        let risk = risk_scores[j];
        s0 += risk;

        for k in 0..p {
            s1[k] += covariates[[j, k]] * risk;
        }

        for k1 in 0..p {
            for k2 in 0..p {
                s2[[k1, k2]] += covariates[[j, k1]] * covariates[[j, k2]] * risk;
            }
        }
    }
    (s0, s1, s2)
}

/// 计算事件个体的统计量 D0, D1
/// D0 = Σ exp(β'X_i) (i 为事件个体)
/// D1 = Σ X_i * exp(β'X_i) (i 为事件个体)
fn compute_event_statistics(
    risk_scores: &Array1<f64>,
    covariates: &Array2<f64>,
    event_indices: &[usize],
) -> (f64, Array1<f64>) {
    let p = covariates.ncols();

    let mut d0 = 0.0;
    let mut d1 = Array1::<f64>::zeros(p);

    for &i in event_indices {
        let risk = risk_scores[i];
        d0 += risk;

        for k in 0..p {
            d1[k] += covariates[[i, k]] * risk;
        }
    }
    (d0, d1)
}

/// Breslow 方法：处理并列时间
/// 假设所有在同一时间发生的事件是"同时"发生的
/// 对每个事件使用相同的风险集分母
fn compute_breslow_contribution(
    event_group: &EventGroup,
    risk_scores: &Array1<f64>,
    covariates: &Array2<f64>,
    sorted: &SortedIndices,
    n: usize,
) -> (Array1<f64>, Array2<f64>, f64) {
    let p = covariates.ncols();
    let d = event_group.event_indices.len(); // 同时发生的事件数
    
    // 构建风险集
    let mut risk_set = Vec::new();
    for j in event_group.risk_set_start..n {
        risk_set.push(sorted.indices[j]);
    }
    
    // 计算风险集统计量
    let (s0, s1, s2) = compute_risk_set_statistics(risk_scores, covariates, &risk_set);
    
    // 初始化梯度和 Hessian 的贡献
    let mut gradient_contrib = Array1::<f64>::zeros(p);
    let mut hessian_contrib = Array2::<f64>::zeros((p, p));
    let mut log_lik_contrib = 0.0;
    
    // Breslow 方法：对每个事件使用相同的分母
    for &event_idx in &event_group.event_indices {
        // 梯度贡献：X_i - S1/S0
        for k in 0..p {
            gradient_contrib[k] += covariates[[event_idx, k]] - s1[k] / s0;
        }
        
        // 对数似然贡献：ln(risk_score) - ln(S0) = β'X - ln(S0)
        log_lik_contrib += risk_scores[event_idx].ln() - s0.ln();
    }
    
    // Hessian 贡献：-d * (S2/S0 - (S1/S0)⊗(S1/S0))
    for k1 in 0..p {
        for k2 in 0..p {
            let term = s2[[k1, k2]] / s0 - (s1[k1] / s0) * (s1[k2] / s0);
            hessian_contrib[[k1, k2]] -= (d as f64) * term;
        }
    }
    
    (gradient_contrib, hessian_contrib, log_lik_contrib)
}

/// Efron 方法：处理并列时间
/// 对风险集进行逐步调整，更准确地处理并列事件
fn compute_efron_contribution(
    event_group: &EventGroup,
    risk_scores: &Array1<f64>,
    covariates: &Array2<f64>,
    sorted: &SortedIndices,
    n: usize,
) -> (Array1<f64>, Array2<f64>, f64) {
    let p = covariates.ncols();
    let d = event_group.event_indices.len() as f64; // 同时发生的事件数
    
    // 构建风险集
    let mut risk_set = Vec::new();
    for j in event_group.risk_set_start..n {
        risk_set.push(sorted.indices[j]);
    }
    
    // 计算风险集统计量 S
    let (s0, s1, s2) = compute_risk_set_statistics(risk_scores, covariates, &risk_set);
    
    // 计算事件个体统计量 D
    let (d0, d1) = compute_event_statistics(risk_scores, covariates, &event_group.event_indices);
    
    // 初始化
    let mut gradient_contrib = Array1::<f64>::zeros(p);
    let mut hessian_contrib = Array2::<f64>::zeros((p, p));
    let mut log_lik_contrib = 0.0;
    
    // Efron 方法：对每个事件 k，使用调整后的风险集
    // 分母 = S0 - (k-1)/d * D0
    for k in 0..(d as usize) {
        let k_f64 = k as f64;
        
        // 调整后的风险集统计量
        let s0_adj = s0 - (k_f64 / d) * d0;
        
        let mut s1_adj = s1.clone();
        for j in 0..p {
            s1_adj[j] -= (k_f64 / d) * d1[j];
        }
        
        let event_idx = event_group.event_indices[k];
        
        // 梯度贡献
        for j in 0..p {
            gradient_contrib[j] += covariates[[event_idx, j]] - s1_adj[j] / s0_adj;
        }
        
        // 对数似然贡献：ln(risk_score) - ln(S0_adj) = β'X - ln(S0_adj)
        log_lik_contrib += risk_scores[event_idx].ln() - s0_adj.ln();
        
        // Hessian 贡献（简化计算，使用平均调整）
        // 这里使用中点近似：k = (d-1)/2
        if k == (d as usize) / 2 {
            let mid_k = (d - 1.0) / 2.0;
            let s0_mid = s0 - (mid_k / d) * d0;
            
            let mut s1_mid = s1.clone();
            let mut s2_mid = s2.clone();
            
            for j in 0..p {
                s1_mid[j] -= (mid_k / d) * d1[j];
            }
            
            // S2 的调整（近似）
            for j1 in 0..p {
                for j2 in 0..p {
                    let d2_term = d1[j1] * d1[j2] / d0;
                    s2_mid[[j1, j2]] -= (mid_k / d) * d2_term;
                }
            }
            
            for k1 in 0..p {
                for k2 in 0..p {
                    let term = s2_mid[[k1, k2]] / s0_mid - (s1_mid[k1] / s0_mid) * (s1_mid[k2] / s0_mid);
                    hessian_contrib[[k1, k2]] -= d * term;
                }
            }
        }
    }
    
    (gradient_contrib, hessian_contrib, log_lik_contrib)
}

/// 计算统计推断：标准误、z值、p值、风险比和置信区间
fn compute_inference(
    beta: &Array1<f64>,
    hessian: &Array2<f64>,
) -> Result<(Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>), String> {
    let p = beta.len();

    let hessian_na = nalgebra::DMatrix::from_iterator(
        p, p,
        hessian.iter().cloned(),
    );

    let cov_matrix = match hessian_na.try_inverse() {
        Some(inv) => -inv,
        None => return Err("无法计算协方差矩阵".to_string()),
    };

    let mut std_errors = Vec::with_capacity(p);
    let mut z_values = Vec::with_capacity(p);
    let mut p_values = Vec::with_capacity(p);
    let mut hazard_ratios = Vec::with_capacity(p);
    let mut hr_ci_lower = Vec::with_capacity(p);
    let mut hr_ci_upper = Vec::with_capacity(p);

    for i in 0..p {
        let se = cov_matrix[(i, i)].sqrt();
        std_errors.push(se);

        let z = beta[i] / se;
        z_values.push(z);

        let p_val = 2.0 * (1.0 - normal_cdf(z.abs()));
        p_values.push(p_val);

        let hr = beta[i].exp();
        hazard_ratios.push(hr);

        // 95%置信区间
        let z_critical = 1.96; // 95% CI
        let log_hr_lower = beta[i] - z_critical * se;
        let log_hr_upper = beta[i] + z_critical * se;
        hr_ci_lower.push(log_hr_lower.exp());
        hr_ci_upper.push(log_hr_upper.exp());
    }
    Ok((std_errors, z_values, p_values, hazard_ratios, hr_ci_lower, hr_ci_upper))
}

/// 标准正态分布的累积分布函数
fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

/// 误差函数的近似实现
fn erf(x: f64) -> f64 {
    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let p = 0.3275911;
    
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    
    let t = 1.0 / (1.0 + p * x);
    let y = 1.0 - (((((a5 * t + a4) * t) + a3) * t + a2) * t + a1) * t * (-x * x).exp();
    
    sign * y
}

fn group_start_stop_events(data: &StartStopCoxData) -> Vec<StartStopEventGroup> {
    let mut event_rows: Vec<(f64, usize)> = (0..data.n_intervals())
        .filter(|&i| data.event[i] == 1)
        .map(|i| (data.stop[i], i))
        .collect();
    event_rows.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut groups = Vec::new();
    let mut i = 0usize;
    while i < event_rows.len() {
        let current_time = event_rows[i].0;
        let mut event_indices = vec![event_rows[i].1];
        i += 1;

        while i < event_rows.len() && (event_rows[i].0 - current_time).abs() < 1e-10 {
            event_indices.push(event_rows[i].1);
            i += 1;
        }

        groups.push(StartStopEventGroup {
            time: current_time,
            event_indices,
        });
    }

    groups
}

fn start_stop_risk_set(data: &StartStopCoxData, time: f64) -> Vec<usize> {
    (0..data.n_intervals())
        .filter(|&i| data.start[i] < time && data.stop[i] >= time)
        .collect()
}

fn compute_start_stop_breslow_contribution(
    data: &StartStopCoxData,
    event_group: &StartStopEventGroup,
    risk_scores: &Array1<f64>,
) -> Result<(Array1<f64>, Array2<f64>, f64), String> {
    let p = data.n_covariates();
    let d = event_group.event_indices.len();
    let risk_set = start_stop_risk_set(data, event_group.time);
    if risk_set.is_empty() {
        return Err(format!("empty risk set at event time {}", event_group.time));
    }

    let (s0, s1, s2) = compute_risk_set_statistics(risk_scores, &data.covariates, &risk_set);
    if s0 <= 0.0 {
        return Err(format!("non-positive risk set sum at event time {}", event_group.time));
    }

    let mut gradient_contrib = Array1::<f64>::zeros(p);
    let mut hessian_contrib = Array2::<f64>::zeros((p, p));
    let mut log_lik_contrib = 0.0;

    for &event_idx in &event_group.event_indices {
        for k in 0..p {
            gradient_contrib[k] += data.covariates[[event_idx, k]] - s1[k] / s0;
        }
        log_lik_contrib += risk_scores[event_idx].ln() - s0.ln();
    }

    for k1 in 0..p {
        for k2 in 0..p {
            let term = s2[[k1, k2]] / s0 - (s1[k1] / s0) * (s1[k2] / s0);
            hessian_contrib[[k1, k2]] -= (d as f64) * term;
        }
    }

    Ok((gradient_contrib, hessian_contrib, log_lik_contrib))
}

fn compute_start_stop_efron_contribution(
    data: &StartStopCoxData,
    event_group: &StartStopEventGroup,
    risk_scores: &Array1<f64>,
) -> Result<(Array1<f64>, Array2<f64>, f64), String> {
    let p = data.n_covariates();
    let d = event_group.event_indices.len() as f64;
    let risk_set = start_stop_risk_set(data, event_group.time);
    if risk_set.is_empty() {
        return Err(format!("empty risk set at event time {}", event_group.time));
    }

    let (s0, s1, s2) = compute_risk_set_statistics(risk_scores, &data.covariates, &risk_set);
    let (d0, d1) = compute_event_statistics(risk_scores, &data.covariates, &event_group.event_indices);
    if s0 <= 0.0 {
        return Err(format!("non-positive risk set sum at event time {}", event_group.time));
    }
    if d0 <= 0.0 {
        return Err(format!("non-positive event risk sum at event time {}", event_group.time));
    }

    let mut gradient_contrib = Array1::<f64>::zeros(p);
    let mut hessian_contrib = Array2::<f64>::zeros((p, p));
    let mut log_lik_contrib = 0.0;

    for k in 0..(d as usize) {
        let k_f64 = k as f64;
        let s0_adj = s0 - (k_f64 / d) * d0;
        if s0_adj <= 0.0 {
            return Err(format!("non-positive adjusted risk set sum at event time {}", event_group.time));
        }

        let mut s1_adj = s1.clone();
        for j in 0..p {
            s1_adj[j] -= (k_f64 / d) * d1[j];
        }

        let event_idx = event_group.event_indices[k];
        for j in 0..p {
            gradient_contrib[j] += data.covariates[[event_idx, j]] - s1_adj[j] / s0_adj;
        }
        log_lik_contrib += risk_scores[event_idx].ln() - s0_adj.ln();

        if k == (d as usize) / 2 {
            let mid_k = (d - 1.0) / 2.0;
            let s0_mid = s0 - (mid_k / d) * d0;
            if s0_mid <= 0.0 {
                return Err(format!("non-positive midpoint risk set sum at event time {}", event_group.time));
            }

            let mut s1_mid = s1.clone();
            let mut s2_mid = s2.clone();
            for j in 0..p {
                s1_mid[j] -= (mid_k / d) * d1[j];
            }
            for j1 in 0..p {
                for j2 in 0..p {
                    let d2_term = d1[j1] * d1[j2] / d0;
                    s2_mid[[j1, j2]] -= (mid_k / d) * d2_term;
                }
            }

            for k1 in 0..p {
                for k2 in 0..p {
                    let term = s2_mid[[k1, k2]] / s0_mid
                        - (s1_mid[k1] / s0_mid) * (s1_mid[k2] / s0_mid);
                    hessian_contrib[[k1, k2]] -= d * term;
                }
            }
        }
    }

    Ok((gradient_contrib, hessian_contrib, log_lik_contrib))
}

fn compute_start_stop_null_log_likelihood(data: &StartStopCoxData) -> Result<f64, String> {
    let event_groups = group_start_stop_events(data);
    let mut log_lik = 0.0;

    for event_group in &event_groups {
        let risk_set = start_stop_risk_set(data, event_group.time);
        let risk_set_size = risk_set.len();
        if risk_set_size == 0 {
            return Err(format!("empty risk set at event time {}", event_group.time));
        }
        for _ in &event_group.event_indices {
            log_lik += -(risk_set_size as f64).ln();
        }
    }

    Ok(log_lik)
}

fn compute_start_stop_score_test(data: &StartStopCoxData) -> Result<(f64, f64), String> {
    let n = data.n_intervals();
    let p = data.n_covariates();
    let risk_scores = Array1::<f64>::ones(n);
    let event_groups = group_start_stop_events(data);

    let mut score = Array1::<f64>::zeros(p);
    let mut information = Array2::<f64>::zeros((p, p));

    for event_group in &event_groups {
        let risk_set = start_stop_risk_set(data, event_group.time);
        if risk_set.is_empty() {
            return Err(format!("empty risk set at event time {}", event_group.time));
        }
        let (s0, s1, s2) = compute_risk_set_statistics(&risk_scores, &data.covariates, &risk_set);
        if s0 <= 0.0 {
            return Err(format!("non-positive risk set sum at event time {}", event_group.time));
        }

        for &event_idx in &event_group.event_indices {
            for k in 0..p {
                score[k] += data.covariates[[event_idx, k]] - s1[k] / s0;
            }
        }

        let d = event_group.event_indices.len() as f64;
        for k1 in 0..p {
            for k2 in 0..p {
                let term = s2[[k1, k2]] / s0 - (s1[k1] / s0) * (s1[k2] / s0);
                information[[k1, k2]] += d * term;
            }
        }
    }

    let info_na = nalgebra::DMatrix::from_iterator(p, p, information.iter().cloned());
    let info_inv = match info_na.try_inverse() {
        Some(inv) => inv,
        None => return Err("score test information matrix is singular".to_string()),
    };

    let score_na = nalgebra::DVector::from_iterator(p, score.iter().cloned());
    let score_stat = score_na.dot(&(info_inv * &score_na));
    let p_value = chi_square_p_value(score_stat, p);

    Ok((score_stat, p_value))
}

/// Cox 比例风险回归的主函数
/// 
/// 使用 Newton-Raphson 方法最大化偏似然函数
/// 支持 Breslow 和 Efron 两种并列时间处理方法
pub fn fit_cox_regression(
    data: &CoxData,
    ties_method: TiesMethod,  // 现在真正使用这个参数
    max_iter: usize,
    tol: f64,
) -> Result<CoxResult, String> {
    let n = data.n_samples();
    let p = data.n_covariates();
    
    // 验证数据
    if n < 2 {
        return Err("Sample size must > 2.".to_string());
    }

    if p == 0 {
        return Err("必须至少有一个协变量".to_string());
    }

    let n_events = data.n_events();
    if n_events == 0 {
        return Err("必须至少有一个事件发生".to_string());
    }

    // 对数据按时间排序
    let sorted = SortedIndices::from_time(&data.time);
    
    // 将事件按时间分组（识别 ties）
    let event_groups = group_events(data, &sorted);

    // 初始化回归系数为0
    let mut beta = Array1::<f64>::zeros(p);

    // 开始迭代
    let mut converged = false;
    let mut iteration = 0;

    // Newton-Raphson 迭代
    while !converged && iteration < max_iter {
        iteration += 1;
        
        // 计算当前 beta 下的风险分数 exp(β'X)
        let mut risk_scores = Array1::<f64>::zeros(n);
        for i in 0..n {
            let mut linear_pred = 0.0;
            for j in 0..p {
                linear_pred += beta[j] * data.covariates[[i, j]];
            }
            risk_scores[i] = linear_pred.exp();
        }

        // 初始化梯度和 Hessian
        let mut gradient = Array1::<f64>::zeros(p);
        let mut hessian = Array2::<f64>::zeros((p, p));

        // 根据选择的方法处理每个事件组
        for event_group in &event_groups {
            let (grad_contrib, hess_contrib, _) = match ties_method {
                TiesMethod::Breslow => compute_breslow_contribution(
                    event_group,
                    &risk_scores,
                    &data.covariates,
                    &sorted,
                    n,
                ),
                TiesMethod::Efron => compute_efron_contribution(
                    event_group,
                    &risk_scores,
                    &data.covariates,
                    &sorted,
                    n,
                ),
            };
            
            // 累加贡献
            gradient = gradient + grad_contrib;
            hessian = hessian + hess_contrib;
        }
        
        // 求解 Hessian × delta = gradient
        let hessian_na = nalgebra::DMatrix::from_iterator(
            p, p,
            hessian.iter().cloned(),
        );
        let gradient_na = nalgebra::DVector::from_iterator(
            p,
            gradient.iter().cloned(),
        );

        let decomp = hessian_na.lu();
        let delta_na = match decomp.solve(&gradient_na) {
            Some(d) => d,
            None => {
                return Err("Hessian矩阵奇异，无法求解".to_string());
            }
        };
        
        // 更新 beta
        let mut beta_new = beta.clone();
        for i in 0..p {
            beta_new[i] -= delta_na[i];
        }
        
        // 检查收敛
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
        }
    }
    
    // 检查是否收敛
    if !converged {
        return Err("达到最大迭代次数，未收敛".to_string());
    }
    
    // 重新计算最终的风险分数和 Hessian（用于标准误计算）
    let mut risk_scores = Array1::<f64>::zeros(n);
    for i in 0..n {
        let mut linear_pred = 0.0;
        for j in 0..p {
            linear_pred += beta[j] * data.covariates[[i, j]];
        }
        risk_scores[i] = linear_pred.exp();
    }
    
    let mut final_hessian = Array2::<f64>::zeros((p, p));
    let mut log_likelihood = 0.0;
    
    for event_group in &event_groups {
        let (_, hess_contrib, ll_contrib) = match ties_method {
            TiesMethod::Breslow => compute_breslow_contribution(
                event_group,
                &risk_scores,
                &data.covariates,
                &sorted,
                n,
            ),
            TiesMethod::Efron => compute_efron_contribution(
                event_group,
                &risk_scores,
                &data.covariates,
                &sorted,
                n,
            ),
        };
        
        final_hessian = final_hessian + hess_contrib;
        log_likelihood += ll_contrib;
    }
    
    // 计算统计推断
    let (std_errors, z_values, p_values, hazard_ratios, hr_ci_lower, hr_ci_upper) = 
        compute_inference(&beta, &final_hessian)?;
    
    // 1. 计算零模型对数似然
    let log_likelihood_null = compute_null_log_likelihood(data, &sorted);
    
    // 2. 计算 Likelihood Ratio Test
    let lr_test = -2.0 * (log_likelihood_null - log_likelihood);
    let lr_test_p_value = chi_square_p_value(lr_test, p);
    
    // 3. 计算 Wald Test
    // Wald = β' × Var(β)⁻¹ × β
    let beta_na = nalgebra::DVector::from_iterator(
        p,
        beta.iter().cloned(),
    );
    
    // 重新构建 hessian_na（因为之前的在不同作用域）
    let final_hessian_na = nalgebra::DMatrix::from_iterator(
        p, p,
        final_hessian.iter().cloned(),
    );
    
    let cov_matrix_na = match final_hessian_na.try_inverse() {
        Some(inv) => -inv,
        None => return Err("无法计算协方差矩阵用于 Wald 检验".to_string()),
    };
    
    let wald_test = beta_na.dot(&(cov_matrix_na.try_inverse().unwrap() * &beta_na));
    let wald_test_p_value = chi_square_p_value(wald_test, p);
    
    // 4. 计算 Score Test
    let (score_test, score_test_p_value) = compute_score_test(data, &sorted)?;
    
    // 5. 计算 AIC 和 BIC
    let aic = -2.0 * log_likelihood + 2.0 * (p as f64);
    let bic = -2.0 * log_likelihood + (p as f64) * (n as f64).ln();
    
    // 6. 计算 Concordance Index
    let concordance_index = compute_concordance_index(data, &risk_scores);

    // 构建结果
    Ok(CoxResult {
        coefficients: beta.to_vec(),
        std_errors,
        z_values,
        p_values,
        hazard_ratios,
        hr_ci_lower,
        hr_ci_upper,
        log_likelihood,
        iterations: iteration,
        converged: true,
        variable_names: None,
        likelihood_ratio_test: lr_test,
        lr_test_p_value,
        wald_test,
        wald_test_p_value,
        score_test,
        score_test_p_value,
        aic,
        bic,
        concordance_index,
        r_squared_nagelkerke: 0.0,  // 不使用
        r_squared_cox_snell: 0.0,   // 不使用
        log_likelihood_null,
    })
}

pub fn fit_start_stop_cox_regression(
    data: &StartStopCoxData,
    ties_method: TiesMethod,
    max_iter: usize,
    tol: f64,
) -> Result<CoxResult, String> {
    let n = data.n_intervals();
    let p = data.n_covariates();

    if n < 2 {
        return Err("Sample size must > 2.".to_string());
    }
    if p == 0 {
        return Err("At least one covariate is required.".to_string());
    }
    if data.n_events() == 0 {
        return Err("At least one event is required.".to_string());
    }

    let event_groups = group_start_stop_events(data);
    if event_groups.is_empty() {
        return Err("At least one event group is required.".to_string());
    }

    let mut beta = Array1::<f64>::zeros(p);
    let mut converged = false;
    let mut iteration = 0usize;

    while !converged && iteration < max_iter {
        iteration += 1;

        let mut risk_scores = Array1::<f64>::zeros(n);
        for i in 0..n {
            let mut linear_pred = 0.0;
            for j in 0..p {
                linear_pred += beta[j] * data.covariates[[i, j]];
            }
            risk_scores[i] = linear_pred.exp();
        }

        let mut gradient = Array1::<f64>::zeros(p);
        let mut hessian = Array2::<f64>::zeros((p, p));

        for event_group in &event_groups {
            let (grad_contrib, hess_contrib, _) = match ties_method {
                TiesMethod::Breslow => {
                    compute_start_stop_breslow_contribution(data, event_group, &risk_scores)?
                }
                TiesMethod::Efron => {
                    compute_start_stop_efron_contribution(data, event_group, &risk_scores)?
                }
            };
            gradient = gradient + grad_contrib;
            hessian = hessian + hess_contrib;
        }

        let hessian_na = nalgebra::DMatrix::from_iterator(p, p, hessian.iter().cloned());
        let gradient_na = nalgebra::DVector::from_iterator(p, gradient.iter().cloned());
        let decomp = hessian_na.lu();
        let delta_na = match decomp.solve(&gradient_na) {
            Some(d) => d,
            None => return Err("Start-stop Cox Hessian is singular.".to_string()),
        };

        let mut beta_new = beta.clone();
        for i in 0..p {
            beta_new[i] -= delta_na[i];
        }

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
        }
    }

    if !converged {
        return Err("Start-stop Cox regression did not converge.".to_string());
    }

    let mut risk_scores = Array1::<f64>::zeros(n);
    for i in 0..n {
        let mut linear_pred = 0.0;
        for j in 0..p {
            linear_pred += beta[j] * data.covariates[[i, j]];
        }
        risk_scores[i] = linear_pred.exp();
    }

    let mut final_hessian = Array2::<f64>::zeros((p, p));
    let mut log_likelihood = 0.0;
    for event_group in &event_groups {
        let (_, hess_contrib, ll_contrib) = match ties_method {
            TiesMethod::Breslow => {
                compute_start_stop_breslow_contribution(data, event_group, &risk_scores)?
            }
            TiesMethod::Efron => {
                compute_start_stop_efron_contribution(data, event_group, &risk_scores)?
            }
        };
        final_hessian = final_hessian + hess_contrib;
        log_likelihood += ll_contrib;
    }

    let (std_errors, z_values, p_values, hazard_ratios, hr_ci_lower, hr_ci_upper) =
        compute_inference(&beta, &final_hessian)?;

    let log_likelihood_null = compute_start_stop_null_log_likelihood(data)?;
    let lr_test = -2.0 * (log_likelihood_null - log_likelihood);
    let lr_test_p_value = chi_square_p_value(lr_test, p);

    let beta_na = nalgebra::DVector::from_iterator(p, beta.iter().cloned());
    let final_hessian_na = nalgebra::DMatrix::from_iterator(p, p, final_hessian.iter().cloned());
    let cov_matrix_na = match final_hessian_na.try_inverse() {
        Some(inv) => -inv,
        None => return Err("Unable to invert start-stop Cox covariance matrix.".to_string()),
    };
    let wald_test = beta_na.dot(&(cov_matrix_na.try_inverse().unwrap() * &beta_na));
    let wald_test_p_value = chi_square_p_value(wald_test, p);

    let (score_test, score_test_p_value) = compute_start_stop_score_test(data)?;
    let aic = -2.0 * log_likelihood + 2.0 * (p as f64);
    let bic = -2.0 * log_likelihood + (p as f64) * (n as f64).ln();
    let concordance_index = compute_start_stop_concordance_index(data, &risk_scores);

    Ok(CoxResult {
        coefficients: beta.to_vec(),
        std_errors,
        z_values,
        p_values,
        hazard_ratios,
        hr_ci_lower,
        hr_ci_upper,
        log_likelihood,
        iterations: iteration,
        converged: true,
        variable_names: None,
        likelihood_ratio_test: lr_test,
        lr_test_p_value,
        wald_test,
        wald_test_p_value,
        score_test,
        score_test_p_value,
        aic,
        bic,
        concordance_index,
        r_squared_nagelkerke: 0.0,
        r_squared_cox_snell: 0.0,
        log_likelihood_null,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ndarray::{array, Array2};

    #[test]
    fn start_stop_cox_runs_on_simple_data() {
        let data = StartStopCoxData::new(
            array![1usize, 1, 2, 2],
            array![0.0, 1.0, 0.0, 2.0],
            array![1.0, 3.0, 2.0, 4.0],
            array![0usize, 1, 0, 1],
            Array2::from_shape_vec((4, 1), vec![0.0, 1.0, 0.0, 0.0]).unwrap(),
            None,
        )
        .unwrap();

        let result = fit_start_stop_cox_regression(&data, TiesMethod::Efron, 100, 1e-6).unwrap();

        assert!(result.converged);
        assert_eq!(result.coefficients.len(), 1);
        assert!(result.log_likelihood.is_finite());
    }
}
