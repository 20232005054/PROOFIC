use crate::compiler::dsl_compiler::{compile_dsl, CompileDslRequest, CompileDslResponse};
use crate::semantics::dataset_semantics::DatasetSemanticProfile;
use crate::semantics::value_domain::VariableDomainProfile;
use crate::semantics::variable_catalog::VariableCatalogEntry;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyAuthoringMutationRequest {
    pub source: String,
    pub block_index: Option<usize>,
    pub action: AuthoringMutationAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuthoringMutationAction {
    ApplyPopulationSelection {
        variable_name: String,
        selected_value: String,
    },
    ApplyVisitSelection {
        variable_name: String,
        selected_value: String,
    },
    ApplyVisitAxis {
        variable_name: String,
    },
    RemoveVisitAxis,
    AddVariableToSummary {
        variable_name: String,
    },
    SetSummaryVariables {
        variable_names: Vec<String>,
    },
    SetSummaryOrdinalVariables {
        variable_names: Vec<String>,
    },
    SetSummaryStats {
        variable_kind: String,
        metric_names: Vec<String>,
    },
    SetSummaryGroupBy {
        variable_name: String,
    },
    WriteWhereFilter {
        variable_name: String,
        value: String,
    },
    SetSummaryMethod {
        method_name: String,
    },
    SetSummaryCompare {
        enabled: bool,
        method_name: String,
    },
    SetSummaryCompareResultColumns {
        column_names: Vec<String>,
    },
    SetSummaryComparePolicy {
        variable_kind: String,
        policy_name: String,
    },
    SetSummaryCompareSetting {
        setting_name: String,
        setting_value: String,
    },
    SetSummaryReportItems {
        report_items: Vec<String>,
    },
    SetSummaryAdjustVariables {
        variable_names: Vec<String>,
    },
    SetContrastResponseVariable {
        variable_name: String,
    },
    SetContrastGroupBy {
        variable_name: String,
    },
    SetContrastSubjectVariable {
        variable_name: String,
    },
    SetContrastSuccessLevel {
        success_level: String,
    },
    SetContrastCompareStrategy {
        strategy: String,
        reference_level: Option<String>,
    },
    SetContrastCompareReference {
        reference_level: String,
        comparator_levels: Vec<String>,
    },
    SetContrastEffectType {
        effect_type: String,
    },
    SetContrastDecision {
        family: String,
        direction: Option<String>,
        margin: Option<String>,
        margin_lower: Option<String>,
        margin_upper: Option<String>,
    },
    SetContrastAlpha {
        alpha: String,
    },
    SetContrastSidedness {
        sidedness: String,
    },
    SetContrastPairedVariable {
        variable_name: String,
    },
    SetContrastPairedStrategy {
        strategy: String,
        reference_level: Option<String>,
    },
    SetContrastPairedReference {
        reference_level: String,
        comparator_levels: Vec<String>,
    },
    RemoveContrastPaired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyAuthoringMutationResponse {
    pub next_source: String,
    pub line_index: usize,
    pub line_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthoringCompileContext {
    pub dataset_name: String,
    pub dataset_semantic_profile: Option<DatasetSemanticProfile>,
    pub variable_catalog: Vec<VariableCatalogEntry>,
    pub variable_domains: BTreeMap<String, VariableDomainProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyAuthoringMutationCompileRequest {
    pub source: String,
    pub block_index: Option<usize>,
    pub action: AuthoringMutationAction,
    pub compile_context: AuthoringCompileContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyAuthoringMutationCompileResponse {
    pub mutation: ApplyAuthoringMutationResponse,
    pub compile_response: CompileDslResponse,
}

pub fn apply_authoring_mutation(
    request: &ApplyAuthoringMutationRequest,
) -> Option<ApplyAuthoringMutationResponse> {
    let mutation = apply_mutation_in_target_block(
        &request.source,
        request.block_index.unwrap_or(0),
        &request.action,
    )?;

    Some(ApplyAuthoringMutationResponse {
        next_source: mutation.next_source,
        line_index: mutation.line_index,
        line_text: mutation.line_text,
    })
}

pub fn apply_authoring_mutation_and_compile(
    request: &ApplyAuthoringMutationCompileRequest,
) -> Option<ApplyAuthoringMutationCompileResponse> {
    let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
        source: request.source.clone(),
        block_index: request.block_index,
        action: request.action.clone(),
    })?;

    // mutation -> compile 是当前 workbench 的正式收敛路径。
    // 这里明确使用 mutation 产出的 next_source 重建 compile request，
    // 避免前端分别维护“改 DSL”和“再编译”的两套串联规则。
    let compile_response = compile_dsl(&CompileDslRequest {
        source: mutation.next_source.clone(),
        dataset_name: request.compile_context.dataset_name.clone(),
        dataset_semantic_profile: request.compile_context.dataset_semantic_profile.clone(),
        variable_catalog: request.compile_context.variable_catalog.clone(),
        variable_domains: request.compile_context.variable_domains.clone(),
    });

    Some(ApplyAuthoringMutationCompileResponse {
        mutation,
        compile_response,
    })
}

#[derive(Debug, Clone)]
struct DslMutationResult {
    next_source: String,
    line_index: usize,
    line_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MutationBlockKind {
    Summary,
    Contrast,
}

#[derive(Debug, Clone, Copy)]
struct BlockRange {
    kind: MutationBlockKind,
    start: usize,
    end: usize,
}

fn apply_mutation_in_target_block(
    source: &str,
    block_index: usize,
    action: &AuthoringMutationAction,
) -> Option<DslMutationResult> {
    let expected_kind = expected_block_kind(action);
    let lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let block_range = find_block_range(&lines, block_index, expected_kind)?;
    let block_source = lines[block_range.start..=block_range.end].join("\n");
    let local_mutation = apply_local_mutation(&block_source, action)?;

    let mut next_lines = Vec::new();
    next_lines.extend_from_slice(&lines[..block_range.start]);
    next_lines.extend(local_mutation.next_source.lines().map(str::to_string));
    next_lines.extend_from_slice(&lines[block_range.end + 1..]);

    Some(DslMutationResult {
        next_source: next_lines.join("\n"),
        line_index: block_range.start + local_mutation.line_index,
        line_text: local_mutation.line_text,
    })
}

fn apply_local_mutation(
    source: &str,
    action: &AuthoringMutationAction,
) -> Option<DslMutationResult> {
    match action {
        AuthoringMutationAction::ApplyPopulationSelection {
            variable_name,
            selected_value,
        } => apply_population_selection(source, variable_name, selected_value),
        AuthoringMutationAction::ApplyVisitSelection {
            variable_name,
            selected_value,
        } => apply_visit_selection(source, variable_name, selected_value),
        AuthoringMutationAction::ApplyVisitAxis { variable_name } => {
            apply_visit_axis(source, variable_name)
        }
        AuthoringMutationAction::RemoveVisitAxis => remove_visit_axis(source),
        AuthoringMutationAction::AddVariableToSummary { variable_name } => {
            add_variable_to_summary(source, variable_name)
        }
        AuthoringMutationAction::SetSummaryVariables { variable_names } => {
            set_summary_variables(source, variable_names)
        }
        AuthoringMutationAction::SetSummaryOrdinalVariables { variable_names } => {
            set_summary_ordinal_variables(source, variable_names)
        }
        AuthoringMutationAction::SetSummaryStats {
            variable_kind,
            metric_names,
        } => set_summary_stats(source, variable_kind, metric_names),
        AuthoringMutationAction::SetSummaryGroupBy { variable_name } => {
            set_summary_group_by(source, variable_name)
        }
        AuthoringMutationAction::WriteWhereFilter {
            variable_name,
            value,
        } => write_where_filter(source, variable_name, value),
        AuthoringMutationAction::SetSummaryMethod { method_name } => {
            set_summary_method(source, method_name)
        }
        AuthoringMutationAction::SetSummaryCompare {
            enabled,
            method_name,
        } => set_summary_compare(source, *enabled, method_name),
        AuthoringMutationAction::SetSummaryCompareResultColumns { column_names } => {
            set_summary_compare_result_columns(source, column_names)
        }
        AuthoringMutationAction::SetSummaryComparePolicy {
            variable_kind,
            policy_name,
        } => set_summary_compare_policy(source, variable_kind, policy_name),
        AuthoringMutationAction::SetSummaryCompareSetting {
            setting_name,
            setting_value,
        } => set_summary_compare_setting(source, setting_name, setting_value),
        AuthoringMutationAction::SetSummaryReportItems { report_items } => {
            set_summary_report_items(source, report_items)
        }
        AuthoringMutationAction::SetSummaryAdjustVariables { variable_names } => {
            set_summary_adjust_variables(source, variable_names)
        }
        AuthoringMutationAction::SetContrastResponseVariable { variable_name } => {
            set_contrast_response_variable(source, variable_name)
        }
        AuthoringMutationAction::SetContrastGroupBy { variable_name } => {
            set_contrast_group_by(source, variable_name)
        }
        AuthoringMutationAction::SetContrastSubjectVariable { variable_name } => {
            set_contrast_subject_variable(source, variable_name)
        }
        AuthoringMutationAction::SetContrastSuccessLevel { success_level } => {
            set_contrast_success_level(source, success_level)
        }
        AuthoringMutationAction::SetContrastCompareStrategy {
            strategy,
            reference_level,
        } => set_contrast_compare_strategy(source, strategy, reference_level.as_deref()),
        AuthoringMutationAction::SetContrastCompareReference {
            reference_level,
            comparator_levels,
        } => set_contrast_compare_reference(source, reference_level, comparator_levels),
        AuthoringMutationAction::SetContrastEffectType { effect_type } => {
            set_contrast_effect_type(source, effect_type)
        }
        AuthoringMutationAction::SetContrastDecision {
            family,
            direction,
            margin,
            margin_lower,
            margin_upper,
        } => set_contrast_decision(
            source,
            family,
            direction,
            margin,
            margin_lower,
            margin_upper,
        ),
        AuthoringMutationAction::SetContrastAlpha { alpha } => set_contrast_alpha(source, alpha),
        AuthoringMutationAction::SetContrastSidedness { sidedness } => {
            set_contrast_sidedness(source, sidedness)
        }
        AuthoringMutationAction::SetContrastPairedVariable { variable_name } => {
            set_contrast_paired_variable(source, variable_name)
        }
        AuthoringMutationAction::SetContrastPairedStrategy {
            strategy,
            reference_level,
        } => set_contrast_paired_strategy(source, strategy, reference_level.as_deref()),
        AuthoringMutationAction::SetContrastPairedReference {
            reference_level,
            comparator_levels,
        } => set_contrast_paired_reference(source, reference_level, comparator_levels),
        AuthoringMutationAction::RemoveContrastPaired => remove_contrast_paired(source),
    }
}

fn expected_block_kind(action: &AuthoringMutationAction) -> Option<MutationBlockKind> {
    match action {
        AuthoringMutationAction::AddVariableToSummary { .. }
        | AuthoringMutationAction::SetSummaryVariables { .. }
        | AuthoringMutationAction::SetSummaryOrdinalVariables { .. }
        | AuthoringMutationAction::SetSummaryStats { .. }
        | AuthoringMutationAction::SetSummaryGroupBy { .. }
        | AuthoringMutationAction::SetSummaryMethod { .. }
        | AuthoringMutationAction::SetSummaryCompare { .. }
        | AuthoringMutationAction::SetSummaryCompareResultColumns { .. }
        | AuthoringMutationAction::SetSummaryComparePolicy { .. }
        | AuthoringMutationAction::SetSummaryCompareSetting { .. }
        | AuthoringMutationAction::SetSummaryReportItems { .. }
        | AuthoringMutationAction::SetSummaryAdjustVariables { .. } => {
            Some(MutationBlockKind::Summary)
        }
        AuthoringMutationAction::SetContrastResponseVariable { .. }
        | AuthoringMutationAction::SetContrastGroupBy { .. }
        | AuthoringMutationAction::SetContrastSubjectVariable { .. }
        | AuthoringMutationAction::SetContrastSuccessLevel { .. }
        | AuthoringMutationAction::SetContrastCompareStrategy { .. }
        | AuthoringMutationAction::SetContrastCompareReference { .. }
        | AuthoringMutationAction::SetContrastEffectType { .. }
        | AuthoringMutationAction::SetContrastDecision { .. }
        | AuthoringMutationAction::SetContrastAlpha { .. }
        | AuthoringMutationAction::SetContrastSidedness { .. }
        | AuthoringMutationAction::SetContrastPairedVariable { .. }
        | AuthoringMutationAction::SetContrastPairedStrategy { .. }
        | AuthoringMutationAction::SetContrastPairedReference { .. }
        | AuthoringMutationAction::ApplyVisitAxis { .. }
        | AuthoringMutationAction::RemoveVisitAxis
        | AuthoringMutationAction::RemoveContrastPaired => Some(MutationBlockKind::Contrast),
        AuthoringMutationAction::ApplyPopulationSelection { .. }
        | AuthoringMutationAction::ApplyVisitSelection { .. }
        | AuthoringMutationAction::WriteWhereFilter { .. } => None,
    }
}

fn find_block_range(
    lines: &[String],
    block_index: usize,
    expected_kind: Option<MutationBlockKind>,
) -> Option<BlockRange> {
    let mut blocks = Vec::new();
    let mut line_index = 0;

    while line_index < lines.len() {
        let trimmed = lines[line_index].trim_start();
        let kind = if trimmed.starts_with("summary ") {
            Some(MutationBlockKind::Summary)
        } else if trimmed.starts_with("contrast ") {
            Some(MutationBlockKind::Contrast)
        } else {
            None
        };

        if let Some(kind) = kind {
            let start = line_index;
            let mut end = line_index;
            while end < lines.len() {
                if lines[end].trim() == "end" {
                    break;
                }
                end += 1;
            }
            if end >= lines.len() {
                return None;
            }
            blocks.push(BlockRange { kind, start, end });
            line_index = end + 1;
            continue;
        }

        line_index += 1;
    }

    let block = blocks.get(block_index).copied()?;
    if let Some(expected_kind) = expected_kind {
        if block.kind != expected_kind {
            return None;
        }
    }
    Some(block)
}

fn set_or_insert_dsl_line(
    source: &str,
    line_prefix: &str,
    next_line: &str,
    insert_after_prefixes: &[&str],
) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let target_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with(line_prefix));
    let anchor_index = lines
        .iter()
        .enumerate()
        .fold(None, |last_match, (index, line)| {
            let trimmed = line.trim_start();
            if insert_after_prefixes
                .iter()
                .any(|prefix| trimmed.starts_with(prefix))
            {
                Some(index)
            } else {
                last_match
            }
        });
    let end_index = lines.iter().position(|line| line.trim() == "end");

    let line_index = if let Some(target_index) = target_index {
        lines[target_index] = next_line.to_string();
        target_index
    } else if let Some(anchor_index) = anchor_index {
        lines.insert(anchor_index + 1, next_line.to_string());
        anchor_index + 1
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.to_string());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line.to_string(),
    })
}

