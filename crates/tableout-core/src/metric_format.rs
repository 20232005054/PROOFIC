//! TableOut metric formatter registry。
//!
//! 这里保存 metric key 到显示策略的最小事实来源。前端 preview 可以复用同样的
//! metadata；Rust BoundTable snapshot 也用它保证 JSON 输出稳定。

use report_shared::{AtomValue, ResultAtom};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricFormatSpec {
    pub metric_key: String,
    pub label: String,
    pub kind: MetricFormatKind,
    pub digits: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricFormatKind {
    Text,
    Integer,
    Fixed,
    PValue,
    Interval,
    ValueWithInterval,
}

pub fn metric_format_spec(metric_key: &str) -> MetricFormatSpec {
    if let Some(level) = ci_level_from_metric_key(metric_key) {
        return spec(
            metric_key,
            &ci_label(level),
            MetricFormatKind::Interval,
            Some(3),
        );
    }
    match metric_key {
        "reference_group" => spec(metric_key, "Group", MetricFormatKind::Text, None),
        "reference_event_n" => spec(metric_key, "Event n", MetricFormatKind::Integer, Some(0)),
        "reference_n" => spec(metric_key, "N", MetricFormatKind::Integer, Some(0)),
        "reference_event_pct" => spec(metric_key, "Event (%)", MetricFormatKind::Text, None),
        "reference_n_pct" => spec(metric_key, "n/N (%)", MetricFormatKind::Text, None),
        "reference_value_ci95" => spec(
            metric_key,
            "LSMean (95% CI)",
            MetricFormatKind::ValueWithInterval,
            Some(3),
        ),
        "comparator_group" => spec(metric_key, "Group", MetricFormatKind::Text, None),
        "comparator_event_n" => spec(metric_key, "Event n", MetricFormatKind::Integer, Some(0)),
        "comparator_n" => spec(metric_key, "N", MetricFormatKind::Integer, Some(0)),
        "comparator_event_pct" => spec(metric_key, "Event (%)", MetricFormatKind::Text, None),
        "comparator_n_pct" => spec(metric_key, "n/N (%)", MetricFormatKind::Text, None),
        "comparator_value_ci95" => spec(
            metric_key,
            "LSMean (95% CI)",
            MetricFormatKind::ValueWithInterval,
            Some(3),
        ),
        "estimate" => spec(metric_key, "Estimate", MetricFormatKind::Fixed, Some(3)),
        "lsmean" => spec(metric_key, "LSMean", MetricFormatKind::Fixed, Some(3)),
        "difference" => spec(metric_key, "Difference", MetricFormatKind::Fixed, Some(3)),
        "summary_value" => spec(metric_key, "Value", MetricFormatKind::Text, None),
        "effect_size" => spec(metric_key, "Effect Size", MetricFormatKind::Fixed, Some(3)),
        "method" => spec(metric_key, "Method", MetricFormatKind::Text, None),
        "statistic" => spec(metric_key, "Statistic", MetricFormatKind::Fixed, Some(4)),
        "beta" => spec(metric_key, "Beta", MetricFormatKind::Fixed, Some(3)),
        "margin" => spec(metric_key, "Margin", MetricFormatKind::Fixed, Some(3)),
        "margin_lower" => spec(metric_key, "Margin Lower", MetricFormatKind::Fixed, Some(3)),
        "margin_upper" => spec(metric_key, "Margin Upper", MetricFormatKind::Fixed, Some(3)),
        "decision" => spec(metric_key, "Decision", MetricFormatKind::Text, None),
        "odds_ratio_ci95" => spec(metric_key, "OR 95% CI", MetricFormatKind::Interval, Some(3)),
        "adjusted_reference_rate" => spec(
            metric_key,
            "Adjusted Reference Risk",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "adjusted_comparator_rate" => spec(
            metric_key,
            "Adjusted Comparator Risk",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "adjusted_risk_difference" => spec(
            metric_key,
            "Adjusted Risk Difference",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "adjusted_risk_difference_ci95" => spec(
            metric_key,
            "Adjusted RD 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "adjusted_risk_ratio" => spec(
            metric_key,
            "Adjusted Risk Ratio",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "adjusted_risk_ratio_ci95" => spec(
            metric_key,
            "Adjusted RR 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "p_value" => spec(metric_key, "P Value", MetricFormatKind::PValue, Some(4)),
        "n" => spec(metric_key, "N", MetricFormatKind::Integer, Some(0)),
        "n_pct" => spec(metric_key, "n (%)", MetricFormatKind::Text, None),
        "mean" => spec(metric_key, "Mean", MetricFormatKind::Fixed, Some(3)),
        "mean_sd" => spec(metric_key, "Mean (SD)", MetricFormatKind::Text, None),
        "median_q1q3" => spec(metric_key, "Median (Q1, Q3)", MetricFormatKind::Text, None),
        "min_max" => spec(metric_key, "Min, Max", MetricFormatKind::Text, None),
        "sd" => spec(metric_key, "SD", MetricFormatKind::Fixed, Some(3)),
        "se" => spec(metric_key, "SE", MetricFormatKind::Fixed, Some(3)),
        "df" => spec(metric_key, "DF", MetricFormatKind::Fixed, Some(1)),
        "t_value" => spec(metric_key, "t Value", MetricFormatKind::Fixed, Some(3)),
        "z_value" => spec(metric_key, "z Value", MetricFormatKind::Fixed, Some(3)),
        "odds_ratio" => spec(metric_key, "Odds Ratio", MetricFormatKind::Fixed, Some(3)),
        "hazard_ratio" => spec(metric_key, "Hazard Ratio", MetricFormatKind::Fixed, Some(3)),
        "hazard_ratio_ci95" => spec(metric_key, "HR 95% CI", MetricFormatKind::Interval, Some(3)),
        "rmst" => spec(metric_key, "RMST", MetricFormatKind::Fixed, Some(3)),
        "rmst_ci95" => spec(
            metric_key,
            "RMST 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "rmtl" => spec(metric_key, "RMTL", MetricFormatKind::Fixed, Some(3)),
        "rmtl_ci95" => spec(
            metric_key,
            "RMTL 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "rmst_difference" => spec(
            metric_key,
            "RMST Difference",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "rmst_difference_ci95" => spec(
            metric_key,
            "RMST Difference 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "wald_chi_square" => spec(
            metric_key,
            "Wald Chi-square",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "wald_p_value" => spec(
            metric_key,
            "Wald P Value",
            MetricFormatKind::PValue,
            Some(4),
        ),
        "r_squared" => spec(metric_key, "R-squared", MetricFormatKind::Fixed, Some(3)),
        "adj_r_squared" => spec(
            metric_key,
            "Adjusted R-squared",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "tau" => spec(metric_key, "Tau", MetricFormatKind::Fixed, Some(3)),
        "ph_test" => spec(metric_key, "PH Test", MetricFormatKind::Text, None),
        "ph_status" => spec(metric_key, "PH Status", MetricFormatKind::Text, None),
        "ph_p_value" => spec(metric_key, "PH P Value", MetricFormatKind::PValue, Some(4)),
        "ph_global_p_value" => spec(
            metric_key,
            "PH Global P Value",
            MetricFormatKind::PValue,
            Some(4),
        ),
        "ph_global_status" => spec(metric_key, "PH Status", MetricFormatKind::Text, None),
        "event_n" => spec(metric_key, "Events", MetricFormatKind::Integer, Some(0)),
        "censor_n" => spec(metric_key, "Censored", MetricFormatKind::Integer, Some(0)),
        "followup_total" => spec(
            metric_key,
            "Total Follow-up",
            MetricFormatKind::Fixed,
            Some(1),
        ),
        "followup_mean" => spec(
            metric_key,
            "Mean Follow-up",
            MetricFormatKind::Fixed,
            Some(1),
        ),
        "followup_median" => spec(
            metric_key,
            "Median Follow-up",
            MetricFormatKind::Fixed,
            Some(1),
        ),
        "median_survival" => spec(
            metric_key,
            "Median Survival",
            MetricFormatKind::Fixed,
            Some(3),
        ),
        "median_survival_ci95" => spec(
            metric_key,
            "Median Survival 95% CI",
            MetricFormatKind::Interval,
            Some(3),
        ),
        "median" => spec(metric_key, "Median", MetricFormatKind::Fixed, Some(3)),
        "q1" => spec(metric_key, "Q1", MetricFormatKind::Fixed, Some(3)),
        "q3" => spec(metric_key, "Q3", MetricFormatKind::Fixed, Some(3)),
        _ => spec(metric_key, metric_key, MetricFormatKind::Fixed, Some(4)),
    }
}

pub fn ci_level_from_metric_key(metric_key: &str) -> Option<f64> {
    let normalized = metric_key.to_ascii_lowercase();
    if let Some(raw) = normalized.strip_prefix("ci=") {
        return parse_ci_level(raw);
    }
    if let Some(raw) = normalized.strip_prefix("ci") {
        if raw.len() == 2 && raw.chars().all(|ch| ch.is_ascii_digit()) {
            return parse_ci_level(&format!("0.{raw}"));
        }
    }
    None
}

pub fn ci_metric_key_for_level(level: f64) -> String {
    if (level - 0.95).abs() < 1e-9 {
        "ci95".to_string()
    } else if (level - 0.90).abs() < 1e-9 {
        "ci90".to_string()
    } else {
        format!("ci={}", trim_level(level))
    }
}

fn parse_ci_level(raw: &str) -> Option<f64> {
    let level = raw.trim().parse::<f64>().ok()?;
    (level.is_finite() && level > 0.0 && level < 1.0).then_some(level)
}

fn ci_label(level: f64) -> String {
    format!("{}% CI", trim_percent(level * 100.0))
}

fn trim_percent(value: f64) -> String {
    let formatted = format!("{value:.3}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn trim_level(value: f64) -> String {
    let formatted = format!("{value:.6}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

pub fn format_metric_atom(metric_key: &str, atom: &ResultAtom) -> Option<String> {
    let format = metric_format_spec(metric_key);
    match format.kind {
        MetricFormatKind::Text => Some(format_atom_value(&atom.value, 0)),
        MetricFormatKind::Integer => Some(format_atom_value(&atom.value, 0)),
        MetricFormatKind::Fixed => Some(format_atom_value(&atom.value, format.digits.unwrap_or(4))),
        MetricFormatKind::PValue => Some(format_p_value(&atom.value)),
        MetricFormatKind::Interval => format_interval(atom, format.digits.unwrap_or(3)),
        MetricFormatKind::ValueWithInterval => {
            let value = format_atom_value(&atom.value, format.digits.unwrap_or(3));
            match format_interval(atom, format.digits.unwrap_or(3)) {
                Some(interval) => Some(format!("{value} {interval}")),
                None => Some(value),
            }
        }
    }
}

fn spec(
    metric_key: &str,
    label: &str,
    kind: MetricFormatKind,
    digits: Option<usize>,
) -> MetricFormatSpec {
    MetricFormatSpec {
        metric_key: metric_key.to_string(),
        label: label.to_string(),
        kind,
        digits,
    }
}

fn format_interval(atom: &ResultAtom, digits: usize) -> Option<String> {
    let lower = atom
        .components
        .iter()
        .find(|component| component.key == "lower")
        .map(|component| format_atom_value(&component.value, digits));
    let upper = atom
        .components
        .iter()
        .find(|component| component.key == "upper")
        .map(|component| format_atom_value(&component.value, digits));

    match (lower, upper) {
        (Some(lower), Some(upper)) => Some(format!("[{lower}, {upper}]")),
        _ => None,
    }
}

fn format_p_value(value: &AtomValue) -> String {
    match value {
        AtomValue::Number(value) if value.is_finite() && *value >= 0.0 && *value < 0.0001 => {
            "<0.0001".to_string()
        }
        AtomValue::Number(value) if value.is_finite() => format!("{value:.4}"),
        _ => format_atom_value(value, 4),
    }
}

fn format_atom_value(value: &AtomValue, digits: usize) -> String {
    match value {
        AtomValue::Number(value) if value.is_finite() => format!("{value:.digits$}"),
        AtomValue::Text(value) => value.clone(),
        AtomValue::Bool(value) => value.to_string(),
        AtomValue::Missing => "NA".to_string(),
        AtomValue::Number(_) => "NA".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use report_shared::{
        AtomValue, ResultAtom, ResultAtomComponent, ResultAtomDimension, ResultFamilyKind,
    };

    use super::*;

    #[test]
    fn formats_current_contrast_metric_set() {
        assert_eq!(
            format_metric_atom(
                "estimate",
                &atom("estimate", AtomValue::Number(1.23456), vec![])
            ),
            Some("1.235".to_string())
        );
        assert_eq!(
            format_metric_atom(
                "p_value",
                &atom("p_value", AtomValue::Number(0.00001), vec![])
            ),
            Some("<0.0001".to_string())
        );
        assert_eq!(
            format_metric_atom("p_value", &atom("p_value", AtomValue::Number(0.0), vec![])),
            Some("<0.0001".to_string())
        );
        assert_eq!(
            format_metric_atom(
                "reference_value_ci95",
                &atom(
                    "reference_value_ci95",
                    AtomValue::Number(10.0),
                    vec![component("lower", 8.5), component("upper", 11.5)]
                )
            ),
            Some("10.000 [8.500, 11.500]".to_string())
        );
    }

    fn atom(
        metric_key: &str,
        value: AtomValue,
        components: Vec<ResultAtomComponent>,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: metric_key.to_string(),
            semantic_unit_id: "unit".to_string(),
            metric_key: metric_key.to_string(),
            result_family: ResultFamilyKind::Inference,
            value,
            components,
            unit: None,
            dimensions: vec![ResultAtomDimension {
                key: "comparison_id".to_string(),
                value: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
            }],
            provenance_refs: Vec::new(),
        }
    }

    fn component(key: &str, value: f64) -> ResultAtomComponent {
        ResultAtomComponent {
            key: key.to_string(),
            value: AtomValue::Number(value),
            label: None,
        }
    }
}
