use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;

use csv::ReaderBuilder;

use crate::compiler::CompiledContrastContract;
use crate::dsl::ast::{ComparisonOp, FilterExpr, LiteralValue, LogicalOp};
use crate::execution::contrast_provider_contract::{ContrastProviderInput, ContrastProviderOutput};
use crate::execution::stat_kernel::describe_numeric_values;
use crate::intent::normalized_contrast_intent::{
    ContrastCompareStrategyKind, ContrastEffectType, ContrastPairingKind,
};

type RowRef = BTreeMap<String, String>;

#[derive(Debug, Clone)]
pub struct ContrastRawDataProvider {
    rows: Vec<RowRef>,
}

impl ContrastRawDataProvider {
    pub fn from_csv_text(csv_text: &str) -> Result<Self, String> {
        Ok(Self {
            rows: parse_rows(csv_text)?,
        })
    }

    pub fn build_input(&self, contract: &CompiledContrastContract) -> ContrastProviderInput {
        let subject_id_variable = resolve_subject_id_variable(&self.rows);
        // 显式 authoring 和数据语义回填优先；启发式识别只保留为兼容旧输入的最后回退。
        ContrastProviderInput {
            analysis_variable: contract.intent.analysis_variable.value.clone(),
            group_variable: contract.intent.group_by.value.clone(),
            comparison_family: contract.intent.contrast_scope.comparison_family,
            effect_type: contract.intent.estimand.value.effect_type,
            compare_strategy: contract.intent.contrast_scope.compare_strategy,
            pairing: contract.intent.contrast_scope.pairing,
            reference_level: contract
                .group_members
                .first()
                .map(|member| member.value.clone())
                .or_else(|| {
                    contract
                        .scope_resolution
                        .reference
                        .as_ref()
                        .map(|member| member.value.clone())
                }),
            comparator_level: contract
                .group_members
                .get(1)
                .map(|member| member.value.clone())
                .or_else(|| {
                    contract
                        .scope_resolution
                        .comparators
                        .first()
                        .map(|member| member.value.clone())
                }),
            time_variable: contract
                .intent
                .contrast_scope
                .paired_variable
                .as_ref()
                .map(|scope| scope.value.clone())
                .or_else(|| {
                    contract
                        .intent
                        .contrast_scope
                .time_target
                .as_ref()
                .map(|scope| scope.time_variable.value.clone())
                .or_else(|| {
                    contract
                        .intent
                        .contrast_scope
                        .time_ref
                        .as_ref()
                        .map(|scope| scope.time_variable.value.clone())
                })
                }),
            paired_variable: contract
                .intent
                .contrast_scope
                .paired_variable
                .as_ref()
                .map(|variable| variable.value.clone()),
            time_ref: contract
                .intent
                .contrast_scope
                .time_ref
                .as_ref()
                .map(|scope| scope.level_value.clone()),
            time_target: contract
                .intent
                .contrast_scope
                .time_target
                .as_ref()
                .map(|scope| scope.level_value.clone()),
            score_variable: contract
                .intent
                .contrast_scope
                .score_variable
                .as_ref()
                .map(|variable| variable.value.clone()),
            subject_id_variable: contract
                .intent
                .subject_variable
                .value
                .as_ref()
                .map(|variable| variable.value.clone())
                .or(subject_id_variable),
            binary_success_level: contract.intent.binary_success_level.value.clone(),
            filters: contract.intent.filters.clone(),
            decision_margin: contract
                .intent
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.margin.clone()),
            decision_margin_lower: contract
                .intent
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.margin_lower.clone()),
            decision_margin_upper: contract
                .intent
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.margin_upper.clone()),
            method_name: contract.plugin_binding_hint.method_name.clone(),
        }
    }

    pub fn compute(&self, input: &ContrastProviderInput) -> Option<ContrastProviderOutput> {
        let filtered_rows = apply_filters(&self.rows, &input.filters);
        if filtered_rows.is_empty() {
            return None;
        }

        if matches!(input.compare_strategy, ContrastCompareStrategyKind::Trend)
            || input.method_name == "trend_test"
        {
            return compute_trend_output(input, &filtered_rows);
        }

        if matches!(
            input.comparison_family,
            crate::intent::normalized_contrast_intent::ContrastComparisonFamily::WithinGroupTime
        ) && input.time_ref.is_some()
            && input.time_target.is_some()
        {
            return compute_within_group_paired_output(input, &filtered_rows);
        }

        if matches!(input.pairing, ContrastPairingKind::Paired)
            && input.time_ref.is_some()
            && input.time_target.is_some()
        {
            return compute_paired_continuous_output(input, &filtered_rows);
        }

        match input.effect_type {
            ContrastEffectType::RiskDifference
            | ContrastEffectType::RiskRatio
            | ContrastEffectType::OddsRatio => compute_binary_effect_output(input, &filtered_rows),
            _ => {
                if values_are_binary(
                    &filtered_rows,
                    &input.analysis_variable,
                    input.binary_success_level.as_deref(),
                ) {
                    compute_binary_effect_output(input, &filtered_rows)
                } else if values_are_numeric(&filtered_rows, &input.analysis_variable) {
                    compute_continuous_between_group_output(input, &filtered_rows)
                } else {
                    compute_categorical_output(input, &filtered_rows)
                }
            }
        }
    }
}