fn set_or_remove_dsl_line(
    source: &str,
    line_prefix: &str,
    next_line: Option<String>,
    insert_after_prefixes: &[&str],
) -> Option<DslMutationResult> {
    if let Some(next_line) = next_line {
        return set_or_insert_dsl_line(source, line_prefix, &next_line, insert_after_prefixes);
    }

    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let target_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with(line_prefix))?;
    let removed_line = lines.remove(target_index);
    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: target_index.saturating_sub(1),
        line_text: removed_line,
    })
}

fn remove_dsl_line_by_prefix(source: &str, line_prefix: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with(line_prefix))
        .collect::<Vec<_>>()
        .join("\n")
}

fn apply_population_selection(
    source: &str,
    variable_name: &str,
    selected_value: &str,
) -> Option<DslMutationResult> {
    if variable_name.is_empty() || selected_value.is_empty() {
        return None;
    }

    let next_line = if selected_value == "Y" {
        format!("  population {variable_name}")
    } else {
        format!("  where {variable_name} == \"{selected_value}\"")
    };
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let population_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("population "));
    let where_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("where "));
    let use_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("use "));
    let end_index = lines.iter().position(|line| line.trim() == "end");

    let line_index = if let Some(population_index) = population_index {
        lines[population_index] = next_line.clone();
        population_index
    } else if selected_value != "Y" {
        if let Some(where_index) = where_index {
            lines[where_index] = next_line.clone();
            where_index
        } else if let Some(use_index) = use_index {
            lines.insert(use_index + 1, next_line.clone());
            use_index + 1
        } else if let Some(end_index) = end_index {
            lines.insert(end_index, next_line.clone());
            end_index
        } else {
            return None;
        }
    } else if let Some(use_index) = use_index {
        lines.insert(use_index + 1, next_line.clone());
        use_index + 1
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.clone());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn apply_visit_selection(
    source: &str,
    variable_name: &str,
    selected_value: &str,
) -> Option<DslMutationResult> {
    if variable_name.is_empty() || selected_value.is_empty() {
        return None;
    }

    let next_line = format!("  visit {variable_name} = \"{selected_value}\"");
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let visit_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("visit "));
    let insert_after_index = lines.iter().position(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("population ") || trimmed.starts_with("use ")
    });
    let end_index = lines.iter().position(|line| line.trim() == "end");

    let line_index = if let Some(visit_index) = visit_index {
        lines[visit_index] = next_line.clone();
        visit_index
    } else if let Some(insert_after_index) = insert_after_index {
        lines.insert(insert_after_index + 1, next_line.clone());
        insert_after_index + 1
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.clone());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn apply_visit_axis(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    if variable_name.is_empty() {
        return None;
    }

    set_or_insert_dsl_line(
        source,
        "visit ",
        &format!("  visit {variable_name}"),
        &["population ", "use "],
    )
}

