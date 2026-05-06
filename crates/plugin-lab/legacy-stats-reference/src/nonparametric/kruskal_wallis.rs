use super::types::KruskalWallisResult;
use statrs::distribution::{ChiSquared, ContinuousCDF};
use std::collections::BTreeMap;

fn preprocess_pairs_finite(values: &[f64], groups: &[u32]) -> Vec<(f64, u32)> {
    let n = values.len().min(groups.len());
    let mut out: Vec<(f64, u32)> = Vec::new();
    for i in 0..n {
        let v = values[i];
        if v.is_finite() {
            out.push((v, groups[i]));
        }
    }
    out
}

pub fn kruskal_wallis_impl(values: Vec<f64>, groups: Vec<u32>) -> Result<KruskalWallisResult, String> {
    if values.len() != groups.len() {
        return Err("kruskal_wallis: values and groups must have the same length".to_string());
    }

    let pairs = preprocess_pairs_finite(&values, &groups);
    if pairs.len() < 2 {
        return Err("kruskal_wallis: need at least 2 finite observations".to_string());
    }

    let mut group_map: BTreeMap<u32, usize> = BTreeMap::new();
    for (_v, g) in pairs.iter() {
        if !group_map.contains_key(g) {
            let next = group_map.len();
            group_map.insert(*g, next);
        }
    }

    let k = group_map.len();
    if k < 2 {
        return Err("kruskal_wallis: need at least 2 groups".to_string());
    }

    let mut combined: Vec<(f64, usize)> = pairs
        .into_iter()
        .map(|(v, g)| {
            let idx = *group_map.get(&g).expect("group index missing");
            (v, idx)
        })
        .collect();

    combined.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    let n_total = combined.len();
    let nf = n_total as f64;

    let mut group_ns = vec![0usize; k];
    for (_v, gi) in combined.iter() {
        group_ns[*gi] += 1;
    }
    if group_ns.iter().any(|&n| n < 1) {
        return Err("kruskal_wallis: each group needs at least 1 finite observation".to_string());
    }

    let mut rank_sums = vec![0.0f64; k];
    let mut tie_sum = 0.0f64;

    let mut i = 0usize;
    while i < n_total {
        let mut j = i + 1;
        while j < n_total && combined[j].0 == combined[i].0 {
            j += 1;
        }

        let rank_start = (i + 1) as f64;
        let rank_end = j as f64;
        let avg_rank = (rank_start + rank_end) / 2.0;

        for idx in i..j {
            let gi = combined[idx].1;
            rank_sums[gi] += avg_rank;
        }

        let t = (j - i) as f64;
        if t > 1.0 {
            tie_sum += t * t * t - t;
        }

        i = j;
    }

    let mut sum_term = 0.0f64;
    for gi in 0..k {
        let ni = group_ns[gi] as f64;
        sum_term += (rank_sums[gi] * rank_sums[gi]) / ni;
    }

    let mut h = (12.0 / (nf * (nf + 1.0))) * sum_term - 3.0 * (nf + 1.0);
    if !h.is_finite() {
        return Err("kruskal_wallis: H statistic invalid (check data)".to_string());
    }

    let tie_corrected = tie_sum > 0.0;
    let correction_factor = if tie_corrected {
        let denom = nf * nf * nf - nf; // N^3 - N
        if denom <= 0.0 {
            return Err("kruskal_wallis: tie correction denominator invalid".to_string());
        }
        1.0 - tie_sum / denom
    } else {
        1.0
    };

    if correction_factor <= 0.0 || !correction_factor.is_finite() {
        return Err("kruskal_wallis: tie correction factor invalid (check data)".to_string());
    }

    // clamp 数值误差
    h = h.max(0.0);
    let mut h_corrected = if tie_corrected { h / correction_factor } else { h };
    h_corrected = h_corrected.max(0.0);

    let df = k - 1;
    let chi2 = ChiSquared::new(df as f64)
        .map_err(|e| format!("kruskal_wallis: chi-square init error: {e}"))?;
    let mut p_value = 1.0 - chi2.cdf(h_corrected);
    if !p_value.is_finite() {
        return Err("kruskal_wallis: p-value invalid (check data)".to_string());
    }
    if p_value < 0.0 {
        p_value = 0.0;
    }
    if p_value > 1.0 {
        p_value = 1.0;
    }

    Ok(KruskalWallisResult {
        k,
        n_total,
        group_ns,
        h,
        h_corrected,
        df,
        p_value,
        tie_corrected,
        correction_factor,
    })
}