fn compute_within_group_paired_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let subject_id = input.subject_id_variable.as_ref()?;
    let time_variable = input
        .paired_variable
        .as_ref()
        .or(input.time_variable.as_ref())?;
    let reference = input.reference_level.as_ref()?;
    let comparator = input.comparator_level.as_ref()?;

    let paired_values = rows
        .iter()
        .filter_map(|row| {
            let subject = row.get(subject_id)?.clone();
            let time = row.get(time_variable)?.clone();
            let value = parse_numeric_or_boolish(row.get(&input.analysis_variable)?)?;
            Some((subject, time, value))
        })
        .fold(
            HashMap::<String, (Option<f64>, Option<f64>)>::new(),
            |mut acc, (subject, time, value)| {
                let entry = acc.entry(subject).or_insert((None, None));
                if &time == reference {
                    entry.0 = Some(value);
                } else if &time == comparator {
                    entry.1 = Some(value);
                }
                acc
            },
        );

    let ref_values = paired_values
        .values()
        .filter_map(|(baseline, target)| Some((*baseline.as_ref()?, *target.as_ref()?)))
        .map(|(baseline, _)| baseline)
        .collect::<Vec<_>>();
    let cmp_values = paired_values
        .values()
        .filter_map(|(baseline, target)| Some((*baseline.as_ref()?, *target.as_ref()?)))
        .map(|(_, target)| target)
        .collect::<Vec<_>>();
    let deltas = paired_values
        .values()
        .filter_map(|(baseline, target)| Some(*target.as_ref()? - *baseline.as_ref()?))
        .collect::<Vec<_>>();

    let (ref_mean, ref_variance, ref_n) = summary_stats(&ref_values)?;
    let (cmp_mean, cmp_variance, cmp_n) = summary_stats(&cmp_values)?;
    let (estimate, delta_variance, delta_n) = summary_stats(&deltas)?;
    let se = (delta_variance / delta_n as f64).sqrt();
    let test_statistic = if se > 0.0 { estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let ci_lower = estimate - 1.96 * se;
    let ci_upper = estimate + 1.96 * se;
    let ref_se = (ref_variance / ref_n as f64).sqrt();
    let cmp_se = (cmp_variance / cmp_n as f64).sqrt();
    let ref_ci_lower = ref_mean - 1.96 * ref_se;
    let ref_ci_upper = ref_mean + 1.96 * ref_se;
    let cmp_ci_lower = cmp_mean - 1.96 * cmp_se;
    let cmp_ci_upper = cmp_mean + 1.96 * cmp_se;

    Some(ContrastProviderOutput {
        provider_key: "builtin.within_group_paired".to_string(),
        fields: base_decision_fields(input)
            .into_iter()
            .chain(BTreeMap::from([
                ("n_ref".to_string(), ref_n.to_string()),
                ("n_cmp".to_string(), cmp_n.to_string()),
                ("estimate_ref".to_string(), format!("{:.3}", ref_mean)),
                ("ci_lower_ref".to_string(), format!("{:.3}", ref_ci_lower)),
                ("ci_upper_ref".to_string(), format!("{:.3}", ref_ci_upper)),
                ("estimate_cmp".to_string(), format!("{:.3}", cmp_mean)),
                ("ci_lower_cmp".to_string(), format!("{:.3}", cmp_ci_lower)),
                ("ci_upper_cmp".to_string(), format!("{:.3}", cmp_ci_upper)),
                ("estimate".to_string(), format!("{:.3}", estimate)),
                ("difference".to_string(), format!("{:.3}", estimate)),
                ("standard_error".to_string(), format!("{:.3}", se)),
                ("test_statistic".to_string(), format!("{:.3}", test_statistic)),
                ("p_value".to_string(), format!("{:.4}", p_value)),
                ("ci_lower".to_string(), format!("{:.3}", ci_lower)),
                ("ci_upper".to_string(), format!("{:.3}", ci_upper)),
                ("method".to_string(), format!("paired_{}", input.method_name)),
            ]))
            .collect(),
        diagnostics: vec![format!(
            "paired provider 使用 {} 内的 {} vs {} 形成组内配对比较。",
            time_variable, reference, comparator
        )],
    })
}