fn remove_visit_axis(source: &str) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let target_index = lines.iter().position(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("visit ") && !trimmed.contains('=')
    })?;
    let removed_line = lines.remove(target_index);
    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: target_index.saturating_sub(1),
        line_text: removed_line,
    })
}

fn add_variable_to_summary(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    if variable_name.is_empty() {
        return None;
    }

    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let summary_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("summary "))?;
    let summary_line = lines[summary_index].clone();
    let (head, tail) = if let Some(by_index) = summary_line.find(" by ") {
        (&summary_line[..by_index], &summary_line[by_index..])
    } else {
        (summary_line.as_str(), "")
    };
    let mut variables = head
        .trim_start_matches("summary ")
        .trim()
        .split('+')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();

    if !variables.iter().any(|item| item == variable_name) {
        variables.push(variable_name.to_string());
    }

    lines[summary_index] = format!("summary {}{tail}", variables.join("+"));
    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: summary_index,
        line_text: lines[summary_index].clone(),
    })
}

fn set_summary_variables(source: &str, variable_names: &[String]) -> Option<DslMutationResult> {
    if variable_names.is_empty() {
        return None;
    }

    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let summary_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("summary "))?;
    let summary_line = lines[summary_index].clone();
    let tail = summary_line
        .split_once(" by ")
        .map(|(_, right)| format!(" by {right}"))
        .unwrap_or_default();
    lines[summary_index] = format!("summary {}{tail}", variable_names.join("+"));

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: summary_index,
        line_text: lines[summary_index].clone(),
    })
}

