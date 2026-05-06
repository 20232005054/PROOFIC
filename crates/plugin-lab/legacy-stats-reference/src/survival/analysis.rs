use std::collections::{BTreeMap, BTreeSet};
use nalgebra::{DMatrix, DVector};
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

use super::types::*;

fn time_key(time: f64) -> i64 {
    (time * 1_000_000.0).round() as i64
}

fn z_value(ci_level: f64) -> f64 {
    let alpha = 1.0 - ci_level;
    Normal::new(0.0, 1.0).unwrap().inverse_cdf(1.0 - alpha / 2.0)
}

fn ll_ci(s: f64, se: f64, z: f64) -> (Option<f64>, Option<f64>) {
    if !(0.0 < s && s < 1.0) || !se.is_finite() || se <= 0.0 {
        return (Some(s.max(0.0)), Some(s.min(1.0)));
    }
    let g = (-s.ln()).ln();
    let se_g = se / (s * (-s.ln()));
    let lo = -((g + z * se_g).exp());
    let hi = -((g - z * se_g).exp());
    (Some(lo.exp()), Some(hi.exp()))
}

fn median_survival_ci(steps: &[KMStep]) -> (Option<f64>, Option<f64>) {
    let lower = steps
        .iter()
        .find(|step| step.ci_lower.map(|value| value <= 0.5).unwrap_or(false))
        .map(|step| step.time);
    let upper = steps
        .iter()
        .find(|step| step.ci_upper.map(|value| value <= 0.5).unwrap_or(false))
        .map(|step| step.time);
    (lower, upper)
}

fn default_tau(records: &[SurvivalRecord]) -> Result<f64, String> {
    let mut group_max_time: BTreeMap<&str, f64> = BTreeMap::new();
    for record in records {
        group_max_time
            .entry(record.group.as_str())
            .and_modify(|current| {
                if record.time > *current {
                    *current = record.time;
                }
            })
            .or_insert(record.time);
    }

    group_max_time
        .values()
        .copied()
        .reduce(f64::min)
        .ok_or_else(|| "cannot determine RMST tau from empty records".to_string())
}

fn validate_tau(tau: f64) -> Result<f64, String> {
    if !tau.is_finite() || tau < 0.0 {
        return Err("tau must be a finite number greater than or equal to 0".to_string());
    }
    Ok(tau)
}

fn compute_rmst_from_steps(steps: &[KMStep], tau: f64) -> f64 {
    if tau <= 0.0 {
        return 0.0;
    }

    let mut area = 0.0;
    let mut previous_time = 0.0;
    let mut previous_survival = 1.0;

    for step in steps {
        let upper = step.time.min(tau);
        if upper > previous_time {
            area += previous_survival * (upper - previous_time);
            previous_time = upper;
        }
        if step.time >= tau {
            return area;
        }
        previous_survival = step.survival;
    }

    if tau > previous_time {
        area += previous_survival * (tau - previous_time);
    }

    area
}

fn compute_rmst_variance_from_groups(
    grouped_times: &BTreeMap<i64, (f64, usize, usize)>,
    n: usize,
    tau: f64,
    z: f64,
) -> (f64, f64, f64, f64) {
    if tau <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let mut wk_time = Vec::new();
    let mut wk_survival = Vec::new();
    let mut wk_var = Vec::new();
    let mut n_risk = n;
    let mut survival = 1.0_f64;

    for (_, (time, d, c)) in grouped_times {
        if *time > tau {
            break;
        }
        if *d > 0 {
            survival *= 1.0 - (*d as f64 / n_risk as f64);
        }
        wk_time.push(*time);
        wk_survival.push(survival);
        wk_var.push(if n_risk > *d && *d > 0 {
            *d as f64 / ((n_risk * (n_risk - *d)) as f64)
        } else {
            0.0
        });
        n_risk -= *d + *c;
    }

    wk_time.push(tau);
    wk_var.push(0.0);

    let mut interval_areas = Vec::with_capacity(wk_time.len());
    let mut previous_time = 0.0;
    let mut previous_survival = 1.0;
    for (index, time) in wk_time.iter().enumerate() {
        interval_areas.push((time - previous_time).max(0.0) * previous_survival);
        previous_time = *time;
        if index < wk_survival.len() {
            previous_survival = wk_survival[index];
        }
    }

    let mut rmst_var = 0.0;
    for index in 0..wk_var.len().saturating_sub(1) {
        let tail_area = interval_areas[(index + 1)..].iter().sum::<f64>();
        rmst_var += tail_area * tail_area * wk_var[index];
    }

    let rmst_se = rmst_var.sqrt();
    let rmst = interval_areas.iter().sum::<f64>();
    let rmst_ci_lower = (rmst - z * rmst_se).max(0.0);
    let rmst_ci_upper = rmst + z * rmst_se;

    (rmst_var, rmst_se, rmst_ci_lower, rmst_ci_upper)
}

