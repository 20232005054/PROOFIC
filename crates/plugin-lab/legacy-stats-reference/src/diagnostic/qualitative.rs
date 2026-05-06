use serde::Serialize;
use statrs::distribution::{ContinuousCDF, Normal};

#[derive(Serialize, Clone, Copy)]
pub struct ProportionCi {
    pub estimate: f64,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Serialize)]
pub struct BinaryDiagnosticInputSummary {
    pub predicted_positive_label: String,
    pub reference_positive_label: String,
    pub n_total: usize,
    pub n_used: usize,
    pub n_missing: usize,
}

#[derive(Serialize)]
pub struct BinaryDiagnosticResult {
    pub true_positive: u64,
    pub false_positive: u64,
    pub false_negative: u64,
    pub true_negative: u64,
    pub sensitivity: ProportionCi,
    pub specificity: ProportionCi,
    pub positive_predictive_value: ProportionCi,
    pub negative_predictive_value: ProportionCi,
    pub accuracy: ProportionCi,
    pub prevalence: ProportionCi,
    pub balanced_accuracy: f64,
    pub f1_score: f64,
    pub youden_j: f64,
    pub positive_likelihood_ratio: Option<f64>,
    pub positive_likelihood_ratio_ci: Option<[f64; 2]>,
    pub negative_likelihood_ratio: Option<f64>,
    pub negative_likelihood_ratio_ci: Option<[f64; 2]>,
    pub diagnostic_odds_ratio: Option<f64>,
    pub diagnostic_odds_ratio_ci: Option<[f64; 2]>,
    pub kappa: Option<f64>,
}

#[derive(Serialize)]
pub struct BinaryDiagnosticByLabelResult {
    pub input: BinaryDiagnosticInputSummary,
    pub analysis: BinaryDiagnosticResult,
}

fn z_critical(ci_level: f64) -> Result<f64, String> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err("binary_diagnostic_from_categories_impl: ci_level must be between 0 and 1".to_string());
    }
    let alpha = 1.0 - ci_level;
    let normal = Normal::new(0.0, 1.0)
        .map_err(|e| format!("binary_diagnostic_from_categories_impl: normal init failed: {e}"))?;
    Ok(normal.inverse_cdf(1.0 - alpha / 2.0))
}

fn wilson_ci(successes: u64, total: u64, z: f64) -> ProportionCi {
    if total == 0 {
        return ProportionCi {
            estimate: f64::NAN,
            lower: f64::NAN,
            upper: f64::NAN,
        };
    }

    let n = total as f64;
    let p = successes as f64 / n;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denom;
    let half = (z / denom) * ((p * (1.0 - p) / n) + z2 / (4.0 * n * n)).sqrt();

    ProportionCi {
        estimate: p,
        lower: (center - half).max(0.0),
        upper: (center + half).min(1.0),
    }
}