fn set_summary_group_by(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let summary_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("summary "))?;
    let summary_line = lines[summary_index].clone();
    if let Some(by_index) = summary_line.find(" by ") {
        lines[summary_index] = if variable_name.is_empty() {
            summary_line[..by_index].to_string()
        } else {
            format!("{} by {variable_name}", &summary_line[..by_index])
        };
    } else {
        if variable_name.is_empty() {
            return None;
        }
        lines[summary_index] = format!("{summary_line} by {variable_name}");
    }
    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: summary_index,
        line_text: lines[summary_index].clone(),
    })
}

fn set_contrast_response_variable(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let contrast_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("contrast "))?;
    let contrast_line = lines[contrast_index].clone();
    let by_index = contrast_line.find(" by ")?;
    let group_by = contrast_line[by_index + 4..].trim();
    lines[contrast_index] = format!("contrast {variable_name} by {group_by}");

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: contrast_index,
        line_text: lines[contrast_index].clone(),
    })
}

fn set_contrast_group_by(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let contrast_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("contrast "))?;
    let contrast_line = lines[contrast_index].clone();
    let by_index = contrast_line.find(" by ")?;
    let response_variable = contrast_line["contrast ".len()..by_index].trim();
    lines[contrast_index] = format!("contrast {response_variable} by {variable_name}");

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index: contrast_index,
        line_text: lines[contrast_index].clone(),
    })
}

fn set_summary_stats(
    source: &str,
    variable_kind: &str,
    metric_names: &[String],
) -> Option<DslMutationResult> {
    if !matches!(variable_kind, "continuous" | "categorical" | "binary") {
        return None;
    }

    let prefix = format!("stats {variable_kind}=");
    let next_line = (!metric_names.is_empty())
        .then(|| format!("  stats {variable_kind}={}", metric_names.join(",")));

    set_or_remove_dsl_line(
        source,
        &prefix,
        next_line,
        &["where ", "visit ", "population ", "use "],
    )
}

fn write_where_filter(source: &str, variable_name: &str, value: &str) -> Option<DslMutationResult> {
    if variable_name.is_empty() || value.is_empty() {
        return None;
    }

    let next_line = format!("  where {variable_name} == \"{value}\"");
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let where_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("where "));
    let use_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("use "));
    let end_index = lines.iter().position(|line| line.trim() == "end");

    let line_index = if let Some(where_index) = where_index {
        lines[where_index] = next_line.clone();
        where_index
    } else if let Some(use_index) = use_index {
        lines.insert(use_index + 1, next_line.clone());
        use_index + 1
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.clone());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_summary_method(source: &str, method_name: &str) -> Option<DslMutationResult> {
    if method_name.is_empty() {
        return None;
    }
    set_or_insert_dsl_line(
        source,
        "method ",
        &format!("  method {method_name}"),
        &["visit ", "population ", "where ", "use "],
    )
}

