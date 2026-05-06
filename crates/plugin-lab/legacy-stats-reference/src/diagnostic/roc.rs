use serde::Serialize;
use statrs::distribution::{ContinuousCDF, Normal};

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum RocDirection {
    HigherScoresIndicatePositive,
    LowerScoresIndicatePositive,
}

impl RocDirection {
    pub fn from_str(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "higher" | "higher_scores_indicate_positive" | "greater" | "ge" => {
                Ok(Self::HigherScoresIndicatePositive)
            }
            "lower" | "lower_scores_indicate_positive" | "less" | "le" => {
                Ok(Self::LowerScoresIndicatePositive)
            }
            _ => Err("RocDirection must be one of: higher, lower".to_string()),
        }
    }
}

#[derive(Serialize, Clone)]
pub struct ThresholdMetric {
    pub threshold: f64,
    pub sensitivity: f64,
    pub specificity: f64,
    pub false_positive_rate: f64,
    pub false_negative_rate: f64,
    pub accuracy: f64,
    pub youden_j: f64,
    pub true_positive: u64,
    pub false_positive: u64,
    pub false_negative: u64,
    pub true_negative: u64,
}

#[derive(Serialize, Clone)]
pub struct RocCurvePoint {
    pub threshold: f64,
    pub false_positive_rate: f64,
    pub true_positive_rate: f64,
    pub specificity: f64,
    pub sensitivity: f64,
}

#[derive(Serialize)]
pub struct RocAnalysisResult {
    pub positive_label: String,
    pub direction: RocDirection,
    pub n_total: usize,
    pub n_used: usize,
    pub n_missing: usize,
    pub n_positive: usize,
    pub n_negative: usize,
    pub auc: f64,
    pub auc_ci_lower: f64,
    pub auc_ci_upper: f64,
    pub best_threshold: ThresholdMetric,
    pub thresholds: Vec<ThresholdMetric>,
    pub roc_curve: Vec<RocCurvePoint>,
}

fn maybe_trimmed_label(value: &Option<String>) -> Option<String> {
    let s = value.as_ref()?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

fn infer_positive_label(labels: &[String]) -> Result<String, String> {
    let mut distinct: Vec<String> = Vec::new();
    for label in labels {
        if !distinct.iter().any(|x| x == label) {
            distinct.push(label.clone());
        }
    }
    if distinct.len() != 2 {
        return Err("roc_auc_from_scores_and_categories_impl: reference variable must contain exactly 2 distinct non-missing levels".to_string());
    }
    Ok(distinct[0].clone())
}

fn z_critical(ci_level: f64) -> Result<f64, String> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("roc_auc_from_scores_and_categories_impl: ci_level must be between 0 and 1".to_string());
    }
    let alpha = 1.0 - ci_level;
    let normal = Normal::new(0.0, 1.0)
        .map_err(|e| format!("roc_auc_from_scores_and_categories_impl: normal init failed: {e}"))?;
    Ok(normal.inverse_cdf(1.0 - alpha / 2.0))
}

fn build_threshold_metric(
    data: &[(f64, bool)],
    threshold: f64,
    direction: RocDirection,
    n_positive: u64,
    n_negative: u64,
) -> ThresholdMetric {
    let mut tp = 0u64;
    let mut fp = 0u64;
    let mut fn_ = 0u64;
    let mut tn = 0u64;

    for (score, is_positive) in data {
        let predicted_positive = match direction {
            RocDirection::HigherScoresIndicatePositive => *score >= threshold,
            RocDirection::LowerScoresIndicatePositive => *score <= threshold,
        };
        match (predicted_positive, *is_positive) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
    }

    let sensitivity = if n_positive == 0 { f64::NAN } else { tp as f64 / n_positive as f64 };
    let specificity = if n_negative == 0 { f64::NAN } else { tn as f64 / n_negative as f64 };
    let false_positive_rate = if n_negative == 0 { f64::NAN } else { fp as f64 / n_negative as f64 };
    let false_negative_rate = if n_positive == 0 { f64::NAN } else { fn_ as f64 / n_positive as f64 };
    let total = n_positive + n_negative;
    let accuracy = if total == 0 { f64::NAN } else { (tp + tn) as f64 / total as f64 };

    ThresholdMetric {
        threshold,
        sensitivity,
        specificity,
        false_positive_rate,
        false_negative_rate,
        accuracy,
        youden_j: sensitivity + specificity - 1.0,
        true_positive: tp,
        false_positive: fp,
        false_negative: fn_,
        true_negative: tn,
    }
}

fn auc_from_curve(curve: &[RocCurvePoint]) -> f64 {
    let mut auc = 0.0;
    for i in 1..curve.len() {
        let x0 = curve[i - 1].false_positive_rate;
        let x1 = curve[i].false_positive_rate;
        let y0 = curve[i - 1].true_positive_rate;
        let y1 = curve[i].true_positive_rate;
        auc += (x1 - x0) * (y0 + y1) / 2.0;
    }
    auc
}

fn auc_ci_hanley_mcneil(auc: f64, n_positive: usize, n_negative: usize, z: f64) -> (f64, f64) {
    if n_positive <= 1 || n_negative <= 1 {
        return (f64::NAN, f64::NAN);
    }

    let q1 = auc / (2.0 - auc);
    let q2 = (2.0 * auc * auc) / (1.0 + auc);
    let var = (auc * (1.0 - auc)
        + (n_positive as f64 - 1.0) * (q1 - auc * auc)
        + (n_negative as f64 - 1.0) * (q2 - auc * auc))
        / (n_positive as f64 * n_negative as f64);
    let se = var.max(0.0).sqrt();

    ((auc - z * se).max(0.0), (auc + z * se).min(1.0))
}

