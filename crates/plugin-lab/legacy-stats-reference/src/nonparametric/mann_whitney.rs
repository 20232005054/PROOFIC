use super::types::{Alternative, MannWhitneyUResult};
use statrs::distribution::{ContinuousCDF, Normal};

fn preprocess_finite(x: &[f64]) -> Vec<f64> {
    x.iter().copied().filter(|v| v.is_finite()).collect()
}

// 计算平均秩（ties 用平均秩），并返回：每个观测的秩、tie 修正用的 sum(t^3 - t)
fn rank_with_ties(values: &[(f64, usize)]) -> (Vec<f64>, f64) {
    // values: (value, group) 先按 value 排序
    let n = values.len();
    let mut ranks = vec![0.0; n];

    let mut i = 0usize;
    let mut tie_sum = 0.0f64;

    while i < n {
        let mut j = i + 1;
        while j < n && values[j].0 == values[i].0 {
            j += 1;
        }

        // i..j 是同值区间，秩是 i+1..j
        let rank_start = (i + 1) as f64;
        let rank_end = j as f64;
        let avg_rank = (rank_start + rank_end) / 2.0;

        for k in i..j {
            ranks[k] = avg_rank;
        }

        let t = (j - i) as f64;
        if t > 1.0 {
            tie_sum += t * t * t - t;
        }

        i = j;
    }

    (ranks, tie_sum)
}

pub fn mann_whitney_u_impl(
    x: Vec<f64>,
    y: Vec<f64>,
    alternative: Alternative,
    continuity: bool,
) -> Result<MannWhitneyUResult, String> {
    let x1 = preprocess_finite(&x);
    let x2 = preprocess_finite(&y);

    if x1.len() < 1 || x2.len() < 1 {
        return Err("mann_whitney_u: each group needs at least 1 finite value".to_string());
    }

    let n1 = x1.len();
    let n2 = x2.len();
    let n = n1 + n2;

    // 合并并标记组别：0 => x, 1 => y
    let mut combined: Vec<(f64, usize)> = Vec::with_capacity(n);
    combined.extend(x1.iter().map(|&v| (v, 0)));
    combined.extend(x2.iter().map(|&v| (v, 1)));

    combined.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    // 计算秩 + tie 信息
    let (ranks, tie_sum) = rank_with_ties(&combined);

    // 计算 x 组秩和
    let mut rank_sum_x = 0.0f64;
    for (idx, (_v, g)) in combined.iter().enumerate() {
        if *g == 0 {
            rank_sum_x += ranks[idx];
        }
    }

    let n1f = n1 as f64;
    let n2f = n2 as f64;

    // U1 = R1 - n1(n1+1)/2
    let u1 = rank_sum_x - n1f * (n1f + 1.0) / 2.0;
    let u2 = n1f * n2f - u1;

    // 正态近似参数
    let mean_u = n1f * n2f / 2.0;

    // tie 修正的方差：
    // Var(U) = n1*n2/12 * [ (n+1) - sum(t^3-t)/(n*(n-1)) ]
    let nf = n as f64;
    let tie_correction = if n > 1 {
        tie_sum / (nf * (nf - 1.0))
    } else {
        0.0
    };

    let var_u = (n1f * n2f / 12.0) * ((nf + 1.0) - tie_correction);
    if var_u <= 0.0 || !var_u.is_finite() {
        return Err("mann_whitney_u: variance invalid (check data)".to_string());
    }
    let sd_u = var_u.sqrt();

    // z with continuity correction (可选)
    // 这里的方向：z = (U1 - mean)/sd
    // alternative 的含义：
    // - Less:     x tends to be smaller than y  => U1 tends to be small
    // - Greater:  x tends to be larger than y   => U1 tends to be large
    let mut z = (u1 - mean_u) / sd_u;

    if continuity {
        // 连续性校正：按检验方向对 (u1 - mean) 做 0.5 修正
        // two_sided: 用 sign(u1-mean) 来决定 ±0.5
        let diff = u1 - mean_u;
        let cc = match alternative {
            Alternative::TwoSided => {
                if diff > 0.0 { 0.5 } else if diff < 0.0 { -0.5 } else { 0.0 }
            }
            Alternative::Greater => 0.5,
            Alternative::Less => -0.5,
        };
        z = (diff - cc) / sd_u;
    }

    let normal = Normal::new(0.0, 1.0).map_err(|e| format!("mann_whitney_u: normal init error: {e}"))?;

    let p_value = match alternative {
        Alternative::TwoSided => {
            let p = 2.0 * (1.0 - normal.cdf(z.abs()));
            p.min(1.0)
        }
        Alternative::Greater => 1.0 - normal.cdf(z),
        Alternative::Less => normal.cdf(z),
    };

    // 效应量
    let denom = n1f * n2f;
    let a12 = if denom > 0.0 { u1 / denom } else { f64::NAN };
    let rank_biserial = if denom > 0.0 { 1.0 - 2.0 * u1 / denom } else { f64::NAN };

    Ok(MannWhitneyUResult {
        n1,
        n2,
        u1,
        u2,
        u: u1.min(u2),
        mean_u,
        sd_u,
        z,
        p_value,
        alternative: match alternative {
            Alternative::TwoSided => "two_sided".to_string(),
            Alternative::Less => "less".to_string(),
            Alternative::Greater => "greater".to_string(),
        },
        rank_biserial,
        a12,
        tie_corrected: tie_sum > 0.0,
    })
}