fn compute_continuous_between_group_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let reference = input.reference_level.as_ref()?;
    let comparator = input.comparator_level.as_ref()?;

    let ref_values = rows
        .iter()
        .filter(|row| {
            row.get(&input.group_variable)
                .is_some_and(|value| value == reference)
        })
        .filter_map(|row| parse_numeric_or_boolish(row.get(&input.analysis_variable)?))
        .collect::<Vec<_>>();
    let cmp_values = rows
        .iter()
        .filter(|row| {
            row.get(&input.group_variable)
                .is_some_and(|value| value == comparator)
        })
        .filter_map(|row| parse_numeric_or_boolish(row.get(&input.analysis_variable)?))
        .collect::<Vec<_>>();

    let (ref_mean, ref_variance, ref_n) = summary_stats(&ref_values)?;
    let (cmp_mean, cmp_variance, cmp_n) = summary_stats(&cmp_values)?;
    let estimate = cmp_mean - ref_mean;
    let se = (ref_variance / ref_n as f64 + cmp_variance / cmp_n as f64).sqrt();
    let test_statistic = if se > 0.0 { estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let ci_lower = estimate - 1.96 * se;
    let ci_upper = estimate + 1.96 * se;
    let ref_se = (ref_variance / ref_n as f64).sqrt();
    let cmp_se = (cmp_variance / cmp_n as f64).sqrt();
    let ref_ci_lower = ref_mean - 1.96 * ref_se;
    let ref_ci_upper = ref_mean + 1.96 * ref_se;
    let cmp_ci_lower = cmp_mean - 1.96 * cmp_se;
    let cmp_ci_upper = cmp_mean + 1.96 * cmp_se;

    Some(ContrastProviderOutput {
        provider_key: "builtin.continuous_between_group".to_string(),
        fields: base_decision_fields(input)
            .into_iter()
            .chain(BTreeMap::from([
                ("n_ref".to_string(), ref_n.to_string()),
                ("n_cmp".to_string(), cmp_n.to_string()),
                ("estimate_ref".to_string(), format!("{:.3}", ref_mean)),
                ("ci_lower_ref".to_string(), format!("{:.3}", ref_ci_lower)),
                ("ci_upper_ref".to_string(), format!("{:.3}", ref_ci_upper)),
                ("estimate_cmp".to_string(), format!("{:.3}", cmp_mean)),
                ("ci_lower_cmp".to_string(), format!("{:.3}", cmp_ci_lower)),
                ("ci_upper_cmp".to_string(), format!("{:.3}", cmp_ci_upper)),
                ("estimate".to_string(), format!("{:.3}", estimate)),
                ("difference".to_string(), format!("{:.3}", estimate)),
                ("standard_error".to_string(), format!("{:.3}", se)),
                (
                    "test_statistic".to_string(),
                    format!("{:.3}", test_statistic),
                ),
                ("p_value".to_string(), format!("{:.4}", p_value)),
                ("ci_lower".to_string(), format!("{:.3}", ci_lower)),
                ("ci_upper".to_string(), format!("{:.3}", ci_upper)),
                ("method".to_string(), input.method_name.clone()),
            ]))
            .collect(),
        diagnostics: Vec::new(),
    })
}

fn compute_paired_continuous_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let subject_id = input.subject_id_variable.as_ref()?;
    let time_variable = input.time_variable.as_ref()?;
    let time_ref = input.time_ref.as_ref()?;
    let time_target = input.time_target.as_ref()?;
    let reference = input.reference_level.as_ref()?;
    let comparator = input.comparator_level.as_ref()?;

    let paired_changes = rows
        .iter()
        .filter_map(|row| {
            let subject = row.get(subject_id)?.clone();
            let group = row.get(&input.group_variable)?.clone();
            let time = row.get(time_variable)?.clone();
            let value = parse_numeric_or_boolish(row.get(&input.analysis_variable)?)?;
            Some((subject, group, time, value))
        })
        .fold(
            HashMap::<(String, String), (Option<f64>, Option<f64>)>::new(),
            |mut acc, (subject, group, time, value)| {
                let entry = acc.entry((subject, group)).or_insert((None, None));
                if &time == time_ref {
                    entry.0 = Some(value);
                } else if &time == time_target {
                    entry.1 = Some(value);
                }
                acc
            },
        );

    let ref_changes = paired_changes
        .iter()
        .filter(|((_, group), _)| group == reference)
        .filter_map(|(_, (baseline, target))| Some(*target.as_ref()? - *baseline.as_ref()?))
        .collect::<Vec<_>>();
    let cmp_changes = paired_changes
        .iter()
        .filter(|((_, group), _)| group == comparator)
        .filter_map(|(_, (baseline, target))| Some(*target.as_ref()? - *baseline.as_ref()?))
        .collect::<Vec<_>>();

    let (ref_mean, ref_variance, ref_n) = summary_stats(&ref_changes)?;
    let (cmp_mean, cmp_variance, cmp_n) = summary_stats(&cmp_changes)?;
    let estimate = cmp_mean - ref_mean;
    let se = (ref_variance / ref_n as f64 + cmp_variance / cmp_n as f64).sqrt();
    let test_statistic = if se > 0.0 { estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let ci_lower = estimate - 1.96 * se;
    let ci_upper = estimate + 1.96 * se;
    let ref_se = (ref_variance / ref_n as f64).sqrt();
    let cmp_se = (cmp_variance / cmp_n as f64).sqrt();
    let ref_ci_lower = ref_mean - 1.96 * ref_se;
    let ref_ci_upper = ref_mean + 1.96 * ref_se;
    let cmp_ci_lower = cmp_mean - 1.96 * cmp_se;
    let cmp_ci_upper = cmp_mean + 1.96 * cmp_se;

    Some(ContrastProviderOutput {
        provider_key: "builtin.continuous_paired_change".to_string(),
        fields: base_decision_fields(input)
            .into_iter()
            .chain(BTreeMap::from([
                ("n_ref".to_string(), ref_n.to_string()),
                ("n_cmp".to_string(), cmp_n.to_string()),
                ("estimate_ref".to_string(), format!("{:.3}", ref_mean)),
                ("ci_lower_ref".to_string(), format!("{:.3}", ref_ci_lower)),
                ("ci_upper_ref".to_string(), format!("{:.3}", ref_ci_upper)),
                ("estimate_cmp".to_string(), format!("{:.3}", cmp_mean)),
                ("ci_lower_cmp".to_string(), format!("{:.3}", cmp_ci_lower)),
                ("ci_upper_cmp".to_string(), format!("{:.3}", cmp_ci_upper)),
                ("estimate".to_string(), format!("{:.3}", estimate)),
                ("difference".to_string(), format!("{:.3}", estimate)),
                ("standard_error".to_string(), format!("{:.3}", se)),
                (
                    "test_statistic".to_string(),
                    format!("{:.3}", test_statistic),
                ),
                ("p_value".to_string(), format!("{:.4}", p_value)),
                ("ci_lower".to_string(), format!("{:.3}", ci_lower)),
                ("ci_upper".to_string(), format!("{:.3}", ci_upper)),
                (
                    "method".to_string(),
                    format!("paired_{}", input.method_name),
                ),
            ]))
            .collect(),
        diagnostics: vec![format!(
            "paired provider 使用 {} / {} 形成 subject-level change。",
            time_ref, time_target
        )],
    })
}

