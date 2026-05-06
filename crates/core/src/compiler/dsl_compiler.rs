use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::compiler::axis_member_resolver::{AxisMember, AxisMemberResolution};
use crate::compiler::resolve_axis_members;
use crate::dsl::ast::{ComparisonOp, LogicalOp};
use crate::dsl::{
    normalize_contrast_block, normalize_summary_block, parse_document,
    validate_normalized_summary_intent, Diagnostic, DslDocument, FilterExpr, LiteralValue,
    NormalizeContext, TableBlock,
};
use crate::intent::normalized_contrast_intent::{
    ContrastCompareStrategyKind, ContrastComparisonFamily, ContrastDecisionFamily,
    ContrastDecisionRuleSpec, ContrastOutcomePreference, ContrastPairingKind,
    ContrastProjectionSlotKind, ContrastReportBundle, ContrastShellKind, NormalizedContrastIntent,
};
use crate::intent::normalized_summary_intent::NormalizedSummaryIntent;
use crate::semantics::dataset_semantics::DatasetSemanticProfile;
use crate::semantics::value_domain::VariableDomainProfile;
use crate::semantics::variable_catalog::VariableCatalogEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDslRequest {
    pub source: String,
    // 变量目录已去掉 dataset_name，当前数据集上下文在 request 层显式给出。
    pub dataset_name: String,
    pub dataset_semantic_profile: Option<DatasetSemanticProfile>,
    pub variable_catalog: Vec<VariableCatalogEntry>,
    pub variable_domains: BTreeMap<String, VariableDomainProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDslResponse {
    pub document: Option<DslDocument>,
    pub authoring: CompileDslAuthoringSnapshot,
    pub normalized_summaries: Vec<NormalizedSummaryIntent>,
    pub normalized_contrasts: Vec<NormalizedContrastIntent>,
    pub summary_contracts: Vec<CompiledSummaryContract>,
    pub contrast_contracts: Vec<CompiledContrastContract>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileDslAuthoringSnapshot {
    pub active_block_kind: Option<AuthoringBlockKind>,
    pub active_block_index: Option<usize>,
    pub summary_snapshots: Vec<SummaryAuthoringSnapshot>,
    pub contrast_snapshots: Vec<ContrastAuthoringSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthoringBlockKind {
    Summary,
    Contrast,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthoringBindingSnapshot {
    pub dataset_name: Option<String>,
    pub group_by: Option<String>,
    pub population_variable: Option<String>,
    pub visit_variable: Option<String>,
    pub visit_value: Option<String>,
    pub visit_mode: Option<String>,
    pub where_clauses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SummaryAuthoringSnapshot {
    pub block_index: usize,
    pub binding: AuthoringBindingSnapshot,
    pub variables: Vec<String>,
    pub ordinal_variables: Vec<String>,
    pub compare_result_columns: Vec<String>,
    pub continuous_compare_policy: String,
    pub categorical_compare_policy: String,
    pub normality_rule: String,
    pub normality_alpha: String,
    pub expected_count_threshold: String,
    pub sparse_cell_ratio_threshold: String,
    pub small_sample_total_threshold: String,
    pub p_value_digits: String,
    pub p_value_floor: String,
    pub p_value_style: String,
    pub method_name: Option<String>,
    pub continuous_stats: Vec<String>,
    pub categorical_stats: Vec<String>,
    pub binary_stats: Vec<String>,
    pub compare_enabled: bool,
    pub compare_method_name: Option<String>,
    pub adjust_variables: Vec<String>,
    pub report_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastAuthoringSnapshot {
    pub block_index: usize,
    pub binding: AuthoringBindingSnapshot,
    pub endpoint_variable: Option<String>,
    pub analysis_variable: Option<String>,
    pub response_variable: Option<String>,
    pub method_name: Option<String>,
    pub subject_variable: Option<String>,
    pub success_level: Option<String>,
    pub compare_strategy: Option<String>,
    pub reference_level: Option<String>,
    pub comparator_levels: Vec<String>,
    pub effect_type: Option<String>,
    pub paired_variable: Option<String>,
    pub paired_strategy: Option<String>,
    pub paired_reference_level: Option<String>,
    pub paired_comparator_levels: Vec<String>,
    pub decision_family: Option<String>,
    pub decision_direction: Option<String>,
    pub decision_margin: Option<String>,
    pub decision_margin_lower: Option<String>,
    pub decision_margin_upper: Option<String>,
    pub alpha: Option<String>,
    pub sidedness: Option<String>,
    pub adjust_variables: Vec<String>,
    pub report_items: Vec<String>,
}

// compiler 现在显式产出 summary contract，
// 让 shell / binding / render / export 复用同一份 resolved members。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledSummaryContract {
    pub block_index: usize,
    pub intent: NormalizedSummaryIntent,
    pub axis_resolution: AxisMemberResolution,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastContract {
    pub block_index: usize,
    pub intent: NormalizedContrastIntent,
    pub plugin_binding_hint: CompiledContrastPluginBindingHint,
    pub comparison_unit: CompiledContrastComparisonUnit,
    pub compare_strategy: CompiledContrastCompareStrategyBinding,
    pub scope_resolution: CompiledContrastScopeResolution,
    pub decision_binding: Option<CompiledContrastDecisionBinding>,
    pub group_members: Vec<CompiledContrastGroupMember>,
    pub report_bundle: CompiledContrastReportBundleBinding,
    pub projection_slots: Vec<CompiledContrastProjectionSlot>,
    pub shell_binding: CompiledContrastShellBinding,
    pub row_axis_resolution: AxisMemberResolution,
    pub column_axis_resolution: AxisMemberResolution,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastPluginBindingHint {
    pub method_name: String,
    pub plugin_key: String,
    pub family: CompiledContrastMethodFamily,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastMethodFamily {
    GroupComparison,
    Regression,
    MixedEffects,
    Survival,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastGroupMember {
    pub value: String,
    pub label: String,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastComparisonUnit {
    pub contrast_id: String,
    pub comparison_label: String,
    pub comparison_family: CompiledContrastComparisonFamily,
    pub estimand_label: String,
    pub decision_family: Option<CompiledContrastDecisionFamily>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastCompareStrategyBinding {
    pub strategy_key: String,
    pub strategy_label: String,
    pub strategy_kind: CompiledContrastCompareStrategyKind,
    pub expands_to_multiple_contracts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastScopeResolution {
    pub reference: Option<CompiledContrastScopeMember>,
    pub comparators: Vec<CompiledContrastScopeMember>,
    pub time_ref: Option<CompiledContrastScopeMember>,
    pub time_target: Option<CompiledContrastScopeMember>,
    pub pairing: CompiledContrastPairingKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastScopeMember {
    pub scope_id: String,
    pub scope_kind: CompiledContrastScopeKind,
    pub variable: String,
    pub value: String,
    pub label: String,
    pub order: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastReportBundleBinding {
    pub bundle_key: String,
    pub bundle_label: String,
    pub slot_kinds: Vec<ContrastProjectionSlotKind>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastShellBinding {
    pub shell_key: String,
    pub shell_label: String,
    pub row_axis_roles: Vec<String>,
    pub column_axis_roles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastDecisionBinding {
    pub family: CompiledContrastDecisionFamily,
    pub outcome_preference: Option<CompiledContrastOutcomePreference>,
    pub alpha: Option<String>,
    pub sidedness: Option<String>,
    pub alpha_family_wise: Option<String>,
    pub alpha_per_tail: Option<String>,
    pub alpha_interpretation: Option<String>,
    pub evaluation_side: String,
    pub conclusion_rule_key: String,
    pub conclusion_rule_label: String,
    pub formatter_key: String,
    pub narrative_template_key: String,
    pub positive_conclusion_text: String,
    pub negative_conclusion_text: String,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledContrastProjectionSlot {
    pub key: String,
    pub label: String,
    pub bundle_kind: CompiledContrastBundleKind,
    pub source_report_item: String,
    pub slot_kind: ContrastProjectionSlotKind,
    pub field_keys: Vec<String>,
    pub render_mode: CompiledContrastRenderMode,
    pub default_column_role: String,
    pub sortable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastRenderMode {
    SingleValueCell,
    CompositeTextCell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastBundleKind {
    Descriptive,
    Contrast,
    Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastComparisonFamily {
    BetweenGroup,
    WithinGroupTime,
    BetweenGroupChange,
    LongitudinalBetweenGroup,
    BinaryEffect,
    TimeToEvent,
    SubgroupInteraction,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastDecisionFamily {
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastCompareStrategyKind {
    Auto,
    ReferenceVs,
    AllVsControl,
    Pairwise,
    Trend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastOutcomePreference {
    HigherBetter,
    LowerBetter,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastScopeKind {
    GroupLevel,
    TimeLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompiledContrastPairingKind {
    Unpaired,
    Paired,
    Auto,
}

pub fn compile_dsl(request: &CompileDslRequest) -> CompileDslResponse {
    let document = match parse_document(&request.source) {
        Ok(document) => document,
        Err(diagnostics) => {
            return CompileDslResponse {
                document: None,
                authoring: CompileDslAuthoringSnapshot::empty(),
                normalized_summaries: Vec::new(),
                normalized_contrasts: Vec::new(),
                summary_contracts: Vec::new(),
                contrast_contracts: Vec::new(),
                diagnostics,
            };
        }
    };

    let mut normalized_summaries = Vec::new();
    let mut normalized_contrasts = Vec::new();
    let mut summary_contracts = Vec::new();
    let mut contrast_contracts = Vec::new();
    let mut summary_snapshots = Vec::new();
    let mut contrast_snapshots = Vec::new();
    let mut diagnostics = Vec::new();
    let context = NormalizeContext::default();

    for (block_index, block) in document.blocks.iter().enumerate() {
        match block {
            TableBlock::Summary(summary_block) => {
                match normalize_summary_block(summary_block, &context) {
                    Ok(intent) => {
                        summary_snapshots
                            .push(build_summary_authoring_snapshot(block_index, &intent));
                        diagnostics.extend(validate_normalized_summary_intent(
                            &intent,
                            &request.dataset_name,
                            &request.variable_catalog,
                            request.dataset_semantic_profile.as_ref(),
                        ));
                        let axis_resolution =
                            resolve_axis_members(&intent, &request.variable_domains);
                        summary_contracts.push(CompiledSummaryContract {
                            block_index,
                            intent: intent.clone(),
                            axis_resolution,
                        });
                        normalized_summaries.push(intent);
                    }
                    Err(mut block_diagnostics) => diagnostics.append(&mut block_diagnostics),
                }
            }
            TableBlock::Contrast(contrast_block) => {
                match normalize_contrast_block(contrast_block, &context) {
                    Ok(intent) => {
                        let enriched_intent = enrich_contrast_semantic_defaults(
                            intent,
                            request.dataset_semantic_profile.as_ref(),
                        );
                        contrast_snapshots.push(build_contrast_authoring_snapshot(
                            block_index,
                            &enriched_intent,
                        ));
                        let expanded_intents = expand_contrast_intent_fanout(
                            &enriched_intent,
                            &request.variable_domains,
                        );
                        for expanded_intent in expanded_intents {
                            let group_members = resolve_contrast_group_members(
                                &expanded_intent,
                                &request.variable_domains,
                            );
                            let report_bundle = resolve_contrast_report_bundle(&expanded_intent);
                            let projection_slots =
                                resolve_contrast_projection_slots(&expanded_intent, &report_bundle);
                            let shell_binding =
                                resolve_contrast_shell_binding(&expanded_intent, &projection_slots);
                            let row_axis_resolution = resolve_contrast_row_axis_members(
                                &expanded_intent,
                                &group_members,
                                &shell_binding,
                            );
                            let column_axis_resolution = resolve_contrast_column_axis_members(
                                &expanded_intent,
                                &group_members,
                                &projection_slots,
                                &shell_binding,
                            );
                            contrast_contracts.push(CompiledContrastContract {
                                block_index,
                                plugin_binding_hint: resolve_contrast_plugin_binding_hint(
                                    &expanded_intent,
                                    &request.variable_catalog,
                                ),
                                comparison_unit: resolve_contrast_comparison_unit(&expanded_intent),
                                compare_strategy: resolve_contrast_compare_strategy_binding(
                                    &expanded_intent,
                                ),
                                scope_resolution: resolve_contrast_scope_resolution(
                                    &expanded_intent,
                                ),
                                decision_binding: resolve_contrast_decision_binding(
                                    &expanded_intent,
                                ),
                                group_members,
                                report_bundle,
                                projection_slots,
                                shell_binding,
                                row_axis_resolution,
                                column_axis_resolution,
                                diagnostics: Vec::new(),
                                intent: expanded_intent.clone(),
                            });
                            normalized_contrasts.push(expanded_intent);
                        }
                    }
                    Err(mut block_diagnostics) => diagnostics.append(&mut block_diagnostics),
                }
            }
        }
    }

    let active_block_kind = active_authoring_block_kind_from_document(&document);
    let active_block_index = document.blocks.first().map(|_| 0);

    CompileDslResponse {
        document: Some(document),
        authoring: CompileDslAuthoringSnapshot {
            active_block_kind,
            active_block_index,
            summary_snapshots,
            contrast_snapshots,
        },
        normalized_summaries,
        normalized_contrasts,
        summary_contracts,
        contrast_contracts,
        diagnostics,
    }
}

impl CompileDslAuthoringSnapshot {
    pub fn empty() -> Self {
        Self {
            active_block_kind: None,
            active_block_index: None,
            summary_snapshots: Vec::new(),
            contrast_snapshots: Vec::new(),
        }
    }
}

fn active_authoring_block_kind_from_document(document: &DslDocument) -> Option<AuthoringBlockKind> {
    match document.blocks.first() {
        Some(TableBlock::Summary(_)) => Some(AuthoringBlockKind::Summary),
        Some(TableBlock::Contrast(_)) => Some(AuthoringBlockKind::Contrast),
        None => None,
    }
}

fn build_summary_authoring_snapshot(
    block_index: usize,
    intent: &NormalizedSummaryIntent,
) -> SummaryAuthoringSnapshot {
    SummaryAuthoringSnapshot {
        block_index,
        binding: build_authoring_binding_snapshot(
            Some(intent.dataset.value.clone()),
            intent
                .group_by
                .as_ref()
                .map(|group_by| group_by.value.clone()),
            &intent.filters,
            None,
        ),
        variables: intent
            .variables
            .iter()
            .map(|variable| variable.value.clone())
            .collect(),
        ordinal_variables: intent
            .ordinal_variables
            .value
            .iter()
            .map(|variable| variable.value.clone())
            .collect(),
        compare_result_columns: intent
            .compare_policy
            .result_columns
            .value
            .iter()
            .map(|column| column.value.clone())
            .collect(),
        continuous_compare_policy: intent.compare_policy.continuous_policy.value.value.clone(),
        categorical_compare_policy: intent.compare_policy.categorical_policy.value.value.clone(),
        normality_rule: intent.compare_policy.normality_rule.value.value.clone(),
        normality_alpha: intent.compare_policy.normality_alpha.value.value.clone(),
        expected_count_threshold: intent.compare_policy.expected_count_threshold.value.value.clone(),
        sparse_cell_ratio_threshold: intent
            .compare_policy
            .sparse_cell_ratio_threshold
            .value
            .value
            .clone(),
        small_sample_total_threshold: intent
            .compare_policy
            .small_sample_total_threshold
            .value
            .value
            .clone(),
        p_value_digits: intent.compare_policy.p_value_digits.value.value.clone(),
        p_value_floor: intent.compare_policy.p_value_floor.value.value.clone(),
        p_value_style: intent.compare_policy.p_value_style.value.value.clone(),
        method_name: intent
            .method_binding
            .value
            .as_ref()
            .map(|method| method.value.clone()),
        continuous_stats: intent
            .stats_policy
            .continuous
            .value
            .iter()
            .map(|metric| metric.value.clone())
            .collect(),
        categorical_stats: intent
            .stats_policy
            .categorical
            .value
            .iter()
            .map(|metric| metric.value.clone())
            .collect(),
        binary_stats: intent
            .stats_policy
            .binary
            .value
            .iter()
            .map(|metric| metric.value.clone())
            .collect(),
        compare_enabled: intent.compare_policy.enabled,
        compare_method_name: Some(intent.compare_policy.method.value.clone()),
        adjust_variables: intent
            .adjustment
            .value
            .iter()
            .map(|variable| variable.value.clone())
            .collect(),
        report_items: intent
            .report_spec
            .value
            .iter()
            .map(|item| item.value.clone())
            .collect(),
    }
}

fn build_contrast_authoring_snapshot(
    block_index: usize,
    intent: &NormalizedContrastIntent,
) -> ContrastAuthoringSnapshot {
    let decision_rule = intent.decision_rule.value.as_ref();
    let report_items = if intent.report_spec.value.is_empty() {
        vec![contrast_report_bundle_key_string(
            intent.report_bundle.value,
        )]
    } else {
        intent
            .report_spec
            .value
            .iter()
            .map(|item| item.value.clone())
            .collect()
    };

    ContrastAuthoringSnapshot {
        block_index,
        binding: build_authoring_binding_snapshot(
            Some(intent.dataset.value.clone()),
            Some(intent.group_by.value.clone()),
            &intent.filters,
            intent
                .contrast_scope
                .visit_axis
                .as_ref()
                .map(|variable| variable.value.clone()),
        ),
        endpoint_variable: Some(intent.endpoint_variable.value.clone()),
        analysis_variable: Some(intent.analysis_variable.value.clone()),
        response_variable: Some(intent.response_variable.value.clone()),
        method_name: intent
            .method_binding
            .value
            .as_ref()
            .map(|method| method.value.clone()),
        subject_variable: intent
            .subject_variable
            .value
            .as_ref()
            .map(|variable| variable.value.clone()),
        success_level: intent.binary_success_level.value.clone(),
        compare_strategy: Some(contrast_compare_strategy_key(
            intent.contrast_scope.compare_strategy,
        )),
        reference_level: intent
            .contrast_scope
            .reference
            .as_ref()
            .map(|reference| reference.level_value.clone()),
        comparator_levels: intent
            .contrast_scope
            .comparators
            .iter()
            .map(|comparator| comparator.level_value.clone())
            .collect(),
        effect_type: authored_contrast_effect_type(intent.estimand.value.effect_type),
        paired_variable: intent
            .contrast_scope
            .paired_variable
            .as_ref()
            .map(|variable| variable.value.clone()),
        paired_strategy: intent
            .contrast_scope
            .paired_compare_strategy
            .map(contrast_compare_strategy_key),
        paired_reference_level: intent
            .contrast_scope
            .paired_reference
            .as_ref()
            .map(|reference| reference.level_value.clone()),
        paired_comparator_levels: intent
            .contrast_scope
            .paired_comparators
            .iter()
            .map(|comparator| comparator.level_value.clone())
            .collect(),
        decision_family: decision_rule.and_then(authored_decision_family),
        decision_direction: decision_rule.and_then(authored_decision_direction),
        decision_margin: decision_rule.and_then(authored_decision_margin),
        decision_margin_lower: decision_rule.and_then(authored_decision_margin_lower),
        decision_margin_upper: decision_rule.and_then(authored_decision_margin_upper),
        alpha: decision_rule.and_then(authored_decision_alpha),
        sidedness: decision_rule.and_then(authored_decision_sidedness),
        adjust_variables: intent
            .adjustment
            .value
            .iter()
            .map(|variable| variable.value.clone())
            .collect(),
        report_items,
    }
}

fn build_authoring_binding_snapshot(
    dataset_name: Option<String>,
    group_by: Option<String>,
    filters: &[crate::intent::common::FilterExprWithOrigin],
    visit_axis_variable: Option<String>,
) -> AuthoringBindingSnapshot {
    let population_variable = filters
        .iter()
        .find(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Population
            )
        })
        .and_then(extract_eq_filter)
        .map(|(variable, _)| variable);
    let visit_binding = filters
        .iter()
        .find(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Visit
            )
        })
        .and_then(extract_eq_filter);
    let where_clauses = filters
        .iter()
        .filter(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Where
            )
        })
        .map(|filter| format_filter_expr(&filter.value))
        .collect();

    AuthoringBindingSnapshot {
        dataset_name,
        group_by,
        population_variable,
        visit_variable: visit_axis_variable
            .clone()
            .or_else(|| visit_binding.as_ref().map(|(variable, _)| variable.clone())),
        visit_value: visit_binding.map(|(_, value)| value),
        visit_mode: if visit_axis_variable.is_some() {
            Some("axis".to_string())
        } else if filters.iter().any(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Visit
            )
        }) {
            Some("filter".to_string())
        } else {
            None
        },
        where_clauses,
    }
}

fn extract_eq_filter(
    filter: &crate::intent::common::FilterExprWithOrigin,
) -> Option<(String, String)> {
    match &filter.value {
        FilterExpr::Comparison {
            left, op, right, ..
        } if matches!(op, ComparisonOp::Eq) => match (left.as_ref(), right.as_ref()) {
            (
                FilterExpr::Identifier(identifier),
                FilterExpr::Literal(LiteralValue::String { value, .. }),
            )
            | (
                FilterExpr::Identifier(identifier),
                FilterExpr::Literal(LiteralValue::Number { value, .. }),
            ) => Some((identifier.value.clone(), value.clone())),
            _ => None,
        },
        _ => None,
    }
}

fn visit_filter_binding(intent: &NormalizedContrastIntent) -> Option<(String, String)> {
    intent
        .filters
        .iter()
        .find(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Visit
            )
        })
        .and_then(extract_eq_filter)
}

fn visit_label_for_level(
    variable_name: &str,
    level_value: &str,
    intent: &NormalizedContrastIntent,
) -> Option<String> {
    if let Some(scope) = &intent.contrast_scope.time_target {
        if scope.time_variable.value == variable_name && scope.level_value == level_value {
            return scope
                .level_label
                .clone()
                .or_else(|| Some(scope.level_value.clone()));
        }
    }

    intent
        .contrast_scope
        .visit_axis
        .as_ref()
        .filter(|variable| variable.value == variable_name)
        .map(|_| level_value.to_string())
}

fn format_filter_expr(expr: &FilterExpr) -> String {
    match expr {
        FilterExpr::Identifier(identifier) => identifier.value.clone(),
        FilterExpr::Literal(LiteralValue::String { value, .. }) => format!("\"{value}\""),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.clone(),
        FilterExpr::Comparison {
            left, op, right, ..
        } => format!(
            "{} {} {}",
            format_filter_expr(left),
            comparison_op_symbol(*op),
            format_filter_expr(right)
        ),
        FilterExpr::Not { expr, .. } => format!("not ({})", format_filter_expr(expr)),
        FilterExpr::Logical {
            left, op, right, ..
        } => format!(
            "({}) {} ({})",
            format_filter_expr(left),
            logical_op_symbol(*op),
            format_filter_expr(right)
        ),
    }
}

fn comparison_op_symbol(op: ComparisonOp) -> &'static str {
    match op {
        ComparisonOp::Eq => "==",
        ComparisonOp::NotEq => "!=",
        ComparisonOp::Gt => ">",
        ComparisonOp::Gte => ">=",
        ComparisonOp::Lt => "<",
        ComparisonOp::Lte => "<=",
    }
}

fn logical_op_symbol(op: LogicalOp) -> &'static str {
    match op {
        LogicalOp::And => "and",
        LogicalOp::Or => "or",
    }
}

fn contrast_compare_strategy_key(strategy: ContrastCompareStrategyKind) -> String {
    match strategy {
        ContrastCompareStrategyKind::Auto => "auto",
        ContrastCompareStrategyKind::ReferenceVs => "reference_vs",
        ContrastCompareStrategyKind::AllVsControl => "all_vs_control",
        ContrastCompareStrategyKind::Pairwise => "pairwise",
        ContrastCompareStrategyKind::Trend => "trend",
    }
    .to_string()
}

fn contrast_effect_type_key(
    effect_type: crate::intent::normalized_contrast_intent::ContrastEffectType,
) -> String {
    match effect_type {
        crate::intent::normalized_contrast_intent::ContrastEffectType::Difference => "difference",
        crate::intent::normalized_contrast_intent::ContrastEffectType::ChangeDifference => {
            "change_difference"
        }
        crate::intent::normalized_contrast_intent::ContrastEffectType::Ratio => "ratio",
        crate::intent::normalized_contrast_intent::ContrastEffectType::RiskDifference => {
            "risk_difference"
        }
        crate::intent::normalized_contrast_intent::ContrastEffectType::RiskRatio => "risk_ratio",
        crate::intent::normalized_contrast_intent::ContrastEffectType::OddsRatio => "odds_ratio",
        crate::intent::normalized_contrast_intent::ContrastEffectType::HazardRatio => {
            "hazard_ratio"
        }
    }
    .to_string()
}

// 连续型默认差值目前不会切换执行分支，因此 authoring snapshot 不再把它回显成显式 DSL 配置。
// 只有真正改变 provider/估计语义的 effect 才继续暴露给前端 authoring。
fn authored_contrast_effect_type(
    effect_type: crate::intent::normalized_contrast_intent::ContrastEffectType,
) -> Option<String> {
    match effect_type {
        crate::intent::normalized_contrast_intent::ContrastEffectType::Difference
        | crate::intent::normalized_contrast_intent::ContrastEffectType::ChangeDifference => None,
        _ => Some(contrast_effect_type_key(effect_type)),
    }
}

fn contrast_decision_family_key(
    family: crate::intent::normalized_contrast_intent::ContrastDecisionFamily,
) -> String {
    match family {
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::DescriptiveOnly => {
            "descriptive_only"
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::Superiority => {
            "superiority"
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::NonInferiority => {
            "non_inferiority"
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::Equivalence => {
            "equivalence"
        }
    }
    .to_string()
}

fn authored_decision_family(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    (!matches!(
        rule.family,
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::DescriptiveOnly
    ))
    .then(|| contrast_decision_family_key(rule.family))
}

fn authored_decision_direction(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    match rule.outcome_preference? {
        crate::intent::normalized_contrast_intent::ContrastOutcomePreference::HigherBetter => {
            Some("higher_better".to_string())
        }
        crate::intent::normalized_contrast_intent::ContrastOutcomePreference::LowerBetter => {
            Some("lower_better".to_string())
        }
        crate::intent::normalized_contrast_intent::ContrastOutcomePreference::Neutral => None,
    }
}

fn authored_decision_margin(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    authored_abs_margin(rule.margin.as_deref())
}

fn authored_decision_margin_lower(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    authored_abs_margin(rule.margin_lower.as_deref())
}

fn authored_decision_margin_upper(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    authored_abs_margin(rule.margin_upper.as_deref())
}

fn authored_abs_margin(value: Option<&str>) -> Option<String> {
    let raw = value?;
    match raw.parse::<f64>() {
        Ok(parsed) => Some({
            let abs = parsed.abs();
            if abs.fract() == 0.0 {
                format!("{abs:.0}")
            } else {
                abs.to_string()
            }
        }),
        Err(_) => Some(raw.trim_start_matches('-').to_string()),
    }
}

fn contrast_sidedness_key(
    sidedness: crate::intent::normalized_contrast_intent::ContrastSidedness,
) -> String {
    match sidedness {
        crate::intent::normalized_contrast_intent::ContrastSidedness::OneSided => "one_sided",
        crate::intent::normalized_contrast_intent::ContrastSidedness::TwoSided => "two_sided",
    }
    .to_string()
}

fn default_contrast_alpha_for_authoring(
    family: crate::intent::normalized_contrast_intent::ContrastDecisionFamily,
) -> Option<&'static str> {
    (!matches!(
        family,
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::DescriptiveOnly
    ))
    .then_some("0.05")
}

fn default_contrast_sidedness_key_for_authoring(
    family: crate::intent::normalized_contrast_intent::ContrastDecisionFamily,
) -> Option<&'static str> {
    match family {
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::Superiority => {
            Some("two_sided")
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::NonInferiority => {
            Some("one_sided")
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::Equivalence => {
            Some("two_sided")
        }
        crate::intent::normalized_contrast_intent::ContrastDecisionFamily::DescriptiveOnly => None,
    }
}

fn authored_decision_alpha(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    let alpha = rule.alpha.clone()?;
    if default_contrast_alpha_for_authoring(rule.family) == Some(alpha.as_str()) {
        None
    } else {
        Some(alpha)
    }
}

fn authored_decision_sidedness(
    rule: &crate::intent::normalized_contrast_intent::ContrastDecisionRuleSpec,
) -> Option<String> {
    let sidedness = rule.sidedness.map(contrast_sidedness_key)?;
    if default_contrast_sidedness_key_for_authoring(rule.family) == Some(sidedness.as_str()) {
        None
    } else {
        Some(sidedness)
    }
}

fn contrast_report_bundle_key_string(
    bundle: crate::intent::normalized_contrast_intent::ContrastReportBundle,
) -> String {
    match bundle {
        crate::intent::normalized_contrast_intent::ContrastReportBundle::ContrastBasic => {
            "contrast_basic"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::ContrastWithDescriptives => {
            "contrast_with_descriptives"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::DecisionSuperiority => {
            "decision_superiority"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::DecisionNonInferiority => {
            "decision_non_inferiority"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::DecisionEquivalence => {
            "decision_equivalence"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::TrendBasic => {
            "trend_basic"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::BinaryEffectBasic => {
            "binary_effect_basic"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::TimeToEventBasic => {
            "time_to_event_basic"
        }
        crate::intent::normalized_contrast_intent::ContrastReportBundle::Custom => "custom",
    }
    .to_string()
}

fn resolve_contrast_group_members(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<CompiledContrastGroupMember> {
    if let Some(reference) = &intent.contrast_scope.reference {
        let mut members = Vec::new();
        members.push(compiled_group_member_for_level(
            &intent.group_by.value,
            &reference.level_value,
            reference.level_label.as_deref(),
            0,
            variable_domains,
        ));
        for (index, comparator) in intent.contrast_scope.comparators.iter().enumerate() {
            members.push(compiled_group_member_for_level(
                &intent.group_by.value,
                &comparator.level_value,
                comparator.level_label.as_deref(),
                index + 1,
                variable_domains,
            ));
        }
        return members;
    }

    variable_domains
        .get(&intent.group_by.value)
        .map(|domain| {
            domain
                .levels
                .iter()
                .map(|level| CompiledContrastGroupMember {
                    value: level.value.clone(),
                    label: level.label.clone(),
                    order: level.order,
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn compiled_group_member_for_level(
    variable: &str,
    level_value: &str,
    level_label: Option<&str>,
    default_order: usize,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> CompiledContrastGroupMember {
    if let Some(domain) = variable_domains.get(variable) {
        if let Some(level) = domain
            .levels
            .iter()
            .find(|level| level.value == level_value)
        {
            return CompiledContrastGroupMember {
                value: level.value.clone(),
                label: level.label.clone(),
                order: level.order,
            };
        }
    }

    CompiledContrastGroupMember {
        value: level_value.to_string(),
        label: level_label.unwrap_or(level_value).to_string(),
        order: default_order,
    }
}

fn resolve_contrast_plugin_binding_hint(
    intent: &NormalizedContrastIntent,
    variable_catalog: &[VariableCatalogEntry],
) -> CompiledContrastPluginBindingHint {
    let resolved_method_name = intent
        .method_binding
        .value
        .as_ref()
        .map(|method| method.value.clone())
        .unwrap_or_else(|| default_contrast_method_name(intent, variable_catalog));

    let (plugin_key, family) = match resolved_method_name.as_str() {
        "trend_test" => (
            "trend_test".to_string(),
            CompiledContrastMethodFamily::GroupComparison,
        ),
        "ancova" | "anova" => (
            resolved_method_name.clone(),
            CompiledContrastMethodFamily::GroupComparison,
        ),
        "linear" => (
            "linear_regression".to_string(),
            CompiledContrastMethodFamily::Regression,
        ),
        "logistic" => (
            "logistic_regression".to_string(),
            CompiledContrastMethodFamily::Regression,
        ),
        "cox" => (
            "cox_regression".to_string(),
            CompiledContrastMethodFamily::Survival,
        ),
        "mmrm" => (
            "mixed_effects".to_string(),
            CompiledContrastMethodFamily::MixedEffects,
        ),
        other => (other.to_string(), CompiledContrastMethodFamily::Custom),
    };

    CompiledContrastPluginBindingHint {
        method_name: resolved_method_name,
        plugin_key,
        family,
    }
}

fn default_contrast_method_name(
    intent: &NormalizedContrastIntent,
    variable_catalog: &[VariableCatalogEntry],
) -> String {
    if matches!(
        intent.contrast_scope.compare_strategy,
        ContrastCompareStrategyKind::Trend
    ) {
        return "trend_test".to_string();
    }
    let analysis_type = variable_catalog
        .iter()
        .find(|entry| entry.name == intent.response_variable.value)
        .and_then(|entry| entry.analysis_type.as_deref())
        .map(|value| value.to_ascii_lowercase());

    match analysis_type.as_deref() {
        Some("binary") => "score".to_string(),
        Some("categorical") => "logistic".to_string(),
        _ => "ancova".to_string(),
    }
}

fn resolve_contrast_comparison_unit(
    intent: &NormalizedContrastIntent,
) -> CompiledContrastComparisonUnit {
    let reference_label = intent.contrast_scope.reference.as_ref().map(|reference| {
        reference
            .level_label
            .clone()
            .unwrap_or_else(|| reference.level_value.clone())
    });
    let comparator_label = intent.contrast_scope.comparators.first().map(|comparator| {
        comparator
            .level_label
            .clone()
            .unwrap_or_else(|| comparator.level_value.clone())
    });
    let comparison_label = match (reference_label.as_ref(), comparator_label.as_ref()) {
        (Some(reference), Some(comparator)) => format!("{comparator} vs {reference}"),
        _ => intent.endpoint_variable.value.clone(),
    };
    CompiledContrastComparisonUnit {
        contrast_id: format!(
            "{}_{}_by_{}",
            intent.analysis_variable.value.to_ascii_lowercase(),
            comparator_label
                .as_deref()
                .map(slugify)
                .unwrap_or_else(|| "overall".to_string()),
            intent.group_by.value.to_ascii_lowercase()
        ),
        comparison_label,
        comparison_family: map_compiled_comparison_family(intent.contrast_scope.comparison_family),
        estimand_label: format!("{:?}", intent.estimand.value.effect_type),
        decision_family: intent
            .decision_rule
            .value
            .as_ref()
            .and_then(|rule| match rule.family {
                ContrastDecisionFamily::DescriptiveOnly => None,
                ContrastDecisionFamily::Superiority => {
                    Some(CompiledContrastDecisionFamily::Superiority)
                }
                ContrastDecisionFamily::NonInferiority => {
                    Some(CompiledContrastDecisionFamily::NonInferiority)
                }
                ContrastDecisionFamily::Equivalence => {
                    Some(CompiledContrastDecisionFamily::Equivalence)
                }
            }),
    }
}

fn resolve_contrast_compare_strategy_binding(
    intent: &NormalizedContrastIntent,
) -> CompiledContrastCompareStrategyBinding {
    let strategy_kind = match intent.contrast_scope.compare_strategy {
        ContrastCompareStrategyKind::Auto => CompiledContrastCompareStrategyKind::Auto,
        ContrastCompareStrategyKind::ReferenceVs => {
            CompiledContrastCompareStrategyKind::ReferenceVs
        }
        ContrastCompareStrategyKind::AllVsControl => {
            CompiledContrastCompareStrategyKind::AllVsControl
        }
        ContrastCompareStrategyKind::Pairwise => CompiledContrastCompareStrategyKind::Pairwise,
        ContrastCompareStrategyKind::Trend => CompiledContrastCompareStrategyKind::Trend,
    };
    let (strategy_key, strategy_label) = match strategy_kind {
        CompiledContrastCompareStrategyKind::Auto => ("auto", "Auto"),
        CompiledContrastCompareStrategyKind::ReferenceVs => ("reference_vs", "Reference vs"),
        CompiledContrastCompareStrategyKind::AllVsControl => ("all_vs_control", "All vs Control"),
        CompiledContrastCompareStrategyKind::Pairwise => ("pairwise", "Pairwise"),
        CompiledContrastCompareStrategyKind::Trend => ("trend", "Trend"),
    };

    CompiledContrastCompareStrategyBinding {
        strategy_key: strategy_key.to_string(),
        strategy_label: strategy_label.to_string(),
        strategy_kind,
        expands_to_multiple_contracts: matches!(
            strategy_kind,
            CompiledContrastCompareStrategyKind::AllVsControl
                | CompiledContrastCompareStrategyKind::Pairwise
        ) || intent.contrast_scope.comparators.len() > 1,
    }
}

fn resolve_contrast_decision_binding(
    intent: &NormalizedContrastIntent,
) -> Option<CompiledContrastDecisionBinding> {
    // decision binding 把 formatter / narrative / conclusion rule 固化到 contract，
    // 后续 executor 和 renderer 只消费合同，不再各自推导 NI/等效规则。
    let rule = intent.decision_rule.value.as_ref()?;
    let family = match rule.family {
        ContrastDecisionFamily::DescriptiveOnly => return None,
        ContrastDecisionFamily::Superiority => CompiledContrastDecisionFamily::Superiority,
        ContrastDecisionFamily::NonInferiority => CompiledContrastDecisionFamily::NonInferiority,
        ContrastDecisionFamily::Equivalence => CompiledContrastDecisionFamily::Equivalence,
    };
    let outcome_preference = rule.outcome_preference.map(map_compiled_outcome_preference);
    let evaluation_side = decision_evaluation_side(rule);
    let (conclusion_rule_key, conclusion_rule_label, positive, negative) =
        decision_rule_contract(rule, &evaluation_side);
    let formatter_key = format!("contrast.decision.{}", conclusion_rule_key);
    let narrative_template_key = format!("contrast.narrative.{}", conclusion_rule_key);
    let (alpha_family_wise, alpha_per_tail, alpha_interpretation) =
        resolved_decision_alpha_contract(rule);
    let mut diagnostics = Vec::new();
    diagnostics.extend(decision_rule_diagnostics(rule, &evaluation_side));

    Some(CompiledContrastDecisionBinding {
        family,
        outcome_preference,
        alpha: rule.alpha.clone(),
        sidedness: rule.sidedness.map(|value| match value {
            crate::intent::normalized_contrast_intent::ContrastSidedness::OneSided => {
                "one_sided".to_string()
            }
            crate::intent::normalized_contrast_intent::ContrastSidedness::TwoSided => {
                "two_sided".to_string()
            }
        }),
        alpha_family_wise,
        alpha_per_tail,
        alpha_interpretation,
        evaluation_side,
        conclusion_rule_key,
        conclusion_rule_label,
        formatter_key,
        narrative_template_key,
        positive_conclusion_text: positive,
        negative_conclusion_text: negative,
        diagnostics,
    })
}

fn expand_contrast_intent_fanout(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<NormalizedContrastIntent> {
    // compare strategy 在 compiler 阶段完成 fan-out，后续链路只处理标准化后的比较单元。
    if intent.contrast_scope.paired_variable.is_some() {
        return expand_paired_contrast_intents(intent, variable_domains);
    }

    expand_visit_axis_contrasts(intent, variable_domains)
        .into_iter()
        .flat_map(|expanded| match expanded.contrast_scope.compare_strategy {
            ContrastCompareStrategyKind::AllVsControl => {
                expand_all_vs_control_contrasts(&expanded, variable_domains)
            }
            ContrastCompareStrategyKind::Pairwise => {
                expand_pairwise_contrasts(&expanded, variable_domains)
            }
            ContrastCompareStrategyKind::ReferenceVs | ContrastCompareStrategyKind::Auto => {
                expand_reference_vs_contrasts(&expanded)
            }
            ContrastCompareStrategyKind::Trend => vec![expanded],
        })
        .collect()
}

fn expand_paired_contrast_intents(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<NormalizedContrastIntent> {
    let Some(paired_variable) = &intent.contrast_scope.paired_variable else {
        return vec![intent.clone()];
    };
    let Some(group_domain) = variable_domains.get(&intent.group_by.value) else {
        return vec![intent.clone()];
    };
    let paired_comparisons = paired_level_pairs(intent, variable_domains);
    if paired_comparisons.is_empty() {
        return vec![intent.clone()];
    }

    let mut expanded = Vec::new();
    for group_level in &group_domain.levels {
        for (reference, comparator) in &paired_comparisons {
            let mut cloned = intent.clone();
            cloned.filters.push(crate::intent::common::FilterExprWithOrigin {
                value: build_eq_filter_expr(&intent.group_by.value, &group_level.value),
                source_kind: crate::intent::common::FilterSourceKind::Where,
                origin: crate::dsl::normalize::ValueOrigin::Derived,
                span: intent.span,
            });
            cloned.contrast_scope.reference = Some(
                crate::intent::normalized_contrast_intent::ContrastMemberScopeRef {
                    group_variable: paired_variable.clone(),
                    level_value: reference.level_value.clone(),
                    level_label: reference.level_label.clone(),
                    span: reference.span,
                },
            );
            cloned.contrast_scope.comparators = vec![
                crate::intent::normalized_contrast_intent::ContrastMemberScopeRef {
                    group_variable: paired_variable.clone(),
                    level_value: comparator.level_value.clone(),
                    level_label: comparator.level_label.clone(),
                    span: comparator.span,
                },
            ];
            cloned.contrast_scope.time_ref = Some(reference.clone());
            cloned.contrast_scope.time_target = Some(comparator.clone());
            expanded.push(cloned);
        }
    }

    expanded
}

fn paired_level_pairs(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<(
    crate::intent::normalized_contrast_intent::ContrastTimeScopeRef,
    crate::intent::normalized_contrast_intent::ContrastTimeScopeRef,
)> {
    let Some(paired_variable) = &intent.contrast_scope.paired_variable else {
        return Vec::new();
    };
    let Some(domain) = variable_domains.get(&paired_variable.value) else {
        return Vec::new();
    };
    let strategy = intent
        .contrast_scope
        .paired_compare_strategy
        .unwrap_or(ContrastCompareStrategyKind::Pairwise);

    match strategy {
        ContrastCompareStrategyKind::AllVsControl => {
            let Some(reference) = intent.contrast_scope.paired_reference.clone() else {
                return Vec::new();
            };
            domain
                .levels
                .iter()
                .filter(|level| level.value != reference.level_value)
                .map(|level| {
                    (
                        reference.clone(),
                        crate::intent::normalized_contrast_intent::ContrastTimeScopeRef {
                            time_variable: paired_variable.clone(),
                            level_value: level.value.clone(),
                            level_label: Some(level.label.clone()),
                            span: intent.span,
                        },
                    )
                })
                .collect()
        }
        ContrastCompareStrategyKind::ReferenceVs => {
            let Some(reference) = intent.contrast_scope.paired_reference.clone() else {
                return Vec::new();
            };
            let comparators = if intent.contrast_scope.paired_comparators.is_empty() {
                return Vec::new();
            } else {
                intent.contrast_scope.paired_comparators.clone()
            };
            comparators
                .into_iter()
                .map(|comparator| (reference.clone(), comparator))
                .collect()
        }
        ContrastCompareStrategyKind::Pairwise | ContrastCompareStrategyKind::Auto => {
            let mut pairs = Vec::new();
            for left_index in 0..domain.levels.len() {
                for right_index in (left_index + 1)..domain.levels.len() {
                    let left = &domain.levels[left_index];
                    let right = &domain.levels[right_index];
                    pairs.push((
                        crate::intent::normalized_contrast_intent::ContrastTimeScopeRef {
                            time_variable: paired_variable.clone(),
                            level_value: left.value.clone(),
                            level_label: Some(left.label.clone()),
                            span: intent.span,
                        },
                        crate::intent::normalized_contrast_intent::ContrastTimeScopeRef {
                            time_variable: paired_variable.clone(),
                            level_value: right.value.clone(),
                            level_label: Some(right.label.clone()),
                            span: intent.span,
                        },
                    ));
                }
            }
            pairs
        }
        ContrastCompareStrategyKind::Trend => Vec::new(),
    }
}

fn enrich_contrast_semantic_defaults(
    mut intent: NormalizedContrastIntent,
    semantic_profile: Option<&DatasetSemanticProfile>,
) -> NormalizedContrastIntent {
    if intent.subject_variable.value.is_none()
        && matches!(intent.contrast_scope.pairing, ContrastPairingKind::Paired)
    {
        if let Some(subject_id_variable) =
            semantic_profile.and_then(|profile| profile.subject_id_variable.as_ref())
        {
            intent.subject_variable.value = Some(crate::intent::common::VariableRef {
                value: subject_id_variable.clone(),
                span: intent.span,
            });
            intent.subject_variable.origin = crate::dsl::normalize::ValueOrigin::Derived;
        }
    }

    intent
}

fn expand_reference_vs_contrasts(
    intent: &NormalizedContrastIntent,
) -> Vec<NormalizedContrastIntent> {
    if intent.contrast_scope.comparators.len() <= 1 {
        return vec![intent.clone()];
    }

    fan_out_with_comparators(intent, intent.contrast_scope.comparators.clone())
}

fn expand_all_vs_control_contrasts(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<NormalizedContrastIntent> {
    let Some(reference) = intent.contrast_scope.reference.clone() else {
        return vec![intent.clone()];
    };
    let Some(domain) = variable_domains.get(&intent.group_by.value) else {
        return vec![intent.clone()];
    };

    let comparators = domain
        .levels
        .iter()
        .filter(|level| {
            level.value != reference.level_value && level.label != reference.level_value
        })
        .map(
            |level| crate::intent::normalized_contrast_intent::ContrastMemberScopeRef {
                group_variable: intent.group_by.clone(),
                level_value: level.value.clone(),
                level_label: Some(level.label.clone()),
                span: reference.span,
            },
        )
        .collect::<Vec<_>>();

    if comparators.is_empty() {
        vec![intent.clone()]
    } else {
        fan_out_with_comparators(intent, comparators)
    }
}

fn expand_pairwise_contrasts(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<NormalizedContrastIntent> {
    let Some(domain) = variable_domains.get(&intent.group_by.value) else {
        return vec![intent.clone()];
    };

    let mut expanded = Vec::new();
    for left_index in 0..domain.levels.len() {
        for right_index in (left_index + 1)..domain.levels.len() {
            let left = &domain.levels[left_index];
            let right = &domain.levels[right_index];
            let mut cloned = intent.clone();
            cloned.contrast_scope.reference = Some(
                crate::intent::normalized_contrast_intent::ContrastMemberScopeRef {
                    group_variable: intent.group_by.clone(),
                    level_value: left.value.clone(),
                    level_label: Some(left.label.clone()),
                    span: intent.span,
                },
            );
            cloned.contrast_scope.comparators = vec![
                crate::intent::normalized_contrast_intent::ContrastMemberScopeRef {
                    group_variable: intent.group_by.clone(),
                    level_value: right.value.clone(),
                    level_label: Some(right.label.clone()),
                    span: intent.span,
                },
            ];
            expanded.push(cloned);
        }
    }

    if expanded.is_empty() {
        vec![intent.clone()]
    } else {
        expanded
    }
}

fn fan_out_with_comparators(
    intent: &NormalizedContrastIntent,
    comparators: Vec<crate::intent::normalized_contrast_intent::ContrastMemberScopeRef>,
) -> Vec<NormalizedContrastIntent> {
    comparators
        .into_iter()
        .map(|comparator| {
            let mut cloned = intent.clone();
            cloned.contrast_scope.comparators = vec![comparator];
            cloned
        })
        .collect()
}

fn expand_visit_axis_contrasts(
    intent: &NormalizedContrastIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> Vec<NormalizedContrastIntent> {
    let Some(visit_axis) = &intent.contrast_scope.visit_axis else {
        return vec![intent.clone()];
    };
    let Some(domain) = variable_domains.get(&visit_axis.value) else {
        return vec![intent.clone()];
    };

    let expanded = domain
        .levels
        .iter()
        .map(|level| {
            let mut cloned = intent.clone();
            cloned.filters.push(crate::intent::common::FilterExprWithOrigin {
                value: build_eq_filter_expr(&visit_axis.value, &level.value),
                source_kind: crate::intent::common::FilterSourceKind::Visit,
                origin: crate::dsl::normalize::ValueOrigin::Derived,
                span: visit_axis.span,
            });
            // visit <var> 是“按 visit 展开”的轴声明，不应该覆盖 paired 所依赖的 time_ref/time_target。
            // 这里仅把具体 level 写成派生 visit filter，供 provider 和 row axis 消费。
            cloned
        })
        .collect::<Vec<_>>();

    if expanded.is_empty() {
        vec![intent.clone()]
    } else {
        expanded
    }
}

fn build_eq_filter_expr(variable_name: &str, value: &str) -> FilterExpr {
    FilterExpr::Comparison {
        left: Box::new(FilterExpr::Identifier(crate::dsl::ast::Identifier {
            value: variable_name.to_string(),
            span: crate::dsl::ast::SourceSpan::default(),
        })),
        op: ComparisonOp::Eq,
        right: Box::new(FilterExpr::Literal(LiteralValue::String {
            value: value.to_string(),
            span: crate::dsl::ast::SourceSpan::default(),
        })),
        span: crate::dsl::ast::SourceSpan::default(),
    }
}

fn resolve_contrast_scope_resolution(
    intent: &NormalizedContrastIntent,
) -> CompiledContrastScopeResolution {
    CompiledContrastScopeResolution {
        reference: intent.contrast_scope.reference.as_ref().map(|reference| {
            CompiledContrastScopeMember {
                scope_id: format!(
                    "group.{}.{}",
                    reference.group_variable.value.to_ascii_lowercase(),
                    slugify(&reference.level_value)
                ),
                scope_kind: CompiledContrastScopeKind::GroupLevel,
                variable: reference.group_variable.value.clone(),
                value: reference.level_value.clone(),
                label: reference
                    .level_label
                    .clone()
                    .unwrap_or_else(|| reference.level_value.clone()),
                order: 0,
            }
        }),
        comparators: intent
            .contrast_scope
            .comparators
            .iter()
            .enumerate()
            .map(|(index, comparator)| CompiledContrastScopeMember {
                scope_id: format!(
                    "group.{}.{}",
                    comparator.group_variable.value.to_ascii_lowercase(),
                    slugify(&comparator.level_value)
                ),
                scope_kind: CompiledContrastScopeKind::GroupLevel,
                variable: comparator.group_variable.value.clone(),
                value: comparator.level_value.clone(),
                label: comparator
                    .level_label
                    .clone()
                    .unwrap_or_else(|| comparator.level_value.clone()),
                order: index,
            })
            .collect(),
        time_ref: intent.contrast_scope.time_ref.as_ref().map(|scope| {
            CompiledContrastScopeMember {
                scope_id: format!(
                    "time.{}.{}",
                    scope.time_variable.value.to_ascii_lowercase(),
                    slugify(&scope.level_value)
                ),
                scope_kind: CompiledContrastScopeKind::TimeLevel,
                variable: scope.time_variable.value.clone(),
                value: scope.level_value.clone(),
                label: scope
                    .level_label
                    .clone()
                    .unwrap_or_else(|| scope.level_value.clone()),
                order: 0,
            }
        }),
        time_target: intent.contrast_scope.time_target.as_ref().map(|scope| {
            CompiledContrastScopeMember {
                scope_id: format!(
                    "time.{}.{}",
                    scope.time_variable.value.to_ascii_lowercase(),
                    slugify(&scope.level_value)
                ),
                scope_kind: CompiledContrastScopeKind::TimeLevel,
                variable: scope.time_variable.value.clone(),
                value: scope.level_value.clone(),
                label: scope
                    .level_label
                    .clone()
                    .unwrap_or_else(|| scope.level_value.clone()),
                order: 0,
            }
        }),
        pairing: match intent.contrast_scope.pairing {
            ContrastPairingKind::Unpaired => CompiledContrastPairingKind::Unpaired,
            ContrastPairingKind::Paired => CompiledContrastPairingKind::Paired,
            ContrastPairingKind::Auto => CompiledContrastPairingKind::Auto,
        },
    }
}

fn resolve_contrast_report_bundle(
    intent: &NormalizedContrastIntent,
) -> CompiledContrastReportBundleBinding {
    let bundle = if !intent.report_spec.value.is_empty() {
        infer_report_bundle_from_legacy_report_items(intent)
    } else {
        intent.report_bundle.value
    };
    let slot_kinds = default_slots_for_bundle(bundle);
    CompiledContrastReportBundleBinding {
        bundle_key: contrast_report_bundle_key(bundle).to_string(),
        bundle_label: contrast_report_bundle_label(bundle).to_string(),
        slot_kinds,
    }
}

fn resolve_contrast_projection_slots(
    intent: &NormalizedContrastIntent,
    report_bundle: &CompiledContrastReportBundleBinding,
) -> Vec<CompiledContrastProjectionSlot> {
    let slot_kinds = if !intent.report_spec.value.is_empty() {
        legacy_report_item_slots(intent)
    } else {
        report_bundle.slot_kinds.clone()
    };

    slot_kinds
        .into_iter()
        .map(compiled_projection_slot_from_kind)
        .collect()
}

fn resolve_contrast_shell_binding(
    intent: &NormalizedContrastIntent,
    projection_slots: &[CompiledContrastProjectionSlot],
) -> CompiledContrastShellBinding {
    let shell = coerce_contrast_shell_kind(
        intent,
        intent
            .layout
            .value
            .unwrap_or_else(|| default_shell_kind(intent, projection_slots)),
    );
    let (row_axis_roles, column_axis_roles) = if matches!(
        intent.contrast_scope.comparison_family,
        ContrastComparisonFamily::WithinGroupTime
    ) {
        (
            vec!["group".to_string(), "comparison".to_string()],
            vec!["section".to_string(), "measure".to_string()],
        )
    } else {
        match shell {
        // contrast 结果表默认展示“比较结果槽位”，而不是 summary 风格的 treatment 列。
        // 对于 all-vs-control / pairwise fan-out，组别语义已经进入 row 的 contrast_member，
        // 列轴这里改为“section -> measure”的复合表头：
        // 先展示 Reference / Comparator 的 descriptives，
        // 再展示 Contrast / Decision 结果，避免继续平铺成 N Reference 这类单层列名。
        ContrastShellKind::InlineContrast => {
            (vec!["endpoint".to_string()], vec!["section".to_string(), "measure".to_string()])
        }
        ContrastShellKind::VisitContrast => (
            vec!["visit".to_string(), "comparison".to_string()],
            vec!["section".to_string(), "measure".to_string()],
        ),
        ContrastShellKind::DecisionContrast => (
            vec!["endpoint".to_string(), "contrast_member".to_string()],
            vec!["section".to_string(), "measure".to_string()],
        ),
        ContrastShellKind::SubgroupContrast => (
            vec![
                "endpoint".to_string(),
                "subgroup".to_string(),
                "contrast_member".to_string(),
            ],
            vec!["section".to_string(), "measure".to_string()],
        ),
        }
    };

    CompiledContrastShellBinding {
        shell_key: contrast_shell_key(shell).to_string(),
        shell_label: contrast_shell_label(shell).to_string(),
        row_axis_roles,
        column_axis_roles,
    }
}

// visit-aware contrast 若被显式写成 inline_contrast，会导致主表丢失 visit 行头。
// 这里统一把这类 authored inline 壳提升回 visit_contrast，避免作者手写 layout 破坏主线语义。
fn coerce_contrast_shell_kind(
    intent: &NormalizedContrastIntent,
    shell: ContrastShellKind,
) -> ContrastShellKind {
    let is_visit_aware = (intent.contrast_scope.visit_axis.is_some()
        || intent.contrast_scope.time_target.is_some())
        && !matches!(
            intent.contrast_scope.comparison_family,
            ContrastComparisonFamily::WithinGroupTime
        );

    if is_visit_aware && matches!(shell, ContrastShellKind::InlineContrast) {
        ContrastShellKind::VisitContrast
    } else {
        shell
    }
}

fn resolve_contrast_row_axis_members(
    intent: &NormalizedContrastIntent,
    group_members: &[CompiledContrastGroupMember],
    shell_binding: &CompiledContrastShellBinding,
) -> AxisMemberResolution {
    let row_members = match shell_binding.shell_key.as_str() {
        "decision_contrast" => {
            if let Some(reference) = &intent.contrast_scope.reference {
                if !intent.contrast_scope.comparators.is_empty() {
                    intent
                        .contrast_scope
                        .comparators
                        .iter()
                        .enumerate()
                        .map(|(index, comparator)| AxisMember {
                            axis: "row".to_string(),
                            role: "contrast_member".to_string(),
                            variable: Some(intent.group_by.value.clone()),
                            value: Some(format!(
                                "{}_vs_{}",
                                comparator.level_value, reference.level_value
                            )),
                            label: format!(
                                "{} vs {}",
                                comparator
                                    .level_label
                                    .clone()
                                    .unwrap_or_else(|| comparator.level_value.clone()),
                                reference
                                    .level_label
                                    .clone()
                                    .unwrap_or_else(|| reference.level_value.clone())
                            ),
                            order: index,
                            source: "planned".to_string(),
                        })
                        .collect::<Vec<_>>()
                } else {
                    group_members
                        .iter()
                        .enumerate()
                        .map(|(index, member)| AxisMember {
                            axis: "row".to_string(),
                            role: "contrast_member".to_string(),
                            variable: Some(intent.group_by.value.clone()),
                            value: Some(member.value.clone()),
                            label: member.label.clone(),
                            order: index,
                            source: "planned".to_string(),
                        })
                        .collect::<Vec<_>>()
                }
            } else {
                group_members
                    .iter()
                    .enumerate()
                    .map(|(index, member)| AxisMember {
                        axis: "row".to_string(),
                        role: "contrast_member".to_string(),
                        variable: Some(intent.group_by.value.clone()),
                        value: Some(member.value.clone()),
                        label: member.label.clone(),
                        order: index,
                        source: "planned".to_string(),
                    })
                    .collect::<Vec<_>>()
            }
        }
        "visit_contrast" => {
            if let Some((visit_variable, visit_value)) = visit_filter_binding(intent) {
                vec![AxisMember {
                    axis: "row".to_string(),
                    role: "visit".to_string(),
                    variable: Some(visit_variable.clone()),
                    value: Some(visit_value.clone()),
                    label: visit_label_for_level(&visit_variable, &visit_value, intent)
                        .unwrap_or(visit_value),
                    order: 0,
                    source: "planned".to_string(),
                }]
            } else if let Some(time_target) = &intent.contrast_scope.time_target {
                vec![AxisMember {
                    axis: "row".to_string(),
                    role: "visit".to_string(),
                    variable: Some(time_target.time_variable.value.clone()),
                    value: Some(time_target.level_value.clone()),
                    label: time_target
                        .level_label
                        .clone()
                        .unwrap_or_else(|| time_target.level_value.clone()),
                    order: 0,
                    source: "planned".to_string(),
                }]
            } else {
                vec![AxisMember {
                    axis: "row".to_string(),
                    role: "endpoint".to_string(),
                    variable: Some(intent.endpoint_variable.value.clone()),
                    value: Some(intent.endpoint_variable.value.clone()),
                    label: intent.endpoint_variable.value.clone(),
                    order: 0,
                    source: "planned".to_string(),
                }]
            }
        }
        _ => vec![AxisMember {
            axis: "row".to_string(),
            role: "endpoint".to_string(),
            variable: Some(intent.endpoint_variable.value.clone()),
            value: Some(intent.endpoint_variable.value.clone()),
            label: intent.endpoint_variable.value.clone(),
            order: 0,
            source: "planned".to_string(),
        }],
    };

    AxisMemberResolution {
        row_members,
        column_members: Vec::new(),
        diagnostics: Vec::new(),
    }
}

fn resolve_contrast_column_axis_members(
    intent: &NormalizedContrastIntent,
    group_members: &[CompiledContrastGroupMember],
    projection_slots: &[CompiledContrastProjectionSlot],
    shell_binding: &CompiledContrastShellBinding,
) -> AxisMemberResolution {
    let column_members = if shell_binding.column_axis_roles.len() >= 2
        && shell_binding.column_axis_roles[0] == "group"
    {
        group_members
            .iter()
            .flat_map(|member| projection_slots.iter().map(move |slot| (member, slot)))
            .enumerate()
            .map(|(index, (member, slot))| AxisMember {
                axis: "column".to_string(),
                role: slot.default_column_role.clone(),
                variable: Some(intent.group_by.value.clone()),
                value: Some(format!("{}::{}", member.value, slot.key)),
                label: format!("{} / {}", member.label, slot.label),
                order: index,
                source: "planned".to_string(),
            })
            .collect()
    } else {
        projection_slots
            .iter()
            .enumerate()
            .map(|(index, slot)| AxisMember {
                axis: "column".to_string(),
                role: slot.default_column_role.clone(),
                variable: Some("report".to_string()),
                value: Some(slot.key.clone()),
                label: slot.label.clone(),
                order: index,
                source: "planned".to_string(),
            })
            .collect()
    };

    AxisMemberResolution {
        row_members: Vec::new(),
        column_members,
        diagnostics: Vec::new(),
    }
}

fn map_compiled_outcome_preference(
    preference: ContrastOutcomePreference,
) -> CompiledContrastOutcomePreference {
    match preference {
        ContrastOutcomePreference::HigherBetter => CompiledContrastOutcomePreference::HigherBetter,
        ContrastOutcomePreference::LowerBetter => CompiledContrastOutcomePreference::LowerBetter,
        ContrastOutcomePreference::Neutral => CompiledContrastOutcomePreference::Neutral,
    }
}

fn decision_evaluation_side(rule: &ContrastDecisionRuleSpec) -> String {
    if let Some(direction) = rule.direction {
        return match direction {
            crate::intent::normalized_contrast_intent::ContrastDecisionDirection::Lower => {
                "lower_ci".to_string()
            }
            crate::intent::normalized_contrast_intent::ContrastDecisionDirection::Upper => {
                "upper_ci".to_string()
            }
            crate::intent::normalized_contrast_intent::ContrastDecisionDirection::TwoSided => {
                "two_sided_ci".to_string()
            }
        };
    }

    match (rule.family, rule.outcome_preference) {
        (ContrastDecisionFamily::NonInferiority, Some(ContrastOutcomePreference::LowerBetter)) => {
            "upper_ci".to_string()
        }
        (ContrastDecisionFamily::Equivalence, _) => "two_sided_ci".to_string(),
        _ => "lower_ci".to_string(),
    }
}

fn decision_rule_contract(
    rule: &ContrastDecisionRuleSpec,
    evaluation_side: &str,
) -> (String, String, String, String) {
    match rule.family {
        ContrastDecisionFamily::Superiority => {
            if rule.margin.is_some() {
                if evaluation_side == "upper_ci" {
                    return (
                        "upper_ci_le_margin".to_string(),
                        "Upper CI <= margin".to_string(),
                        "Superiority established".to_string(),
                        "Superiority not established".to_string(),
                    );
                }
                return (
                    "lower_ci_ge_margin".to_string(),
                    "Lower CI >= margin".to_string(),
                    "Superiority established".to_string(),
                    "Superiority not established".to_string(),
                );
            }
            if evaluation_side == "upper_ci" {
                (
                    "upper_ci_lt_zero".to_string(),
                    "Upper CI < 0".to_string(),
                    "Superiority established".to_string(),
                    "Superiority not established".to_string(),
                )
            } else {
                (
                    "lower_ci_gt_zero".to_string(),
                    "Lower CI > 0".to_string(),
                    "Superiority established".to_string(),
                    "Superiority not established".to_string(),
                )
            }
        }
        ContrastDecisionFamily::NonInferiority => {
            if evaluation_side == "upper_ci" {
                (
                    "upper_ci_le_margin".to_string(),
                    "Upper CI <= margin".to_string(),
                    "Non-inferiority established".to_string(),
                    "Non-inferiority not established".to_string(),
                )
            } else {
                (
                    "lower_ci_ge_margin".to_string(),
                    "Lower CI >= margin".to_string(),
                    "Non-inferiority established".to_string(),
                    "Non-inferiority not established".to_string(),
                )
            }
        }
        ContrastDecisionFamily::Equivalence => (
            "ci_within_bounds".to_string(),
            "CI within [margin_lower, margin_upper]".to_string(),
            "Equivalence established".to_string(),
            "Equivalence not established".to_string(),
        ),
        ContrastDecisionFamily::DescriptiveOnly => (
            "descriptive_only".to_string(),
            "Descriptive only".to_string(),
            "Decision not evaluated".to_string(),
            "Decision not evaluated".to_string(),
        ),
    }
}

// 决策合同里显式固化 alpha 的解释口径，避免后续 provider / renderer / UI 各自猜测。
// 当前统一规则：
// - alpha 永远表示 family-wise alpha
// - superiority 默认双侧，per-tail alpha = alpha / 2
// - non-inferiority 默认单侧，但 operational alpha 仍按总 alpha / 2 解释
// - equivalence 按双单侧检验（TOST），每侧 alpha = alpha / 2
fn resolved_decision_alpha_contract(
    rule: &ContrastDecisionRuleSpec,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(alpha_family_wise) = rule.alpha.clone() else {
        return (None, None, None);
    };
    let Some(alpha_value) = parse_f64(alpha_family_wise.as_str()) else {
        return (
            Some(alpha_family_wise),
            None,
            Some("alpha 未能解析成数值，暂无法计算单侧口径。".to_string()),
        );
    };
    let alpha_per_tail_value = match rule.family {
        ContrastDecisionFamily::Superiority
        | ContrastDecisionFamily::NonInferiority
        | ContrastDecisionFamily::Equivalence => alpha_value / 2.0,
        ContrastDecisionFamily::DescriptiveOnly => alpha_value,
    };
    let alpha_per_tail = format!("{alpha_per_tail_value:.4}");
    let interpretation = match rule.family {
        ContrastDecisionFamily::Superiority => format!(
            "Superiority: family-wise alpha = {alpha_family_wise}; 默认双侧检验，各尾 alpha = {alpha_per_tail}。"
        ),
        ContrastDecisionFamily::NonInferiority => format!(
            "Non-inferiority: family-wise alpha = {alpha_family_wise}; 默认按单侧检验解释，operational alpha = {alpha_per_tail}。"
        ),
        ContrastDecisionFamily::Equivalence => format!(
            "Equivalence: family-wise alpha = {alpha_family_wise}; 按双单侧检验（TOST）解释，每侧 alpha = {alpha_per_tail}。"
        ),
        ContrastDecisionFamily::DescriptiveOnly => {
            "Descriptive only: alpha 不参与 decision 结论。".to_string()
        }
    };

    (
        Some(alpha_family_wise),
        Some(alpha_per_tail),
        Some(interpretation),
    )
}

fn decision_rule_diagnostics(
    rule: &ContrastDecisionRuleSpec,
    _evaluation_side: &str,
) -> Vec<String> {
    let mut diagnostics = Vec::new();

    let lower = rule.margin_lower.as_deref().and_then(parse_f64);
    let upper = rule.margin_upper.as_deref().and_then(parse_f64);
    if let (Some(lower), Some(upper)) = (lower, upper) {
        if lower >= upper {
            diagnostics.push("equivalence 的 margin_lower 必须小于 margin_upper。".to_string());
        }
    }

    if let Some(sidedness) = rule.sidedness {
        let default_sidedness = match rule.family {
            ContrastDecisionFamily::Superiority => Some("two_sided"),
            ContrastDecisionFamily::NonInferiority => Some("one_sided"),
            ContrastDecisionFamily::Equivalence => Some("two_sided"),
            ContrastDecisionFamily::DescriptiveOnly => None,
        };
        let sidedness_key = match sidedness {
            crate::intent::normalized_contrast_intent::ContrastSidedness::OneSided => "one_sided",
            crate::intent::normalized_contrast_intent::ContrastSidedness::TwoSided => "two_sided",
        };
        if default_sidedness.is_some_and(|default| default != sidedness_key) {
            diagnostics.push(
                "当前 sidedness 偏离了该 decision family 的默认统计口径，请确认研究方案是否要求显式覆盖。"
                    .to_string(),
            );
        }
    }

    diagnostics
}

fn parse_f64(value: &str) -> Option<f64> {
    value.parse::<f64>().ok()
}

fn map_compiled_comparison_family(
    family: ContrastComparisonFamily,
) -> CompiledContrastComparisonFamily {
    match family {
        ContrastComparisonFamily::BetweenGroup => CompiledContrastComparisonFamily::BetweenGroup,
        ContrastComparisonFamily::WithinGroupTime => {
            CompiledContrastComparisonFamily::WithinGroupTime
        }
        ContrastComparisonFamily::BetweenGroupChange => {
            CompiledContrastComparisonFamily::BetweenGroupChange
        }
        ContrastComparisonFamily::LongitudinalBetweenGroup => {
            CompiledContrastComparisonFamily::LongitudinalBetweenGroup
        }
        ContrastComparisonFamily::BinaryEffect => CompiledContrastComparisonFamily::BinaryEffect,
        ContrastComparisonFamily::TimeToEvent => CompiledContrastComparisonFamily::TimeToEvent,
        ContrastComparisonFamily::SubgroupInteraction => {
            CompiledContrastComparisonFamily::SubgroupInteraction
        }
        ContrastComparisonFamily::Custom => CompiledContrastComparisonFamily::Custom,
    }
}

fn infer_report_bundle_from_legacy_report_items(
    intent: &NormalizedContrastIntent,
) -> ContrastReportBundle {
    let items = intent
        .report_spec
        .value
        .iter()
        .map(|item| item.value.as_str())
        .collect::<Vec<_>>();
    // report 行现在既可能是旧式 slot item，也可能已经写成正式 bundle 名称。
    // 这里必须先识别 bundle 名称，否则像 trend_basic 这类 contract 会被误降级成单个 estimate 列。
    if items.iter().any(|item| *item == "trend_basic") {
        ContrastReportBundle::TrendBasic
    } else if items.iter().any(|item| *item == "decision_equivalence") {
        ContrastReportBundle::DecisionEquivalence
    } else if items.iter().any(|item| *item == "decision_non_inferiority") {
        ContrastReportBundle::DecisionNonInferiority
    } else if items.iter().any(|item| *item == "decision_superiority") {
        ContrastReportBundle::DecisionSuperiority
    } else if items
        .iter()
        .any(|item| *item == "contrast_with_descriptives")
    {
        ContrastReportBundle::ContrastWithDescriptives
    } else if items.iter().any(|item| *item == "contrast_basic") {
        ContrastReportBundle::ContrastBasic
    } else if items.iter().any(|item| *item == "decision") {
        ContrastReportBundle::DecisionSuperiority
    } else if items
        .iter()
        .any(|item| *item == "estimate_ref" || *item == "estimate_cmp")
    {
        ContrastReportBundle::ContrastWithDescriptives
    } else {
        ContrastReportBundle::ContrastBasic
    }
}

fn legacy_report_item_slots(intent: &NormalizedContrastIntent) -> Vec<ContrastProjectionSlotKind> {
    intent
        .report_spec
        .value
        .iter()
        .flat_map(|item| match item.value.as_str() {
            // 兼容 DSL 里直接写正式 report bundle 名称的场景，让 fixture/snapshot 能稳定反映完整列位。
            "contrast_basic" => default_slots_for_bundle(ContrastReportBundle::ContrastBasic),
            "contrast_with_descriptives" => {
                default_slots_for_bundle(ContrastReportBundle::ContrastWithDescriptives)
            }
            "decision_superiority" => {
                default_slots_for_bundle(ContrastReportBundle::DecisionSuperiority)
            }
            "decision_non_inferiority" => {
                default_slots_for_bundle(ContrastReportBundle::DecisionNonInferiority)
            }
            "decision_equivalence" => {
                default_slots_for_bundle(ContrastReportBundle::DecisionEquivalence)
            }
            "trend_basic" => default_slots_for_bundle(ContrastReportBundle::TrendBasic),
            "estimate_ci" => vec![
                ContrastProjectionSlotKind::Estimate,
                ContrastProjectionSlotKind::Ci95,
            ],
            "ci" => vec![ContrastProjectionSlotKind::Ci],
            "p_value" => vec![ContrastProjectionSlotKind::PValue],
            "method" => vec![ContrastProjectionSlotKind::Method],
            "decision" => vec![ContrastProjectionSlotKind::Decision],
            _ => vec![ContrastProjectionSlotKind::Estimate],
        })
        .collect()
}

fn default_slots_for_bundle(bundle: ContrastReportBundle) -> Vec<ContrastProjectionSlotKind> {
    match bundle {
        ContrastReportBundle::ContrastBasic => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::ContrastWithDescriptives => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::DecisionSuperiority => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::DecisionNonInferiority => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::Margin,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::DecisionEquivalence => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::MarginLower,
            ContrastProjectionSlotKind::MarginUpper,
            ContrastProjectionSlotKind::Decision,
        ],
        ContrastReportBundle::TrendBasic => vec![
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::TestStatistic,
            ContrastProjectionSlotKind::PValue,
            ContrastProjectionSlotKind::Method,
        ],
        ContrastReportBundle::BinaryEffectBasic => vec![
            ContrastProjectionSlotKind::NRef,
            ContrastProjectionSlotKind::NCmp,
            ContrastProjectionSlotKind::EstimateRef,
            ContrastProjectionSlotKind::EstimateCmp,
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
        ],
        ContrastReportBundle::TimeToEventBasic => vec![
            ContrastProjectionSlotKind::Estimate,
            ContrastProjectionSlotKind::Ci95,
            ContrastProjectionSlotKind::PValue,
            ContrastProjectionSlotKind::Method,
        ],
        ContrastReportBundle::Custom => Vec::new(),
    }
}

fn compiled_projection_slot_from_kind(
    slot_kind: ContrastProjectionSlotKind,
) -> CompiledContrastProjectionSlot {
    match slot_kind {
        ContrastProjectionSlotKind::NRef => compiled_projection_slot(
            "n_ref",
            "N Reference",
            CompiledContrastBundleKind::Descriptive,
            slot_kind,
            vec!["n_ref"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::NCmp => compiled_projection_slot(
            "n_cmp",
            "N Comparator",
            CompiledContrastBundleKind::Descriptive,
            slot_kind,
            vec!["n_cmp"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::EstimateRef => compiled_projection_slot(
            "estimate_ref",
            "Reference",
            CompiledContrastBundleKind::Descriptive,
            slot_kind,
            vec!["estimate_ref", "ci_lower_ref", "ci_upper_ref"],
            CompiledContrastRenderMode::CompositeTextCell,
        ),
        ContrastProjectionSlotKind::EstimateCmp => compiled_projection_slot(
            "estimate_cmp",
            "Comparator",
            CompiledContrastBundleKind::Descriptive,
            slot_kind,
            vec!["estimate_cmp", "ci_lower_cmp", "ci_upper_cmp"],
            CompiledContrastRenderMode::CompositeTextCell,
        ),
        ContrastProjectionSlotKind::Estimate => compiled_projection_slot(
            "estimate",
            "Estimate",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["estimate"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Difference => compiled_projection_slot(
            "difference",
            "Difference",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["difference"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Ratio => compiled_projection_slot(
            "ratio",
            "Ratio",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["ratio"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Ci | ContrastProjectionSlotKind::Ci95 => {
            compiled_projection_slot(
                if matches!(slot_kind, ContrastProjectionSlotKind::Ci95) {
                    "ci95"
                } else {
                    "ci"
                },
                if matches!(slot_kind, ContrastProjectionSlotKind::Ci95) {
                    "95% CI"
                } else {
                    "CI"
                },
                CompiledContrastBundleKind::Contrast,
                slot_kind,
                vec!["ci_lower", "ci_upper"],
                CompiledContrastRenderMode::CompositeTextCell,
            )
        }
        ContrastProjectionSlotKind::PValue => compiled_projection_slot(
            "p_value",
            "P Value",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["p_value"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Method => compiled_projection_slot(
            "method",
            "Method",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["method"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::StandardError => compiled_projection_slot(
            "standard_error",
            "SE",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["standard_error"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::TestStatistic => compiled_projection_slot(
            "test_statistic",
            "Test Statistic",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["test_statistic"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::DegreesOfFreedom => compiled_projection_slot(
            "degrees_of_freedom",
            "DF",
            CompiledContrastBundleKind::Contrast,
            slot_kind,
            vec!["degrees_of_freedom"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Margin => compiled_projection_slot(
            "margin",
            "Margin",
            CompiledContrastBundleKind::Decision,
            slot_kind,
            vec!["margin"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::MarginLower => compiled_projection_slot(
            "margin_lower",
            "Margin Lower",
            CompiledContrastBundleKind::Decision,
            slot_kind,
            vec!["margin_lower"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::MarginUpper => compiled_projection_slot(
            "margin_upper",
            "Margin Upper",
            CompiledContrastBundleKind::Decision,
            slot_kind,
            vec!["margin_upper"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
        ContrastProjectionSlotKind::Decision => compiled_projection_slot(
            "decision",
            "Decision",
            CompiledContrastBundleKind::Decision,
            slot_kind,
            vec!["decision"],
            CompiledContrastRenderMode::SingleValueCell,
        ),
    }
}

fn compiled_projection_slot(
    key: &str,
    label: &str,
    bundle_kind: CompiledContrastBundleKind,
    slot_kind: ContrastProjectionSlotKind,
    field_keys: Vec<&str>,
    render_mode: CompiledContrastRenderMode,
) -> CompiledContrastProjectionSlot {
    CompiledContrastProjectionSlot {
        key: key.to_string(),
        label: label.to_string(),
        bundle_kind,
        source_report_item: key.to_string(),
        slot_kind,
        field_keys: field_keys.into_iter().map(str::to_string).collect(),
        render_mode,
        default_column_role: "measure".to_string(),
        sortable: true,
    }
}

fn contrast_report_bundle_key(bundle: ContrastReportBundle) -> &'static str {
    match bundle {
        ContrastReportBundle::ContrastBasic => "contrast_basic",
        ContrastReportBundle::ContrastWithDescriptives => "contrast_with_descriptives",
        ContrastReportBundle::DecisionSuperiority => "decision_superiority",
        ContrastReportBundle::DecisionNonInferiority => "decision_non_inferiority",
        ContrastReportBundle::DecisionEquivalence => "decision_equivalence",
        ContrastReportBundle::TrendBasic => "trend_basic",
        ContrastReportBundle::BinaryEffectBasic => "binary_effect_basic",
        ContrastReportBundle::TimeToEventBasic => "time_to_event_basic",
        ContrastReportBundle::Custom => "custom",
    }
}

fn contrast_report_bundle_label(bundle: ContrastReportBundle) -> &'static str {
    match bundle {
        ContrastReportBundle::ContrastBasic => "Contrast Basic",
        ContrastReportBundle::ContrastWithDescriptives => "Contrast Basic",
        ContrastReportBundle::DecisionSuperiority => "Decision Superiority",
        ContrastReportBundle::DecisionNonInferiority => "Decision Non-Inferiority",
        ContrastReportBundle::DecisionEquivalence => "Decision Equivalence",
        ContrastReportBundle::TrendBasic => "Trend Basic",
        ContrastReportBundle::BinaryEffectBasic => "Binary Effect Basic",
        ContrastReportBundle::TimeToEventBasic => "Time-to-Event Basic",
        ContrastReportBundle::Custom => "Custom",
    }
}

fn default_shell_kind(
    intent: &NormalizedContrastIntent,
    projection_slots: &[CompiledContrastProjectionSlot],
) -> ContrastShellKind {
    let has_visit_axis = intent.contrast_scope.visit_axis.is_some()
        || intent.contrast_scope.time_target.is_some()
        || (matches!(intent.contrast_scope.pairing, ContrastPairingKind::Paired)
            && intent.contrast_scope.time_ref.is_some());

    if has_visit_axis
        && !matches!(
            intent.contrast_scope.comparison_family,
            ContrastComparisonFamily::WithinGroupTime
        )
    {
        ContrastShellKind::VisitContrast
    } else if intent.decision_rule.value.is_some()
        || projection_slots
            .iter()
            .any(|slot| matches!(slot.bundle_kind, CompiledContrastBundleKind::Decision))
    {
        ContrastShellKind::DecisionContrast
    } else {
        ContrastShellKind::InlineContrast
    }
}

fn contrast_shell_key(shell: ContrastShellKind) -> &'static str {
    match shell {
        ContrastShellKind::InlineContrast => "inline_contrast",
        ContrastShellKind::VisitContrast => "visit_contrast",
        ContrastShellKind::DecisionContrast => "decision_contrast",
        ContrastShellKind::SubgroupContrast => "subgroup_contrast",
    }
}

fn contrast_shell_label(shell: ContrastShellKind) -> &'static str {
    match shell {
        ContrastShellKind::InlineContrast => "Inline Contrast",
        ContrastShellKind::VisitContrast => "Visit Contrast",
        ContrastShellKind::DecisionContrast => "Decision Contrast",
        ContrastShellKind::SubgroupContrast => "Subgroup Contrast",
    }
}

fn slugify(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{compile_dsl, CompileDslRequest, CompiledContrastMethodFamily};
    use crate::intent::normalized_contrast_intent::ContrastCompareStrategyKind;
    use crate::semantics::dataset_semantics::DatasetSemanticProfile;
    use crate::semantics::value_domain::{
        CategoryLevelProfile, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
    };
    use crate::semantics::variable_catalog::VariableCatalogEntry;
    use std::collections::BTreeMap;

    #[test]
    fn compile_response_includes_summary_contracts() {
        let response = compile_dsl(&CompileDslRequest {
            source: "summary SEX by TRT01A\n  use ADSL\n  stats categorical=count_pct\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: Some(DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["ITTFL".to_string()],
            }),
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "SEX".to_string(),
                    label: "SEX".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("baseline_characteristic".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([
                (
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "A".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "B".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
                (
                    "SEX".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        });

        assert_eq!(response.summary_contracts.len(), 1);
        let contract = &response.summary_contracts[0];
        assert!(contract
            .axis_resolution
            .column_members
            .iter()
            .any(|member| member.value.as_deref() == Some("B")));
        assert!(contract
            .axis_resolution
            .row_members
            .iter()
            .any(|member| member.value.as_deref() == Some("Female")));
    }

    #[test]
    fn compile_response_includes_normalized_contrasts() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  adjust BASE\n  report estimate_ci, p_value\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
                VariableCatalogEntry {
                    name: "BASE".to_string(),
                    label: "BASE".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("baseline_value".to_string()),
                },
            ],
            variable_domains: BTreeMap::new(),
        });

        assert_eq!(response.normalized_contrasts.len(), 1);
        assert_eq!(response.contrast_contracts.len(), 1);
        assert_eq!(
            response.normalized_contrasts[0].response_variable.value,
            "CHG"
        );
        assert_eq!(response.normalized_contrasts[0].group_by.value, "TRT01A");
        assert_eq!(response.contrast_contracts[0].group_members.len(), 0);
        assert_eq!(response.contrast_contracts[0].projection_slots.len(), 3);
        assert_eq!(
            response.contrast_contracts[0].report_bundle.bundle_key,
            "contrast_basic"
        );
        assert_eq!(
            response.contrast_contracts[0].shell_binding.shell_key,
            "inline_contrast"
        );
        assert_eq!(
            response.contrast_contracts[0]
                .plugin_binding_hint
                .method_name,
            "ancova"
        );
        assert_eq!(
            response.contrast_contracts[0]
                .plugin_binding_hint
                .plugin_key,
            "ancova"
        );
        assert_eq!(
            response.contrast_contracts[0].plugin_binding_hint.family,
            CompiledContrastMethodFamily::GroupComparison
        );
        assert_eq!(
            response.normalized_contrasts[0]
                .method_binding
                .value
                .as_ref()
                .map(|method| method.value.as_str()),
            Some("ancova")
        );
    }

    #[test]
    fn compile_response_includes_contrast_group_members_from_domain() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  report estimate_ci, p_value\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([(
                "TRT01A".to_string(),
                VariableDomainProfile {
                    domain_kind: ValueDomainKind::Categorical,
                    levels: vec![
                        CategoryLevelProfile {
                            value: "A".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        CategoryLevelProfile {
                            value: "B".to_string(),
                            label: "Active".to_string(),
                            order: 1,
                        },
                    ],
                    source: ValueDomainSource::Merged,
                },
            )]),
        });

        assert_eq!(response.contrast_contracts.len(), 1);
        assert_eq!(response.contrast_contracts[0].group_members.len(), 2);
        assert_eq!(
            response.contrast_contracts[0]
                .plugin_binding_hint
                .method_name,
            "ancova"
        );
        assert_eq!(
            response.contrast_contracts[0].group_members[0].label,
            "Placebo"
        );
        assert_eq!(
            response.contrast_contracts[0].projection_slots[0].field_keys,
            vec!["estimate".to_string()]
        );
        assert_eq!(
            response.contrast_contracts[0].projection_slots[1].field_keys,
            vec!["ci_lower".to_string(), "ci_upper".to_string()]
        );
        assert_eq!(
            response.contrast_contracts[0]
                .shell_binding
                .column_axis_roles,
            vec!["section".to_string(), "measure".to_string()]
        );
    }

    #[test]
    fn compile_response_resolves_binary_contrast_method_family_when_method_omitted() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast RESPFL by TRT01A\n  use ADSL\n  report estimate_ci, p_value\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "RESPFL".to_string(),
                    label: "RESPFL".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Binary".to_string()),
                    semantic_role: Some("response_flag".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::new(),
        });

        assert_eq!(
            response.contrast_contracts[0]
                .plugin_binding_hint
                .method_name,
            "logistic"
        );
        assert_eq!(
            response.contrast_contracts[0]
                .plugin_binding_hint
                .plugin_key,
            "logistic_regression"
        );
        assert_eq!(
            response.contrast_contracts[0].plugin_binding_hint.family,
            CompiledContrastMethodFamily::Regression
        );
    }

    #[test]
    fn compile_response_derives_subject_variable_for_paired_contrast_from_semantics() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  paired AVISIT\n  paired strategy all_vs_control reference \"Baseline\"\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: Some(DatasetSemanticProfile {
                dataset_name: "ADLB".to_string(),
                grain: "visit".to_string(),
                dataset_class: Some("adlb".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["EFFFL".to_string()],
            }),
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
                VariableCatalogEntry {
                    name: "AVISIT".to_string(),
                    label: "AVISIT".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("visit_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::new(),
        });

        assert_eq!(
            response.normalized_contrasts[0]
                .subject_variable
                .value
                .as_ref()
                .map(|variable| variable.value.as_str()),
            Some("USUBJID")
        );
        assert_eq!(
            response.normalized_contrasts[0].subject_variable.origin,
            crate::dsl::normalize::ValueOrigin::Derived
        );
    }

    #[test]
    fn compile_response_fans_out_multi_comparator_contrast_requests() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  compare strategy all_vs_control reference \"Placebo\"\n  equivalence 0.1\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([(
                "TRT01A".to_string(),
                VariableDomainProfile {
                    domain_kind: ValueDomainKind::Categorical,
                    levels: vec![
                        CategoryLevelProfile {
                            value: "PBO".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        CategoryLevelProfile {
                            value: "A".to_string(),
                            label: "Drug A".to_string(),
                            order: 1,
                        },
                        CategoryLevelProfile {
                            value: "B".to_string(),
                            label: "Drug B".to_string(),
                            order: 2,
                        },
                    ],
                    source: ValueDomainSource::Merged,
                },
            )]),
        });

        assert_eq!(response.normalized_contrasts.len(), 2);
        assert_eq!(response.contrast_contracts.len(), 2);
        assert_eq!(
            response.normalized_contrasts[0]
                .contrast_scope
                .compare_strategy,
            ContrastCompareStrategyKind::AllVsControl
        );
        assert_eq!(
            response.contrast_contracts[0]
                .comparison_unit
                .comparison_label,
            "Drug A vs Placebo"
        );
        assert_eq!(
            response.contrast_contracts[1]
                .comparison_unit
                .comparison_label,
            "Drug B vs Placebo"
        );
        assert_eq!(
            response.contrast_contracts[0].report_bundle.bundle_key,
            "decision_equivalence"
        );
        assert_eq!(
            response.contrast_contracts[0].projection_slots[6].key,
            "margin_lower"
        );
        assert_eq!(
            response.contrast_contracts[0].projection_slots[7].key,
            "margin_upper"
        );
        assert_eq!(
            response.contrast_contracts[0]
                .decision_binding
                .as_ref()
                .map(|binding| binding.conclusion_rule_key.as_str()),
            Some("ci_within_bounds")
        );
    }

    #[test]
    fn compile_response_fans_out_visit_axis_contrast_requests() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT\n  compare strategy all_vs_control reference \"Placebo\"\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
                VariableCatalogEntry {
                    name: "AVISIT".to_string(),
                    label: "Visit".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("visit_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([
                (
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Placebo".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Low Dose".to_string(),
                                label: "Low Dose".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
                (
                    "AVISIT".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Week 12".to_string(),
                                label: "Week 12".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        });

        assert_eq!(response.authoring.contrast_snapshots.len(), 1);
        assert_eq!(
            response.authoring.contrast_snapshots[0]
                .binding
                .visit_mode
                .as_deref(),
            Some("axis")
        );
        assert_eq!(response.normalized_contrasts.len(), 2);
        assert!(response.normalized_contrasts.iter().all(|intent| {
            intent
                .filters
                .iter()
                .any(|filter| matches!(filter.source_kind, crate::intent::common::FilterSourceKind::Visit))
        }));
        assert!(response
            .contrast_contracts
            .iter()
            .all(|contract| contract.shell_binding.shell_key == "visit_contrast"));
        assert_eq!(
            response.contrast_contracts[0].row_axis_resolution.row_members[0].label,
            "Baseline"
        );
        assert_eq!(
            response.contrast_contracts[1].row_axis_resolution.row_members[0].label,
            "Week 12"
        );
    }

    #[test]
    fn compile_response_promotes_inline_layout_to_visit_shell_for_visit_axis() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT\n  compare strategy pairwise\n  layout inline_contrast\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
                VariableCatalogEntry {
                    name: "AVISIT".to_string(),
                    label: "Visit".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("visit_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([
                (
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Placebo".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Drug A".to_string(),
                                label: "Drug A".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
                (
                    "AVISIT".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Week 12".to_string(),
                                label: "Week 12".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        });

        assert!(response
            .contrast_contracts
            .iter()
            .all(|contract| contract.shell_binding.shell_key == "visit_contrast"));
    }

    #[test]
    fn compile_response_supports_pairwise_compare_strategy() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  compare strategy pairwise\n  non_inferiority lower_better 0.2\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::from([(
                "TRT01A".to_string(),
                VariableDomainProfile {
                    domain_kind: ValueDomainKind::Categorical,
                    levels: vec![
                        CategoryLevelProfile {
                            value: "PBO".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        CategoryLevelProfile {
                            value: "A".to_string(),
                            label: "Drug A".to_string(),
                            order: 1,
                        },
                        CategoryLevelProfile {
                            value: "B".to_string(),
                            label: "Drug B".to_string(),
                            order: 2,
                        },
                    ],
                    source: ValueDomainSource::Merged,
                },
            )]),
        });

        assert_eq!(response.contrast_contracts.len(), 3);
        assert_eq!(
            response.contrast_contracts[0].compare_strategy.strategy_key,
            "pairwise"
        );
        assert_eq!(
            response.contrast_contracts[0]
                .decision_binding
                .as_ref()
                .map(|binding| binding.evaluation_side.as_str()),
            Some("upper_ci")
        );
    }

    #[test]
    fn compile_response_hides_default_decision_alpha_and_sidedness_from_authoring_snapshot() {
        let response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  superiority\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("treatment_variable".to_string()),
                },
            ],
            variable_domains: BTreeMap::new(),
        });

        assert_eq!(
            response.authoring.contrast_snapshots[0].decision_family.as_deref(),
            Some("superiority")
        );
        assert_eq!(response.authoring.contrast_snapshots[0].alpha, None);
        assert_eq!(response.authoring.contrast_snapshots[0].sidedness, None);
        assert_eq!(
            response.contrast_contracts[0]
                .decision_binding
                .as_ref()
                .and_then(|binding| binding.alpha_family_wise.as_deref()),
            Some("0.05")
        );
        assert_eq!(
            response.contrast_contracts[0]
                .decision_binding
                .as_ref()
                .and_then(|binding| binding.alpha_per_tail.as_deref()),
            Some("0.0250")
        );
    }
}
