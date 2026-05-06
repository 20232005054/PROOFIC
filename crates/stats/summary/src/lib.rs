//! 统计描述方法包。
//!
//! 这里承接 TableOut 和 FigureOut 都会复用的描述统计 executor。包边界按浏览器
//! lazy-load 设计，保持轻量、常用、低依赖；模型和平滑预测不放在这里。

use report_shared::{
    AtomValue, Diagnostic, ExecutionLocation, ExecutionResultContract, LoadingHint, PluginFamily,
    PluginManifest, PluginRuntimeKind, ResultAtom, ResultAtomBundle, ResultAtomComponent,
    ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use std::collections::BTreeMap;
use thiserror::Error;

pub const PACKAGE_KEY: &str = "stats-summary";
pub const MEAN_KEY: &str = "summary.mean";
pub const MEAN_SE_KEY: &str = "summary.mean_se";
pub const MEAN_CI_KEY: &str = "summary.mean_ci";
pub const MEDIAN_Q1Q3_KEY: &str = "summary.median_q1q3";
pub const COUNT_KEY: &str = "summary.count";
pub const BASELINE_KEY: &str = "summary.baseline";
pub const COMPARE_KEY: &str = "summary.compare";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryRequest {
    pub observations: Vec<SummaryObservation>,
    pub ci_level: Option<f64>,
    pub denominator: Option<usize>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineSummaryRequest {
    pub observations: Vec<BaselineObservation>,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineObservation {
    pub variable: String,
    pub group: String,
    pub value_number: Option<f64>,
    pub value_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryCompareRequest {
    pub observations: Vec<BaselineObservation>,
    pub variable: String,
    pub value_type: SummaryCompareValueType,
    pub group_levels: Vec<String>,
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default)]
    pub primary_row: bool,
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryCompareValueType {
    Continuous,
    Categorical,
    Ordinal,
    Boolean,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
struct SummaryCompareResult {
    method_name: String,
    statistic_label: String,
    statistic_value: f64,
    p_value: f64,
    effect_size: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryObservation {
    pub value: Option<f64>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
}

#[derive(Debug, Clone, PartialEq)]
struct SummaryGroup {
    dimensions: Vec<ResultAtomDimension>,
    values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
struct DescriptiveSummary {
    n: usize,
    mean: Option<f64>,
    sd: Option<f64>,
    se: Option<f64>,
    ci95: Option<(f64, f64)>,
    median: Option<f64>,
    q1: Option<f64>,
    q3: Option<f64>,
    min: Option<f64>,
    max: Option<f64>,
    whisker_low: Option<f64>,
    whisker_high: Option<f64>,
    outliers: Vec<f64>,
}

#[derive(Debug, Error, PartialEq)]
pub enum SummaryError {
    #[error("{method} invalid ci_level")]
    InvalidCiLevel { method: &'static str },
    #[error("{method} failed to construct t distribution")]
    InvalidDistribution { method: &'static str },
}

pub fn manifests() -> Vec<PluginManifest> {
    vec![
        manifest(MEAN_KEY, vec!["n", "mean"]),
        manifest(MEAN_SE_KEY, vec!["n", "mean", "se"]),
        manifest(MEAN_CI_KEY, vec!["n", "mean", "se", "ci95"]),
        manifest(
            MEDIAN_Q1Q3_KEY,
            vec![
                "n",
                "median",
                "q1",
                "q3",
                "whisker_low",
                "whisker_high",
                "outlier",
            ],
        ),
        manifest(COUNT_KEY, vec!["n", "n_pct"]),
        manifest(BASELINE_KEY, vec!["summary_value"]),
        manifest(
            COMPARE_KEY,
            vec!["p_value", "effect_size", "method", "statistic"],
        ),
    ]
}

pub fn execute_method(method_key: &str, request_json: &str) -> ResultAtomBundle {
    if method_key == BASELINE_KEY {
        return match serde_json::from_str::<BaselineSummaryRequest>(request_json) {
            Ok(request) => execute_baseline_summary(request),
            Err(error) => ResultAtomBundle {
                plugin_key: method_key.to_string(),
                atoms: Vec::new(),
                diagnostics: vec![Diagnostic::error(
                    "stats.baseline.invalid_request",
                    format!("无法解析基线表统计请求 JSON: {error}"),
                )],
            },
        };
    }
    if method_key == COMPARE_KEY {
        return match serde_json::from_str::<SummaryCompareRequest>(request_json) {
            Ok(request) => execute_summary_compare(request),
            Err(error) => ResultAtomBundle {
                plugin_key: method_key.to_string(),
                atoms: Vec::new(),
                diagnostics: vec![Diagnostic::error(
                    "stats.compare.invalid_request",
                    format!("无法解析单因素比较请求 JSON: {error}"),
                )],
            },
        };
    }

    match serde_json::from_str::<SummaryRequest>(request_json) {
        Ok(request) => execute_summary_method(method_key, request),
        Err(error) => ResultAtomBundle {
            plugin_key: method_key.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.summary.invalid_request",
                format!("无法解析统计描述请求 JSON: {error}"),
            )],
        },
    }
}

pub fn execute_summary_method(method_key: &str, request: SummaryRequest) -> ResultAtomBundle {
    if !is_supported_method(method_key) {
        return ResultAtomBundle {
            plugin_key: method_key.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.summary.method.unsupported",
                format!("不支持的统计描述方法: {method_key}"),
            )],
        };
    }

    let mut atoms = Vec::new();
    for group in group_observations(&request.observations) {
        match summarize_group(method_key, &group.values, request.ci_level) {
            Ok(summary) => atoms.extend(summary_atoms(method_key, &summary, &group, &request)),
            Err(error) => {
                return ResultAtomBundle {
                    plugin_key: method_key.to_string(),
                    atoms: Vec::new(),
                    diagnostics: vec![Diagnostic::error(
                        "stats.summary.compute_failed",
                        error.to_string(),
                    )],
                };
            }
        }
    }

    ResultAtomBundle {
        plugin_key: method_key.to_string(),
        atoms,
        diagnostics: Vec::new(),
    }
}

fn execute_baseline_summary(request: BaselineSummaryRequest) -> ResultAtomBundle {
    let Some(contract) = request.result_contract.as_ref() else {
        return ResultAtomBundle {
            plugin_key: BASELINE_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.baseline.missing_contract",
                "summary.baseline requires an execution result contract.",
            )],
        };
    };
    let baseline_row_id = contract
        .dimensions
        .iter()
        .find(|dimension| dimension.key == "baseline_row_id")
        .map(|dimension| dimension.value.as_str());
    let group_dimension = contract
        .dimensions
        .iter()
        .find(|dimension| dimension.key != "baseline_row_id");
    let Some(row_id) = baseline_row_id else {
        return ResultAtomBundle {
            plugin_key: BASELINE_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.baseline.missing_row",
                "summary.baseline requires baseline_row_id dimension.",
            )],
        };
    };
    let Some((variable, row_kind, row_value)) = parse_baseline_row_id(row_id) else {
        return ResultAtomBundle {
            plugin_key: BASELINE_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.baseline.invalid_row",
                format!("Invalid baseline_row_id: {row_id}"),
            )],
        };
    };
    let values = request
        .observations
        .iter()
        .filter(|observation| observation.variable == variable)
        .filter(|observation| {
            group_dimension.is_none_or(|dimension| {
                dimension.value == "Overall" || observation.group == dimension.value
            })
        })
        .collect::<Vec<_>>();
    let text = match row_kind {
        "variable" => String::new(),
        "stat" => baseline_stat_text(row_value, &values),
        "level" => baseline_level_text(row_value, &values),
        _ => "NA".to_string(),
    };

    ResultAtomBundle {
        plugin_key: BASELINE_KEY.to_string(),
        atoms: vec![ResultAtom {
            atom_id: atom_id(
                &contract.semantic_unit_id,
                "summary_value",
                &contract.dimensions,
            ),
            semantic_unit_id: contract.semantic_unit_id.clone(),
            metric_key: "summary_value".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Text(text),
            components: Vec::new(),
            unit: None,
            dimensions: contract.dimensions.clone(),
            provenance_refs: Vec::new(),
        }],
        diagnostics: Vec::new(),
    }
}