fn compute_binary_effect_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let reference = input.reference_level.as_ref()?;
    let comparator = input.comparator_level.as_ref()?;

    let (ref_success, ref_total) = binary_counts(
        rows,
        &input.group_variable,
        reference,
        &input.analysis_variable,
        input.binary_success_level.as_deref(),
    )?;
    let (cmp_success, cmp_total) = binary_counts(
        rows,
        &input.group_variable,
        comparator,
        &input.analysis_variable,
        input.binary_success_level.as_deref(),
    )?;
    if ref_total == 0 || cmp_total == 0 {
        return None;
    }

    let p_ref = ref_success as f64 / ref_total as f64;
    let p_cmp = cmp_success as f64 / cmp_total as f64;
    let method_family = resolve_binary_method_family(&input.method_name);
    let effect = binary_effect_estimate(
        input.effect_type,
        method_family,
        ref_success,
        ref_total,
        cmp_success,
        cmp_total,
    )?;
    let p_value = match method_family {
        BinaryCiMethodFamily::Exact => fisher_exact_two_sided(
            ref_success,
            ref_total - ref_success,
            cmp_success,
            cmp_total - cmp_success,
        ),
        _ => Some(effect.p_value),
    }?;
    let (ref_ci_lower, ref_ci_upper) = match method_family {
        BinaryCiMethodFamily::Exact => clopper_pearson_interval(ref_success, ref_total, 0.05),
        BinaryCiMethodFamily::Wald => wald_proportion_interval(ref_success, ref_total),
        BinaryCiMethodFamily::Score => wilson_score_interval(ref_success, ref_total),
    };
    let (cmp_ci_lower, cmp_ci_upper) = match method_family {
        BinaryCiMethodFamily::Exact => clopper_pearson_interval(cmp_success, cmp_total, 0.05),
        BinaryCiMethodFamily::Wald => wald_proportion_interval(cmp_success, cmp_total),
        BinaryCiMethodFamily::Score => wilson_score_interval(cmp_success, cmp_total),
    };
    let ref_rate = format!("{} ({:.1}%)", ref_success, p_ref * 100.0);
    let cmp_rate = format!("{} ({:.1}%)", cmp_success, p_cmp * 100.0);
    let mut effect_fields = BTreeMap::new();
    effect_fields.insert(effect.effect_key.to_string(), format!("{:.3}", effect.display_estimate));
    effect_fields.insert("estimate".to_string(), format!("{:.3}", effect.display_estimate));

    Some(ContrastProviderOutput {
        provider_key: "builtin.binary_effect".to_string(),
        fields: base_decision_fields(input)
            .into_iter()
            .chain(effect_fields)
            .chain(BTreeMap::from([
                ("n_ref".to_string(), ref_total.to_string()),
                ("n_cmp".to_string(), cmp_total.to_string()),
                ("estimate_ref".to_string(), ref_rate),
                ("ci_lower_ref".to_string(), format!("{:.3}", ref_ci_lower)),
                ("ci_upper_ref".to_string(), format!("{:.3}", ref_ci_upper)),
                ("estimate_cmp".to_string(), cmp_rate),
                ("ci_lower_cmp".to_string(), format!("{:.3}", cmp_ci_lower)),
                ("ci_upper_cmp".to_string(), format!("{:.3}", cmp_ci_upper)),
                ("standard_error".to_string(), format!("{:.3}", effect.standard_error)),
                (
                    "test_statistic".to_string(),
                    format!("{:.3}", effect.test_statistic),
                ),
                ("p_value".to_string(), format!("{:.4}", p_value)),
                ("ci_lower".to_string(), format!("{:.3}", effect.display_ci_lower)),
                ("ci_upper".to_string(), format!("{:.3}", effect.display_ci_upper)),
                ("method".to_string(), effect.method_label),
            ]))
            .collect(),
        diagnostics: binary_effect_diagnostics(input, method_family),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BinaryCiMethodFamily {
    Score,
    Exact,
    Wald,
}

#[derive(Debug, Clone)]
struct BinaryEffectEstimate {
    display_estimate: f64,
    display_ci_lower: f64,
    display_ci_upper: f64,
    standard_error: f64,
    test_statistic: f64,
    p_value: f64,
    method_label: String,
    effect_key: &'static str,
}

fn resolve_binary_method_family(method_name: &str) -> BinaryCiMethodFamily {
    let normalized = method_name.trim().to_ascii_lowercase();
    if normalized.contains("exact") || normalized.contains("fisher") {
        BinaryCiMethodFamily::Exact
    } else if normalized.contains("wald") || normalized == "logistic" {
        BinaryCiMethodFamily::Wald
    } else {
        BinaryCiMethodFamily::Score
    }
}

fn binary_effect_estimate(
    effect_type: ContrastEffectType,
    method_family: BinaryCiMethodFamily,
    ref_success: usize,
    ref_total: usize,
    cmp_success: usize,
    cmp_total: usize,
) -> Option<BinaryEffectEstimate> {
    match effect_type {
        ContrastEffectType::RiskRatio => binary_ratio_effect(
            "risk_ratio",
            "ratio",
            method_family,
            ref_success,
            ref_total,
            cmp_success,
            cmp_total,
        ),
        ContrastEffectType::OddsRatio => binary_ratio_effect(
            "odds_ratio",
            "odds_ratio",
            method_family,
            ref_success,
            ref_total,
            cmp_success,
            cmp_total,
        ),
        _ => binary_risk_difference_effect(
            method_family,
            ref_success,
            ref_total,
            cmp_success,
            cmp_total,
        ),
    }
}

fn binary_risk_difference_effect(
    method_family: BinaryCiMethodFamily,
    ref_success: usize,
    ref_total: usize,
    cmp_success: usize,
    cmp_total: usize,
) -> Option<BinaryEffectEstimate> {
    let p_ref = ref_success as f64 / ref_total as f64;
    let p_cmp = cmp_success as f64 / cmp_total as f64;
    let estimate = p_cmp - p_ref;
    let se = ((p_cmp * (1.0 - p_cmp) / cmp_total as f64)
        + (p_ref * (1.0 - p_ref) / ref_total as f64))
        .sqrt();
    let test_statistic = if se > 0.0 { estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let (ci_lower, ci_upper, method_label) = match method_family {
        BinaryCiMethodFamily::Score => {
            let (cmp_l, cmp_u) = wilson_score_interval(cmp_success, cmp_total);
            let (ref_l, ref_u) = wilson_score_interval(ref_success, ref_total);
            (
                estimate - ((p_cmp - cmp_l).powi(2) + (ref_u - p_ref).powi(2)).sqrt(),
                estimate + ((cmp_u - p_cmp).powi(2) + (p_ref - ref_l).powi(2)).sqrt(),
                "risk_difference_score_newcombe",
            )
        }
        BinaryCiMethodFamily::Exact => {
            let (cmp_l, cmp_u) = clopper_pearson_interval(cmp_success, cmp_total, 0.05);
            let (ref_l, ref_u) = clopper_pearson_interval(ref_success, ref_total, 0.05);
            (
                estimate - ((p_cmp - cmp_l).powi(2) + (ref_u - p_ref).powi(2)).sqrt(),
                estimate + ((cmp_u - p_cmp).powi(2) + (p_ref - ref_l).powi(2)).sqrt(),
                "risk_difference_exact_hybrid",
            )
        }
        BinaryCiMethodFamily::Wald => (
            estimate - 1.96 * se,
            estimate + 1.96 * se,
            "risk_difference_wald",
        ),
    };

    Some(BinaryEffectEstimate {
        display_estimate: estimate,
        display_ci_lower: ci_lower.clamp(-1.0, 1.0),
        display_ci_upper: ci_upper.clamp(-1.0, 1.0),
        standard_error: se,
        test_statistic,
        p_value,
        method_label: method_label.to_string(),
        effect_key: "estimate",
    })
}

fn binary_ratio_effect(
    effect_name: &str,
    effect_key: &'static str,
    method_family: BinaryCiMethodFamily,
    ref_success: usize,
    ref_total: usize,
    cmp_success: usize,
    cmp_total: usize,
) -> Option<BinaryEffectEstimate> {
    let ref_failure = ref_total - ref_success;
    let cmp_failure = cmp_total - cmp_success;
    let needs_correction =
        ref_success == 0 || cmp_success == 0 || ref_failure == 0 || cmp_failure == 0;
    let correction = if needs_correction { 0.5 } else { 0.0 };
    let rs = ref_success as f64 + correction;
    let rt = ref_total as f64 + 2.0 * correction;
    let cs = cmp_success as f64 + correction;
    let ct = cmp_total as f64 + 2.0 * correction;
    let rf = (ref_total - ref_success) as f64 + correction;
    let cf = (cmp_total - cmp_success) as f64 + correction;

    let (log_estimate, se) = if effect_name == "odds_ratio" {
        let odds_ratio = (cs * rf) / (cf * rs);
        let se = (1.0 / cs + 1.0 / cf + 1.0 / rs + 1.0 / rf).sqrt();
        (odds_ratio.ln(), se)
    } else {
        let risk_ratio = (cs / ct) / (rs / rt);
        let se = (1.0 / cs - 1.0 / ct + 1.0 / rs - 1.0 / rt).sqrt();
        (risk_ratio.ln(), se)
    };
    let test_statistic = if se > 0.0 { log_estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let method_suffix = match method_family {
        BinaryCiMethodFamily::Score => "score_log",
        BinaryCiMethodFamily::Exact => "exact_hybrid_log",
        BinaryCiMethodFamily::Wald => "wald_log",
    };
    Some(BinaryEffectEstimate {
        display_estimate: log_estimate.exp(),
        display_ci_lower: (log_estimate - 1.96 * se).exp(),
        display_ci_upper: (log_estimate + 1.96 * se).exp(),
        standard_error: se,
        test_statistic,
        p_value,
        method_label: format!("{effect_name}_{method_suffix}"),
        effect_key,
    })
}

fn binary_effect_diagnostics(
    _input: &ContrastProviderInput,
    method_family: BinaryCiMethodFamily,
) -> Vec<String> {
    let mut diagnostics = Vec::new();
    if matches!(method_family, BinaryCiMethodFamily::Wald) {
        diagnostics.push(
            "Wald CI 对小样本或极端响应率可能覆盖不足；confirmatory responder contrast 建议显式使用 score 或 exact。"
                .to_string(),
        );
    }
    diagnostics
}

fn wald_proportion_interval(success: usize, total: usize) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let p = success as f64 / total as f64;
    let se = (p * (1.0 - p) / total as f64).sqrt();
    ((p - 1.96 * se).clamp(0.0, 1.0), (p + 1.96 * se).clamp(0.0, 1.0))
}

fn wilson_score_interval(success: usize, total: usize) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let z = 1.96_f64;
    let n = total as f64;
    let p = success as f64 / n;
    let z2 = z * z;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let half_width = z
        * ((p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt())
        / denominator;
    ((center - half_width).clamp(0.0, 1.0), (center + half_width).clamp(0.0, 1.0))
}

fn clopper_pearson_interval(success: usize, total: usize, alpha: f64) -> (f64, f64) {
    if total == 0 {
        return (0.0, 0.0);
    }
    let lower = if success == 0 {
        0.0
    } else {
        invert_binomial_tail(success, total, 1.0 - alpha / 2.0, true)
    };
    let upper = if success == total {
        1.0
    } else {
        invert_binomial_tail(success, total, alpha / 2.0, false)
    };
    (lower.clamp(0.0, 1.0), upper.clamp(0.0, 1.0))
}

fn invert_binomial_tail(success: usize, total: usize, target: f64, lower_tail: bool) -> f64 {
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        let value = if lower_tail {
            binomial_cdf(success - 1, total, mid)
        } else {
            binomial_cdf(success, total, mid)
        };
        if lower_tail {
            if value > target {
                lo = mid;
            } else {
                hi = mid;
            }
        } else if value > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) / 2.0
}

fn binomial_cdf(k: usize, n: usize, p: f64) -> f64 {
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return if k >= n { 1.0 } else { 0.0 };
    }
    let log_q = (1.0 - p).ln();
    let log_p = p.ln();
    (0..=k.min(n))
        .map(|i| log_combination(n, i) + i as f64 * log_p + (n - i) as f64 * log_q)
        .map(f64::exp)
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

fn fisher_exact_two_sided(a: usize, b: usize, c: usize, d: usize) -> Option<f64> {
    let row1 = a + b;
    let row2 = c + d;
    let col1 = a + c;
    let total = row1 + row2;
    let min_a = col1.saturating_sub(row2);
    let max_a = col1.min(row1);
    let observed = hypergeometric_probability(a, row1, col1, total)?;
    let p = (min_a..=max_a)
        .filter_map(|candidate| hypergeometric_probability(candidate, row1, col1, total))
        .filter(|probability| *probability <= observed + 1e-12)
        .sum::<f64>()
        .clamp(0.0, 1.0);
    Some(p)
}

fn hypergeometric_probability(a: usize, row1: usize, col1: usize, total: usize) -> Option<f64> {
    if a > row1 || a > col1 || row1 > total || col1 > total {
        return None;
    }
    Some(
        (log_combination(col1, a)
            + log_combination(total - col1, row1 - a)
            - log_combination(total, row1))
        .exp(),
    )
}

fn log_combination(n: usize, k: usize) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    log_factorial(n) - log_factorial(k) - log_factorial(n - k)
}

fn log_factorial(n: usize) -> f64 {
    (1..=n).map(|value| (value as f64).ln()).sum()
}

fn compute_categorical_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let reference = input.reference_level.as_ref()?;
    let comparator = input.comparator_level.as_ref()?;

    let mut level_counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut ref_total = 0usize;
    let mut cmp_total = 0usize;
    for row in rows {
        let group = row.get(&input.group_variable)?;
        let category = row.get(&input.analysis_variable)?.clone();
        let entry = level_counts.entry(category).or_insert((0, 0));
        if group == reference {
            entry.0 += 1;
            ref_total += 1;
        } else if group == comparator {
            entry.1 += 1;
            cmp_total += 1;
        }
    }
    if ref_total == 0 || cmp_total == 0 || level_counts.is_empty() {
        return None;
    }

    let grand_total = (ref_total + cmp_total) as f64;
    let mut chi_square = 0.0;
    for (ref_count, cmp_count) in level_counts.values() {
        let row_total = (*ref_count + *cmp_count) as f64;
        let expected_ref = row_total * ref_total as f64 / grand_total;
        let expected_cmp = row_total * cmp_total as f64 / grand_total;
        if expected_ref > 0.0 {
            chi_square += (*ref_count as f64 - expected_ref).powi(2) / expected_ref;
        }
        if expected_cmp > 0.0 {
            chi_square += (*cmp_count as f64 - expected_cmp).powi(2) / expected_cmp;
        }
    }
    let df = level_counts.len().saturating_sub(1);
    let p_value = (-0.5 * chi_square).exp().clamp(0.0, 1.0);

    Some(ContrastProviderOutput {
        provider_key: "builtin.categorical_distribution".to_string(),
        fields: base_decision_fields(input).into_iter().chain(BTreeMap::from([
            ("n_ref".to_string(), ref_total.to_string()),
            ("n_cmp".to_string(), cmp_total.to_string()),
            ("estimate_ref".to_string(), format!("N={ref_total}")),
            ("estimate_cmp".to_string(), format!("N={cmp_total}")),
            (
                "estimate".to_string(),
                level_counts
                    .keys()
                    .next()
                    .cloned()
                    .unwrap_or_else(|| "category_distribution".to_string()),
            ),
            ("test_statistic".to_string(), format!("{:.3}", chi_square)),
            ("degrees_of_freedom".to_string(), df.to_string()),
            ("p_value".to_string(), format!("{:.4}", p_value)),
            ("method".to_string(), "chi_square".to_string()),
        ])).collect(),
        diagnostics: vec![
            "categorical provider 当前主要返回分布检验统计量与 P 值；若需 category-specific effect，应再进入 binary/responder contrast。"
                .to_string(),
        ],
    })
}

