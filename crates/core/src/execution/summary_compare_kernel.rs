use std::collections::BTreeMap;

use crate::execution::stat_kernel::describe_numeric_values;

pub type RowRef = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq)]
pub struct SummaryCompareResult {
    pub statistic_label: String,
    pub statistic_value: f64,
    pub p_value: f64,
    pub method_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContinuousAutoRuleSettings<'a> {
    pub normality_rule: &'a str,
    pub normality_alpha: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CategoricalAutoRuleSettings {
    pub expected_count_threshold: f64,
    pub sparse_cell_ratio_threshold: f64,
    pub small_sample_total_threshold: usize,
}

pub fn compare_continuous_two_group(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    reference_level: &str,
    comparator_level: &str,
    method_name: &str,
    auto_rule_settings: Option<ContinuousAutoRuleSettings<'_>>,
) -> Option<SummaryCompareResult> {
    let reference_values = numeric_group_values(rows, analysis_variable, group_variable, reference_level);
    let comparator_values =
        numeric_group_values(rows, analysis_variable, group_variable, comparator_level);

    let resolved_method_name = resolve_continuous_method(
        method_name,
        &reference_values,
        &comparator_values,
        auto_rule_settings,
    );

    match resolved_method_name {
        "wilcoxon" => wilcoxon_rank_sum(&reference_values, &comparator_values),
        _ => t_test_like(&reference_values, &comparator_values),
    }
    .map(|(statistic_label, statistic_value, p_value, resolved_method_name)| SummaryCompareResult {
        statistic_label: statistic_label.to_string(),
        statistic_value,
        p_value,
        method_name: resolved_method_name.to_string(),
    })
}

pub fn compare_categorical_two_group(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    reference_level: &str,
    comparator_level: &str,
    method_name: &str,
    auto_rule_settings: Option<CategoricalAutoRuleSettings>,
) -> Option<SummaryCompareResult> {
    let contingency = build_contingency_table(
        rows,
        analysis_variable,
        group_variable,
        reference_level,
        comparator_level,
    )?;

    let resolved_method_name = resolve_categorical_method(method_name, &contingency, auto_rule_settings);
    match resolved_method_name {
        "fisher" => fisher_exact_like(&contingency).map(|p_value| SummaryCompareResult {
            statistic_label: "fisher".to_string(),
            statistic_value: 0.0,
            p_value,
            method_name: "fisher".to_string(),
        }),
        _ => chi_square_like(&contingency).map(|(statistic_value, p_value)| SummaryCompareResult {
            statistic_label: "chi_square".to_string(),
            statistic_value,
            p_value,
            method_name: resolved_method_name.to_string(),
        }),
    }
}

pub fn compare_ordinal_two_group(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    reference_level: &str,
    comparator_level: &str,
    method_name: &str,
) -> Option<SummaryCompareResult> {
    let level_order = ordinal_level_order(rows, analysis_variable)?;
    let reference_scores = ordinal_group_scores(
        rows,
        analysis_variable,
        group_variable,
        reference_level,
        &level_order,
    );
    let comparator_scores = ordinal_group_scores(
        rows,
        analysis_variable,
        group_variable,
        comparator_level,
        &level_order,
    );

    match resolve_ordinal_method(method_name) {
        "chi_square" => {
            compare_categorical_two_group(
                rows,
                analysis_variable,
                group_variable,
                reference_level,
                comparator_level,
                "chi_square",
                None,
            )
        }
        _ => wilcoxon_rank_sum(&reference_scores, &comparator_scores).map(
            |(statistic_label, statistic_value, p_value, resolved_method_name)| SummaryCompareResult {
                statistic_label: statistic_label.to_string(),
                statistic_value,
                p_value,
                method_name: resolved_method_name.to_string(),
            },
        ),
    }
}

fn resolve_continuous_method<'a>(
    method_name: &'a str,
    reference_values: &[f64],
    comparator_values: &[f64],
    auto_rule_settings: Option<ContinuousAutoRuleSettings<'_>>,
) -> &'a str {
    match method_name {
        "wilcoxon" => "wilcoxon",
        "auto" | "" => {
            let settings = auto_rule_settings.unwrap_or(ContinuousAutoRuleSettings {
                normality_rule: "jarque_bera",
                normality_alpha: 0.05,
            });
            if should_use_nonparametric(reference_values, comparator_values, settings) {
                "wilcoxon"
            } else {
                "t_test"
            }
        }
        "t_test" => "t_test",
        _ => "t_test",
    }
}