pub fn roc_auc_from_scores_and_categories_impl(
    scores: Vec<f64>,
    reference: Vec<Option<String>>,
    positive_label: Option<String>,
    direction: RocDirection,
    ci_level: Option<f64>,
) -> Result<RocAnalysisResult, String> {
    if scores.len() != reference.len() {
        return Err("roc_auc_from_scores_and_categories_impl: scores and reference must have the same length".to_string());
    }
    if scores.is_empty() {
        return Err("roc_auc_from_scores_and_categories_impl: scores and reference must be non-empty".to_string());
    }

    let mut used: Vec<(f64, String)> = Vec::new();
    let mut missing = 0usize;
    for i in 0..scores.len() {
        let score = scores[i];
        let label = maybe_trimmed_label(&reference[i]);
        if !score.is_finite() || label.is_none() {
            missing += 1;
            continue;
        }
        used.push((score, label.unwrap()));
    }

    if used.is_empty() {
        return Err("roc_auc_from_scores_and_categories_impl: no valid non-missing score/reference pairs".to_string());
    }

    let labels: Vec<String> = used.iter().map(|(_, label)| label.clone()).collect();
    let positive_label = positive_label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(infer_positive_label(&labels)?);

    let mut distinct_labels: Vec<String> = Vec::new();
    for label in &labels {
        if !distinct_labels.iter().any(|x| x == label) {
            distinct_labels.push(label.clone());
        }
    }
    if distinct_labels.len() != 2 {
        return Err("roc_auc_from_scores_and_categories_impl: reference variable must contain exactly 2 distinct non-missing levels".to_string());
    }
    if !distinct_labels.iter().any(|x| x == &positive_label) {
        return Err("roc_auc_from_scores_and_categories_impl: positive_label was not found in the reference data".to_string());
    }

    let data: Vec<(f64, bool)> = used
        .iter()
        .map(|(score, label)| (*score, label == &positive_label))
        .collect();

    let n_positive = data.iter().filter(|(_, is_positive)| *is_positive).count();
    let n_negative = data.len() - n_positive;
    if n_positive == 0 || n_negative == 0 {
        return Err("roc_auc_from_scores_and_categories_impl: reference data must include both positive and negative cases".to_string());
    }

    let mut thresholds: Vec<f64> = data.iter().map(|(score, _)| *score).collect();
    thresholds.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    thresholds.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let min_score = *thresholds.first().unwrap();
    let max_score = *thresholds.last().unwrap();
    let span = (max_score - min_score).abs();
    let epsilon = span.max(1.0) * 1e-9;

    let threshold_metrics: Vec<ThresholdMetric> = thresholds
        .iter()
        .map(|threshold| build_threshold_metric(&data, *threshold, direction, n_positive as u64, n_negative as u64))
        .collect();
    if threshold_metrics.is_empty() {
        return Err("roc_auc_from_scores_and_categories_impl: could not derive thresholds".to_string());
    }

    let mut roc_curve: Vec<RocCurvePoint> = threshold_metrics
        .iter()
        .map(|metric| RocCurvePoint {
            threshold: metric.threshold,
            false_positive_rate: metric.false_positive_rate,
            true_positive_rate: metric.sensitivity,
            specificity: metric.specificity,
            sensitivity: metric.sensitivity,
        })
        .collect();
    roc_curve.sort_by(|a, b| {
        a.false_positive_rate
            .partial_cmp(&b.false_positive_rate)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                a.true_positive_rate
                    .partial_cmp(&b.true_positive_rate)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });

    let first = roc_curve.first().cloned().unwrap();
    let last = roc_curve.last().cloned().unwrap();
    if first.false_positive_rate > 0.0 || first.true_positive_rate > 0.0 {
        roc_curve.insert(
            0,
            RocCurvePoint {
                threshold: match direction {
                    RocDirection::HigherScoresIndicatePositive => max_score + epsilon,
                    RocDirection::LowerScoresIndicatePositive => min_score - epsilon,
                },
                false_positive_rate: 0.0,
                true_positive_rate: 0.0,
                specificity: 1.0,
                sensitivity: 0.0,
            },
        );
    }
    if last.false_positive_rate < 1.0 || last.true_positive_rate < 1.0 {
        roc_curve.push(RocCurvePoint {
            threshold: match direction {
                RocDirection::HigherScoresIndicatePositive => min_score - epsilon,
                RocDirection::LowerScoresIndicatePositive => max_score + epsilon,
            },
            false_positive_rate: 1.0,
            true_positive_rate: 1.0,
            specificity: 0.0,
            sensitivity: 1.0,
        });
    }

    let auc = auc_from_curve(&roc_curve);
    let z = z_critical(ci_level.unwrap_or(0.95))?;
    let (auc_ci_lower, auc_ci_upper) = auc_ci_hanley_mcneil(auc, n_positive, n_negative, z);

    let best_threshold = threshold_metrics
        .iter()
        .cloned()
        .max_by(|a, b| {
            a.youden_j
                .partial_cmp(&b.youden_j)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.accuracy
                        .partial_cmp(&b.accuracy)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        })
        .unwrap();

    Ok(RocAnalysisResult {
        positive_label,
        direction,
        n_total: scores.len(),
        n_used: data.len(),
        n_missing: missing,
        n_positive,
        n_negative,
        auc,
        auc_ci_lower,
        auc_ci_upper,
        best_threshold,
        thresholds: threshold_metrics,
        roc_curve,
    })
}