pub fn build_records(
    time: &[f64],
    event: &[usize],
    groups: Option<&[String]>,
) -> Result<Vec<SurvivalRecord>, String> {
    if time.len() != event.len() {
        return Err("time and event length mismatch".to_string());
    }
    if let Some(g) = groups {
        if g.len() != time.len() {
            return Err("group length mismatch".to_string());
        }
    }

    let mut out = Vec::new();
    for i in 0..time.len() {
        let t = time[i];
        let e = event[i];
        if !t.is_finite() || t < 0.0 {
            continue;
        }
        if e != 0 && e != 1 {
            return Err(format!("event[{i}] must be 0 or 1"));
        }
        let g = groups.map(|x| x[i].clone()).unwrap_or_else(|| "Overall".to_string());
        if g.trim().is_empty() {
            continue;
        }
        out.push(SurvivalRecord { time: t, event: e, group: g });
    }

    if out.is_empty() {
        return Err("no valid survival records".to_string());
    }
    Ok(out)
}

pub fn compute_km_for_group(records: &[SurvivalRecord], ci_level: f64, tau: f64) -> KMGroupResult {
    let group = records[0].group.clone();
    let n = records.len();
    let n_event = records.iter().filter(|r| r.event == 1).count();
    let n_censor = n - n_event;

    let mut by_time: BTreeMap<i64, (f64, usize, usize)> = BTreeMap::new();
    for r in records {
        let key = time_key(r.time);
        let entry = by_time.entry(key).or_insert((r.time, 0, 0));
        if r.event == 1 { entry.1 += 1; } else { entry.2 += 1; }
    }

    let z = z_value(ci_level);
    let mut n_risk = n;
    let mut s = 1.0_f64;
    let mut greenwood_sum = 0.0_f64;
    let mut steps = Vec::new();

    for (_, (time, d, c)) in &by_time {
        if *d > 0 {
            s *= 1.0 - (*d as f64 / n_risk as f64);
            if n_risk > *d {
                greenwood_sum += *d as f64 / ((n_risk * (n_risk - *d)) as f64);
            }
            let se = (s * s * greenwood_sum).sqrt();
            let (ci_lower, ci_upper) = ll_ci(s, se, z);
            steps.push(KMStep {
                time: *time,
                n_risk,
                n_event: *d,
                n_censor: *c,
                survival: s,
                std_error: Some(se),
                ci_lower,
                ci_upper,
            });
        }
        n_risk -= d + c;
    }

    let median_survival = steps.iter().find(|x| x.survival <= 0.5).map(|x| x.time);
    let (median_survival_ci_lower, median_survival_ci_upper) = median_survival_ci(&steps);
    let rmst = compute_rmst_from_steps(&steps, tau);
    let (rmst_var, rmst_se, rmst_ci_lower, rmst_ci_upper) =
        compute_rmst_variance_from_groups(&by_time, n, tau, z);
    let rmtl = tau - rmst;
    let rmtl_var = rmst_var;
    let rmtl_se = rmst_se;
    let rmtl_ci_lower = (tau - rmst_ci_upper).max(0.0);
    let rmtl_ci_upper = (tau - rmst_ci_lower).max(0.0);

    KMGroupResult {
        group,
        n,
        n_event,
        n_censor,
        tau,
        rmst,
        rmst_var,
        rmst_se,
        rmst_ci_lower,
        rmst_ci_upper,
        rmtl,
        rmtl_var,
        rmtl_se,
        rmtl_ci_lower,
        rmtl_ci_upper,
        median_survival,
        median_survival_ci_lower,
        median_survival_ci_upper,
        steps,
    }
}