fn set_summary_compare(
    source: &str,
    enabled: bool,
    method_name: &str,
) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let summary_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("summary "))?;
    let summary_line = lines[summary_index].trim().to_string();
    let group_by = summary_line
        .split_once(" by ")
        .map(|(_, value)| value.trim().to_string());
    let compare_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("compare"));

    if !enabled {
        let compare_index = compare_index?;
        let removed_line = lines.remove(compare_index);
        return Some(DslMutationResult {
            next_source: lines.join("\n"),
            line_index: compare_index.saturating_sub(1),
            line_text: removed_line,
        });
    }

    let next_method = method_name.trim();
    let next_line = if let Some(group_by) = group_by {
        if next_method.is_empty() || next_method == "auto" {
            format!("  compare by {group_by}")
        } else {
            format!("  compare by {group_by} method={next_method}")
        }
    } else if next_method.is_empty() || next_method == "auto" {
        "  compare".to_string()
    } else {
        format!("  compare method={next_method}")
    };
    let method_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("method "));
    let end_index = lines.iter().position(|line| line.trim() == "end")?;
    let line_index = if let Some(compare_index) = compare_index {
        lines[compare_index] = next_line.clone();
        compare_index
    } else if let Some(method_index) = method_index {
        lines.insert(method_index + 1, next_line.clone());
        method_index + 1
    } else {
        lines.insert(end_index, next_line.clone());
        end_index
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_summary_ordinal_variables(
    source: &str,
    variable_names: &[String],
) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let ordinal_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("ordinal "));
    let end_index = lines.iter().position(|line| line.trim() == "end")?;

    if variable_names.is_empty() {
        let ordinal_index = ordinal_index?;
        let removed_line = lines.remove(ordinal_index);
        return Some(DslMutationResult {
            next_source: lines.join("\n"),
            line_index: ordinal_index.saturating_sub(1),
            line_text: removed_line,
        });
    }

    let next_line = format!("  ordinal {}", variable_names.join(", "));
    let line_index = if let Some(ordinal_index) = ordinal_index {
        lines[ordinal_index] = next_line.clone();
        ordinal_index
    } else {
        lines.insert(end_index, next_line.clone());
        end_index
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_summary_compare_result_columns(
    source: &str,
    column_names: &[String],
) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let compare_columns_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("compare_columns "));
    let compare_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("compare"));
    let end_index = lines.iter().position(|line| line.trim() == "end")?;

    if column_names.is_empty() {
        let compare_columns_index = compare_columns_index?;
        let removed_line = lines.remove(compare_columns_index);
        return Some(DslMutationResult {
            next_source: lines.join("\n"),
            line_index: compare_columns_index.saturating_sub(1),
            line_text: removed_line,
        });
    }

    let next_line = format!("  compare_columns {}", column_names.join(", "));
    let line_index = if let Some(compare_columns_index) = compare_columns_index {
        lines[compare_columns_index] = next_line.clone();
        compare_columns_index
    } else if let Some(compare_index) = compare_index {
        lines.insert(compare_index + 1, next_line.clone());
        compare_index + 1
    } else {
        lines.insert(end_index, next_line.clone());
        end_index
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_summary_compare_policy(
    source: &str,
    variable_kind: &str,
    policy_name: &str,
) -> Option<DslMutationResult> {
    if policy_name.trim().is_empty() {
        return None;
    }
    let prefix = format!("compare_policy {variable_kind}=");
    set_or_remove_dsl_line(
        source,
        &prefix,
        Some(format!("  compare_policy {variable_kind}={policy_name}")),
        &["compare_columns ", "compare ", "use "],
    )
}

fn set_summary_compare_setting(
    source: &str,
    setting_name: &str,
    setting_value: &str,
) -> Option<DslMutationResult> {
    if setting_name.trim().is_empty() || setting_value.trim().is_empty() {
        return None;
    }
    let prefix = format!("{setting_name} ");
    set_or_remove_dsl_line(
        source,
        &prefix,
        Some(format!("  {setting_name} {setting_value}")),
        &["compare_policy ", "compare_columns ", "compare ", "use "],
    )
}

fn set_summary_report_items(source: &str, report_items: &[String]) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let report_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("report "));
    let end_index = lines.iter().position(|line| line.trim() == "end");

    if report_items.is_empty() {
        let report_index = report_index?;
        let removed_line = lines.remove(report_index);
        return Some(DslMutationResult {
            next_source: lines.join("\n"),
            line_index: report_index.saturating_sub(1),
            line_text: removed_line,
        });
    }

    let next_line = format!("  report {}", report_items.join(", "));
    let line_index = if let Some(report_index) = report_index {
        lines[report_index] = next_line.clone();
        report_index
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.clone());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_summary_adjust_variables(
    source: &str,
    variable_names: &[String],
) -> Option<DslMutationResult> {
    let mut lines = source.lines().map(str::to_string).collect::<Vec<_>>();
    let adjust_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("adjust "));
    let method_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("method "));
    let report_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("report "));
    let end_index = lines.iter().position(|line| line.trim() == "end");

    if variable_names.is_empty() {
        let adjust_index = adjust_index?;
        let removed_line = lines.remove(adjust_index);
        return Some(DslMutationResult {
            next_source: lines.join("\n"),
            line_index: adjust_index.saturating_sub(1),
            line_text: removed_line,
        });
    }

    let next_line = format!("  adjust {}", variable_names.join(", "));
    let line_index = if let Some(adjust_index) = adjust_index {
        lines[adjust_index] = next_line.clone();
        adjust_index
    } else if let Some(method_index) = method_index {
        lines.insert(method_index + 1, next_line.clone());
        method_index + 1
    } else if let Some(report_index) = report_index {
        lines.insert(report_index, next_line.clone());
        report_index
    } else if let Some(end_index) = end_index {
        lines.insert(end_index, next_line.clone());
        end_index
    } else {
        return None;
    };

    Some(DslMutationResult {
        next_source: lines.join("\n"),
        line_index,
        line_text: next_line,
    })
}