fn execute_summary_compare(request: SummaryCompareRequest) -> ResultAtomBundle {
    let Some(contract) = request.result_contract.as_ref() else {
        return ResultAtomBundle {
            plugin_key: COMPARE_KEY.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.compare.missing_contract",
                "summary.compare requires an execution result contract.",
            )],
        };
    };

    if !request.primary_row {
        return ResultAtomBundle {
            plugin_key: COMPARE_KEY.to_string(),
            atoms: blank_compare_atoms(contract),
            diagnostics: Vec::new(),
        };
    }

    let Some(result) = compare_baseline_variable(&request) else {
        return ResultAtomBundle {
            plugin_key: COMPARE_KEY.to_string(),
            atoms: missing_compare_atoms(contract),
            diagnostics: vec![Diagnostic::warning(
                "stats.compare.insufficient_data",
                format!(
                    "summary.compare cannot compute a p-value for {} with the available groups.",
                    request.variable
                ),
            )],
        };
    };

    let mut atoms = vec![inference_number_atom(
        &contract.semantic_unit_id,
        "p_value",
        result.p_value,
        &contract.dimensions,
    )];
    if let Some(effect_size) = result.effect_size {
        atoms.push(inference_number_atom(
            &contract.semantic_unit_id,
            "effect_size",
            effect_size,
            &contract.dimensions,
        ));
    }
    atoms.push(text_atom(
        &contract.semantic_unit_id,
        "method",
        &result.method_name,
        &contract.dimensions,
    ));
    atoms.push(text_atom(
        &contract.semantic_unit_id,
        "statistic",
        &format!("{}={:.3}", result.statistic_label, result.statistic_value),
        &contract.dimensions,
    ));

    ResultAtomBundle {
        plugin_key: COMPARE_KEY.to_string(),
        atoms,
        diagnostics: Vec::new(),
    }
}

fn blank_compare_atoms(contract: &ExecutionResultContract) -> Vec<ResultAtom> {
    compare_contract_metrics(contract)
        .into_iter()
        .map(|metric| {
            text_atom(
                &contract.semantic_unit_id,
                &metric,
                "",
                &contract.dimensions,
            )
        })
        .collect()
}

fn missing_compare_atoms(contract: &ExecutionResultContract) -> Vec<ResultAtom> {
    compare_contract_metrics(contract)
        .into_iter()
        .map(|metric| {
            text_atom(
                &contract.semantic_unit_id,
                &metric,
                "NA",
                &contract.dimensions,
            )
        })
        .collect()
}

fn compare_contract_metrics(contract: &ExecutionResultContract) -> Vec<String> {
    if contract.metrics.is_empty() {
        strings(&["p_value", "method", "statistic"])
    } else {
        contract.metrics.clone()
    }
}

fn compare_baseline_variable(request: &SummaryCompareRequest) -> Option<SummaryCompareResult> {
    let group_levels = observed_group_levels(request);
    if group_levels.len() < 2 {
        return None;
    }

    match request.value_type {
        SummaryCompareValueType::Continuous => compare_continuous(request, &group_levels),
        SummaryCompareValueType::Ordinal => compare_ordinal(request, &group_levels),
        SummaryCompareValueType::Categorical | SummaryCompareValueType::Boolean => {
            compare_categorical(request, &group_levels)
        }
        SummaryCompareValueType::Unknown => None,
    }
}

fn observed_group_levels(request: &SummaryCompareRequest) -> Vec<String> {
    let mut levels = request
        .group_levels
        .iter()
        .filter(|level| level.as_str() != "Overall")
        .filter(|level| {
            request
                .observations
                .iter()
                .any(|observation| observation.group == **level)
        })
        .cloned()
        .collect::<Vec<_>>();
    levels.dedup();
    levels
}

fn compare_continuous(
    request: &SummaryCompareRequest,
    group_levels: &[String],
) -> Option<SummaryCompareResult> {
    let groups = group_levels
        .iter()
        .map(|group| numeric_values_for_group(&request.observations, group))
        .collect::<Vec<_>>();
    if groups.iter().any(|values| values.len() < 2) {
        return None;
    }

    if groups.len() == 2 {
        let left = summarize_group(MEAN_CI_KEY, &groups[0], Some(0.95)).ok()?;
        let right = summarize_group(MEAN_CI_KEY, &groups[1], Some(0.95)).ok()?;
        let se = (left.sd?.powi(2) / left.n as f64 + right.sd?.powi(2) / right.n as f64).sqrt();
        let statistic = if se > 0.0 {
            (right.mean? - left.mean?) / se
        } else {
            0.0
        };
        let p_value = two_sided_normal_p(statistic.abs())?;
        let pooled_sd = pooled_sd(&groups[0], &groups[1])?;
        let effect_size = if pooled_sd > 0.0 {
            Some((right.mean? - left.mean?) / pooled_sd)
        } else {
            Some(0.0)
        };
        return Some(SummaryCompareResult {
            method_name: "t_test".to_string(),
            statistic_label: "t".to_string(),
            statistic_value: statistic,
            p_value,
            effect_size,
        });
    }

    let (f_value, p_value, eta_squared) = anova_one_way(&groups)?;
    Some(SummaryCompareResult {
        method_name: "anova".to_string(),
        statistic_label: "f".to_string(),
        statistic_value: f_value,
        p_value,
        effect_size: Some(eta_squared),
    })
}