fn maybe_trimmed_label(value: &Option<String>) -> Option<String> {
    let s = value.as_ref()?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

fn infer_positive_label(values: &[(String, String)]) -> Result<String, String> {
    let mut distinct: Vec<String> = Vec::new();
    for (_, reference) in values {
        if !distinct.iter().any(|x| x == reference) {
            distinct.push(reference.clone());
        }
    }
    if distinct.len() != 2 {
        return Err("binary_diagnostic_from_categories_impl: reference variable must contain exactly 2 distinct non-missing levels".to_string());
    }
    Ok(distinct[0].clone())
}

fn log_ratio_ci(num_a: u64, den_a: u64, num_b: u64, den_b: u64, z: f64) -> Option<[f64; 2]> {
    if num_a == 0 || den_a == 0 || num_b == 0 || den_b == 0 {
        return None;
    }

    let a = num_a as f64;
    let b = den_a as f64;
    let c = num_b as f64;
    let d = den_b as f64;
    let estimate = (a / b) / (c / d);
    if !estimate.is_finite() || estimate <= 0.0 {
        return None;
    }

    let se = (1.0 / a - 1.0 / b + 1.0 / c - 1.0 / d).sqrt();
    let log_est = estimate.ln();
    Some([(log_est - z * se).exp(), (log_est + z * se).exp()])
}

fn diagnostic_odds_ratio_ci(tp: u64, fp: u64, fn_: u64, tn: u64, z: f64) -> Option<[f64; 2]> {
    if tp == 0 || fp == 0 || fn_ == 0 || tn == 0 {
        return None;
    }
    let dor = (tp as f64 * tn as f64) / (fp as f64 * fn_ as f64);
    let se = (1.0 / tp as f64 + 1.0 / fp as f64 + 1.0 / fn_ as f64 + 1.0 / tn as f64).sqrt();
    let log_dor = dor.ln();
    Some([(log_dor - z * se).exp(), (log_dor + z * se).exp()])
}

pub fn binary_diagnostic_from_categories_impl(
    predicted: Vec<Option<String>>,
    reference: Vec<Option<String>>,
    predicted_positive_label: Option<String>,
    reference_positive_label: Option<String>,
    ci_level: Option<f64>,
) -> Result<BinaryDiagnosticByLabelResult, String> {
    if predicted.len() != reference.len() {
        return Err("binary_diagnostic_from_categories_impl: predicted and reference must have the same length".to_string());
    }
    if predicted.is_empty() {
        return Err("binary_diagnostic_from_categories_impl: predicted and reference must be non-empty".to_string());
    }

    let mut used_pairs: Vec<(String, String)> = Vec::new();
    let mut missing = 0usize;

    for i in 0..predicted.len() {
        let p = maybe_trimmed_label(&predicted[i]);
        let r = maybe_trimmed_label(&reference[i]);
        match (p, r) {
            (Some(pred_label), Some(ref_label)) => used_pairs.push((pred_label, ref_label)),
            _ => missing += 1,
        }
    }

    if used_pairs.is_empty() {
        return Err("binary_diagnostic_from_categories_impl: no valid non-missing pairs".to_string());
    }

    let ref_positive = reference_positive_label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or(infer_positive_label(&used_pairs)?);
    let pred_positive = predicted_positive_label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| ref_positive.clone());

    let mut ref_levels: Vec<String> = Vec::new();
    let mut pred_levels: Vec<String> = Vec::new();
    for (pred_label, ref_label) in &used_pairs {
        if !ref_levels.iter().any(|x| x == ref_label) {
            ref_levels.push(ref_label.clone());
        }
        if !pred_levels.iter().any(|x| x == pred_label) {
            pred_levels.push(pred_label.clone());
        }
    }
    if ref_levels.len() != 2 {
        return Err("binary_diagnostic_from_categories_impl: reference variable must contain exactly 2 distinct non-missing levels".to_string());
    }
    if pred_levels.len() != 2 {
        return Err("binary_diagnostic_from_categories_impl: predicted variable must contain exactly 2 distinct non-missing levels".to_string());
    }
    if !ref_levels.iter().any(|x| x == &ref_positive) {
        return Err("binary_diagnostic_from_categories_impl: reference_positive_label was not found in the reference data".to_string());
    }
    if !pred_levels.iter().any(|x| x == &pred_positive) {
        return Err("binary_diagnostic_from_categories_impl: predicted_positive_label was not found in the predicted data".to_string());
    }

    let mut tp = 0u64;
    let mut fp = 0u64;
    let mut fn_ = 0u64;
    let mut tn = 0u64;

    for (pred_label, ref_label) in &used_pairs {
        let pred_is_positive = pred_label == &pred_positive;
        let ref_is_positive = ref_label == &ref_positive;
        match (pred_is_positive, ref_is_positive) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
    }

    let positives = tp + fn_;
    let negatives = fp + tn;
    let predicted_positive_total = tp + fp;
    let predicted_negative_total = fn_ + tn;
    let total = positives + negatives;

    if positives == 0 || negatives == 0 {
        return Err("binary_diagnostic_from_categories_impl: reference data must include both positive and negative cases".to_string());
    }
    if predicted_positive_total == 0 || predicted_negative_total == 0 {
        return Err("binary_diagnostic_from_categories_impl: predicted data must include both positive and negative classifications".to_string());
    }

    let z = z_critical(ci_level.unwrap_or(0.95))?;

    let sensitivity = wilson_ci(tp, positives, z);
    let specificity = wilson_ci(tn, negatives, z);
    let ppv = wilson_ci(tp, predicted_positive_total, z);
    let npv = wilson_ci(tn, predicted_negative_total, z);
    let accuracy = wilson_ci(tp + tn, total, z);
    let prevalence = wilson_ci(positives, total, z);

    let sensitivity_est = sensitivity.estimate;
    let specificity_est = specificity.estimate;
    let plr = {
        let denom = 1.0 - specificity_est;
        if denom <= 0.0 { None } else { Some(sensitivity_est / denom) }
    };
    let nlr = {
        if specificity_est <= 0.0 {
            None
        } else {
            Some((1.0 - sensitivity_est) / specificity_est)
        }
    };
    let dor = match (plr, nlr) {
        (Some(plr_val), Some(nlr_val)) if nlr_val > 0.0 => Some(plr_val / nlr_val),
        _ => None,
    };

    let observed_agreement = accuracy.estimate;
    let expected_agreement = (((tp + fp) as f64 * (tp + fn_) as f64)
        + ((fn_ + tn) as f64 * (fp + tn) as f64))
        / ((total as f64) * (total as f64));
    let kappa = if (1.0 - expected_agreement).abs() < 1e-12 {
        None
    } else {
        Some((observed_agreement - expected_agreement) / (1.0 - expected_agreement))
    };

    let f1_score = {
        let denom = 2 * tp + fp + fn_;
        if denom == 0 { f64::NAN } else { 2.0 * tp as f64 / denom as f64 }
    };

    Ok(BinaryDiagnosticByLabelResult {
        input: BinaryDiagnosticInputSummary {
            predicted_positive_label: pred_positive,
            reference_positive_label: ref_positive,
            n_total: predicted.len(),
            n_used: used_pairs.len(),
            n_missing: missing,
        },
        analysis: BinaryDiagnosticResult {
            true_positive: tp,
            false_positive: fp,
            false_negative: fn_,
            true_negative: tn,
            sensitivity,
            specificity,
            positive_predictive_value: ppv,
            negative_predictive_value: npv,
            accuracy,
            prevalence,
            balanced_accuracy: (sensitivity_est + specificity_est) / 2.0,
            f1_score,
            youden_j: sensitivity_est + specificity_est - 1.0,
            positive_likelihood_ratio: plr,
            positive_likelihood_ratio_ci: log_ratio_ci(tp, positives, fp, negatives, z),
            negative_likelihood_ratio: nlr,
            negative_likelihood_ratio_ci: log_ratio_ci(fn_, positives, tn, negatives, z),
            diagnostic_odds_ratio: dor,
            diagnostic_odds_ratio_ci: diagnostic_odds_ratio_ci(tp, fp, fn_, tn, z),
            kappa,
        },
    })
}