fn compute_trend_output(
    input: &ContrastProviderInput,
    rows: &[&RowRef],
) -> Option<ContrastProviderOutput> {
    let explicit_score = input.score_variable.as_ref();
    let score_map = ordered_score_map(rows, &input.group_variable);

    let pairs = rows
        .iter()
        .filter_map(|row| {
            let y = parse_numeric_or_boolish(row.get(&input.analysis_variable)?)?;
            let x = if let Some(score_variable) = explicit_score {
                row.get(score_variable)
                    .and_then(|value| value.parse::<f64>().ok())
            } else {
                row.get(&input.group_variable)
                    .and_then(|value| score_map.get(value).copied())
            }?;
            Some((x, y))
        })
        .collect::<Vec<_>>();

    if pairs.len() < 3 {
        return None;
    }

    let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / pairs.len() as f64;
    let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / pairs.len() as f64;
    let sxx = pairs.iter().map(|(x, _)| (x - mean_x).powi(2)).sum::<f64>();
    if sxx <= 0.0 {
        return None;
    }
    let sxy = pairs
        .iter()
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum::<f64>();
    let slope = sxy / sxx;
    let intercept = mean_y - slope * mean_x;
    let sse = pairs
        .iter()
        .map(|(x, y)| {
            let fitted = intercept + slope * x;
            (y - fitted).powi(2)
        })
        .sum::<f64>();
    let mse = sse / (pairs.len() as f64 - 2.0);
    let se = (mse / sxx).sqrt();
    let test_statistic = if se > 0.0 { slope / se } else { 0.0 };
    let p_value = two_sided_p_from_z(test_statistic.abs());
    let ci_lower = slope - 1.96 * se;
    let ci_upper = slope + 1.96 * se;

    Some(ContrastProviderOutput {
        provider_key: "builtin.trend_test".to_string(),
        fields: base_decision_fields(input)
            .into_iter()
            .chain(BTreeMap::from([
                ("estimate".to_string(), format!("{:.3}", slope)),
                (
                    "test_statistic".to_string(),
                    format!("{:.3}", test_statistic),
                ),
                ("standard_error".to_string(), format!("{:.3}", se)),
                ("p_value".to_string(), format!("{:.4}", p_value)),
                ("ci_lower".to_string(), format!("{:.3}", ci_lower)),
                ("ci_upper".to_string(), format!("{:.3}", ci_upper)),
                ("method".to_string(), "trend_test".to_string()),
            ]))
            .collect(),
        diagnostics: vec![if explicit_score.is_some() {
            "trend provider 使用显式 score variable。".to_string()
        } else {
            "trend provider 回退到 group domain/observed level 顺序。".to_string()
        }],
    })
}