pub fn compute_grouped_km(records: &[SurvivalRecord], ci_level: f64, tau: f64) -> Vec<KMGroupResult> {
    let mut groups: BTreeMap<String, Vec<SurvivalRecord>> = BTreeMap::new();
    for r in records {
        groups.entry(r.group.clone()).or_default().push(r.clone());
    }
    groups.values().map(|v| compute_km_for_group(v, ci_level, tau)).collect()
}

pub fn compute_log_rank(records: &[SurvivalRecord]) -> Option<LogRankResult> {
    let group_names: Vec<String> = records.iter().map(|r| r.group.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let k = group_names.len();
    if k < 2 { return None; }

    let mut o = vec![0.0_f64; k];
    let mut e = vec![0.0_f64; k];
    let mut v = DMatrix::<f64>::zeros(k, k);

    let event_times: Vec<(i64, f64)> = records
        .iter()
        .filter(|r| r.event == 1)
        .fold(BTreeMap::<i64, f64>::new(), |mut acc, r| {
            let key = time_key(r.time);
            acc.entry(key).or_insert(r.time);
            acc
        })
        .into_iter()
        .collect();

    for &(t_key, _) in &event_times {
        let n_j = records.iter().filter(|r| time_key(r.time) >= t_key).count();
        let d_j = records.iter().filter(|r| time_key(r.time) == t_key && r.event == 1).count();
        if n_j == 0 || d_j == 0 { continue; }

        let mut n_g = vec![0usize; k];
        let mut d_g = vec![0usize; k];

        for (gi, g) in group_names.iter().enumerate() {
            n_g[gi] = records.iter().filter(|r| r.group == *g && time_key(r.time) >= t_key).count();
            d_g[gi] = records.iter().filter(|r| r.group == *g && time_key(r.time) == t_key && r.event == 1).count();
            o[gi] += d_g[gi] as f64;
            e[gi] += d_j as f64 * (n_g[gi] as f64 / n_j as f64);
        }

        if n_j > 1 {
            let factor = (d_j as f64 * (n_j - d_j) as f64) / ((n_j * n_j * (n_j - 1)) as f64);
            for g in 0..k {
                for h in 0..k {
                    if g == h {
                        v[(g, h)] += factor * n_g[g] as f64 * (n_j - n_g[g]) as f64;
                    } else {
                        v[(g, h)] -= factor * n_g[g] as f64 * n_g[h] as f64;
                    }
                }
            }
        }
    }

    let df = k - 1;
    let diff = DVector::from_vec(o[..df].iter().zip(e[..df].iter()).map(|(a, b)| a - b).collect());
    let vv = v.view((0, 0), (df, df)).into_owned();
    let inv = vv.try_inverse()?;
    let chi_square = (diff.transpose() * inv * diff)[(0, 0)];
    let p_value = 1.0 - ChiSquared::new(df as f64).ok()?.cdf(chi_square);

    let group_stats = (0..k).map(|i| LogRankGroupStat {
        group: group_names[i].clone(),
        n: records.iter().filter(|r| r.group == group_names[i]).count(),
        observed: o[i],
        expected: e[i],
        oe: o[i] - e[i],
        oe_square_div_e: if e[i] > 0.0 {
            Some((o[i] - e[i]).powi(2) / e[i])
        } else {
            None
        },
        oe_square_div_v: if v[(i, i)] > 0.0 {
            Some((o[i] - e[i]).powi(2) / v[(i, i)])
        } else {
            None
        },
    }).collect();

    Some(LogRankResult { chi_square, df, p_value, group_stats })
}

pub fn perform_survival_analysis_impl(
    time: &[f64],
    event: &[usize],
    groups: Option<&[String]>,
    ci_level: f64,
    tau: Option<f64>,
) -> Result<SurvivalAnalysisResult, String> {
    let records = build_records(time, event, groups)?;
    let tau = match tau {
        Some(value) => validate_tau(value)?,
        None => default_tau(&records)?,
    };
    let groups_out = compute_grouped_km(&records, ci_level, tau);
    let log_rank = compute_log_rank(&records);
    Ok(SurvivalAnalysisResult { tau, groups: groups_out, log_rank })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_survival_ci_tracks_point_estimate_ordering() {
        let records = vec![
            SurvivalRecord { time: 1.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 2.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 3.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 4.0, event: 1, group: "A".to_string() },
        ];

        let result = compute_km_for_group(&records, 0.95, 4.0);

        assert_eq!(result.median_survival, Some(2.0));
        assert!(result
            .median_survival_ci_lower
            .zip(result.median_survival)
            .map(|(lower, median)| lower <= median)
            .unwrap_or(false));
        assert!(result
            .median_survival_ci_upper
            .zip(result.median_survival)
            .map(|(upper, median)| upper >= median)
            .unwrap_or(false));
        assert!((result.rmst - 2.5).abs() < 1e-12);
        assert!((result.rmst_var - 0.3125).abs() < 1e-12);
        assert!((result.rmst_se - 0.5590169943749475).abs() < 1e-12);
        assert!((result.rmtl - 1.5).abs() < 1e-12);
    }

    #[test]
    fn median_survival_ci_is_unbounded_when_bands_do_not_cross_half() {
        let records = vec![
            SurvivalRecord { time: 1.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 2.0, event: 0, group: "A".to_string() },
            SurvivalRecord { time: 3.0, event: 0, group: "A".to_string() },
            SurvivalRecord { time: 4.0, event: 0, group: "A".to_string() },
        ];

        let result = compute_km_for_group(&records, 0.95, 4.0);

        assert_eq!(result.median_survival, None);
        assert_eq!(result.median_survival_ci_upper, None);
        assert!((result.rmst - 3.25).abs() < 1e-12);
        assert!(result.rmst_se > 0.0);
    }

    #[test]
    fn default_tau_uses_smallest_group_max_time() {
        let records = vec![
            SurvivalRecord { time: 1.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 4.0, event: 0, group: "A".to_string() },
            SurvivalRecord { time: 2.0, event: 1, group: "B".to_string() },
            SurvivalRecord { time: 3.0, event: 0, group: "B".to_string() },
        ];

        let tau = default_tau(&records).unwrap();

        assert_eq!(tau, 3.0);
    }

    #[test]
    fn perform_survival_analysis_supports_explicit_tau() {
        let time = vec![1.0, 2.0, 3.0, 4.0];
        let event = vec![1, 1, 0, 0];
        let result = perform_survival_analysis_impl(&time, &event, None, 0.95, Some(2.5)).unwrap();

        assert_eq!(result.tau, 2.5);
        assert_eq!(result.groups.len(), 1);
        assert!((result.groups[0].rmst - 2.0).abs() < 1e-12);
        assert!(result.groups[0].rmst_se > 0.0);
    }

    #[test]
    fn rmst_and_rmtl_confidence_intervals_are_consistent() {
        let records = vec![
            SurvivalRecord { time: 100.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 200.0, event: 1, group: "A".to_string() },
            SurvivalRecord { time: 300.0, event: 0, group: "A".to_string() },
            SurvivalRecord { time: 365.0, event: 0, group: "A".to_string() },
        ];

        let result = compute_km_for_group(&records, 0.95, 365.0);

        assert!(result.rmst_ci_lower <= result.rmst);
        assert!(result.rmst <= result.rmst_ci_upper);
        assert!(result.rmtl_ci_lower <= result.rmtl);
        assert!(result.rmtl <= result.rmtl_ci_upper);
        assert!((result.rmst + result.rmtl - result.tau).abs() < 1e-9);
    }
}