fn resolve_categorical_method<'a>(
    method_name: &'a str,
    contingency: &[(usize, usize)],
    auto_rule_settings: Option<CategoricalAutoRuleSettings>,
) -> &'a str {
    match method_name {
        "fisher" => "fisher",
        "auto" | "" => {
            let settings = auto_rule_settings.unwrap_or(CategoricalAutoRuleSettings {
                expected_count_threshold: 5.0,
                sparse_cell_ratio_threshold: 0.2,
                small_sample_total_threshold: 40,
            });
            if should_use_fisher(contingency, settings) {
                "fisher"
            } else {
                "chi_square"
            }
        }
        "chi_square" => "chi_square",
        other => other,
    }
}

fn resolve_ordinal_method(method_name: &str) -> &str {
    match method_name {
        "chi_square" => "chi_square",
        "auto" | "wilcoxon" | "" => "wilcoxon",
        other => other,
    }
}

fn numeric_group_values(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    group_level: &str,
) -> Vec<f64> {
    rows.iter()
        .filter(|row| row.get(group_variable).is_some_and(|value| value == group_level))
        .filter_map(|row| row.get(analysis_variable))
        .filter_map(|value| value.parse::<f64>().ok())
        .collect()
}

fn ordinal_level_order(rows: &[&RowRef], analysis_variable: &str) -> Option<BTreeMap<String, usize>> {
    // 第一阶段先用观测 level 的稳定排序近似 ordinal 顺序。
    // 后续如果 compile/render 能拿到 metadata codelist 顺序，再把这里升级成正式来源。
    let mut levels = rows
        .iter()
        .filter_map(|row| row.get(analysis_variable).cloned())
        .collect::<Vec<_>>();
    levels.sort();
    levels.dedup();
    if levels.is_empty() {
        return None;
    }

    Some(
        levels
            .into_iter()
            .enumerate()
            .map(|(index, level)| (level, index + 1))
            .collect(),
    )
}

fn ordinal_group_scores(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    group_level: &str,
    level_order: &BTreeMap<String, usize>,
) -> Vec<f64> {
    rows.iter()
        .filter(|row| row.get(group_variable).is_some_and(|value| value == group_level))
        .filter_map(|row| row.get(analysis_variable))
        .filter_map(|value| level_order.get(value).copied())
        .map(|order| order as f64)
        .collect()
}

fn should_use_nonparametric(
    reference_values: &[f64],
    comparator_values: &[f64],
    settings: ContinuousAutoRuleSettings<'_>,
) -> bool {
    match settings.normality_rule {
        "skip_test" => false,
        _ => {
            let pooled = reference_values
                .iter()
                .chain(comparator_values.iter())
                .copied()
                .collect::<Vec<_>>();
            !passes_normality_probe(&pooled, settings.normality_alpha)
        }
    }
}

fn passes_normality_probe(values: &[f64], alpha: f64) -> bool {
    if values.len() < 3 {
        return false;
    }
    let Some(stats) = describe_numeric_values(values) else {
        return false;
    };
    let sd = stats.sample_variance.sqrt();
    if sd <= f64::EPSILON {
        return false;
    }
    let n = values.len() as f64;
    let skewness = values
        .iter()
        .map(|value| ((value - stats.mean) / sd).powi(3))
        .sum::<f64>()
        / n;
    let kurtosis = values
        .iter()
        .map(|value| ((value - stats.mean) / sd).powi(4))
        .sum::<f64>()
        / n;
    let jb = n / 6.0 * (skewness.powi(2) + 0.25 * (kurtosis - 3.0).powi(2));
    let p_value = (-0.5 * jb).exp().clamp(0.0, 1.0);
    p_value >= alpha
}

fn should_use_fisher(table: &[(usize, usize)], settings: CategoricalAutoRuleSettings) -> bool {
    let total_n = table.iter().map(|(left, right)| left + right).sum::<usize>();
    if total_n < settings.small_sample_total_threshold {
        return true;
    }

    let expected_counts = expected_counts(table);
    if expected_counts.is_empty() {
        return false;
    }

    let sparse_cells = expected_counts
        .iter()
        .filter(|value| **value < settings.expected_count_threshold)
        .count();
    let sparse_ratio = sparse_cells as f64 / expected_counts.len() as f64;

    sparse_cells > 0 && sparse_ratio >= settings.sparse_cell_ratio_threshold
        || expected_counts
            .iter()
            .any(|value| *value < settings.expected_count_threshold)
}