fn base_decision_fields(input: &ContrastProviderInput) -> BTreeMap<String, String> {
    let mut fields = BTreeMap::new();
    if let Some(value) = input.decision_margin.clone() {
        fields.insert("margin".to_string(), value);
    }
    if let Some(value) = input.decision_margin_lower.clone() {
        fields.insert("margin_lower".to_string(), value);
    }
    if let Some(value) = input.decision_margin_upper.clone() {
        fields.insert("margin_upper".to_string(), value);
    }
    fields
}

fn summary_stats(values: &[f64]) -> Option<(f64, f64, usize)> {
    let stats = describe_numeric_values(values)?;
    if stats.n < 2 {
        return None;
    }

    Some((stats.mean, stats.sample_variance, stats.n))
}

fn binary_counts(
    rows: &[&RowRef],
    group_variable: &str,
    group_level: &str,
    response_variable: &str,
    success_level: Option<&str>,
) -> Option<(usize, usize)> {
    let mut success = 0usize;
    let mut total = 0usize;
    for row in rows {
        if row
            .get(group_variable)
            .is_some_and(|value| value == group_level)
        {
            let numeric = parse_binary_value(row.get(response_variable)?, success_level)?;
            if numeric >= 0.5 {
                success += 1;
            }
            total += 1;
        }
    }
    Some((success, total))
}

