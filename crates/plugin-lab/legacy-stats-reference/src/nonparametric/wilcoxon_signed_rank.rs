use super::types::{Alternative,WilcoxonSignedRankResult};
use statrs::distribution::{ContinuousCDF,Normal};

fn preprocess_pairs_finite(x:&[f64],y:&[f64])->Vec<(f64,f64)>{
    let mut out: Vec<(f64, f64)> = Vec::new();
    let n = x.len().min(y.len());
    for i in 0.. n {
        let a = x[i];
        let b= y[i];
        if a.is_finite() && b.is_finite() {
            out.push((a,b));
        }
    }
    out
}

fn preprocess_finite(x: &[f64])->Vec<f64>{
    x.iter().copied().filter(|v| v.is_finite()).collect()
}

fn rank_abs_with_ties(values: &mut [(f64, bool)]) -> (Vec<f64>, f64, bool) {
    values.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let n = values.len();
    let mut ranks = vec![0.0; n];
    let mut tie_sum = 0.0f64;
    let mut has_ties = false;
    let mut i = 0usize;
    while i < n {
        let mut j = i + 1;
        while j < n && values[j].0 == values[i].0 {
            j += 1;
        }
        let rank_start = (i + 1) as f64;
        let rank_end = j as f64;
        let avg_rank = (rank_start + rank_end) / 2.0;
        for k in i..j {
            ranks[k] = avg_rank;
        }
        let t = (j - i) as f64;
        if t > 1.0 {
            has_ties = true;
            tie_sum += t * t * t - t;
        }
        i = j;
    }
    (ranks, tie_sum, has_ties)
}
fn exact_p_value_no_ties(n: usize, w_plus_obs: usize, alternative: Alternative) -> Result<f64, String> {
    let s = n * (n + 1) / 2;
    let mut dp = vec![0u64; s + 1];
    dp[0] = 1;
    for r in 1..=n {
        for sum in (r..=s).rev() {
            dp[sum] = dp[sum].saturating_add(dp[sum - r]);
        }
    }
    let total: u64 = 1u64 << n;
    let count_le: u64 = dp[..=w_plus_obs].iter().copied().sum();
    let count_ge: u64 = dp[w_plus_obs..].iter().copied().sum();
    let p_le = (count_le as f64) / (total as f64);
    let p_ge = (count_ge as f64) / (total as f64);
    let p = match alternative {
        Alternative::Less => p_le,
        Alternative::Greater => p_ge,
        Alternative::TwoSided => (2.0 * p_le.min(p_ge)).min(1.0),
    };
    Ok(p)
}

pub fn wilcoxon_signed_rank_one_sample_impl(
    x : Vec<f64>,
    mu0:f64,
    alternative:Alternative,
    continuity:bool,
    method:Option<&str>,
    exact_n_max:usize,
)-> Result<WilcoxonSignedRankResult, String> {
    let x1=preprocess_finite(&x);
    if x1.is_empty() {
        return Err("wilcoxon_signed_rank: need at least 1 finite value".to_string());
    }
    let mut diffs: Vec<f64> = x1.into_iter() .map(|v| v-mu0).collect();
    wilcoxon_signed_rank_from_diffs(&mut diffs,alternative,continuity,method,exact_n_max)
}

pub fn wilcoxon_signed_rank_paired_impl(
    x: Vec<f64>,
    y: Vec<f64>,
    alternative: Alternative,
    continuity: bool,
    method: Option<&str>,
    exact_n_max: usize,
) -> Result<WilcoxonSignedRankResult, String> {
    if x.len() != y.len() {
        return Err("wilcoxon_signed_rank_paired: x and y must have the same length".to_string());
    }
    let pairs = preprocess_pairs_finite(&x, &y);
    if pairs.is_empty() {
        return Err("wilcoxon_signed_rank_paired: need at least 1 finite pair".to_string());
    }
    let mut diffs: Vec<f64> = pairs.into_iter().map(|(a, b)| a - b).collect();
    wilcoxon_signed_rank_from_diffs(&mut diffs, alternative, continuity, method, exact_n_max)
}

fn wilcoxon_signed_rank_from_diffs(
    diffs: &mut Vec<f64>,
    alternative: Alternative,
    continuity: bool,
    method: Option<&str>,
    exact_n_max: usize,
) -> Result<WilcoxonSignedRankResult, String> {
    diffs.retain(|d| *d != 0.0);
    if diffs.is_empty() {
        return Err("wilcoxon_signed_rank: all differences are zero (after filtering)".to_string());
    }
    let mut abs_and_sign: Vec<(f64, bool)> = diffs
        .iter()
        .map(|d| (d.abs(), *d > 0.0))
        .collect();
    let n = abs_and_sign.len();
    if n < 1 {
        return Err("wilcoxon_signed_rank: not enough non-zero differences".to_string());
    }
    let (ranks, tie_sum, has_ties) = rank_abs_with_ties(&mut abs_and_sign);
    let mut w_plus = 0.0f64;
    for i in 0..n {
        if abs_and_sign[i].1 {
            w_plus += ranks[i];
        }
    }
    let total_rank_sum = (n as f64) * ((n + 1) as f64) / 2.0;
    let w_minus = total_rank_sum - w_plus;
    let t_stat = w_plus.min(w_minus);
    let method_str = method.unwrap_or("auto").trim().to_lowercase();
    let want_exact = method_str == "exact";
    let want_normal = method_str == "normal";
    let can_exact = !has_ties && n <= exact_n_max;
    let use_exact = if want_exact { true } else if want_normal { false } else { can_exact };
    let (z, p_value, used_method) = if use_exact {
        let w_plus_obs = w_plus.round() as usize;
        let p = exact_p_value_no_ties(n, w_plus_obs, alternative)?;
        (f64::NAN, p, "exact".to_string())
    } else {
        let nf = n as f64;
        let mean_w_plus = nf * (nf + 1.0) / 4.0;
        let var_base = nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0;
        let var_w_plus = if has_ties {
            (nf * (nf + 1.0) * (2.0 * nf + 1.0) - tie_sum) / 24.0
        } else {
            var_base
        };
        if var_w_plus <= 0.0 || !var_w_plus.is_finite() {
            return Err("wilcoxon_signed_rank: variance invalid (check data)".to_string());
        }
        let sd = var_w_plus.sqrt();
        let diff = w_plus - mean_w_plus;
        let cc = if continuity {
            match alternative {
                Alternative::TwoSided => {
                    if diff > 0.0 {
                        0.5
                    } else if diff < 0.0 {
                        -0.5
                    } else {
                        0.0
                    }
                }
                Alternative::Greater => 0.5,
                Alternative::Less => -0.5,
            }
        } else {
            0.0
        };
        let z = (diff - cc) / sd;
        let normal = Normal::new(0.0, 1.0)
            .map_err(|e| format!("wilcoxon_signed_rank: normal init error: {e}"))?;
        let p = match alternative {
            Alternative::TwoSided => {
                let p = 2.0 * (1.0 - normal.cdf(z.abs()));
                p.min(1.0)
            }
            Alternative::Greater => 1.0 - normal.cdf(z),
            Alternative::Less => normal.cdf(z),
        };
        (z, p, "normal".to_string())
    };
    Ok(WilcoxonSignedRankResult {
        n,
        w_plus,
        w_minus,
        t: t_stat,
        z,
        p_value,
        alternative: match alternative {
            Alternative::TwoSided => "two_sided".to_string(),
            Alternative::Less => "less".to_string(),
            Alternative::Greater => "greater".to_string(),
        },
        method: used_method,
        tie_corrected: has_ties,
        continuity,
        exact: use_exact,
    })
}