fn set_contrast_subject_variable(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    if variable_name.is_empty() {
        return None;
    }
    set_or_insert_dsl_line(
        source,
        "subject ",
        &format!("  subject {variable_name}"),
        &["use ", "population ", "where "],
    )
}

fn set_contrast_success_level(source: &str, success_level: &str) -> Option<DslMutationResult> {
    if success_level.is_empty() {
        return None;
    }
    set_or_insert_dsl_line(
        source,
        "success level ",
        &format!("  success level \"{success_level}\""),
        &[
            "effect ", "method ", "compare ", "paired ", "subject ", "use ",
        ],
    )
}

fn set_contrast_compare_strategy(
    source: &str,
    strategy: &str,
    reference_level: Option<&str>,
) -> Option<DslMutationResult> {
    if strategy.is_empty() {
        return None;
    }
    let normalized_source =
        remove_contrast_paired_lines(&remove_dsl_line_by_prefix(source, "compare "));
    let next_line = if strategy == "all_vs_control" {
        match reference_level {
            Some(reference_level) if !reference_level.is_empty() => {
                format!("  compare all_vs_control reference \"{reference_level}\"")
            }
            _ => "  compare all_vs_control".to_string(),
        }
    } else {
        format!("  compare {strategy}")
    };

    set_or_insert_dsl_line(
        &normalized_source,
        if strategy == "all_vs_control" {
            "compare all_vs_control"
        } else {
            "compare pairwise"
        },
        &next_line,
        &["use ", "population ", "where ", "subject ", "visit "],
    )
}

fn set_contrast_compare_reference(
    source: &str,
    reference_level: &str,
    comparator_levels: &[String],
) -> Option<DslMutationResult> {
    if reference_level.is_empty() || comparator_levels.is_empty() {
        return None;
    }
    let normalized_source =
        remove_contrast_paired_lines(&remove_dsl_line_by_prefix(source, "compare "));
    let comparators = comparator_levels
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(", ");
    set_or_insert_dsl_line(
        &normalized_source,
        "compare reference ",
        &format!("  compare reference \"{reference_level}\" vs {comparators}"),
        &["compare strategy ", "use ", "population ", "where "],
    )
}

fn set_contrast_effect_type(source: &str, effect_type: &str) -> Option<DslMutationResult> {
    if effect_type.is_empty() {
        return None;
    }
    if matches!(effect_type, "difference" | "change_difference") {
        return Some(DslMutationResult {
            next_source: remove_dsl_line_by_prefix(source, "effect "),
            line_index: 0,
            line_text: String::new(),
        });
    }
    set_or_insert_dsl_line(
        source,
        "effect ",
        &format!("  effect {effect_type}"),
        &["compare ", "paired ", "subject ", "success level ", "use "],
    )
}

fn set_contrast_paired_variable(source: &str, variable_name: &str) -> Option<DslMutationResult> {
    if variable_name.is_empty() {
        return None;
    }
    let normalized_source = remove_contrast_compare_lines(source);
    set_or_insert_dsl_line(
        &normalized_source,
        "paired ",
        &format!("  paired {variable_name}"),
        &["visit ", "effect ", "subject ", "use "],
    )
}

fn remove_contrast_paired(source: &str) -> Option<DslMutationResult> {
    let target_index = source.lines().position(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("paired ")
            || trimmed.starts_with("paired all_vs_control")
            || trimmed.starts_with("paired pairwise")
            || trimmed.starts_with("paired reference ")
            || trimmed.starts_with("paired trend")
    })?;
    let removed_line = source.lines().nth(target_index)?.to_string();
    let next_source = source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("paired ")
                || trimmed.starts_with("paired all_vs_control")
                || trimmed.starts_with("paired pairwise")
                || trimmed.starts_with("paired reference ")
                || trimmed.starts_with("paired trend"))
        })
        .collect::<Vec<_>>()
        .join("\n");

    Some(DslMutationResult {
        next_source,
        line_index: target_index.saturating_sub(1),
        line_text: removed_line,
    })
}