fn expected_counts(table: &[(usize, usize)]) -> Vec<f64> {
    let reference_total = table.iter().map(|(reference_count, _)| *reference_count).sum::<usize>();
    let comparator_total = table.iter().map(|(_, comparator_count)| *comparator_count).sum::<usize>();
    let total = reference_total + comparator_total;
    if total == 0 {
        return Vec::new();
    }

    table.iter()
        .flat_map(|(reference_count, comparator_count)| {
            let row_total = reference_count + comparator_count;
            if row_total == 0 {
                return vec![0.0, 0.0];
            }
            vec![
                row_total as f64 * reference_total as f64 / total as f64,
                row_total as f64 * comparator_total as f64 / total as f64,
            ]
        })
        .collect()
}

fn t_test_like(reference_values: &[f64], comparator_values: &[f64]) -> Option<(&'static str, f64, f64, &'static str)> {
    let reference_stats = describe_numeric_values(reference_values)?;
    let comparator_stats = describe_numeric_values(comparator_values)?;
    if reference_stats.n < 2 || comparator_stats.n < 2 {
        return None;
    }

    let estimate = comparator_stats.mean - reference_stats.mean;
    let se = (reference_stats.sample_variance / reference_stats.n as f64
        + comparator_stats.sample_variance / comparator_stats.n as f64)
        .sqrt();
    let statistic_value = if se > 0.0 { estimate / se } else { 0.0 };
    let p_value = two_sided_p_from_z(statistic_value.abs());
    Some(("t", statistic_value, p_value, "t_test"))
}