fn compare_categorical(
    request: &SummaryCompareRequest,
    group_levels: &[String],
) -> Option<SummaryCompareResult> {
    let levels = categorical_levels(request);
    let table = contingency_table(&request.observations, group_levels, &levels);
    if table.is_empty() || table.iter().flatten().sum::<usize>() == 0 {
        return None;
    }
    if group_levels.len() == 2 && levels.len() == 2 && should_use_fisher(&table) {
        let p_value = fisher_2x2(&table)?;
        return Some(SummaryCompareResult {
            method_name: "fisher_exact".to_string(),
            statistic_label: "fisher".to_string(),
            statistic_value: 0.0,
            p_value,
            effect_size: phi_coefficient(&table),
        });
    }

    let (chi_square, p_value, cramers_v) = chi_square_test(&table)?;
    Some(SummaryCompareResult {
        method_name: "chi_square".to_string(),
        statistic_label: "chi_square".to_string(),
        statistic_value: chi_square,
        p_value,
        effect_size: Some(cramers_v),
    })
}

fn compare_ordinal(
    request: &SummaryCompareRequest,
    group_levels: &[String],
) -> Option<SummaryCompareResult> {
    let levels = categorical_levels(request);
    if levels.is_empty() {
        return None;
    }
    let scores = request
        .observations
        .iter()
        .filter_map(|observation| {
            let value = observation.value_text.as_ref()?;
            let score = levels.iter().position(|level| level == value)? + 1;
            Some((observation.group.clone(), score as f64))
        })
        .collect::<Vec<_>>();
    let groups = group_levels
        .iter()
        .map(|group| {
            scores
                .iter()
                .filter(|(candidate_group, _)| candidate_group == group)
                .map(|(_, score)| *score)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    if groups.len() == 2 {
        let (z, p_value, rank_biserial) = wilcoxon_rank_sum(&groups[0], &groups[1])?;
        return Some(SummaryCompareResult {
            method_name: "wilcoxon_rank_sum".to_string(),
            statistic_label: "z".to_string(),
            statistic_value: z,
            p_value,
            effect_size: Some(rank_biserial),
        });
    }

    let (h, p_value, epsilon_squared) = kruskal_wallis(&groups)?;
    Some(SummaryCompareResult {
        method_name: "kruskal_wallis".to_string(),
        statistic_label: "h".to_string(),
        statistic_value: h,
        p_value,
        effect_size: Some(epsilon_squared),
    })
}

fn parse_baseline_row_id(row_id: &str) -> Option<(&str, &str, &str)> {
    let mut parts = row_id.splitn(3, ':');
    let variable = parts.next()?;
    let row_kind = parts.next()?;
    let row_value = parts.next().unwrap_or("");
    Some((variable, row_kind, row_value))
}

fn baseline_stat_text(stat: &str, observations: &[&BaselineObservation]) -> String {
    let mut values = observations
        .iter()
        .filter_map(|observation| observation.value_number)
        .filter(|value| value.is_finite())
        .collect::<Vec<_>>();
    values.sort_by(f64::total_cmp);
    let summary = summarize_group(MEAN_CI_KEY, &values, Some(0.95));
    let Ok(summary) = summary else {
        return "NA".to_string();
    };
    match stat {
        "n" => summary.n.to_string(),
        "mean_sd" => match (summary.mean, summary.sd) {
            (Some(mean), Some(sd)) => format!("{mean:.1} ({sd:.1})"),
            (Some(mean), None) => format!("{mean:.1} (NA)"),
            _ => "NA".to_string(),
        },
        "median_q1q3" => match (summary.median, summary.q1, summary.q3) {
            (Some(median), Some(q1), Some(q3)) => format!("{median:.1} ({q1:.1}, {q3:.1})"),
            _ => "NA".to_string(),
        },
        "min_max" => match (values.first(), values.last()) {
            (Some(min), Some(max)) => format!("{min:.1}, {max:.1}"),
            _ => "NA".to_string(),
        },
        _ => "NA".to_string(),
    }
}

fn baseline_level_text(level: &str, observations: &[&BaselineObservation]) -> String {
    let denominator = observations
        .iter()
        .filter(|observation| observation.value_text.is_some())
        .count();
    let count = observations
        .iter()
        .filter(|observation| observation.value_text.as_deref() == Some(level))
        .count();
    format_n_pct(count, Some(denominator))
}

fn numeric_values_for_group(observations: &[BaselineObservation], group: &str) -> Vec<f64> {
    observations
        .iter()
        .filter(|observation| observation.group == group)
        .filter_map(|observation| observation.value_number)
        .filter(|value| value.is_finite())
        .collect()
}

fn categorical_levels(request: &SummaryCompareRequest) -> Vec<String> {
    if !request.levels.is_empty() {
        return request.levels.clone();
    }
    let mut levels = request
        .observations
        .iter()
        .filter_map(|observation| observation.value_text.clone())
        .collect::<Vec<_>>();
    levels.sort();
    levels.dedup();
    levels
}

fn contingency_table(
    observations: &[BaselineObservation],
    group_levels: &[String],
    levels: &[String],
) -> Vec<Vec<usize>> {
    levels
        .iter()
        .map(|level| {
            group_levels
                .iter()
                .map(|group| {
                    observations
                        .iter()
                        .filter(|observation| {
                            observation.group == *group
                                && observation.value_text.as_deref() == Some(level.as_str())
                        })
                        .count()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn should_use_fisher(table: &[Vec<usize>]) -> bool {
    if table.len() != 2 || table.iter().any(|row| row.len() != 2) {
        return false;
    }
    let total = table.iter().flatten().sum::<usize>();
    total < 40 || expected_counts(table).iter().any(|value| *value < 5.0)
}

fn expected_counts(table: &[Vec<usize>]) -> Vec<f64> {
    let row_totals = table
        .iter()
        .map(|row| row.iter().sum::<usize>())
        .collect::<Vec<_>>();
    let column_count = table.first().map(Vec::len).unwrap_or(0);
    let column_totals = (0..column_count)
        .map(|column| table.iter().map(|row| row[column]).sum::<usize>())
        .collect::<Vec<_>>();
    let total = row_totals.iter().sum::<usize>();
    if total == 0 {
        return Vec::new();
    }
    row_totals
        .iter()
        .flat_map(|row_total| {
            column_totals
                .iter()
                .map(|column_total| (*row_total as f64 * *column_total as f64) / total as f64)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn chi_square_test(table: &[Vec<usize>]) -> Option<(f64, f64, f64)> {
    let row_count = table.len();
    let column_count = table.first().map(Vec::len).unwrap_or(0);
    if row_count < 2 || column_count < 2 || table.iter().any(|row| row.len() != column_count) {
        return None;
    }
    let row_totals = table
        .iter()
        .map(|row| row.iter().sum::<usize>())
        .collect::<Vec<_>>();
    let column_totals = (0..column_count)
        .map(|column| table.iter().map(|row| row[column]).sum::<usize>())
        .collect::<Vec<_>>();
    let total = row_totals.iter().sum::<usize>();
    if total == 0 {
        return None;
    }
    let mut statistic = 0.0;
    for (row_index, row) in table.iter().enumerate() {
        for (column_index, observed) in row.iter().enumerate() {
            let expected =
                row_totals[row_index] as f64 * column_totals[column_index] as f64 / total as f64;
            if expected > 0.0 {
                statistic += (*observed as f64 - expected).powi(2) / expected;
            }
        }
    }
    let df = ((row_count - 1) * (column_count - 1)) as f64;
    let distribution = ChiSquared::new(df).ok()?;
    let p_value = (1.0 - distribution.cdf(statistic)).clamp(0.0, 1.0);
    let min_dimension = row_count.min(column_count).saturating_sub(1) as f64;
    let cramers_v = if min_dimension > 0.0 {
        (statistic / (total as f64 * min_dimension)).sqrt()
    } else {
        0.0
    };
    Some((statistic, p_value, cramers_v))
}

fn fisher_2x2(table: &[Vec<usize>]) -> Option<f64> {
    let a = *table.first()?.first()?;
    let b = *table.first()?.get(1)?;
    let c = *table.get(1)?.first()?;
    let d = *table.get(1)?.get(1)?;
    let row1 = a + b;
    let row2 = c + d;
    let col1 = a + c;
    let total = row1 + row2;
    if total == 0 {
        return None;
    }
    let observed = hypergeometric_probability(a, row1, row2, col1, total)?;
    let min_a = col1.saturating_sub(row2);
    let max_a = row1.min(col1);
    let mut p_value = 0.0;
    for candidate in min_a..=max_a {
        if let Some(probability) = hypergeometric_probability(candidate, row1, row2, col1, total) {
            if probability <= observed + 1e-12 {
                p_value += probability;
            }
        }
    }
    Some(p_value.clamp(0.0, 1.0))
}

fn hypergeometric_probability(
    a: usize,
    row1: usize,
    row2: usize,
    col1: usize,
    total: usize,
) -> Option<f64> {
    let log_probability = log_combination(row1, a)?
        + log_combination(row2, col1.saturating_sub(a))?
        - log_combination(total, col1)?;
    Some(log_probability.exp())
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

fn phi_coefficient(table: &[Vec<usize>]) -> Option<f64> {
    let a = *table.first()?.first()? as f64;
    let b = *table.first()?.get(1)? as f64;
    let c = *table.get(1)?.first()? as f64;
    let d = *table.get(1)?.get(1)? as f64;
    let denominator = ((a + b) * (c + d) * (a + c) * (b + d)).sqrt();
    Some(if denominator > 0.0 {
        ((a * d - b * c) / denominator).abs()
    } else {
        0.0
    })
}

fn anova_one_way(groups: &[Vec<f64>]) -> Option<(f64, f64, f64)> {
    let total_n = groups.iter().map(Vec::len).sum::<usize>();
    if groups.len() < 2 || total_n <= groups.len() {
        return None;
    }
    let grand_mean = groups.iter().flatten().sum::<f64>() / total_n as f64;
    let mut between = 0.0;
    let mut within = 0.0;
    for group in groups {
        if group.is_empty() {
            return None;
        }
        let mean = group.iter().sum::<f64>() / group.len() as f64;
        between += group.len() as f64 * (mean - grand_mean).powi(2);
        within += group
            .iter()
            .map(|value| (value - mean).powi(2))
            .sum::<f64>();
    }
    let df_between = (groups.len() - 1) as f64;
    let df_within = (total_n - groups.len()) as f64;
    if df_within <= 0.0 {
        return None;
    }
    let f_value = (between / df_between) / (within / df_within);
    let distribution = FisherSnedecor::new(df_between, df_within).ok()?;
    let p_value = (1.0 - distribution.cdf(f_value)).clamp(0.0, 1.0);
    let eta_squared = if between + within > 0.0 {
        between / (between + within)
    } else {
        0.0
    };
    Some((f_value, p_value, eta_squared))
}

fn pooled_sd(left: &[f64], right: &[f64]) -> Option<f64> {
    if left.len() < 2 || right.len() < 2 {
        return None;
    }
    let left_summary = summarize_group(MEAN_CI_KEY, left, Some(0.95)).ok()?;
    let right_summary = summarize_group(MEAN_CI_KEY, right, Some(0.95)).ok()?;
    let numerator = (left.len() - 1) as f64 * left_summary.sd?.powi(2)
        + (right.len() - 1) as f64 * right_summary.sd?.powi(2);
    let denominator = (left.len() + right.len() - 2) as f64;
    Some((numerator / denominator).sqrt())
}

fn wilcoxon_rank_sum(left: &[f64], right: &[f64]) -> Option<(f64, f64, f64)> {
    if left.is_empty() || right.is_empty() {
        return None;
    }
    let mut pooled = left
        .iter()
        .copied()
        .map(|value| (value, true))
        .chain(right.iter().copied().map(|value| (value, false)))
        .collect::<Vec<_>>();
    pooled.sort_by(|left, right| left.0.total_cmp(&right.0));
    let mut rank_sum_left = 0.0;
    for (index, (_, is_left)) in pooled.iter().enumerate() {
        if *is_left {
            rank_sum_left += index as f64 + 1.0;
        }
    }
    let n1 = left.len() as f64;
    let n2 = right.len() as f64;
    let u1 = rank_sum_left - n1 * (n1 + 1.0) / 2.0;
    let mean_u = n1 * n2 / 2.0;
    let sd_u = (n1 * n2 * (n1 + n2 + 1.0) / 12.0).sqrt();
    let z = if sd_u > 0.0 {
        (u1 - mean_u) / sd_u
    } else {
        0.0
    };
    let p_value = two_sided_normal_p(z.abs())?;
    let rank_biserial = (1.0 - (2.0 * u1 / (n1 * n2))).abs();
    Some((z, p_value, rank_biserial))
}

fn kruskal_wallis(groups: &[Vec<f64>]) -> Option<(f64, f64, f64)> {
    if groups.len() < 2 || groups.iter().any(Vec::is_empty) {
        return None;
    }
    let mut pooled = Vec::new();
    for (group_index, group) in groups.iter().enumerate() {
        for value in group {
            pooled.push((*value, group_index));
        }
    }
    pooled.sort_by(|left, right| left.0.total_cmp(&right.0));
    let n = pooled.len() as f64;
    let mut rank_sums = vec![0.0; groups.len()];
    for (index, (_, group_index)) in pooled.iter().enumerate() {
        rank_sums[*group_index] += index as f64 + 1.0;
    }
    let h = 12.0 / (n * (n + 1.0))
        * rank_sums
            .iter()
            .zip(groups.iter())
            .map(|(rank_sum, group)| rank_sum.powi(2) / group.len() as f64)
            .sum::<f64>()
        - 3.0 * (n + 1.0);
    let df = (groups.len() - 1) as f64;
    let distribution = ChiSquared::new(df).ok()?;
    let p_value = (1.0 - distribution.cdf(h)).clamp(0.0, 1.0);
    let epsilon_squared = if n > groups.len() as f64 {
        (h - groups.len() as f64 + 1.0).max(0.0) / (n - groups.len() as f64)
    } else {
        0.0
    };
    Some((h, p_value, epsilon_squared))
}

fn two_sided_normal_p(z: f64) -> Option<f64> {
    let distribution = Normal::new(0.0, 1.0).ok()?;
    Some((2.0 * (1.0 - distribution.cdf(z))).clamp(0.0, 1.0))
}

fn group_observations(observations: &[SummaryObservation]) -> Vec<SummaryGroup> {
    let mut groups: BTreeMap<String, SummaryGroup> = BTreeMap::new();
    for observation in observations {
        let dimensions = normalize_dimensions(&observation.dimensions);
        let key = dimension_key(&dimensions);
        let group = groups.entry(key).or_insert_with(|| SummaryGroup {
            dimensions,
            values: Vec::new(),
        });
        if let Some(value) = observation.value {
            if value.is_finite() {
                group.values.push(value);
            }
        }
    }

    if groups.is_empty() {
        vec![SummaryGroup {
            dimensions: Vec::new(),
            values: Vec::new(),
        }]
    } else {
        groups.into_values().collect()
    }
}

fn summarize_group(
    method: &str,
    values: &[f64],
    ci_level: Option<f64>,
) -> Result<DescriptiveSummary, SummaryError> {
    let n = values.len();
    let mean = (!values.is_empty()).then(|| values.iter().sum::<f64>() / n as f64);
    let sd = mean.and_then(|mean| sample_sd(values, mean));
    let se = sd.map(|sd| sd / (n as f64).sqrt());
    let ci95 = match (method, mean, se) {
        (MEAN_CI_KEY, Some(mean), Some(se)) => {
            Some(mean_ci(MEAN_CI_KEY, mean, se, n, ci_level.unwrap_or(0.95))?)
        }
        _ => None,
    };
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = (!sorted.is_empty()).then(|| quantile(&sorted, 0.5));
    let q1 = (!sorted.is_empty()).then(|| quantile(&sorted, 0.25));
    let q3 = (!sorted.is_empty()).then(|| quantile(&sorted, 0.75));
    let min = sorted.first().copied();
    let max = sorted.last().copied();
    let (whisker_low, whisker_high, outliers) = match (q1, q3) {
        (Some(q1), Some(q3)) => tukey_whiskers_and_outliers(&sorted, q1, q3),
        _ => (None, None, Vec::new()),
    };

    Ok(DescriptiveSummary {
        n,
        mean,
        sd,
        se,
        ci95,
        median,
        q1,
        q3,
        min,
        max,
        whisker_low,
        whisker_high,
        outliers,
    })
}

fn mean_ci(
    method: &'static str,
    mean: f64,
    se: f64,
    n: usize,
    ci_level: f64,
) -> Result<(f64, f64), SummaryError> {
    if !(0.0 < ci_level && ci_level < 1.0) {
        return Err(SummaryError::InvalidCiLevel { method });
    }
    if n < 2 || !se.is_finite() {
        return Ok((f64::NAN, f64::NAN));
    }

    let df = (n as f64) - 1.0;
    let distribution =
        StudentsT::new(0.0, 1.0, df).map_err(|_| SummaryError::InvalidDistribution { method })?;
    let alpha = 1.0 - ci_level;
    let tcrit = distribution.inverse_cdf(1.0 - alpha / 2.0);
    Ok((mean - tcrit * se, mean + tcrit * se))
}

fn sample_sd(values: &[f64], mean: f64) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let sum_squares = values
        .iter()
        .map(|value| {
            let diff = value - mean;
            diff * diff
        })
        .sum::<f64>();
    Some((sum_squares / ((values.len() as f64) - 1.0)).sqrt())
}

fn quantile(sorted_values: &[f64], probability: f64) -> f64 {
    if sorted_values.len() == 1 {
        return sorted_values[0];
    }
    let position = probability * ((sorted_values.len() - 1) as f64);
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    if lower == upper {
        sorted_values[lower]
    } else {
        let weight = position - lower as f64;
        sorted_values[lower] * (1.0 - weight) + sorted_values[upper] * weight
    }
}

fn tukey_whiskers_and_outliers(
    sorted_values: &[f64],
    q1: f64,
    q3: f64,
) -> (Option<f64>, Option<f64>, Vec<f64>) {
    if sorted_values.is_empty() {
        return (None, None, Vec::new());
    }

    let iqr = q3 - q1;
    let lower_fence = q1 - 1.5 * iqr;
    let upper_fence = q3 + 1.5 * iqr;
    let mut non_outliers = Vec::new();
    let mut outliers = Vec::new();

    for value in sorted_values {
        if *value < lower_fence || *value > upper_fence {
            outliers.push(*value);
        } else {
            non_outliers.push(*value);
        }
    }

    let whisker_low = non_outliers.first().copied().or(Some(q1));
    let whisker_high = non_outliers.last().copied().or(Some(q3));
    (whisker_low, whisker_high, outliers)
}

fn summary_atoms(
    method_key: &str,
    summary: &DescriptiveSummary,
    group: &SummaryGroup,
    request: &SummaryRequest,
) -> Vec<ResultAtom> {
    let semantic_unit_id = request
        .result_contract
        .as_ref()
        .map(|contract| contract.semantic_unit_id.as_str())
        .unwrap_or("summary");
    let metrics = request
        .result_contract
        .as_ref()
        .map(|contract| contract.metrics.clone())
        .unwrap_or_else(|| default_metrics(method_key));
    let dimensions = merged_dimensions(request.result_contract.as_ref(), &group.dimensions);
    let mut atoms = Vec::new();

    for metric in metrics {
        match metric.as_str() {
            "n" => atoms.push(number_atom(
                semantic_unit_id,
                "n",
                summary.n as f64,
                &dimensions,
            )),
            "n_pct" => atoms.push(text_atom(
                semantic_unit_id,
                "n_pct",
                &format_n_pct(summary.n, request.denominator),
                &dimensions,
            )),
            "mean" => push_optional_number(
                &mut atoms,
                semantic_unit_id,
                "mean",
                summary.mean,
                &dimensions,
            ),
            "mean_sd" => {
                if let (Some(mean), Some(sd)) = (summary.mean, summary.sd) {
                    atoms.push(text_atom(
                        semantic_unit_id,
                        "mean_sd",
                        &format!("{mean:.3} ({sd:.3})"),
                        &dimensions,
                    ));
                }
            }
            "sd" => {
                push_optional_number(&mut atoms, semantic_unit_id, "sd", summary.sd, &dimensions)
            }
            "se" => {
                push_optional_number(&mut atoms, semantic_unit_id, "se", summary.se, &dimensions)
            }
            "median" => push_optional_number(
                &mut atoms,
                semantic_unit_id,
                "median",
                summary.median,
                &dimensions,
            ),
            "median_q1q3" => {
                if let (Some(median), Some(q1), Some(q3)) = (summary.median, summary.q1, summary.q3)
                {
                    atoms.push(text_atom(
                        semantic_unit_id,
                        "median_q1q3",
                        &format!("{median:.3} ({q1:.3}, {q3:.3})"),
                        &dimensions,
                    ));
                }
            }
            "q1" => {
                push_optional_number(&mut atoms, semantic_unit_id, "q1", summary.q1, &dimensions)
            }
            "q3" => {
                push_optional_number(&mut atoms, semantic_unit_id, "q3", summary.q3, &dimensions)
            }
            "whisker_low" => push_optional_number(
                &mut atoms,
                semantic_unit_id,
                "whisker_low",
                summary.whisker_low,
                &dimensions,
            ),
            "whisker_high" => push_optional_number(
                &mut atoms,
                semantic_unit_id,
                "whisker_high",
                summary.whisker_high,
                &dimensions,
            ),
            "min_max" => {
                if let (Some(min), Some(max)) = (summary.min, summary.max) {
                    atoms.push(text_atom(
                        semantic_unit_id,
                        "min_max",
                        &format!("{min:.3}, {max:.3}"),
                        &dimensions,
                    ));
                }
            }
            "outlier" => {
                for (index, value) in summary.outliers.iter().enumerate() {
                    let mut outlier_dimensions = dimensions.to_vec();
                    outlier_dimensions.push(ResultAtomDimension {
                        key: "outlier_index".to_string(),
                        value: index.to_string(),
                    });
                    atoms.push(number_atom(
                        semantic_unit_id,
                        "outlier",
                        *value,
                        &normalize_dimensions(&outlier_dimensions),
                    ));
                }
            }
            "ci95" => {
                if let Some((lower, upper)) = summary.ci95 {
                    if lower.is_finite() && upper.is_finite() {
                        atoms.push(interval_atom(
                            semantic_unit_id,
                            "ci95",
                            lower,
                            upper,
                            &dimensions,
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    atoms
}

fn number_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: f64,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Descriptive,
        value: AtomValue::Number(value),
        components: Vec::new(),
        unit: None,
        dimensions: dimensions.to_vec(),
        provenance_refs: Vec::new(),
    }
}

fn inference_number_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: f64,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Inference,
        value: AtomValue::Number(value),
        components: Vec::new(),
        unit: None,
        dimensions: dimensions.to_vec(),
        provenance_refs: Vec::new(),
    }
}

fn text_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    value: &str,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Descriptive,
        value: AtomValue::Text(value.to_string()),
        components: Vec::new(),
        unit: None,
        dimensions: dimensions.to_vec(),
        provenance_refs: Vec::new(),
    }
}

fn format_n_pct(n: usize, denominator: Option<usize>) -> String {
    match denominator {
        Some(denominator) if denominator > 0 => {
            let percent = (n as f64 / denominator as f64) * 100.0;
            format!("{n} ({percent:.1}%)")
        }
        _ => format!("{n}"),
    }
}

fn interval_atom(
    semantic_unit_id: &str,
    metric_key: &str,
    lower: f64,
    upper: f64,
    dimensions: &[ResultAtomDimension],
) -> ResultAtom {
    ResultAtom {
        atom_id: atom_id(semantic_unit_id, metric_key, dimensions),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Descriptive,
        value: AtomValue::Missing,
        components: vec![
            ResultAtomComponent {
                key: "lower".to_string(),
                value: AtomValue::Number(lower),
                label: Some("Lower".to_string()),
            },
            ResultAtomComponent {
                key: "upper".to_string(),
                value: AtomValue::Number(upper),
                label: Some("Upper".to_string()),
            },
        ],
        unit: None,
        dimensions: dimensions.to_vec(),
        provenance_refs: Vec::new(),
    }
}

fn push_optional_number(
    atoms: &mut Vec<ResultAtom>,
    semantic_unit_id: &str,
    metric_key: &str,
    value: Option<f64>,
    dimensions: &[ResultAtomDimension],
) {
    if let Some(value) = value {
        if value.is_finite() {
            atoms.push(number_atom(semantic_unit_id, metric_key, value, dimensions));
        }
    }
}

fn default_metrics(method_key: &str) -> Vec<String> {
    match method_key {
        MEAN_KEY => strings(&["n", "mean"]),
        MEAN_SE_KEY => strings(&["n", "mean", "se"]),
        MEAN_CI_KEY => strings(&["n", "mean", "se", "ci95"]),
        MEDIAN_Q1Q3_KEY => strings(&[
            "n",
            "median",
            "q1",
            "q3",
            "whisker_low",
            "whisker_high",
            "outlier",
        ]),
        COUNT_KEY => strings(&["n", "n_pct"]),
        BASELINE_KEY => strings(&["summary_value"]),
        COMPARE_KEY => strings(&["p_value", "effect_size", "method", "statistic"]),
        _ => Vec::new(),
    }
}

fn is_supported_method(method_key: &str) -> bool {
    matches!(
        method_key,
        MEAN_KEY
            | MEAN_SE_KEY
            | MEAN_CI_KEY
            | MEDIAN_Q1Q3_KEY
            | COUNT_KEY
            | BASELINE_KEY
            | COMPARE_KEY
    )
}

fn manifest(key: &str, output_fields: Vec<&str>) -> PluginManifest {
    PluginManifest {
        key: key.to_string(),
        family: PluginFamily::Summary,
        version: env!("CARGO_PKG_VERSION").to_string(),
        input_roles: vec![
            "analysis_variable".to_string(),
            "group_by_dimensions".to_string(),
        ],
        output_fields: output_fields.into_iter().map(str::to_string).collect(),
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some(PACKAGE_KEY.to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
    }
}

fn merged_dimensions(
    contract: Option<&ExecutionResultContract>,
    group_dimensions: &[ResultAtomDimension],
) -> Vec<ResultAtomDimension> {
    let mut dimensions = contract
        .map(|contract| contract.dimensions.clone())
        .unwrap_or_default();
    for dimension in group_dimensions {
        if !dimensions
            .iter()
            .any(|existing| existing.key == dimension.key && existing.value == dimension.value)
        {
            dimensions.push(dimension.clone());
        }
    }
    normalize_dimensions(&dimensions)
}

fn normalize_dimensions(dimensions: &[ResultAtomDimension]) -> Vec<ResultAtomDimension> {
    let mut dimensions = dimensions.to_vec();
    dimensions.sort_by(|left, right| left.key.cmp(&right.key).then(left.value.cmp(&right.value)));
    dimensions
}

fn dimension_key(dimensions: &[ResultAtomDimension]) -> String {
    dimensions
        .iter()
        .map(|dimension| format!("{}={}", dimension.key, dimension.value))
        .collect::<Vec<_>>()
        .join("|")
}

fn atom_id(semantic_unit_id: &str, metric_key: &str, dimensions: &[ResultAtomDimension]) -> String {
    let suffix = dimension_key(dimensions).replace(['=', '|', ' '], "_");
    if suffix.is_empty() {
        format!("{semantic_unit_id}:{metric_key}")
    } else {
        format!("{semantic_unit_id}:{suffix}:{metric_key}")
    }
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_ci_groups_by_dimensions() {
        let result = execute_summary_method(
            MEAN_CI_KEY,
            SummaryRequest {
                observations: vec![
                    observation(2.0, "AVISIT", "Week 1"),
                    observation(4.0, "AVISIT", "Week 1"),
                    observation(6.0, "AVISIT", "Week 1"),
                    observation(10.0, "AVISIT", "Week 2"),
                    observation(12.0, "AVISIT", "Week 2"),
                ],
                ci_level: Some(0.95),
                denominator: None,
                result_contract: None,
            },
        );

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.plugin_key, MEAN_CI_KEY);
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "mean"
            && atom.dimensions
                == vec![ResultAtomDimension {
                    key: "AVISIT".to_string(),
                    value: "Week 1".to_string()
                }]
            && atom.value == AtomValue::Number(4.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "ci95" && atom.components.len() == 2));
    }

    #[test]
    fn mean_outputs_composite_descriptive_text_when_requested_by_contract() {
        let result = execute_summary_method(
            MEAN_KEY,
            SummaryRequest {
                observations: vec![
                    observation(2.0, "TRT01A", "Drug A"),
                    observation(4.0, "TRT01A", "Drug A"),
                    observation(6.0, "TRT01A", "Drug A"),
                ],
                ci_level: None,
                denominator: None,
                result_contract: Some(ExecutionResultContract {
                    semantic_unit_id: "statement:0:target:AVAL".to_string(),
                    metrics: vec![
                        "n".to_string(),
                        "mean_sd".to_string(),
                        "median_q1q3".to_string(),
                        "min_max".to_string(),
                    ],
                    ci_level: None,
                    comparison: None,
                    paired: None,
                    binary_success_values: Vec::new(),
                    binary_effect: None,
                    binary_ci_method: None,
                    binary_test_method: None,
                    binary_group_ci_method: None,
                    binary_strata: Vec::new(),
                    binary_standardization: None,
                    dimensions: Vec::new(),
                    filters: Vec::new(),
                    safety_overview_rules: Vec::new(),
                    model_design: None,
                    mmrm_design: None,
                    lsmeans: Vec::new(),
                }),
            },
        );

        assert!(result.diagnostics.is_empty());
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "mean_sd"
                && atom.value == AtomValue::Text("4.000 (2.000)".to_string())
        }));
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "median_q1q3"
                && atom.value == AtomValue::Text("4.000 (3.000, 5.000)".to_string())
        }));
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "min_max"
                && atom.value == AtomValue::Text("2.000, 6.000".to_string())
        }));
    }

    #[test]
    fn median_q1q3_outputs_quantiles() {
        let result = execute_summary_method(
            MEDIAN_Q1Q3_KEY,
            SummaryRequest {
                observations: vec![
                    observation(1.0, "TRT01A", "A"),
                    observation(2.0, "TRT01A", "A"),
                    observation(3.0, "TRT01A", "A"),
                    observation(4.0, "TRT01A", "A"),
                    observation(100.0, "TRT01A", "A"),
                ],
                ci_level: None,
                denominator: None,
                result_contract: None,
            },
        );

        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "median" && atom.value == AtomValue::Number(3.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "q1" && atom.value == AtomValue::Number(2.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "q3" && atom.value == AtomValue::Number(4.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "whisker_low" && atom.value == AtomValue::Number(1.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "whisker_high" && atom.value == AtomValue::Number(4.0)));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "outlier" && atom.value == AtomValue::Number(100.0)));
    }

    #[test]
    fn manifests_point_to_summary_wasm_package() {
        let manifest = manifests()
            .into_iter()
            .find(|manifest| manifest.key == MEAN_CI_KEY)
            .expect("mean_ci manifest");

        assert_eq!(manifest.loading.package.as_deref(), Some(PACKAGE_KEY));
        assert_eq!(
            manifest.loading.export_name.as_deref(),
            Some("execute_method_json")
        );
    }

    #[test]
    fn summary_compare_selects_anova_for_multigroup_continuous() {
        let result = execute_summary_compare(compare_request(
            SummaryCompareValueType::Continuous,
            vec![
                baseline_number("AGE", "A", 40.0),
                baseline_number("AGE", "A", 42.0),
                baseline_number("AGE", "B", 50.0),
                baseline_number("AGE", "B", 52.0),
                baseline_number("AGE", "C", 60.0),
                baseline_number("AGE", "C", 62.0),
            ],
            vec!["A", "B", "C"],
            Vec::new(),
            true,
        ));

        assert!(result.diagnostics.is_empty());
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "p_value"));
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "method" && atom.value == AtomValue::Text("anova".to_string())
        }));
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "effect_size"));
    }

    #[test]
    fn summary_compare_selects_fisher_for_sparse_binary() {
        let result = execute_summary_compare(compare_request(
            SummaryCompareValueType::Boolean,
            vec![
                baseline_text("RESP", "A", "Y"),
                baseline_text("RESP", "A", "N"),
                baseline_text("RESP", "B", "Y"),
                baseline_text("RESP", "B", "Y"),
            ],
            vec!["A", "B"],
            vec!["N", "Y"],
            true,
        ));

        assert!(result.diagnostics.is_empty());
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "method" && atom.value == AtomValue::Text("fisher_exact".to_string())
        }));
    }

    #[test]
    fn summary_compare_selects_wilcoxon_for_two_group_ordinal() {
        let result = execute_summary_compare(compare_request(
            SummaryCompareValueType::Ordinal,
            vec![
                baseline_text("AVALCAT", "A", "Low"),
                baseline_text("AVALCAT", "A", "Medium"),
                baseline_text("AVALCAT", "B", "Medium"),
                baseline_text("AVALCAT", "B", "High"),
            ],
            vec!["A", "B"],
            vec!["Low", "Medium", "High"],
            true,
        ));

        assert!(result.diagnostics.is_empty());
        assert!(result.atoms.iter().any(|atom| {
            atom.metric_key == "method"
                && atom.value == AtomValue::Text("wilcoxon_rank_sum".to_string())
        }));
    }

    #[test]
    fn summary_compare_blanks_non_primary_rows() {
        let result = execute_summary_compare(compare_request(
            SummaryCompareValueType::Continuous,
            vec![
                baseline_number("AGE", "A", 40.0),
                baseline_number("AGE", "B", 50.0),
            ],
            vec!["A", "B"],
            Vec::new(),
            false,
        ));

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.atoms.len(), 1);
        assert_eq!(result.atoms[0].metric_key, "p_value");
        assert_eq!(result.atoms[0].value, AtomValue::Text(String::new()));
    }

    #[test]
    fn baseline_summary_blanks_variable_parent_rows() {
        let result = execute_baseline_summary(BaselineSummaryRequest {
            observations: vec![
                baseline_number("AGE", "Placebo", 40.0),
                baseline_number("AGE", "Drug A", 50.0),
            ],
            result_contract: Some(ExecutionResultContract {
                semantic_unit_id: "statement:0:target:AGE".to_string(),
                metrics: vec!["summary_value".to_string()],
                ci_level: None,
                comparison: None,
                paired: None,
                binary_success_values: Vec::new(),
                binary_effect: None,
                binary_ci_method: None,
                binary_test_method: None,
                binary_group_ci_method: None,
                binary_strata: Vec::new(),
                binary_standardization: None,
                dimensions: vec![
                    ResultAtomDimension {
                        key: "baseline_row_id".to_string(),
                        value: "AGE:variable".to_string(),
                    },
                    ResultAtomDimension {
                        key: "TRT01A".to_string(),
                        value: "Placebo".to_string(),
                    },
                ],
                filters: Vec::new(),
                safety_overview_rules: Vec::new(),
                model_design: None,
                mmrm_design: None,
                lsmeans: Vec::new(),
            }),
        });

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.atoms.len(), 1);
        assert_eq!(result.atoms[0].metric_key, "summary_value");
        assert_eq!(result.atoms[0].value, AtomValue::Text(String::new()));
    }

    fn observation(value: f64, key: &str, group: &str) -> SummaryObservation {
        SummaryObservation {
            value: Some(value),
            dimensions: vec![ResultAtomDimension {
                key: key.to_string(),
                value: group.to_string(),
            }],
        }
    }

    fn compare_request(
        value_type: SummaryCompareValueType,
        observations: Vec<BaselineObservation>,
        group_levels: Vec<&str>,
        levels: Vec<&str>,
        primary_row: bool,
    ) -> SummaryCompareRequest {
        SummaryCompareRequest {
            observations,
            variable: "AGE".to_string(),
            value_type,
            group_levels: group_levels.into_iter().map(str::to_string).collect(),
            levels: levels.into_iter().map(str::to_string).collect(),
            primary_row,
            result_contract: Some(ExecutionResultContract {
                semantic_unit_id: "statement:0:target:AGE".to_string(),
                metrics: vec!["p_value".to_string()],
                ci_level: None,
                comparison: None,
                paired: None,
                binary_success_values: Vec::new(),
                binary_effect: None,
                binary_ci_method: None,
                binary_test_method: None,
                binary_group_ci_method: None,
                binary_strata: Vec::new(),
                binary_standardization: None,
                dimensions: vec![ResultAtomDimension {
                    key: "baseline_row_id".to_string(),
                    value: "AGE:stat:n".to_string(),
                }],
                filters: Vec::new(),
                safety_overview_rules: Vec::new(),
                model_design: None,
                mmrm_design: None,
                lsmeans: Vec::new(),
            }),
        }
    }

    fn baseline_number(variable: &str, group: &str, value: f64) -> BaselineObservation {
        BaselineObservation {
            variable: variable.to_string(),
            group: group.to_string(),
            value_number: Some(value),
            value_text: Some(value.to_string()),
        }
    }

    fn baseline_text(variable: &str, group: &str, value: &str) -> BaselineObservation {
        BaselineObservation {
            variable: variable.to_string(),
            group: group.to_string(),
            value_number: None,
            value_text: Some(value.to_string()),
        }
    }
}