fn ordered_score_map(rows: &[&RowRef], group_variable: &str) -> HashMap<String, f64> {
    let mut levels = rows
        .iter()
        .filter_map(|row| row.get(group_variable).cloned())
        .collect::<Vec<_>>();
    levels.sort();
    levels.dedup();
    levels
        .into_iter()
        .enumerate()
        .map(|(index, level)| (level, index as f64))
        .collect()
}

fn resolve_subject_id_variable(rows: &[RowRef]) -> Option<String> {
    let headers = rows.first()?.keys().cloned().collect::<Vec<_>>();
    ["USUBJID", "SUBJID", "SUBJECT_ID", "PATIENT_ID"]
        .iter()
        .find(|candidate| headers.iter().any(|header| header == **candidate))
        .map(|value| (*value).to_string())
}

fn values_are_numeric(rows: &[&RowRef], analysis_variable: &str) -> bool {
    rows.iter()
        .filter_map(|row| row.get(analysis_variable))
        .take(5)
        .all(|value| value.parse::<f64>().is_ok())
}

fn values_are_binary(
    rows: &[&RowRef],
    analysis_variable: &str,
    success_level: Option<&str>,
) -> bool {
    if success_level.is_some() {
        return rows
            .iter()
            .filter_map(|row| row.get(analysis_variable))
            .take(20)
            .all(|value| parse_binary_value(value, success_level).is_some());
    }
    let observed = rows
        .iter()
        .filter_map(|row| row.get(analysis_variable))
        .take(20)
        .map(|value| value.trim().to_ascii_uppercase())
        .collect::<Vec<_>>();
    !observed.is_empty()
        && observed.iter().all(|value| {
            matches!(
                value.as_str(),
                "0" | "1"
                    | "Y"
                    | "N"
                    | "YES"
                    | "NO"
                    | "TRUE"
                    | "FALSE"
                    | "RESPONDER"
                    | "NONRESPONDER"
            )
        })
}