fn wilcoxon_rank_sum(
    reference_values: &[f64],
    comparator_values: &[f64],
) -> Option<(&'static str, f64, f64, &'static str)> {
    if reference_values.is_empty() || comparator_values.is_empty() {
        return None;
    }

    let mut pooled = reference_values
        .iter()
        .copied()
        .map(|value| (value, true))
        .chain(comparator_values.iter().copied().map(|value| (value, false)))
        .collect::<Vec<_>>();
    pooled.sort_by(|left, right| left.0.partial_cmp(&right.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut rank_sum_reference = 0.0;
    for (index, (_, is_reference)) in pooled.iter().enumerate() {
        if *is_reference {
            rank_sum_reference += index as f64 + 1.0;
        }
    }

    let n1 = reference_values.len() as f64;
    let n2 = comparator_values.len() as f64;
    let u1 = rank_sum_reference - n1 * (n1 + 1.0) / 2.0;
    let mean_u = n1 * n2 / 2.0;
    let sd_u = (n1 * n2 * (n1 + n2 + 1.0) / 12.0).sqrt();
    let statistic_value = if sd_u > 0.0 { (u1 - mean_u) / sd_u } else { 0.0 };
    let p_value = two_sided_p_from_z(statistic_value.abs());
    Some(("z", statistic_value, p_value, "wilcoxon"))
}

fn build_contingency_table(
    rows: &[&RowRef],
    analysis_variable: &str,
    group_variable: &str,
    reference_level: &str,
    comparator_level: &str,
) -> Option<Vec<(usize, usize)>> {
    let mut levels = rows
        .iter()
        .filter_map(|row| row.get(analysis_variable).cloned())
        .collect::<Vec<_>>();
    levels.sort();
    levels.dedup();
    if levels.is_empty() {
        return None;
    }

    let table = levels
        .iter()
        .map(|level| {
            let reference_count = rows
                .iter()
                .filter(|row| {
                    row.get(group_variable).is_some_and(|value| value == reference_level)
                        && row.get(analysis_variable).is_some_and(|value| value == level)
                })
                .count();
            let comparator_count = rows
                .iter()
                .filter(|row| {
                    row.get(group_variable).is_some_and(|value| value == comparator_level)
                        && row.get(analysis_variable).is_some_and(|value| value == level)
                })
                .count();
            (reference_count, comparator_count)
        })
        .collect::<Vec<_>>();

    Some(table)
}

fn chi_square_like(table: &[(usize, usize)]) -> Option<(f64, f64)> {
    if table.is_empty() {
        return None;
    }

    let reference_total = table.iter().map(|(reference_count, _)| *reference_count).sum::<usize>();
    let comparator_total = table.iter().map(|(_, comparator_count)| *comparator_count).sum::<usize>();
    let total = reference_total + comparator_total;
    if reference_total == 0 || comparator_total == 0 || total == 0 {
        return None;
    }

    let mut chi_square = 0.0;
    for (reference_count, comparator_count) in table {
        let row_total = reference_count + comparator_count;
        if row_total == 0 {
            continue;
        }

        let expected_reference = row_total as f64 * reference_total as f64 / total as f64;
        let expected_comparator = row_total as f64 * comparator_total as f64 / total as f64;
        if expected_reference > 0.0 {
            chi_square += (*reference_count as f64 - expected_reference).powi(2) / expected_reference;
        }
        if expected_comparator > 0.0 {
            chi_square += (*comparator_count as f64 - expected_comparator).powi(2) / expected_comparator;
        }
    }

    let p_value = (-0.5 * chi_square).exp().clamp(0.0, 1.0);
    Some((chi_square, p_value))
}

fn fisher_exact_like(table: &[(usize, usize)]) -> Option<f64> {
    if table.len() != 2 {
        return chi_square_like(table).map(|(_, p_value)| p_value);
    }
    let a = table[0].0;
    let b = table[0].1;
    let c = table[1].0;
    let d = table[1].1;
    let row1 = a + b;
    let row2 = c + d;
    let col1 = a + c;
    let total = row1 + row2;
    if total == 0 {
        return None;
    }
    let min_a = col1.saturating_sub(row2);
    let max_a = row1.min(col1);
    let observed = hypergeometric_probability(a, row1, row2, col1, total)?;
    let mut p_two_sided = 0.0;
    for candidate_a in min_a..=max_a {
        if let Some(probability) =
            hypergeometric_probability(candidate_a, row1, row2, col1, total)
        {
            if probability <= observed + 1e-12 {
                p_two_sided += probability;
            }
        }
    }
    Some(p_two_sided.clamp(0.0, 1.0))
}

fn hypergeometric_probability(
    a: usize,
    row1: usize,
    row2: usize,
    col1: usize,
    total: usize,
) -> Option<f64> {
    let log_prob = log_combination(row1, a)?
        + log_combination(row2, col1.saturating_sub(a))?
        - log_combination(total, col1)?;
    Some(log_prob.exp())
}

fn log_combination(n: usize, k: usize) -> Option<f64> {
    if k > n {
        return None;
    }
    let k = k.min(n - k);
    let mut value = 0.0;
    for index in 0..k {
        value += ((n - index) as f64).ln() - ((index + 1) as f64).ln();
    }
    Some(value)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_rows() -> Vec<RowRef> {
        vec![
            BTreeMap::from([
                ("TRT01A".to_string(), "A".to_string()),
                ("AGE".to_string(), "34".to_string()),
                ("SEX".to_string(), "Male".to_string()),
                ("AVALCAT".to_string(), "Low".to_string()),
            ]),
            BTreeMap::from([
                ("TRT01A".to_string(), "A".to_string()),
                ("AGE".to_string(), "42".to_string()),
                ("SEX".to_string(), "Female".to_string()),
                ("AVALCAT".to_string(), "Low".to_string()),
            ]),
            BTreeMap::from([
                ("TRT01A".to_string(), "B".to_string()),
                ("AGE".to_string(), "51".to_string()),
                ("SEX".to_string(), "Male".to_string()),
                ("AVALCAT".to_string(), "High".to_string()),
            ]),
            BTreeMap::from([
                ("TRT01A".to_string(), "B".to_string()),
                ("AGE".to_string(), "47".to_string()),
                ("SEX".to_string(), "Female".to_string()),
                ("AVALCAT".to_string(), "Medium".to_string()),
            ]),
        ]
    }

    #[test]
    fn compares_continuous_two_group_with_auto_route() {
        let rows = demo_rows();
        let row_refs = rows.iter().collect::<Vec<_>>();
        let result = compare_continuous_two_group(
            &row_refs,
            "AGE",
            "TRT01A",
            "A",
            "B",
            "auto",
            Some(ContinuousAutoRuleSettings {
                normality_rule: "skip_test",
                normality_alpha: 0.05,
            }),
        )
        .expect("result");

        assert_eq!(result.method_name, "t_test");
        assert_eq!(result.statistic_label, "t");
        assert!(result.p_value < 0.05);
    }

    #[test]
    fn compares_ordinal_two_group_with_auto_route() {
        let rows = demo_rows();
        let row_refs = rows.iter().collect::<Vec<_>>();
        let result =
            compare_ordinal_two_group(&row_refs, "AVALCAT", "TRT01A", "A", "B", "auto")
                .expect("result");

        assert_eq!(result.method_name, "wilcoxon");
        assert_eq!(result.statistic_label, "z");
    }
}