fn set_contrast_paired_strategy(
    source: &str,
    strategy: &str,
    reference_level: Option<&str>,
) -> Option<DslMutationResult> {
    if strategy.is_empty() {
        return None;
    }
    let normalized_source = {
        let source = remove_contrast_compare_lines(source);
        source
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !(trimmed.starts_with("paired strategy ")
                    || trimmed.starts_with("paired reference ")
                    || trimmed.starts_with("paired pairwise")
                    || trimmed.starts_with("paired all_vs_control")
                    || trimmed.starts_with("paired trend"))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let next_line = if strategy == "all_vs_control" {
        match reference_level {
            Some(reference_level) if !reference_level.is_empty() => {
                format!("  paired all_vs_control reference \"{reference_level}\"")
            }
            _ => "  paired all_vs_control".to_string(),
        }
    } else {
        format!("  paired {strategy}")
    };

    set_or_insert_dsl_line(
        &normalized_source,
        if strategy == "all_vs_control" {
            "paired all_vs_control"
        } else {
            match strategy {
                "pairwise" => "paired pairwise",
                "trend" => "paired trend",
                _ => "paired pairwise",
            }
        },
        &next_line,
        &["paired ", "visit ", "subject ", "use "],
    )
}

fn set_contrast_paired_reference(
    source: &str,
    reference_level: &str,
    comparator_levels: &[String],
) -> Option<DslMutationResult> {
    if reference_level.is_empty() || comparator_levels.is_empty() {
        return None;
    }
    let normalized_source = {
        let source = remove_contrast_compare_lines(source);
        source
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                !(trimmed.starts_with("paired strategy ")
                    || trimmed.starts_with("paired all_vs_control")
                    || trimmed.starts_with("paired pairwise")
                    || trimmed.starts_with("paired trend")
                    || trimmed.starts_with("paired reference "))
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let comparators = comparator_levels
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(", ");
    set_or_insert_dsl_line(
        &normalized_source,
        "paired reference ",
        &format!("  paired reference \"{reference_level}\" vs {comparators}"),
        &["paired ", "visit ", "subject ", "use "],
    )
}

fn set_contrast_decision(
    source: &str,
    family: &str,
    direction: &Option<String>,
    margin: &Option<String>,
    margin_lower: &Option<String>,
    margin_upper: &Option<String>,
) -> Option<DslMutationResult> {
    let next_line = match family {
        "superiority" => match (direction.as_deref(), margin.as_deref()) {
            (Some(direction), Some(margin)) if !direction.is_empty() && !margin.is_empty() => {
                Some(format!("  superiority {direction} {margin}"))
            }
            _ => Some("  superiority".to_string()),
        },
        "non_inferiority" => match (direction.as_deref(), margin.as_deref()) {
            (Some(direction), Some(margin)) if !direction.is_empty() && !margin.is_empty() => {
                Some(format!("  non_inferiority {direction} {margin}"))
            }
            _ => None,
        },
        "equivalence" => match (
            margin.as_deref(),
            margin_lower.as_deref(),
            margin_upper.as_deref(),
        ) {
            (Some(margin), _, _) if !margin.is_empty() => Some(format!("  equivalence {margin}")),
            (_, Some(lower), Some(upper)) if !lower.is_empty() && !upper.is_empty() => {
                Some(format!("  equivalence lower {lower} upper {upper}"))
            }
            _ => None,
        },
        _ => None,
    }?;

    let without_decision = remove_decision_dsl_lines(source);
    set_or_insert_dsl_line(
        &without_decision,
        "superiority",
        &next_line,
        &[
            "effect ",
            "paired ",
            "compare ",
            "success level ",
            "subject ",
            "use ",
        ],
    )
}

fn remove_decision_dsl_lines(source: &str) -> String {
    source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("superiority")
                && !trimmed.starts_with("non_inferiority")
                && !trimmed.starts_with("equivalence")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// contrast 的 compare / paired 是互斥主线：
// 写入 compare 时要先清掉 paired，写入 paired 时要先清掉 compare。
fn remove_contrast_compare_lines(source: &str) -> String {
    source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("compare ")
                || trimmed.starts_with("compare strategy ")
                || trimmed.starts_with("compare reference "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_contrast_paired_lines(source: &str) -> String {
    source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("paired ")
                || trimmed.starts_with("paired strategy ")
                || trimmed.starts_with("paired reference ")
                || trimmed.starts_with("paired all_vs_control")
                || trimmed.starts_with("paired pairwise")
                || trimmed.starts_with("paired trend"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn set_contrast_alpha(source: &str, alpha: &str) -> Option<DslMutationResult> {
    if alpha == "0.05" {
        return set_or_remove_dsl_line(
            source,
            "alpha ",
            None,
            &[
                "superiority",
                "non_inferiority",
                "equivalence",
                "effect ",
                "paired ",
                "use ",
            ],
        );
    }
    set_or_remove_dsl_line(
        source,
        "alpha ",
        (!alpha.is_empty()).then(|| format!("  alpha {alpha}")),
        &[
            "superiority",
            "non_inferiority",
            "equivalence",
            "effect ",
            "paired ",
            "use ",
        ],
    )
}

fn set_contrast_sidedness(source: &str, sidedness: &str) -> Option<DslMutationResult> {
    if default_contrast_sidedness_in_source(source)
        .is_some_and(|default_value| default_value == sidedness)
    {
        return set_or_remove_dsl_line(
            source,
            "sidedness ",
            None,
            &[
                "alpha ",
                "superiority",
                "non_inferiority",
                "equivalence",
                "effect ",
                "paired ",
                "use ",
            ],
        );
    }
    set_or_remove_dsl_line(
        source,
        "sidedness ",
        (!sidedness.is_empty()).then(|| format!("  sidedness {sidedness}")),
        &[
            "alpha ",
            "superiority",
            "non_inferiority",
            "equivalence",
            "effect ",
            "paired ",
            "use ",
        ],
    )
}

fn default_contrast_sidedness_in_source(source: &str) -> Option<&'static str> {
    let family = source.lines().find_map(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with("superiority") {
            Some("superiority")
        } else if trimmed.starts_with("non_inferiority") {
            Some("non_inferiority")
        } else if trimmed.starts_with("equivalence") {
            Some("equivalence")
        } else {
            None
        }
    })?;

    match family {
        "superiority" => Some("two_sided"),
        "non_inferiority" => Some("one_sided"),
        "equivalence" => Some("two_sided"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_summary_variables_rewrites_summary_head_and_preserves_group_by() {
        let source = "summary AGE+SEX by TRT01A\n  use ADSL\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryVariables {
                variable_names: vec!["SEX".to_string(), "AGE".to_string(), "RACE".to_string()],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "summary SEX+AGE+RACE by TRT01A");
        assert_eq!(
            mutation.next_source,
            "summary SEX+AGE+RACE by TRT01A\n  use ADSL\nend"
        );
    }

    #[test]
    fn set_summary_group_by_can_remove_existing_by_clause() {
        let source = "summary AGE+SEX by TRT01A\n  use ADSL\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryGroupBy {
                variable_name: String::new(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "summary AGE+SEX");
        assert_eq!(mutation.next_source, "summary AGE+SEX\n  use ADSL\nend");
    }

    #[test]
    fn set_summary_stats_rewrites_continuous_metrics() {
        let source = "summary AGE by TRT01A\n  use ADSL\n  stats continuous=mean_sd\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryStats {
                variable_kind: "continuous".to_string(),
                metric_names: vec![
                    "n".to_string(),
                    "mean_sd".to_string(),
                    "min_max".to_string(),
                ],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  stats continuous=n,mean_sd,min_max");
    }

    #[test]
    fn set_summary_compare_inserts_compare_statement() {
        let source = "summary AGE by TRT01A\n  use ADSL\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryCompare {
                enabled: true,
                method_name: "auto".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  compare by TRT01A");
    }

    #[test]
    fn set_summary_ordinal_variables_inserts_ordinal_statement() {
        let source = "summary AGE+AVALCAT by TRT01A\n  use ADSL\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryOrdinalVariables {
                variable_names: vec!["AVALCAT".to_string()],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  ordinal AVALCAT");
    }

    #[test]
    fn set_summary_compare_result_columns_inserts_statement() {
        let source = "summary AGE by TRT01A\n  use ADSL\n  compare\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryCompareResultColumns {
                column_names: vec!["p_value".to_string(), "method".to_string()],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  compare_columns p_value, method");
    }

    #[test]
    fn set_summary_compare_policy_inserts_statement() {
        let source = "summary AGE by TRT01A\n  use ADSL\n  compare\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryComparePolicy {
                variable_kind: "continuous".to_string(),
                policy_name: "nonparametric_only".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(
            mutation.line_text,
            "  compare_policy continuous=nonparametric_only"
        );
    }

    #[test]
    fn set_summary_compare_setting_inserts_statement() {
        let source = "summary AGE by TRT01A\n  use ADSL\n  compare\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryCompareSetting {
                setting_name: "small_sample_total_threshold".to_string(),
                setting_value: "40".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  small_sample_total_threshold 40");
    }

    #[test]
    fn set_summary_compare_p_value_setting_inserts_statement() {
        let source = "summary AGE by TRT01A\n  use ADSL\n  compare\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetSummaryCompareSetting {
                setting_name: "p_value_style".to_string(),
                setting_value: "fixed".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  p_value_style fixed");
    }

    #[test]
    fn set_contrast_response_variable_rewrites_contrast_head() {
        let source = "contrast AGE by TRT01A\n  use ADSL\n  method auto\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetContrastResponseVariable {
                variable_name: "CHG".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "contrast CHG by TRT01A");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADSL\n  method auto\nend"
        );
    }

    #[test]
    fn set_contrast_group_by_rewrites_contrast_head() {
        let source = "contrast AGE by TRT01A\n  use ADSL\n  method auto\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetContrastGroupBy {
                variable_name: "SEX".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "contrast AGE by SEX");
        assert_eq!(
            mutation.next_source,
            "contrast AGE by SEX\n  use ADSL\n  method auto\nend"
        );
    }

    #[test]
    fn apply_visit_axis_rewrites_visit_statement_without_level_value() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT = \"Week 12\"\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::ApplyVisitAxis {
                variable_name: "AVISIT".to_string(),
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  visit AVISIT");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT\nend"
        );
    }

    #[test]
    fn remove_visit_axis_removes_bare_visit_statement() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::RemoveVisitAxis,
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  visit AVISIT");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADLB\nend"
        );
    }

    #[test]
    fn remove_visit_axis_does_not_remove_visit_filter() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT = \"Week 12\"\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::RemoveVisitAxis,
        });

        assert!(mutation.is_none());
    }

    #[test]
    fn remove_contrast_paired_removes_variable_strategy_and_reference() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  paired AVISIT\n  paired all_vs_control reference \"Baseline\"\n  paired reference \"Baseline\" vs \"Week 12\"\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::RemoveContrastPaired,
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  paired AVISIT");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADLB\nend"
        );
    }

    #[test]
    fn set_contrast_compare_reference_clears_paired_lines() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  paired AVISIT\n  paired all_vs_control reference \"Baseline\"\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetContrastCompareReference {
                reference_level: "Placebo".to_string(),
                comparator_levels: vec!["High Dose".to_string()],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  compare reference \"Placebo\" vs \"High Dose\"");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADLB\n  compare reference \"Placebo\" vs \"High Dose\"\nend"
        );
    }

    #[test]
    fn set_contrast_paired_reference_clears_compare_lines() {
        let source = "contrast CHG by TRT01A\n  use ADLB\n  compare reference \"Placebo\" vs \"High Dose\"\nend";
        let mutation = apply_authoring_mutation(&ApplyAuthoringMutationRequest {
            source: source.to_string(),
            block_index: Some(0),
            action: AuthoringMutationAction::SetContrastPairedReference {
                reference_level: "Baseline".to_string(),
                comparator_levels: vec!["Week 12".to_string()],
            },
        })
        .expect("mutation");

        assert_eq!(mutation.line_text, "  paired reference \"Baseline\" vs \"Week 12\"");
        assert_eq!(
            mutation.next_source,
            "contrast CHG by TRT01A\n  use ADLB\n  paired reference \"Baseline\" vs \"Week 12\"\nend"
        );
    }
}