fn parse_binary_value(value: &str, success_level: Option<&str>) -> Option<f64> {
    if let Some(success_level) = success_level {
        return Some((value == success_level) as u8 as f64);
    }
    parse_numeric_or_boolish(value)
}

fn parse_rows(csv_text: &str) -> Result<Vec<RowRef>, String> {
    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(Cursor::new(csv_text.as_bytes()));
    let headers = reader
        .headers()
        .map_err(|error| format!("无法解析 contrast raw data CSV: {error}"))?
        .clone();

    let mut rows = Vec::new();
    for record in reader.records() {
        let record =
            record.map_err(|error| format!("无法读取 contrast raw data CSV 行: {error}"))?;
        let mut row = BTreeMap::new();
        for (header, value) in headers.iter().zip(record.iter()) {
            row.insert(header.to_string(), value.to_string());
        }
        rows.push(row);
    }
    Ok(rows)
}

fn apply_filters<'a>(
    rows: &'a [RowRef],
    filters: &[crate::intent::common::FilterExprWithOrigin],
) -> Vec<&'a RowRef> {
    if filters.is_empty() {
        return rows.iter().collect();
    }

    rows.iter()
        .filter(|row| filters.iter().all(|filter| eval_filter(row, &filter.value)))
        .collect()
}

fn eval_filter(row: &RowRef, expr: &FilterExpr) -> bool {
    match expr {
        FilterExpr::Identifier(identifier) => row
            .get(&identifier.value)
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false),
        FilterExpr::Literal(LiteralValue::String { value, .. }) => !value.is_empty(),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.parse::<f64>().is_ok(),
        FilterExpr::Comparison {
            left, op, right, ..
        } => {
            let left_value = resolve_filter_value(row, left);
            let right_value = resolve_filter_value(row, right);
            compare_filter_values(&left_value, &right_value, *op)
        }
        FilterExpr::Not { expr, .. } => !eval_filter(row, expr),
        FilterExpr::Logical {
            left, op, right, ..
        } => match op {
            LogicalOp::And => eval_filter(row, left) && eval_filter(row, right),
            LogicalOp::Or => eval_filter(row, left) || eval_filter(row, right),
        },
    }
}

fn resolve_filter_value(row: &RowRef, expr: &FilterExpr) -> String {
    match expr {
        FilterExpr::Identifier(identifier) => {
            row.get(&identifier.value).cloned().unwrap_or_default()
        }
        FilterExpr::Literal(LiteralValue::String { value, .. }) => value.clone(),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.clone(),
        FilterExpr::Comparison { .. } | FilterExpr::Not { .. } | FilterExpr::Logical { .. } => {
            eval_filter(row, expr).to_string()
        }
    }
}

fn compare_filter_values(left: &str, right: &str, op: ComparisonOp) -> bool {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left_number), Ok(right_number)) => match op {
            ComparisonOp::Eq => left_number == right_number,
            ComparisonOp::NotEq => left_number != right_number,
            ComparisonOp::Gt => left_number > right_number,
            ComparisonOp::Gte => left_number >= right_number,
            ComparisonOp::Lt => left_number < right_number,
            ComparisonOp::Lte => left_number <= right_number,
        },
        _ => match op {
            ComparisonOp::Eq => left == right,
            ComparisonOp::NotEq => left != right,
            ComparisonOp::Gt => left > right,
            ComparisonOp::Gte => left >= right,
            ComparisonOp::Lt => left < right,
            ComparisonOp::Lte => left <= right,
        },
    }
}

fn parse_numeric_or_boolish(value: &str) -> Option<f64> {
    if let Ok(number) = value.parse::<f64>() {
        Some(number)
    } else {
        match value.trim().to_ascii_uppercase().as_str() {
            "Y" | "YES" | "TRUE" | "RESPONDER" => Some(1.0),
            "N" | "NO" | "FALSE" | "NONRESPONDER" => Some(0.0),
            _ => None,
        }
    }
}

fn two_sided_p_from_z(z: f64) -> f64 {
    let p_one_side = 1.0 - normal_cdf(z);
    (2.0 * p_one_side).clamp(0.0, 1.0)
}

fn normal_cdf(value: f64) -> f64 {
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let x = value.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let erf = 1.0 - (((((a5 * t + a4) * t + a3) * t + a2) * t + a1) * t * (-x * x).exp());
    0.5 * (1.0 + sign * erf)
}
