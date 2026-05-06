use std::collections::HashSet;

use crate::dsl::ast::{
    ComparisonOp, ContrastBlock, ContrastConfigStmt, EquivalenceStmt, FilterExpr, Identifier,
    LiteralValue, NonInferiorityStmt, ShowItem, SourceSpan, SummaryBlock, SummaryConfigStmt,
    SuperiorityStmt, VariableKind,
};
use crate::dsl::diagnostic::{Diagnostic, DiagnosticCode};
use crate::intent::common::{
    AnalysisMethodNameRef, CompareColumnRef, CompareMethodNameRef, ComparePolicyNameRef,
    DatasetRefWithOrigin, FilterExprWithOrigin, FilterSourceKind, MetricRef, NumericValueRef,
    ReportItemRef, TitleWithOrigin, ValueWithOrigin, VariableRef,
};
use crate::intent::normalized_contrast_intent::NormalizedContrastIntent;
use crate::intent::normalized_contrast_intent::{
    ContrastCompareStrategyKind, ContrastComparisonFamily, ContrastDecisionDirection,
    ContrastDecisionFamily, ContrastDecisionRuleSpec, ContrastEffectScale, ContrastEffectType,
    ContrastEffectUnit, ContrastEstimandSpec, ContrastMemberScopeRef, ContrastOutcomePreference,
    ContrastPairingKind, ContrastReportBundle, ContrastScopeSpec, ContrastShellKind,
    ContrastSidedness, ContrastTimeScopeRef,
};
use crate::intent::normalized_summary_intent::{
    AxisKind, AxisLayerSourceKind, AxisLayerSpec, AxisMappingRule, AxisMappingSourceKind, AxisSpec,
    AxisSpecProducerKind, AxisSpecSourcePlan, NormalizedSummaryIntent, SummaryComparePolicy,
    SummaryShowPolicy, SummaryStatsPolicy,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueOrigin {
    Explicit,
    Defaulted,
    Derived,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizeContext {
    pub default_summary_dataset: String,
}

impl Default for NormalizeContext {
    fn default() -> Self {
        Self {
            default_summary_dataset: "ADSL".to_string(),
        }
    }
}

// 标准化阶段只做补全、冲突检查和来源标记，不做真正的统计求值。
pub fn normalize_summary_block(
    block: &SummaryBlock,
    context: &NormalizeContext,
) -> Result<NormalizedSummaryIntent, Vec<Diagnostic>> {
    let mut dataset: Option<DatasetRefWithOrigin> = None;
    let mut filters: Vec<FilterExprWithOrigin> = Vec::new();
    let mut continuous: Option<ValueWithOrigin<Vec<MetricRef>>> = None;
    let mut categorical: Option<ValueWithOrigin<Vec<MetricRef>>> = None;
    let mut binary: Option<ValueWithOrigin<Vec<MetricRef>>> = None;
    let mut ordinal_variables: Option<ValueWithOrigin<Vec<VariableRef>>> = None;
    let mut compare_policy: Option<SummaryComparePolicy> = None;
    let mut compare_result_columns: Option<ValueWithOrigin<Vec<CompareColumnRef>>> = None;
    let mut continuous_compare_policy: Option<ValueWithOrigin<ComparePolicyNameRef>> = None;
    let mut categorical_compare_policy: Option<ValueWithOrigin<ComparePolicyNameRef>> = None;
    let mut normality_rule: Option<ValueWithOrigin<ComparePolicyNameRef>> = None;
    let mut normality_alpha: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut expected_count_threshold: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut sparse_cell_ratio_threshold: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut small_sample_total_threshold: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut p_value_digits: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut p_value_floor: Option<ValueWithOrigin<NumericValueRef>> = None;
    let mut p_value_style: Option<ValueWithOrigin<ComparePolicyNameRef>> = None;
    let mut method_binding: Option<ValueWithOrigin<Option<AnalysisMethodNameRef>>> = None;
    let mut adjustment: Option<ValueWithOrigin<Vec<VariableRef>>> = None;
    let mut report_spec: Option<ValueWithOrigin<Vec<ReportItemRef>>> = None;
    let mut show_policy: Option<SummaryShowPolicy> = None;
    let mut title: Option<TitleWithOrigin> = None;
    let mut diagnostics = Vec::new();

    for config in &block.configs {
        match config {
            SummaryConfigStmt::Use(stmt) => {
                if dataset.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `use`。",
                        stmt.span,
                    ));
                } else {
                    dataset = Some(DatasetRefWithOrigin {
                        value: stmt.dataset.value.clone(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Where(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Where)
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "v0.1 不允许多个 `where` 语句。",
                        stmt.span,
                    ));
                } else {
                    filters.push(FilterExprWithOrigin {
                        value: stmt.expr.clone(),
                        source_kind: FilterSourceKind::Where,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Population(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Population)
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `population`。",
                        stmt.span,
                    ));
                } else {
                    filters.push(FilterExprWithOrigin {
                        value: build_eq_filter(
                            &stmt.variable,
                            default_population_literal(stmt.span),
                        ),
                        source_kind: FilterSourceKind::Population,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Visit(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Visit)
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `visit`。",
                        stmt.span,
                    ));
                } else if stmt.value.is_none() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::UnexpectedToken,
                        "summary block 里的 `visit` 目前必须写成 `visit <变量> = <值>`；裸 `visit <变量>` 只保留给 contrast 的 visit-aware 展开语义。",
                        stmt.span,
                    ));
                } else {
                    filters.push(FilterExprWithOrigin {
                        value: build_eq_filter(
                            &stmt.variable,
                            stmt.value
                                .clone()
                                .expect("summary visit validated to carry explicit value"),
                        ),
                        source_kind: FilterSourceKind::Visit,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Stats(stmt) => {
                let metrics = ValueWithOrigin {
                    value: stmt
                        .metrics
                        .iter()
                        .map(|metric| MetricRef {
                            value: metric.value.clone(),
                            span: metric.span,
                        })
                        .collect(),
                    origin: ValueOrigin::Explicit,
                    span: stmt.span,
                };

                match stmt.kind {
                    VariableKind::Continuous => {
                        assign_once(&mut continuous, metrics, stmt.span, &mut diagnostics)
                    }
                    VariableKind::Categorical => {
                        assign_once(&mut categorical, metrics, stmt.span, &mut diagnostics)
                    }
                    VariableKind::Binary => {
                        assign_once(&mut binary, metrics, stmt.span, &mut diagnostics)
                    }
                }
            }
            SummaryConfigStmt::Ordinal(stmt) => {
                if ordinal_variables.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `ordinal`。",
                        stmt.span,
                    ));
                } else {
                    let mut seen = HashSet::new();
                    let mut variables = Vec::new();
                    for variable in &stmt.variables {
                        if !seen.insert(variable.value.clone()) {
                            diagnostics.push(Diagnostic::error(
                                DiagnosticCode::DuplicateValue,
                                "ordinal 语句中不允许重复变量。",
                                variable.span,
                            ));
                            continue;
                        }
                        variables.push(VariableRef {
                            value: variable.value.clone(),
                            span: variable.span,
                        });
                    }
                    ordinal_variables = Some(ValueWithOrigin {
                        value: variables,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Compare(stmt) => {
                if compare_policy.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `compare`。",
                        stmt.span,
                    ));
                } else if let (Some(head_group_by), Some(compare_group_by)) =
                    (block.head.group_by.as_ref(), stmt.group_by.as_ref())
                {
                    if compare_group_by.value != head_group_by.value {
                        diagnostics.push(Diagnostic::error(
                            DiagnosticCode::ConflictingCompareGroup,
                            "summary 主句和 compare 语句同时声明 by 时，两者必须一致。",
                            stmt.span,
                        ));
                        continue;
                    }
                    compare_policy = Some(SummaryComparePolicy {
                        enabled: true,
                        origin: ValueOrigin::Explicit,
                        group_by: Some(VariableRef {
                            value: compare_group_by.value.clone(),
                            span: compare_group_by.span,
                        }),
                        method: stmt
                            .method
                            .as_ref()
                            .map(|method| CompareMethodNameRef {
                                value: method.value.clone(),
                                span: method.span,
                            })
                            .unwrap_or_else(|| default_compare_method_ref(stmt.span)),
                        result_columns: default_compare_result_columns(stmt.span),
                        continuous_policy: default_compare_policy_ref(
                            "auto_by_distribution",
                            stmt.span,
                        ),
                        categorical_policy: default_compare_policy_ref(
                            "auto_by_expected_count",
                            stmt.span,
                        ),
                        normality_rule: default_compare_policy_ref("jarque_bera", stmt.span),
                        normality_alpha: default_numeric_value_ref("0.05", stmt.span),
                        expected_count_threshold: default_numeric_value_ref("5", stmt.span),
                        sparse_cell_ratio_threshold: default_numeric_value_ref("0.2", stmt.span),
                        small_sample_total_threshold: default_numeric_value_ref("40", stmt.span),
                        p_value_digits: default_numeric_value_ref("4", stmt.span),
                        p_value_floor: default_numeric_value_ref("0.0001", stmt.span),
                        p_value_style: default_compare_policy_ref("threshold", stmt.span),
                        span: stmt.span,
                    });
                } else {
                    let effective_group_by =
                        stmt.group_by.as_ref().or(block.head.group_by.as_ref());
                    let Some(group_by) = effective_group_by else {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::ConflictingCompareGroup,
                        "summary 启用 `compare` 时，主句或 compare 语句至少要声明一个 `by`。",
                        stmt.span,
                    ));
                    continue;
                    };
                    compare_policy = Some(SummaryComparePolicy {
                        enabled: true,
                        origin: ValueOrigin::Explicit,
                        group_by: Some(VariableRef {
                            value: group_by.value.clone(),
                            span: group_by.span,
                        }),
                        method: stmt
                            .method
                            .as_ref()
                            .map(|method| CompareMethodNameRef {
                                value: method.value.clone(),
                                span: method.span,
                            })
                            .unwrap_or_else(|| default_compare_method_ref(stmt.span)),
                        result_columns: default_compare_result_columns(stmt.span),
                        continuous_policy: default_compare_policy_ref(
                            "auto_by_distribution",
                            stmt.span,
                        ),
                        categorical_policy: default_compare_policy_ref(
                            "auto_by_expected_count",
                            stmt.span,
                        ),
                        normality_rule: default_compare_policy_ref("jarque_bera", stmt.span),
                        normality_alpha: default_numeric_value_ref("0.05", stmt.span),
                        expected_count_threshold: default_numeric_value_ref("5", stmt.span),
                        sparse_cell_ratio_threshold: default_numeric_value_ref("0.2", stmt.span),
                        small_sample_total_threshold: default_numeric_value_ref("40", stmt.span),
                        p_value_digits: default_numeric_value_ref("4", stmt.span),
                        p_value_floor: default_numeric_value_ref("0.0001", stmt.span),
                        p_value_style: default_compare_policy_ref("threshold", stmt.span),
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::CompareColumns(stmt) => {
                if compare_result_columns.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `compare_columns`。",
                        stmt.span,
                    ));
                } else {
                    let mut seen = HashSet::new();
                    let mut columns = Vec::new();
                    for column in &stmt.columns {
                        if !seen.insert(column.value.clone()) {
                            diagnostics.push(Diagnostic::error(
                                DiagnosticCode::DuplicateValue,
                                "compare_columns 语句中不允许重复列项。",
                                column.span,
                            ));
                            continue;
                        }
                        columns.push(CompareColumnRef {
                            value: column.value.clone(),
                            span: column.span,
                        });
                    }
                    compare_result_columns = Some(ValueWithOrigin {
                        value: columns,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::ComparePolicy(stmt) => match stmt.kind {
                crate::dsl::ast::ComparePolicyKind::Continuous => {
                    if continuous_compare_policy.is_some() {
                        diagnostics.push(Diagnostic::error(
                            DiagnosticCode::DuplicateConfig,
                            "summary block 中不允许重复 `compare_policy continuous=...`。",
                            stmt.span,
                        ));
                    } else {
                        continuous_compare_policy = Some(ValueWithOrigin {
                            value: ComparePolicyNameRef {
                                value: stmt.policy.value.clone(),
                                span: stmt.policy.span,
                            },
                            origin: ValueOrigin::Explicit,
                            span: stmt.span,
                        });
                    }
                }
                crate::dsl::ast::ComparePolicyKind::Categorical => {
                    if categorical_compare_policy.is_some() {
                        diagnostics.push(Diagnostic::error(
                            DiagnosticCode::DuplicateConfig,
                            "summary block 中不允许重复 `compare_policy categorical=...`。",
                            stmt.span,
                        ));
                    } else {
                        categorical_compare_policy = Some(ValueWithOrigin {
                            value: ComparePolicyNameRef {
                                value: stmt.policy.value.clone(),
                                span: stmt.policy.span,
                            },
                            origin: ValueOrigin::Explicit,
                            span: stmt.span,
                        });
                    }
                }
            },
            SummaryConfigStmt::NormalityRule(stmt) => {
                if normality_rule.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `normality_rule`。",
                        stmt.span,
                    ));
                } else {
                    normality_rule = Some(ValueWithOrigin {
                        value: ComparePolicyNameRef {
                            value: stmt.rule.value.clone(),
                            span: stmt.rule.span,
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::NormalityAlpha(stmt) => {
                if normality_alpha.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `normality_alpha`。",
                        stmt.span,
                    ));
                } else {
                    normality_alpha = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::ExpectedCountThreshold(stmt) => {
                if expected_count_threshold.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `expected_count_threshold`。",
                        stmt.span,
                    ));
                } else {
                    expected_count_threshold = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::SparseCellRatioThreshold(stmt) => {
                if sparse_cell_ratio_threshold.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `sparse_cell_ratio_threshold`。",
                        stmt.span,
                    ));
                } else {
                    sparse_cell_ratio_threshold = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::SmallSampleTotalThreshold(stmt) => {
                if small_sample_total_threshold.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `small_sample_total_threshold`。",
                        stmt.span,
                    ));
                } else {
                    small_sample_total_threshold = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::PValueDigits(stmt) => {
                if p_value_digits.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `p_value_digits`。",
                        stmt.span,
                    ));
                } else {
                    p_value_digits = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::PValueFloor(stmt) => {
                if p_value_floor.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `p_value_floor`。",
                        stmt.span,
                    ));
                } else {
                    p_value_floor = Some(ValueWithOrigin {
                        value: NumericValueRef {
                            value: literal_to_string(&stmt.value),
                            span: stmt.value.span(),
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::PValueStyle(stmt) => {
                if p_value_style.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `p_value_style`。",
                        stmt.span,
                    ));
                } else {
                    p_value_style = Some(ValueWithOrigin {
                        value: ComparePolicyNameRef {
                            value: stmt.value.value.clone(),
                            span: stmt.value.span,
                        },
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Method(stmt) => {
                if method_binding.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `method`。",
                        stmt.span,
                    ));
                } else {
                    method_binding = Some(ValueWithOrigin {
                        value: Some(AnalysisMethodNameRef {
                            value: stmt.method.value.clone(),
                            span: stmt.method.span,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Adjust(stmt) => {
                if adjustment.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `adjust`。",
                        stmt.span,
                    ));
                } else {
                    adjustment = Some(ValueWithOrigin {
                        value: stmt
                            .variables
                            .iter()
                            .map(|variable| VariableRef {
                                value: variable.value.clone(),
                                span: variable.span,
                            })
                            .collect(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Report(stmt) => {
                if report_spec.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `report`。",
                        stmt.span,
                    ));
                } else {
                    report_spec = Some(ValueWithOrigin {
                        value: stmt
                            .items
                            .iter()
                            .map(|item| ReportItemRef {
                                value: item.value.clone(),
                                span: item.span,
                            })
                            .collect(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Show(stmt) => {
                if show_policy.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `show`。",
                        stmt.span,
                    ));
                } else {
                    let mut seen = HashSet::new();
                    for item in &stmt.items {
                        let label = format!("{item:?}");
                        if !seen.insert(label) {
                            diagnostics.push(Diagnostic::error(
                                DiagnosticCode::DuplicateValue,
                                "show 语句中不允许重复项。",
                                stmt.span,
                            ));
                        }
                    }
                    show_policy = Some(SummaryShowPolicy {
                        items: stmt.items.clone(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            SummaryConfigStmt::Title(stmt) => {
                if title.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "summary block 中不允许重复 `title`。",
                        stmt.span,
                    ));
                } else {
                    title = Some(TitleWithOrigin {
                        value: Some(stmt.value.clone()),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
        }
    }

    let variables = unique_variables(block, &mut diagnostics);
    let effective_group_by = compare_policy
        .as_ref()
        .and_then(|policy| policy.group_by.clone())
        .or_else(|| {
            block.head.group_by.as_ref().map(|group_by| VariableRef {
                value: group_by.value.clone(),
                span: group_by.span,
            })
        });
    let ordinal_variables = ordinal_variables.unwrap_or(ValueWithOrigin {
        value: Vec::new(),
        origin: ValueOrigin::Defaulted,
        span: block.head.span,
    });
    let summary_variable_names = variables
        .iter()
        .map(|variable| variable.value.as_str())
        .collect::<HashSet<_>>();
    for variable in &ordinal_variables.value {
        if !summary_variable_names.contains(variable.value.as_str()) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::MissingReferencedVariable,
                "ordinal 语句中的变量必须已经出现在 summary 主句中。",
                variable.span,
            ));
        }
    }
    let compare_result_columns = compare_result_columns
        .unwrap_or_else(|| default_compare_result_columns(block.head.span));
    let continuous_compare_policy = continuous_compare_policy
        .unwrap_or_else(|| default_compare_policy_ref("auto_by_distribution", block.head.span));
    let categorical_compare_policy = categorical_compare_policy
        .unwrap_or_else(|| default_compare_policy_ref("auto_by_expected_count", block.head.span));
    let normality_rule =
        normality_rule.unwrap_or_else(|| default_compare_policy_ref("jarque_bera", block.head.span));
    let normality_alpha =
        normality_alpha.unwrap_or_else(|| default_numeric_value_ref("0.05", block.head.span));
    let expected_count_threshold = expected_count_threshold
        .unwrap_or_else(|| default_numeric_value_ref("5", block.head.span));
    let sparse_cell_ratio_threshold = sparse_cell_ratio_threshold
        .unwrap_or_else(|| default_numeric_value_ref("0.2", block.head.span));
    let small_sample_total_threshold = small_sample_total_threshold
        .unwrap_or_else(|| default_numeric_value_ref("40", block.head.span));
    let p_value_digits =
        p_value_digits.unwrap_or_else(|| default_numeric_value_ref("4", block.head.span));
    let p_value_floor =
        p_value_floor.unwrap_or_else(|| default_numeric_value_ref("0.0001", block.head.span));
    let p_value_style =
        p_value_style.unwrap_or_else(|| default_compare_policy_ref("threshold", block.head.span));
    let compare_policy = compare_policy.map(|mut policy| {
        policy.result_columns = compare_result_columns.clone();
        policy.continuous_policy = continuous_compare_policy.clone();
        policy.categorical_policy = categorical_compare_policy.clone();
        policy.normality_rule = normality_rule.clone();
        policy.normality_alpha = normality_alpha.clone();
        policy.expected_count_threshold = expected_count_threshold.clone();
        policy.sparse_cell_ratio_threshold = sparse_cell_ratio_threshold.clone();
        policy.small_sample_total_threshold = small_sample_total_threshold.clone();
        policy.p_value_digits = p_value_digits.clone();
        policy.p_value_floor = p_value_floor.clone();
        policy.p_value_style = p_value_style.clone();
        match policy.method.value.as_str() {
            "t_test" => {
                if policy.continuous_policy.origin == ValueOrigin::Defaulted {
                    policy.continuous_policy =
                    default_compare_policy_ref("parametric_only", policy.method.span);
                }
            }
            "wilcoxon" => {
                if policy.continuous_policy.origin == ValueOrigin::Defaulted {
                    policy.continuous_policy =
                    default_compare_policy_ref("nonparametric_only", policy.method.span);
                }
            }
            "chi_square" => {
                if policy.categorical_policy.origin == ValueOrigin::Defaulted {
                    policy.categorical_policy =
                    default_compare_policy_ref("chi_square_only", policy.method.span);
                }
            }
            "fisher" => {
                if policy.categorical_policy.origin == ValueOrigin::Defaulted {
                    policy.categorical_policy =
                    default_compare_policy_ref("fisher_only", policy.method.span);
                }
            }
            _ => {}
        }
        policy
    });

    let normalized = NormalizedSummaryIntent {
        dataset: dataset.unwrap_or_else(|| DatasetRefWithOrigin {
            value: context.default_summary_dataset.clone(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        variables,
        group_by: effective_group_by.clone(),
        ordinal_variables,
        method_binding: method_binding.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        adjustment: adjustment.unwrap_or(ValueWithOrigin {
            value: Vec::new(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        report_spec: report_spec.unwrap_or(ValueWithOrigin {
            value: Vec::new(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        template_ref: None,
        row_axis_spec: build_default_row_axis_spec(block),
        column_axis_spec: build_default_column_axis_spec(block, effective_group_by.as_ref()),
        filters,
        stats_policy: SummaryStatsPolicy {
            continuous: continuous
                .unwrap_or_else(|| default_metrics(vec!["mean_sd"], block.head.span)),
            categorical: categorical
                .unwrap_or_else(|| default_metrics(vec!["count_pct"], block.head.span)),
            binary: binary.unwrap_or_else(|| default_metrics(vec!["count_pct"], block.head.span)),
            span: block.span,
        },
        compare_policy: compare_policy.unwrap_or(SummaryComparePolicy {
            enabled: false,
            origin: ValueOrigin::Defaulted,
            group_by: effective_group_by,
            method: default_compare_method_ref(block.head.span),
            result_columns: compare_result_columns,
            continuous_policy: continuous_compare_policy,
            categorical_policy: categorical_compare_policy,
            normality_rule,
            normality_alpha,
            expected_count_threshold,
            sparse_cell_ratio_threshold,
            small_sample_total_threshold,
            p_value_digits,
            p_value_floor,
            p_value_style,
            span: block.head.span,
        }),
        show_policy: show_policy.unwrap_or(SummaryShowPolicy {
            items: vec![ShowItem::Total],
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        title: title.unwrap_or(TitleWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        span: block.span,
    };

    if diagnostics.is_empty() {
        Ok(normalized)
    } else {
        Err(diagnostics)
    }
}

pub fn normalize_contrast_block(
    block: &ContrastBlock,
    context: &NormalizeContext,
) -> Result<NormalizedContrastIntent, Vec<Diagnostic>> {
    let mut dataset: Option<DatasetRefWithOrigin> = None;
    let mut filters: Vec<FilterExprWithOrigin> = Vec::new();
    let mut population_ref: Option<ValueWithOrigin<Option<VariableRef>>> = None;
    let mut subject_variable: Option<ValueWithOrigin<Option<VariableRef>>> = None;
    let mut binary_success_level: Option<ValueWithOrigin<Option<String>>> = None;
    let mut visit_scope: Option<ContrastTimeScopeRef> = None;
    let mut visit_axis_variable: Option<VariableRef> = None;
    let mut paired_axis_variable: Option<VariableRef> = None;
    let mut paired_compare_strategy: Option<ContrastCompareStrategyKind> = None;
    let mut paired_reference_scope: Option<ContrastTimeScopeRef> = None;
    let mut paired_comparator_scopes: Option<Vec<ContrastTimeScopeRef>> = None;
    let mut score_variable: Option<VariableRef> = None;
    let mut compare_strategy: Option<ContrastCompareStrategyKind> = None;
    let mut reference_scope: Option<ContrastMemberScopeRef> = None;
    let mut comparator_scopes: Option<Vec<ContrastMemberScopeRef>> = None;
    let mut estimand: Option<ValueWithOrigin<ContrastEstimandSpec>> = None;
    let mut method_binding: Option<ValueWithOrigin<Option<AnalysisMethodNameRef>>> = None;
    let mut adjustment: Option<ValueWithOrigin<Vec<VariableRef>>> = None;
    let mut decision_rule: Option<ValueWithOrigin<Option<ContrastDecisionRuleSpec>>> = None;
    let mut report_spec: Option<ValueWithOrigin<Vec<ReportItemRef>>> = None;
    let mut layout: Option<ValueWithOrigin<Option<ContrastShellKind>>> = None;
    let mut title: Option<TitleWithOrigin> = None;
    let mut diagnostics = Vec::new();

    for config in &block.configs {
        match config {
            ContrastConfigStmt::Use(stmt) => {
                if dataset.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `use`。",
                        stmt.span,
                    ));
                } else {
                    dataset = Some(DatasetRefWithOrigin {
                        value: stmt.dataset.value.clone(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Where(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Where)
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `where`。",
                        stmt.span,
                    ));
                } else {
                    filters.push(FilterExprWithOrigin {
                        value: stmt.expr.clone(),
                        source_kind: FilterSourceKind::Where,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Population(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Population)
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `population`。",
                        stmt.span,
                    ));
                } else {
                    population_ref = Some(ValueWithOrigin {
                        value: Some(VariableRef {
                            value: stmt.variable.value.clone(),
                            span: stmt.variable.span,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                    filters.push(FilterExprWithOrigin {
                        value: build_eq_filter(
                            &stmt.variable,
                            default_population_literal(stmt.span),
                        ),
                        source_kind: FilterSourceKind::Population,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Subject(stmt) => {
                if subject_variable.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `subject`。",
                        stmt.span,
                    ));
                } else {
                    subject_variable = Some(ValueWithOrigin {
                        value: Some(VariableRef {
                            value: stmt.variable.value.clone(),
                            span: stmt.variable.span,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Visit(stmt) => {
                if filters
                    .iter()
                    .any(|filter| filter.source_kind == FilterSourceKind::Visit)
                    || visit_axis_variable.is_some()
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `visit`。",
                        stmt.span,
                    ));
                } else if let Some(value) = &stmt.value {
                    let visit_value = literal_to_string(value);
                    visit_scope = Some(ContrastTimeScopeRef {
                        time_variable: VariableRef {
                            value: stmt.variable.value.clone(),
                            span: stmt.variable.span,
                        },
                        level_value: visit_value.clone(),
                        level_label: Some(visit_value),
                        span: stmt.span,
                    });
                    filters.push(FilterExprWithOrigin {
                        value: build_eq_filter(&stmt.variable, value.clone()),
                        source_kind: FilterSourceKind::Visit,
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                } else {
                    visit_axis_variable = Some(VariableRef {
                        value: stmt.variable.value.clone(),
                        span: stmt.variable.span,
                    });
                }
            }
            ContrastConfigStmt::Paired(stmt) => {
                if paired_axis_variable.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `paired` 维度声明。",
                        stmt.span,
                    ));
                } else {
                    paired_axis_variable = Some(VariableRef {
                        value: stmt.variable.value.clone(),
                        span: stmt.variable.span,
                    });
                }
            }
            ContrastConfigStmt::Score(stmt) => {
                if score_variable.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `score`。",
                        stmt.span,
                    ));
                } else {
                    score_variable = Some(VariableRef {
                        value: stmt.variable.value.clone(),
                        span: stmt.variable.span,
                    });
                }
            }
            ContrastConfigStmt::CompareContrast(stmt) => {
                if reference_scope.is_some() || comparator_scopes.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `compare`。",
                        stmt.span,
                    ));
                } else {
                    compare_strategy = Some(ContrastCompareStrategyKind::ReferenceVs);
                    let group_variable = VariableRef {
                        value: block.head.group_by.value.clone(),
                        span: block.head.group_by.span,
                    };
                    reference_scope = Some(ContrastMemberScopeRef {
                        group_variable: group_variable.clone(),
                        level_value: literal_to_string(&stmt.reference),
                        level_label: Some(literal_to_string(&stmt.reference)),
                        span: stmt.reference.span(),
                    });
                    comparator_scopes = Some(
                        stmt.comparators
                            .iter()
                            .map(|literal| ContrastMemberScopeRef {
                                group_variable: group_variable.clone(),
                                level_value: literal_to_string(literal),
                                level_label: Some(literal_to_string(literal)),
                                span: literal.span(),
                            })
                            .collect(),
                    );
                }
            }
            ContrastConfigStmt::CompareStrategy(stmt) => {
                if compare_strategy.is_some()
                    || reference_scope.is_some()
                    || comparator_scopes.is_some()
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `compare`。",
                        stmt.span,
                    ));
                } else {
                    compare_strategy = Some(parse_contrast_compare_strategy_kind(&stmt.strategy));
                    if let Some(reference) = &stmt.reference {
                        reference_scope = Some(ContrastMemberScopeRef {
                            group_variable: VariableRef {
                                value: block.head.group_by.value.clone(),
                                span: block.head.group_by.span,
                            },
                            level_value: literal_to_string(reference),
                            level_label: Some(literal_to_string(reference)),
                            span: reference.span(),
                        });
                    }
                }
            }
            ContrastConfigStmt::PairedContrast(stmt) => {
                if paired_reference_scope.is_some() || paired_comparator_scopes.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `paired`。",
                        stmt.span,
                    ));
                } else {
                    paired_compare_strategy = Some(ContrastCompareStrategyKind::ReferenceVs);
                    let paired_variable = paired_axis_variable.clone().unwrap_or(VariableRef {
                        value: "__paired__".to_string(),
                        span: stmt.span,
                    });
                    paired_reference_scope = Some(ContrastTimeScopeRef {
                        time_variable: paired_variable.clone(),
                        level_value: literal_to_string(&stmt.reference),
                        level_label: Some(literal_to_string(&stmt.reference)),
                        span: stmt.reference.span(),
                    });
                    paired_comparator_scopes = Some(
                        stmt.comparators
                            .iter()
                            .map(|literal| ContrastTimeScopeRef {
                                time_variable: paired_variable.clone(),
                                level_value: literal_to_string(literal),
                                level_label: Some(literal_to_string(literal)),
                                span: literal.span(),
                            })
                            .collect(),
                    );
                }
            }
            ContrastConfigStmt::PairedStrategy(stmt) => {
                if paired_compare_strategy.is_some()
                    || paired_reference_scope.is_some()
                    || paired_comparator_scopes.is_some()
                {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `paired`。",
                        stmt.span,
                    ));
                } else {
                    paired_compare_strategy =
                        Some(parse_contrast_compare_strategy_kind(&stmt.strategy));
                    if let Some(reference) = &stmt.reference {
                        let paired_variable = paired_axis_variable.clone().unwrap_or(VariableRef {
                            value: "__paired__".to_string(),
                            span: stmt.span,
                        });
                        paired_reference_scope = Some(ContrastTimeScopeRef {
                            time_variable: paired_variable,
                            level_value: literal_to_string(reference),
                            level_label: Some(literal_to_string(reference)),
                            span: reference.span(),
                        });
                    }
                }
            }
            ContrastConfigStmt::Effect(stmt) => {
                if estimand.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `effect`。",
                        stmt.span,
                    ));
                } else {
                    estimand = Some(ValueWithOrigin {
                        value: parse_contrast_estimand(&stmt.effect),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Method(stmt) => {
                if method_binding.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `method`。",
                        stmt.span,
                    ));
                } else {
                    method_binding = Some(ValueWithOrigin {
                        value: Some(AnalysisMethodNameRef {
                            value: stmt.method.value.clone(),
                            span: stmt.method.span,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Superiority(stmt) => {
                let rule = parse_superiority_decision_rule(stmt);
                decision_rule = Some(ValueWithOrigin {
                    value: Some(rule),
                    origin: ValueOrigin::Explicit,
                    span: stmt.span,
                });
            }
            ContrastConfigStmt::NonInferiority(stmt) => {
                let rule = parse_non_inferiority_decision_rule(stmt);
                decision_rule = Some(ValueWithOrigin {
                    value: Some(rule),
                    origin: ValueOrigin::Explicit,
                    span: stmt.span,
                });
            }
            ContrastConfigStmt::Equivalence(stmt) => {
                let rule = parse_equivalence_decision_rule(stmt);
                decision_rule = Some(ValueWithOrigin {
                    value: Some(rule),
                    origin: ValueOrigin::Explicit,
                    span: stmt.span,
                });
            }
            ContrastConfigStmt::SuccessLevel(stmt) => {
                if binary_success_level.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `success level`。",
                        stmt.span,
                    ));
                } else {
                    binary_success_level = Some(ValueWithOrigin {
                        value: Some(literal_to_string(&stmt.value)),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Alpha(stmt) => {
                if let Some(rule) = decision_rule.as_mut() {
                    if let Some(rule) = rule.value.as_mut() {
                        rule.alpha = Some(literal_to_string(&stmt.value));
                    }
                } else {
                    decision_rule = Some(ValueWithOrigin {
                        value: Some(ContrastDecisionRuleSpec {
                            family: ContrastDecisionFamily::DescriptiveOnly,
                            alpha: Some(literal_to_string(&stmt.value)),
                            sidedness: None,
                            direction: None,
                            outcome_preference: None,
                            margin: None,
                            margin_lower: None,
                            margin_upper: None,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Sidedness(stmt) => {
                let sidedness = parse_contrast_sidedness(&stmt.value);
                if let Some(rule) = decision_rule.as_mut() {
                    if let Some(rule) = rule.value.as_mut() {
                        rule.sidedness = Some(sidedness);
                    }
                } else {
                    decision_rule = Some(ValueWithOrigin {
                        value: Some(ContrastDecisionRuleSpec {
                            family: ContrastDecisionFamily::DescriptiveOnly,
                            alpha: None,
                            sidedness: Some(sidedness),
                            direction: None,
                            outcome_preference: None,
                            margin: None,
                            margin_lower: None,
                            margin_upper: None,
                        }),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Adjust(stmt) => {
                if adjustment.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `adjust`。",
                        stmt.span,
                    ));
                } else {
                    adjustment = Some(ValueWithOrigin {
                        value: stmt
                            .variables
                            .iter()
                            .map(|variable| VariableRef {
                                value: variable.value.clone(),
                                span: variable.span,
                            })
                            .collect(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Report(stmt) => {
                if report_spec.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `report`。",
                        stmt.span,
                    ));
                } else {
                    report_spec = Some(ValueWithOrigin {
                        value: stmt
                            .items
                            .iter()
                            .map(|item| ReportItemRef {
                                value: item.value.clone(),
                                span: item.span,
                            })
                            .collect(),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Layout(stmt) => {
                if layout.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `layout`。",
                        stmt.span,
                    ));
                } else {
                    layout = Some(ValueWithOrigin {
                        value: Some(parse_contrast_shell_kind(&stmt.shell)),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
            ContrastConfigStmt::Title(stmt) => {
                if title.is_some() {
                    diagnostics.push(Diagnostic::error(
                        DiagnosticCode::DuplicateConfig,
                        "contrast block 中不允许重复 `title`。",
                        stmt.span,
                    ));
                } else {
                    title = Some(TitleWithOrigin {
                        value: Some(stmt.value.clone()),
                        origin: ValueOrigin::Explicit,
                        span: stmt.span,
                    });
                }
            }
        }
    }

    let resolved_compare_strategy = compare_strategy.unwrap_or(ContrastCompareStrategyKind::Pairwise);
    let resolved_paired_compare_strategy = if paired_axis_variable.is_some() {
        Some(paired_compare_strategy.unwrap_or(ContrastCompareStrategyKind::Pairwise))
    } else {
        None
    };
    if let Some(rule_with_origin) = decision_rule.as_mut() {
        if let Some(rule) = rule_with_origin.value.as_mut() {
            apply_contrast_decision_defaults(rule);
        }
    }
    let default_report_bundle = default_contrast_report_bundle(
        resolved_compare_strategy,
        decision_rule
            .as_ref()
            .and_then(|value| value.value.as_ref())
            .map(|rule| rule.family),
    );
    let resolved_paired_reference = paired_reference_scope.clone().map(|scope| {
        let resolved_variable = paired_axis_variable
            .clone()
            .unwrap_or_else(|| scope.time_variable.clone());
        ContrastTimeScopeRef {
            time_variable: resolved_variable,
            ..scope
        }
    });
    let resolved_paired_comparators = paired_comparator_scopes
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|scope| {
            let resolved_variable = paired_axis_variable
                .clone()
                .unwrap_or_else(|| scope.time_variable.clone());
            ContrastTimeScopeRef {
                time_variable: resolved_variable,
                ..scope
            }
        })
        .collect::<Vec<_>>();

    let normalized = NormalizedContrastIntent {
        dataset: dataset.unwrap_or_else(|| DatasetRefWithOrigin {
            value: context.default_summary_dataset.clone(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        endpoint_variable: VariableRef {
            value: block.head.response_variable.value.clone(),
            span: block.head.response_variable.span,
        },
        analysis_variable: VariableRef {
            value: block.head.response_variable.value.clone(),
            span: block.head.response_variable.span,
        },
        response_variable: VariableRef {
            value: block.head.response_variable.value.clone(),
            span: block.head.response_variable.span,
        },
        group_by: VariableRef {
            value: block.head.group_by.value.clone(),
            span: block.head.group_by.span,
        },
        filters,
        population_ref: population_ref.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        subject_variable: subject_variable.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        binary_success_level: binary_success_level.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        contrast_scope: ContrastScopeSpec {
            comparison_family: if paired_axis_variable.is_some() {
                ContrastComparisonFamily::WithinGroupTime
            } else if visit_scope.is_some() || visit_axis_variable.is_some() {
                ContrastComparisonFamily::LongitudinalBetweenGroup
            } else {
                ContrastComparisonFamily::BetweenGroup
            },
            compare_strategy: resolved_compare_strategy,
            score_variable,
            visit_axis: visit_axis_variable,
            reference: reference_scope,
            comparators: comparator_scopes.unwrap_or_default(),
            paired_variable: paired_axis_variable.clone(),
            paired_compare_strategy: resolved_paired_compare_strategy,
            paired_reference: resolved_paired_reference.clone(),
            paired_comparators: resolved_paired_comparators.clone(),
            time_ref: resolved_paired_reference.or_else(|| visit_scope.clone()),
            time_target: resolved_paired_comparators
                .first()
                .cloned()
                .or(visit_scope),
            pairing: if paired_axis_variable.is_some() {
                ContrastPairingKind::Paired
            } else {
                ContrastPairingKind::Auto
            },
        },
        estimand: estimand.unwrap_or(ValueWithOrigin {
            value: ContrastEstimandSpec {
                effect_type: ContrastEffectType::Difference,
                scale: ContrastEffectScale::Raw,
                unit: ContrastEffectUnit::Original,
            },
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        method_binding: method_binding.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        adjustment: adjustment.unwrap_or(ValueWithOrigin {
            value: Vec::new(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        decision_rule: decision_rule.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        report_bundle: ValueWithOrigin {
            value: default_report_bundle,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        },
        report_spec: report_spec.unwrap_or(ValueWithOrigin {
            value: Vec::new(),
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        layout: layout.unwrap_or(ValueWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        title: title.unwrap_or(TitleWithOrigin {
            value: None,
            origin: ValueOrigin::Defaulted,
            span: block.head.span,
        }),
        span: block.span,
    };

    if diagnostics.is_empty() {
        Ok(normalized)
    } else {
        Err(diagnostics)
    }
}

// 在 DSL 具备显式 axis 语法前，标准化阶段先产出默认 AxisSpec。
// 这样 builder 后续可以统一消费 row/column axis spec，而不是继续只认单一 group_by。
fn build_default_row_axis_spec(block: &SummaryBlock) -> AxisSpec {
    AxisSpec {
        axis: AxisKind::Row,
        layers: vec![AxisLayerSpec {
            role: "variable".to_string(),
            source: ValueOrigin::Defaulted,
            source_kind: AxisLayerSourceKind::VariableList,
            variable: None,
            values: Some(
                block
                    .head
                    .variables
                    .iter()
                    .map(|variable| variable.value.clone())
                    .collect(),
            ),
            measure_bundle: None,
            label: None,
            display_mode: Some("variable_or_level".to_string()),
            span: block.head.span,
        }],
        source_plan: AxisSpecSourcePlan {
            producer: AxisSpecProducerKind::SummaryDefaults,
            template_name: None,
            mapping_rules: vec![AxisMappingRule {
                source_kind: AxisMappingSourceKind::Variables,
                source_ref: Some("summary.head.variables".to_string()),
                target_role: "variable".to_string(),
                notes: "默认把 summary head 中列出的分析变量展开为 row axis 第一层。".to_string(),
            }],
        },
        origin: ValueOrigin::Defaulted,
        span: block.span,
    }
}

fn build_default_column_axis_spec(
    block: &SummaryBlock,
    effective_group_by: Option<&VariableRef>,
) -> AxisSpec {
    AxisSpec {
        axis: AxisKind::Column,
        layers: effective_group_by
            .map(|group_by| {
                vec![AxisLayerSpec {
                    role: "group".to_string(),
                    source: ValueOrigin::Explicit,
                    source_kind: AxisLayerSourceKind::VariableLevels,
                    variable: Some(VariableRef {
                        value: group_by.value.clone(),
                        span: group_by.span,
                    }),
                    values: None,
                    measure_bundle: None,
                    label: None,
                    display_mode: Some("level".to_string()),
                    span: group_by.span,
                }]
            })
            .unwrap_or_default(),
        source_plan: AxisSpecSourcePlan {
            producer: AxisSpecProducerKind::SummaryDefaults,
            template_name: None,
            mapping_rules: if effective_group_by.is_some() {
                vec![
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::GroupBy,
                        source_ref: Some("summary.group_by".to_string()),
                        target_role: "group".to_string(),
                        notes: "默认把 summary 主句或 compare 语句解析出的 by 变量展开为 column axis 第一层。"
                            .to_string(),
                    },
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::Show,
                        source_ref: Some("summary.show.total".to_string()),
                        target_role: "total".to_string(),
                        notes: "show total 不单独新增 layer，而是在列轴叶子阶段派生 Total 列。"
                            .to_string(),
                    },
                    AxisMappingRule {
                        source_kind: AxisMappingSourceKind::Compare,
                        source_ref: Some("summary.compare".to_string()),
                        target_role: "measure".to_string(),
                        notes: "compare 不改动主 column layer，而是在布局阶段派生 Compare 叶列。"
                            .to_string(),
                    },
                ]
            } else {
                vec![AxisMappingRule {
                    source_kind: AxisMappingSourceKind::Show,
                    source_ref: Some("summary.show.total".to_string()),
                    target_role: "total".to_string(),
                    notes: "未声明 by 时，summary 默认只保留整体列；show total 不额外新增 layer。"
                        .to_string(),
                }]
            },
        },
        origin: ValueOrigin::Defaulted,
        span: block.span,
    }
}

fn default_compare_method_ref(span: SourceSpan) -> CompareMethodNameRef {
    CompareMethodNameRef {
        value: "auto".to_string(),
        span,
    }
}

fn default_compare_result_columns(span: SourceSpan) -> ValueWithOrigin<Vec<CompareColumnRef>> {
    ValueWithOrigin {
        value: vec![
            CompareColumnRef {
                value: "statistic".to_string(),
                span,
            },
            CompareColumnRef {
                value: "p_value".to_string(),
                span,
            },
            CompareColumnRef {
                value: "method".to_string(),
                span,
            },
        ],
        origin: ValueOrigin::Defaulted,
        span,
    }
}

fn default_compare_policy_ref(
    value: &str,
    span: SourceSpan,
) -> ValueWithOrigin<ComparePolicyNameRef> {
    ValueWithOrigin {
        value: ComparePolicyNameRef {
            value: value.to_string(),
            span,
        },
        origin: ValueOrigin::Defaulted,
        span,
    }
}

fn default_numeric_value_ref(value: &str, span: SourceSpan) -> ValueWithOrigin<NumericValueRef> {
    ValueWithOrigin {
        value: NumericValueRef {
            value: value.to_string(),
            span,
        },
        origin: ValueOrigin::Defaulted,
        span,
    }
}

fn assign_once<T>(
    slot: &mut Option<ValueWithOrigin<T>>,
    value: ValueWithOrigin<T>,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if slot.is_some() {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::DuplicateConfig,
            "同一配置类型在 summary block 中只能出现一次。",
            span,
        ));
    } else {
        *slot = Some(value);
    }
}

fn unique_variables(block: &SummaryBlock, diagnostics: &mut Vec<Diagnostic>) -> Vec<VariableRef> {
    let mut seen = HashSet::new();
    let mut variables = Vec::new();

    for variable in &block.head.variables {
        if !seen.insert(variable.value.clone()) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::DuplicateValue,
                format!("变量 `{}` 重复出现。", variable.value),
                variable.span,
            ));
        }

        variables.push(VariableRef {
            value: variable.value.clone(),
            span: variable.span,
        });
    }

    variables
}

fn default_metrics(values: Vec<&str>, span: SourceSpan) -> ValueWithOrigin<Vec<MetricRef>> {
    ValueWithOrigin {
        value: values
            .into_iter()
            .map(|value| MetricRef {
                value: value.to_string(),
                span,
            })
            .collect(),
        origin: ValueOrigin::Defaulted,
        span,
    }
}

fn build_eq_filter(variable: &Identifier, literal: LiteralValue) -> FilterExpr {
    let right_span = literal.span();
    let span = variable.span.merge(right_span);
    FilterExpr::Comparison {
        left: Box::new(FilterExpr::Identifier(variable.clone())),
        op: ComparisonOp::Eq,
        right: Box::new(FilterExpr::Literal(literal)),
        span,
    }
}

fn default_population_literal(span: SourceSpan) -> LiteralValue {
    LiteralValue::String {
        value: "Y".to_string(),
        span,
    }
}

fn literal_to_string(literal: &LiteralValue) -> String {
    match literal {
        LiteralValue::String { value, .. } | LiteralValue::Number { value, .. } => value.clone(),
    }
}

fn parse_contrast_estimand(effect: &Identifier) -> ContrastEstimandSpec {
    let effect_type = match effect.value.as_str() {
        "difference" => ContrastEffectType::Difference,
        "change_difference" => ContrastEffectType::ChangeDifference,
        "ratio" => ContrastEffectType::Ratio,
        "risk_difference" => ContrastEffectType::RiskDifference,
        "risk_ratio" => ContrastEffectType::RiskRatio,
        "odds_ratio" => ContrastEffectType::OddsRatio,
        "hazard_ratio" => ContrastEffectType::HazardRatio,
        _ => ContrastEffectType::Difference,
    };

    let unit = match effect_type {
        ContrastEffectType::Ratio
        | ContrastEffectType::RiskRatio
        | ContrastEffectType::OddsRatio
        | ContrastEffectType::HazardRatio => ContrastEffectUnit::Ratio,
        _ => ContrastEffectUnit::Original,
    };

    ContrastEstimandSpec {
        effect_type,
        scale: ContrastEffectScale::Raw,
        unit,
    }
}

fn parse_contrast_compare_strategy_kind(strategy: &Identifier) -> ContrastCompareStrategyKind {
    match strategy.value.as_str() {
        "reference_vs" => ContrastCompareStrategyKind::ReferenceVs,
        "all_vs_control" => ContrastCompareStrategyKind::AllVsControl,
        "pairwise" => ContrastCompareStrategyKind::Pairwise,
        "trend" => ContrastCompareStrategyKind::Trend,
        _ => ContrastCompareStrategyKind::Auto,
    }
}

fn parse_superiority_decision_rule(stmt: &SuperiorityStmt) -> ContrastDecisionRuleSpec {
    let mut rule = empty_contrast_decision_rule(ContrastDecisionFamily::Superiority);
    if let (Some(direction), Some(margin)) = (&stmt.direction, &stmt.margin) {
        let outcome_preference = parse_contrast_outcome_preference(direction);
        rule.outcome_preference = Some(outcome_preference);
        rule.direction = Some(match outcome_preference {
            ContrastOutcomePreference::LowerBetter => ContrastDecisionDirection::Upper,
            _ => ContrastDecisionDirection::Lower,
        });
        rule.margin = Some(normalize_signed_margin(
            literal_to_string(margin),
            match outcome_preference {
                ContrastOutcomePreference::HigherBetter => MarginSignPolicy::Positive,
                ContrastOutcomePreference::LowerBetter => MarginSignPolicy::Negative,
                ContrastOutcomePreference::Neutral => MarginSignPolicy::Positive,
            },
        ));
    }
    rule
}

fn parse_non_inferiority_decision_rule(stmt: &NonInferiorityStmt) -> ContrastDecisionRuleSpec {
    let outcome_preference = parse_contrast_outcome_preference(&stmt.direction);
    let mut rule = empty_contrast_decision_rule(ContrastDecisionFamily::NonInferiority);
    rule.outcome_preference = Some(outcome_preference);
    rule.direction = Some(match outcome_preference {
        ContrastOutcomePreference::LowerBetter => ContrastDecisionDirection::Upper,
        _ => ContrastDecisionDirection::Lower,
    });
    rule.margin = Some(normalize_signed_margin(
        literal_to_string(&stmt.margin),
        match outcome_preference {
            ContrastOutcomePreference::HigherBetter => MarginSignPolicy::Negative,
            ContrastOutcomePreference::LowerBetter => MarginSignPolicy::Positive,
            ContrastOutcomePreference::Neutral => MarginSignPolicy::Negative,
        },
    ));
    rule
}

fn parse_equivalence_decision_rule(stmt: &EquivalenceStmt) -> ContrastDecisionRuleSpec {
    let mut rule = empty_contrast_decision_rule(ContrastDecisionFamily::Equivalence);
    rule.direction = Some(ContrastDecisionDirection::TwoSided);
    if let Some(symmetric_margin) = stmt.symmetric_margin.as_ref() {
        let normalized = normalize_abs_margin(literal_to_string(symmetric_margin));
        rule.margin_lower = Some(apply_margin_sign(&normalized, MarginSignPolicy::Negative));
        rule.margin_upper = Some(apply_margin_sign(&normalized, MarginSignPolicy::Positive));
    } else {
        let lower = stmt
            .lower_margin
            .as_ref()
            .map(|value| normalize_abs_margin(literal_to_string(value)));
        let upper = stmt
            .upper_margin
            .as_ref()
            .map(|value| normalize_abs_margin(literal_to_string(value)));
        rule.margin_lower = lower
            .as_ref()
            .map(|value| apply_margin_sign(value, MarginSignPolicy::Negative));
        rule.margin_upper = upper
            .as_ref()
            .map(|value| apply_margin_sign(value, MarginSignPolicy::Positive));
    }
    rule
}

fn empty_contrast_decision_rule(family: ContrastDecisionFamily) -> ContrastDecisionRuleSpec {
    ContrastDecisionRuleSpec {
        family,
        alpha: None,
        sidedness: None,
        direction: None,
        outcome_preference: None,
        margin: None,
        margin_lower: None,
        margin_upper: None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MarginSignPolicy {
    Positive,
    Negative,
}

fn normalize_signed_margin(raw: String, sign_policy: MarginSignPolicy) -> String {
    let normalized = normalize_abs_margin(raw);
    apply_margin_sign(&normalized, sign_policy)
}

fn normalize_abs_margin(raw: String) -> String {
    raw.parse::<f64>()
        .map(|value| format_numeric_margin(value.abs()))
        .unwrap_or(raw)
}

fn apply_margin_sign(raw_abs: &str, sign_policy: MarginSignPolicy) -> String {
    match raw_abs.parse::<f64>() {
        Ok(value) => match sign_policy {
            MarginSignPolicy::Positive => format_numeric_margin(value.abs()),
            MarginSignPolicy::Negative => format_numeric_margin(-value.abs()),
        },
        Err(_) => raw_abs.to_string(),
    }
}

fn format_numeric_margin(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

// contrast decision 统一把 alpha 解释成 family-wise alpha。
// 当前默认值固定为 0.05；sidedness 默认由 decision family 派生。
// 具体 operational alpha 口径在 compiler contract 中再细化：
// - superiority 双侧各尾 0.025
// - non-inferiority 单侧默认也按 0.025 解释
// - equivalence 按 TOST，每侧 0.025
fn apply_contrast_decision_defaults(rule: &mut ContrastDecisionRuleSpec) {
    if matches!(rule.family, ContrastDecisionFamily::DescriptiveOnly) {
        return;
    }

    if rule.alpha.is_none() {
        rule.alpha = Some("0.05".to_string());
    }

    if rule.sidedness.is_none() {
        rule.sidedness = Some(default_contrast_sidedness(rule.family));
    }
}

fn default_contrast_sidedness(family: ContrastDecisionFamily) -> ContrastSidedness {
    match family {
        ContrastDecisionFamily::Superiority => ContrastSidedness::TwoSided,
        ContrastDecisionFamily::NonInferiority => ContrastSidedness::OneSided,
        ContrastDecisionFamily::Equivalence => ContrastSidedness::TwoSided,
        ContrastDecisionFamily::DescriptiveOnly => ContrastSidedness::TwoSided,
    }
}

fn parse_contrast_sidedness(value: &Identifier) -> ContrastSidedness {
    match value.value.as_str() {
        "one_sided" => ContrastSidedness::OneSided,
        _ => ContrastSidedness::TwoSided,
    }
}

fn parse_contrast_outcome_preference(value: &Identifier) -> ContrastOutcomePreference {
    match value.value.as_str() {
        "higher_better" => ContrastOutcomePreference::HigherBetter,
        "lower_better" => ContrastOutcomePreference::LowerBetter,
        _ => ContrastOutcomePreference::Neutral,
    }
}

fn parse_contrast_shell_kind(shell: &Identifier) -> ContrastShellKind {
    match shell.value.as_str() {
        "visit_contrast" => ContrastShellKind::VisitContrast,
        "decision_contrast" => ContrastShellKind::DecisionContrast,
        "subgroup_contrast" => ContrastShellKind::SubgroupContrast,
        _ => ContrastShellKind::InlineContrast,
    }
}

fn default_contrast_report_bundle(
    compare_strategy: ContrastCompareStrategyKind,
    decision_family: Option<ContrastDecisionFamily>,
) -> ContrastReportBundle {
    if matches!(compare_strategy, ContrastCompareStrategyKind::Trend) {
        return ContrastReportBundle::TrendBasic;
    }
    match decision_family {
        Some(ContrastDecisionFamily::Superiority) => ContrastReportBundle::DecisionSuperiority,
        Some(ContrastDecisionFamily::NonInferiority) => {
            ContrastReportBundle::DecisionNonInferiority
        }
        Some(ContrastDecisionFamily::Equivalence) => ContrastReportBundle::DecisionEquivalence,
        _ => ContrastReportBundle::ContrastBasic,
    }
}

#[cfg(test)]
mod tests {
    use crate::dsl::{
        normalize_contrast_block, normalize_summary_block, parse_document, NormalizeContext,
        TableBlock,
    };
    use crate::intent::normalized_contrast_intent::{
        ContrastCompareStrategyKind, ContrastComparisonFamily, ContrastDecisionFamily,
        ContrastEffectType, ContrastShellKind, ContrastSidedness,
    };
    use crate::intent::normalized_summary_intent::{
        AxisLayerSourceKind, AxisMappingSourceKind, AxisSpecProducerKind, FilterSourceKind,
    };

    #[test]
    fn normalizes_defaults_for_minimal_summary() {
        let doc = parse_document("summary AGE+SEX by TRT01A\nend\n").unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert_eq!(normalized.dataset.value, "ADSL");
        assert_eq!(normalized.stats_policy.continuous.value[0].value, "mean_sd");
        assert_eq!(
            normalized.stats_policy.categorical.value[0].value,
            "count_pct"
        );
        assert!(!normalized.compare_policy.enabled);
        assert_eq!(
            normalized.row_axis_spec.source_plan.producer,
            AxisSpecProducerKind::SummaryDefaults
        );
        assert_eq!(
            normalized.row_axis_spec.layers[0].source_kind,
            AxisLayerSourceKind::VariableList
        );
        assert_eq!(
            normalized.column_axis_spec.layers[0].source_kind,
            AxisLayerSourceKind::VariableLevels
        );
        assert_eq!(
            normalized.column_axis_spec.source_plan.mapping_rules[0].source_kind,
            AxisMappingSourceKind::GroupBy
        );
    }

    #[test]
    fn normalizes_summary_without_group_by() {
        let doc = parse_document("summary AGE+SEX\nend\n").unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert!(normalized.group_by.is_none());
        assert!(normalized.column_axis_spec.layers.is_empty());
        assert_eq!(
            normalized.column_axis_spec.source_plan.mapping_rules.len(),
            1
        );
        assert_eq!(
            normalized.column_axis_spec.source_plan.mapping_rules[0].source_kind,
            AxisMappingSourceKind::Show
        );
        assert!(!normalized.compare_policy.enabled);
    }

    #[test]
    fn normalizes_population_and_visit_to_filters() {
        let doc = parse_document(
            "summary AGE by TRT01A\n  population ITTFL\n  visit AVISIT = \"Baseline\"\nend\n",
        )
        .unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert_eq!(normalized.filters.len(), 2);
        assert_eq!(
            normalized.filters[0].source_kind,
            FilterSourceKind::Population
        );
        assert_eq!(normalized.filters[1].source_kind, FilterSourceKind::Visit);
    }

    #[test]
    fn rejects_bare_visit_axis_in_summary_block() {
        let doc = parse_document("summary AGE by TRT01A\n  visit AVISIT\nend\n").unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let diagnostics =
            normalize_summary_block(block, &NormalizeContext::default()).expect_err("diagnostics");

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.message.contains("裸 `visit <变量>`")
        }));
    }

    #[test]
    fn normalizes_compare_defaults_and_ordinal_overrides() {
        let doc = parse_document(
            "summary AGE+AVALCAT by TRT01A\n  ordinal AVALCAT\n  compare\n  compare_columns p_value, method\n  compare_policy continuous=nonparametric_only\n  compare_policy categorical=fisher_only\n  normality_rule jarque_bera\n  normality_alpha 0.05\n  expected_count_threshold 5\n  sparse_cell_ratio_threshold 0.2\n  small_sample_total_threshold 40\n  p_value_digits 4\n  p_value_floor 0.0001\n  p_value_style threshold\nend\n",
        )
        .unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert!(normalized.compare_policy.enabled);
        assert_eq!(normalized.compare_policy.method.value, "auto");
        assert_eq!(
            normalized
                .compare_policy
                .result_columns
                .value
                .iter()
                .map(|column| column.value.clone())
                .collect::<Vec<_>>(),
            vec!["p_value".to_string(), "method".to_string()]
        );
        assert_eq!(
            normalized.compare_policy.continuous_policy.value.value,
            "nonparametric_only"
        );
        assert_eq!(
            normalized.compare_policy.categorical_policy.value.value,
            "fisher_only"
        );
        assert_eq!(normalized.compare_policy.normality_rule.value.value, "jarque_bera");
        assert_eq!(normalized.compare_policy.normality_alpha.value.value, "0.05");
        assert_eq!(
            normalized.compare_policy.expected_count_threshold.value.value,
            "5"
        );
        assert_eq!(
            normalized
                .compare_policy
                .small_sample_total_threshold
                .value
                .value,
            "40"
        );
        assert_eq!(normalized.compare_policy.p_value_digits.value.value, "4");
        assert_eq!(normalized.compare_policy.p_value_floor.value.value, "0.0001");
        assert_eq!(normalized.compare_policy.p_value_style.value.value, "threshold");
        assert_eq!(
            normalized
                .group_by
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("TRT01A")
        );
        assert_eq!(normalized.ordinal_variables.value.len(), 1);
        assert_eq!(normalized.ordinal_variables.value[0].value, "AVALCAT");
    }

    #[test]
    fn normalizes_compare_by_without_head_group_by() {
        let doc = parse_document("summary AGE\n  compare by TRT01A\nend\n").unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert_eq!(
            normalized
                .group_by
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("TRT01A")
        );
        assert!(normalized.compare_policy.enabled);
        assert_eq!(normalized.column_axis_spec.layers.len(), 1);
    }

    #[test]
    fn normalizes_method_adjust_and_report_contracts() {
        let doc = parse_document(
            "summary CHG by TRT01A\n  method ancova\n  adjust BASE, SEX\n  report estimate_ci, p_value\nend\n",
        )
        .unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };

        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();

        assert_eq!(
            normalized
                .method_binding
                .value
                .as_ref()
                .map(|method| method.value.as_str()),
            Some("ancova")
        );
        assert_eq!(normalized.adjustment.value.len(), 2);
        assert_eq!(normalized.adjustment.value[0].value, "BASE");
        assert_eq!(normalized.report_spec.value.len(), 2);
        assert_eq!(normalized.report_spec.value[0].value, "estimate_ci");
        assert_eq!(normalized.report_spec.value[1].value, "p_value");
    }

    #[test]
    fn normalizes_contrast_method_adjust_and_report_contracts() {
        let doc = parse_document(
            "contrast CHG by TRT01A\n  use ADLB\n  subject USUBJID\n  success level \"RESPONDER\"\n  score DOSE\n  compare all_vs_control reference \"Placebo\"\n  paired AVISIT\n  paired all_vs_control reference \"Baseline\"\n  effect difference\n  equivalence lower 0.12 upper 0.12\n  alpha 0.025\n  sidedness two_sided\n  layout decision_contrast\n  method ancova\n  adjust BASE, SEX\n  report estimate_ci, p_value\nend\n",
        )
        .unwrap();
        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        let normalized = normalize_contrast_block(block, &NormalizeContext::default()).unwrap();

        assert_eq!(normalized.dataset.value, "ADLB");
        assert_eq!(normalized.response_variable.value, "CHG");
        assert_eq!(normalized.endpoint_variable.value, "CHG");
        assert_eq!(normalized.analysis_variable.value, "CHG");
        assert_eq!(normalized.group_by.value, "TRT01A");
        assert_eq!(
            normalized
                .subject_variable
                .value
                .as_ref()
                .map(|variable| variable.value.as_str()),
            Some("USUBJID")
        );
        assert_eq!(
            normalized.binary_success_level.value.as_deref(),
            Some("RESPONDER")
        );
        assert_eq!(
            normalized
                .contrast_scope
                .score_variable
                .as_ref()
                .map(|variable| variable.value.as_str()),
            Some("DOSE")
        );
        assert_eq!(
            normalized.contrast_scope.compare_strategy,
            ContrastCompareStrategyKind::AllVsControl
        );
        assert_eq!(
            normalized
                .contrast_scope
                .reference
                .as_ref()
                .map(|scope| scope.level_value.as_str()),
            Some("Placebo")
        );
        assert_eq!(normalized.contrast_scope.comparators.len(), 0);
        assert_eq!(
            normalized
                .contrast_scope
                .paired_variable
                .as_ref()
                .map(|variable| variable.value.as_str()),
            Some("AVISIT")
        );
        assert_eq!(
            normalized
                .contrast_scope
                .paired_reference
                .as_ref()
                .map(|scope| scope.level_value.as_str()),
            Some("Baseline")
        );
        assert_eq!(
            normalized.contrast_scope.paired_compare_strategy,
            Some(ContrastCompareStrategyKind::AllVsControl)
        );
        assert_eq!(
            normalized.estimand.value.effect_type,
            ContrastEffectType::Difference
        );
        assert_eq!(
            normalized
                .method_binding
                .value
                .as_ref()
                .map(|method| method.value.as_str()),
            Some("ancova")
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .map(|rule| rule.family),
            Some(ContrastDecisionFamily::Equivalence)
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.outcome_preference),
            None
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.margin_lower.as_deref()),
            Some("-0.12")
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.margin_upper.as_deref()),
            Some("0.12")
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.alpha.as_deref()),
            Some("0.025")
        );
        assert_eq!(
            normalized
                .decision_rule
                .value
                .as_ref()
                .and_then(|rule| rule.sidedness),
            Some(ContrastSidedness::TwoSided)
        );
        assert_eq!(
            normalized.layout.value,
            Some(ContrastShellKind::DecisionContrast)
        );
        assert_eq!(normalized.adjustment.value.len(), 2);
        assert_eq!(normalized.report_spec.value[0].value, "estimate_ci");
        assert_eq!(normalized.report_spec.value[1].value, "p_value");
    }

    #[test]
    fn defaults_superiority_decision_alpha_and_sidedness() {
        let doc = parse_document(
            "contrast CHG by TRT01A\n  use ADLB\n  superiority\nend\n",
        )
        .unwrap();
        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        let normalized = normalize_contrast_block(block, &NormalizeContext::default()).unwrap();
        let rule = normalized
            .decision_rule
            .value
            .as_ref()
            .expect("decision rule");

        assert_eq!(rule.family, ContrastDecisionFamily::Superiority);
        assert_eq!(rule.alpha.as_deref(), Some("0.05"));
        assert_eq!(rule.sidedness, Some(ContrastSidedness::TwoSided));
    }

    #[test]
    fn defaults_non_inferiority_decision_alpha_and_sidedness() {
        let doc = parse_document(
            "contrast CHG by TRT01A\n  use ADLB\n  non_inferiority higher_better 0.2\nend\n",
        )
        .unwrap();
        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        let normalized = normalize_contrast_block(block, &NormalizeContext::default()).unwrap();
        let rule = normalized
            .decision_rule
            .value
            .as_ref()
            .expect("decision rule");

        assert_eq!(rule.family, ContrastDecisionFamily::NonInferiority);
        assert_eq!(rule.alpha.as_deref(), Some("0.05"));
        assert_eq!(rule.sidedness, Some(ContrastSidedness::OneSided));
    }

    #[test]
    fn normalizes_contrast_visit_axis_without_filter_value() {
        let doc = parse_document(
            "contrast CHG by TRT01A\n  use ADLB\n  visit AVISIT\n  compare all_vs_control reference \"Placebo\"\nend\n",
        )
        .unwrap();
        let TableBlock::Contrast(block) = &doc.blocks[0] else {
            panic!("expected contrast block");
        };

        let normalized = normalize_contrast_block(block, &NormalizeContext::default()).unwrap();

        assert!(normalized
            .filters
            .iter()
            .all(|filter| filter.source_kind != FilterSourceKind::Visit));
        assert_eq!(
            normalized
                .contrast_scope
                .visit_axis
                .as_ref()
                .map(|variable| variable.value.as_str()),
            Some("AVISIT")
        );
        assert_eq!(
            normalized.contrast_scope.comparison_family,
            ContrastComparisonFamily::LongitudinalBetweenGroup
        );
    }
}
