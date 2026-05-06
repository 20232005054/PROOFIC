use serde::{Deserialize, Serialize};

use crate::binding::BindingMemberContract;
use crate::compiler::{
    CompiledContrastContract, CompiledContrastMethodFamily, CompiledSummaryContract,
};
use crate::dsl::normalize::ValueOrigin;
use crate::execution::builtin_registry::{
    resolve_builtin_executable_descriptor, ExecutionRegistrationDescriptor,
};
use crate::intent::normalized_contrast_intent::NormalizedContrastIntent;
use crate::intent::normalized_summary_intent::NormalizedSummaryIntent;

type BuiltinPluginDescriptor = ExecutionRegistrationDescriptor;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginFamily {
    Summary,
    GroupComparison,
    Regression,
    MixedEffects,
    Survival,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginPlanReadiness {
    Ready,
    Partial,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginInputRole {
    Method,
    ResponseVariable,
    AnalysisVariable,
    GroupVariable,
    Covariate,
    SubjectVariable,
    TimeVariable,
    VisitVariable,
    PopulationVariable,
    Filter,
    Metric,
    Contrast,
    Policy,
    RepeatedMeasure,
    Stratification,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginInputSourceKind {
    IntentVariable,
    IntentGroupBy,
    IntentFilter,
    PlannedRowMembers,
    PlannedColumnMembers,
    BindingContract,
    PolicyLayer,
    Derived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginBlockKind {
    Summary,
    Model,
    Contrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSelectionMode {
    Single,
    Multiple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginValueSourceKind {
    AnalysisVariables,
    GroupVariable,
    VariableCatalog,
    ReportCatalog,
    StaticOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginParameterValueType {
    Boolean,
    Integer,
    Number,
    String,
    Enum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginOutputSemanticRole {
    SummaryCell,
    ModelCoefficient,
    ContrastEstimate,
    PredictedValue,
    SurvivalEstimate,
    Diagnostic,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginDimensionSourceKind {
    PlannedRowMembers,
    PlannedColumnMembers,
    DerivedTerms,
    DerivedContrasts,
    DerivedScenarios,
    StaticMembers,
    BindingReconciliation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginValueFieldRole {
    Estimate,
    StandardError,
    ConfidenceIntervalLower,
    ConfidenceIntervalUpper,
    PValue,
    Count,
    Percent,
    DegreesOfFreedom,
    TestStatistic,
    EffectSize,
    HazardRatio,
    OddsRatio,
    LsMean,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginReportItemKind {
    Atomic,
    Composite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginProjectionRenderMode {
    SingleValueCell,
    CompositeTextCell,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginExecutionRequest {
    pub plugin_key: String,
    pub dataset_name: String,
    pub summary_contract: CompiledSummaryContract,
    pub binding_contract: Option<BindingMemberContract>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastPluginExecutionRequest {
    pub plugin_key: String,
    pub dataset_name: String,
    pub contrast_contract: CompiledContrastContract,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginExecutionPlan {
    pub plugin_key: String,
    pub family: PluginFamily,
    pub readiness: PluginPlanReadiness,
    pub dataset_name: String,
    pub summary_title: Option<String>,
    pub inputs: Vec<PluginInputBinding>,
    pub outputs: Vec<PluginOutputSchema>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInputBinding {
    pub role: PluginInputRole,
    pub source_kind: PluginInputSourceKind,
    pub key: String,
    pub label: String,
    pub values: Vec<String>,
    pub required: bool,
    pub origin: Option<ValueOrigin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginOutputSchema {
    pub output_id: String,
    pub semantic_role: PluginOutputSemanticRole,
    pub dimensions: Vec<PluginOutputDimension>,
    pub value_fields: Vec<PluginValueField>,
    pub projection_slots: Vec<PluginProjectionSlot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginOutputDimension {
    pub key: String,
    pub label: String,
    pub source_kind: PluginDimensionSourceKind,
    pub dynamic: bool,
    pub members: Vec<PluginDimensionMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDimensionMember {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginValueField {
    pub key: String,
    pub label: String,
    pub role: PluginValueFieldRole,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginCapabilityDescriptor {
    pub method_name: String,
    pub plugin_key: String,
    pub family: PluginFamily,
    pub supported_block_kinds: Vec<PluginBlockKind>,
    pub input_controls: Vec<PluginInputControl>,
    pub parameter_controls: Vec<PluginParameterControl>,
    pub report_items: Vec<PluginReportItemCapability>,
    pub default_report_items: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginInputControl {
    pub role: PluginInputRole,
    pub label: String,
    pub required: bool,
    pub selection_mode: PluginSelectionMode,
    pub value_source: PluginValueSourceKind,
    pub allowed_variable_kinds: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginParameterControl {
    pub key: String,
    pub label: String,
    pub value_type: PluginParameterValueType,
    pub required: bool,
    pub options: Vec<String>,
    pub default_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginReportItemCapability {
    pub key: String,
    pub label: String,
    pub kind: PluginReportItemKind,
    pub value_fields: Vec<String>,
    pub render_mode: PluginProjectionRenderMode,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginProjectionSlot {
    pub key: String,
    pub label: String,
    pub source_report_item: String,
    pub field_keys: Vec<String>,
    pub render_mode: PluginProjectionRenderMode,
}

// plugin executor 现在不再只是“调用某个插件函数”。
// 它先把 summary contract 和 binding contract 归并成通用执行计划，
// 再由具体插件家族去消费这份计划。
pub fn build_plugin_execution_plan(request: &PluginExecutionRequest) -> PluginExecutionPlan {
    let descriptor = builtin_plugin_descriptor(&request.plugin_key);
    match descriptor.family {
        PluginFamily::Summary => build_summary_plan(request, &descriptor),
        PluginFamily::GroupComparison | PluginFamily::Regression => {
            build_regression_like_plan(request, &descriptor)
        }
        PluginFamily::MixedEffects => build_mixed_effects_plan(request, &descriptor),
        PluginFamily::Survival => build_survival_plan(request, &descriptor),
        PluginFamily::Custom => build_custom_plan(request, &descriptor),
    }
}

// contrast 不再把 method family resolve 留到执行阶段临时猜测。
// compiler 会先产出 plugin binding hint，这里只消费同一份 contract。
pub fn build_contrast_plugin_execution_plan(
    request: &ContrastPluginExecutionRequest,
) -> PluginExecutionPlan {
    let descriptor = builtin_plugin_descriptor(&request.plugin_key);
    let expected_family = match request.contrast_contract.plugin_binding_hint.family {
        CompiledContrastMethodFamily::GroupComparison => PluginFamily::GroupComparison,
        CompiledContrastMethodFamily::Regression => PluginFamily::Regression,
        CompiledContrastMethodFamily::MixedEffects => PluginFamily::MixedEffects,
        CompiledContrastMethodFamily::Survival => PluginFamily::Survival,
        CompiledContrastMethodFamily::Custom => PluginFamily::Custom,
    };

    let mut plan = if descriptor.key == "trend_test" {
        build_contrast_trend_plan(request, &descriptor)
    } else {
        match descriptor.family {
            PluginFamily::GroupComparison | PluginFamily::Regression => {
                build_contrast_regression_like_plan(request, &descriptor)
            }
            PluginFamily::MixedEffects => build_contrast_mixed_effects_plan(request, &descriptor),
            PluginFamily::Survival => build_contrast_survival_plan(request, &descriptor),
            PluginFamily::Summary => build_contrast_custom_plan(request, &descriptor),
            PluginFamily::Custom => build_contrast_custom_plan(request, &descriptor),
        }
    };

    if descriptor.family != expected_family {
        plan.diagnostics.push(format!(
            "compiler 解析的 contrast method family 为 {:?}，但 plugin descriptor 当前注册为 {:?}；需检查 method route。",
            expected_family, descriptor.family
        ));
    }

    plan
}

pub fn describe_plugin_capability(method_name: &str) -> PluginCapabilityDescriptor {
    match method_name {
        "trend_test" => trend_capability(),
        "ancova" | "anova" => {
            regression_like_capability(method_name, PluginFamily::GroupComparison)
        }
        "linear" => regression_like_capability("linear", PluginFamily::Regression),
        "logistic" => regression_like_capability("logistic", PluginFamily::Regression),
        "cox" => regression_like_capability("cox", PluginFamily::Regression),
        "mmrm" => mixed_effects_capability(),
        "auto" | "summary" => summary_capability(),
        other => custom_capability(other),
    }
}

pub fn resolve_report_projection(
    method_name: &str,
    report_items: &[String],
) -> Vec<PluginProjectionSlot> {
    let capability = describe_plugin_capability(method_name);
    let selected_items = if report_items.is_empty() {
        capability.default_report_items.clone()
    } else {
        report_items.to_vec()
    };

    selected_items
        .into_iter()
        .map(|item_key| {
            capability
                .report_items
                .iter()
                .find(|item| item.key == item_key)
                .map(|item| PluginProjectionSlot {
                    key: item.key.clone(),
                    label: item.label.clone(),
                    source_report_item: item.key.clone(),
                    field_keys: item.value_fields.clone(),
                    render_mode: item.render_mode,
                })
                .unwrap_or_else(|| PluginProjectionSlot {
                    key: item_key.clone(),
                    label: item_key.clone(),
                    source_report_item: item_key.clone(),
                    field_keys: vec![item_key.clone()],
                    render_mode: PluginProjectionRenderMode::SingleValueCell,
                })
        })
        .collect()
}

fn build_summary_plan(
    request: &PluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let intent = &request.summary_contract.intent;
    let method_name = resolved_method_name(intent, "auto");
    let projection_slots =
        resolve_report_projection(&method_name, &selected_report_item_keys(intent));
    let mut diagnostics = Vec::new();
    if request.binding_contract.is_none() {
        diagnostics.push(
            "当前 summary plan 尚未附带 binding contract，将只按 planned members 组织输出。"
                .to_string(),
        );
    }

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Ready,
        dataset_name: request.dataset_name.clone(),
        summary_title: intent.title.value.clone(),
        inputs: vec![
            method_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec!["auto".to_string()],
                required: false,
                origin: Some(ValueOrigin::Defaulted),
            }),
            PluginInputBinding {
                role: PluginInputRole::GroupVariable,
                source_kind: PluginInputSourceKind::IntentGroupBy,
                key: "group_by".to_string(),
                label: "Group Variable".to_string(),
                values: intent
                    .group_by
                    .as_ref()
                    .map(|group_by| group_by.value.clone())
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(
                    intent
                        .group_by
                        .as_ref()
                        .map(|_| ValueOrigin::Explicit)
                        .unwrap_or(ValueOrigin::Defaulted),
                ),
            },
            PluginInputBinding {
                role: PluginInputRole::AnalysisVariable,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "analysis_variables".to_string(),
                label: "Analysis Variables".to_string(),
                values: intent
                    .variables
                    .iter()
                    .map(|variable| variable.value.clone())
                    .collect::<Vec<_>>(),
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::Metric,
                source_kind: PluginInputSourceKind::Derived,
                key: "categorical_metrics".to_string(),
                label: "Categorical Metrics".to_string(),
                values: intent
                    .stats_policy
                    .categorical
                    .value
                    .iter()
                    .map(|metric| metric.value.clone())
                    .collect::<Vec<_>>(),
                required: true,
                origin: Some(intent.stats_policy.categorical.origin),
            },
            adjustment_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Covariate,
                source_kind: PluginInputSourceKind::Derived,
                key: "adjustment_variables".to_string(),
                label: "Adjustment Variables".to_string(),
                values: Vec::new(),
                required: false,
                origin: Some(ValueOrigin::Defaulted),
            }),
        ],
        outputs: vec![PluginOutputSchema {
            output_id: "summary_cells".to_string(),
            semantic_role: PluginOutputSemanticRole::SummaryCell,
            dimensions: vec![
                planned_row_dimension(&request.summary_contract),
                planned_column_dimension(&request.summary_contract),
            ],
            value_fields: report_value_fields(
                intent,
                summary_default_value_fields(),
                &projection_slots,
            ),
            projection_slots,
        }],
        diagnostics,
    }
}

fn build_regression_like_plan(
    request: &PluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let intent = &request.summary_contract.intent;
    let method_name = resolved_method_name(intent, descriptor.key.as_str());
    let projection_slots =
        resolve_report_projection(&method_name, &selected_report_item_keys(intent));
    let analysis_variables = intent
        .variables
        .iter()
        .map(|variable| variable.value.clone())
        .collect::<Vec<_>>();
    let mut diagnostics = vec![
        "当前 regression-like plan 先复用 summary contract 中的变量绑定；后续应由 model intent / policy resolve 补齐公式、链接函数、协变量类型和 contrast 结构。".to_string(),
    ];
    if request.binding_contract.is_none() {
        diagnostics.push("未附带 binding contract；执行后仍需通过 reconciliation 把 term/statistic 结果对齐回表结构。".to_string());
    }

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Partial,
        dataset_name: request.dataset_name.clone(),
        summary_title: intent.title.value.clone(),
        inputs: vec![
            method_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec![descriptor.key.to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            }),
            PluginInputBinding {
                role: PluginInputRole::ResponseVariable,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "response_variable".to_string(),
                label: "Response Variable".to_string(),
                values: analysis_variables
                    .first()
                    .cloned()
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::GroupVariable,
                source_kind: PluginInputSourceKind::IntentGroupBy,
                key: "group_variable".to_string(),
                label: "Group Variable".to_string(),
                values: intent
                    .group_by
                    .as_ref()
                    .map(|group_by| group_by.value.clone())
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(
                    intent
                        .group_by
                        .as_ref()
                        .map(|_| ValueOrigin::Explicit)
                        .unwrap_or(ValueOrigin::Defaulted),
                ),
            },
            PluginInputBinding {
                role: PluginInputRole::Covariate,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "candidate_covariates".to_string(),
                label: "Candidate Covariates".to_string(),
                values: if intent.adjustment.value.is_empty() {
                    analysis_variables.into_iter().skip(1).collect::<Vec<_>>()
                } else {
                    intent
                        .adjustment
                        .value
                        .iter()
                        .map(|variable| variable.value.clone())
                        .collect::<Vec<_>>()
                },
                required: false,
                origin: Some(intent.adjustment.origin),
            },
            PluginInputBinding {
                role: PluginInputRole::Filter,
                source_kind: PluginInputSourceKind::IntentFilter,
                key: "analysis_filters".to_string(),
                label: "Analysis Filters".to_string(),
                values: intent
                    .filters
                    .iter()
                    .map(|filter| format!("{:?}", filter.value))
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(ValueOrigin::Derived),
            },
        ],
        outputs: vec![PluginOutputSchema {
            output_id: "model_coefficients".to_string(),
            semantic_role: PluginOutputSemanticRole::ModelCoefficient,
            dimensions: vec![
                PluginOutputDimension {
                    key: "term".to_string(),
                    label: "Model Term".to_string(),
                    source_kind: PluginDimensionSourceKind::DerivedTerms,
                    dynamic: true,
                    members: Vec::new(),
                },
                PluginOutputDimension {
                    key: "scenario".to_string(),
                    label: "Scenario".to_string(),
                    source_kind: PluginDimensionSourceKind::DerivedScenarios,
                    dynamic: true,
                    members: Vec::new(),
                },
            ],
            value_fields: report_value_fields(
                intent,
                regression_value_fields(descriptor.family),
                &projection_slots,
            ),
            projection_slots,
        }],
        diagnostics,
    }
}

fn build_mixed_effects_plan(
    request: &PluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let intent = &request.summary_contract.intent;
    let method_name = resolved_method_name(intent, "mmrm");
    let projection_slots =
        resolve_report_projection(&method_name, &selected_report_item_keys(intent));
    let mut diagnostics = vec![
        "mixed effects / MMRM plan 需要后续 policy resolve 和 model intent 补齐 repeated term、协方差结构、visit role 与 estimand 信息。".to_string(),
    ];
    if request.binding_contract.is_none() {
        diagnostics.push("未附带 binding contract；当前只生成 dynamic output schema，不生成最终 term/member 映射。".to_string());
    }

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Partial,
        dataset_name: request.dataset_name.clone(),
        summary_title: intent.title.value.clone(),
        inputs: vec![
            method_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec!["mmrm".to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            }),
            PluginInputBinding {
                role: PluginInputRole::ResponseVariable,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "response_variable".to_string(),
                label: "Response Variable".to_string(),
                values: intent
                    .variables
                    .first()
                    .map(|variable| variable.value.clone())
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::RepeatedMeasure,
                source_kind: PluginInputSourceKind::Derived,
                key: "repeated_measure_axis".to_string(),
                label: "Repeated Measure Axis".to_string(),
                values: vec!["visit/time".to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            },
            PluginInputBinding {
                role: PluginInputRole::SubjectVariable,
                source_kind: PluginInputSourceKind::Derived,
                key: "subject_variable".to_string(),
                label: "Subject Variable".to_string(),
                values: vec!["USUBJID".to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            },
            adjustment_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Covariate,
                source_kind: PluginInputSourceKind::Derived,
                key: "adjustment_variables".to_string(),
                label: "Adjustment Variables".to_string(),
                values: Vec::new(),
                required: false,
                origin: Some(ValueOrigin::Defaulted),
            }),
        ],
        outputs: vec![
            PluginOutputSchema {
                output_id: "lsmeans".to_string(),
                semantic_role: PluginOutputSemanticRole::ContrastEstimate,
                dimensions: vec![
                    PluginOutputDimension {
                        key: "visit".to_string(),
                        label: "Visit".to_string(),
                        source_kind: PluginDimensionSourceKind::PlannedColumnMembers,
                        dynamic: false,
                        members: request
                            .summary_contract
                            .axis_resolution
                            .column_members
                            .iter()
                            .map(|member| PluginDimensionMember {
                                key: member.value.clone().unwrap_or_else(|| member.label.clone()),
                                label: member.label.clone(),
                            })
                            .collect::<Vec<_>>(),
                    },
                    PluginOutputDimension {
                        key: "term".to_string(),
                        label: "Model Term".to_string(),
                        source_kind: PluginDimensionSourceKind::DerivedTerms,
                        dynamic: true,
                        members: Vec::new(),
                    },
                ],
                value_fields: report_value_fields(
                    intent,
                    vec![
                        PluginValueField {
                            key: "lsmean".to_string(),
                            label: "LS Mean".to_string(),
                            role: PluginValueFieldRole::LsMean,
                            required: true,
                        },
                        PluginValueField {
                            key: "ci_lower".to_string(),
                            label: "CI Lower".to_string(),
                            role: PluginValueFieldRole::ConfidenceIntervalLower,
                            required: false,
                        },
                        PluginValueField {
                            key: "ci_upper".to_string(),
                            label: "CI Upper".to_string(),
                            role: PluginValueFieldRole::ConfidenceIntervalUpper,
                            required: false,
                        },
                        PluginValueField {
                            key: "p_value".to_string(),
                            label: "P Value".to_string(),
                            role: PluginValueFieldRole::PValue,
                            required: false,
                        },
                    ],
                    &projection_slots,
                ),
                projection_slots: projection_slots.clone(),
            },
            PluginOutputSchema {
                output_id: "contrasts".to_string(),
                semantic_role: PluginOutputSemanticRole::ContrastEstimate,
                dimensions: vec![
                    PluginOutputDimension {
                        key: "contrast".to_string(),
                        label: "Contrast".to_string(),
                        source_kind: PluginDimensionSourceKind::DerivedContrasts,
                        dynamic: true,
                        members: Vec::new(),
                    },
                    PluginOutputDimension {
                        key: "scenario".to_string(),
                        label: "Scenario".to_string(),
                        source_kind: PluginDimensionSourceKind::DerivedScenarios,
                        dynamic: true,
                        members: Vec::new(),
                    },
                ],
                value_fields: report_value_fields(
                    intent,
                    regression_value_fields(descriptor.family),
                    &projection_slots,
                ),
                projection_slots,
            },
        ],
        diagnostics,
    }
}

fn build_survival_plan(
    request: &PluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let method_name = resolved_method_name(&request.summary_contract.intent, "survival");
    let projection_slots = resolve_report_projection(
        &method_name,
        &selected_report_item_keys(&request.summary_contract.intent),
    );
    let mut diagnostics = vec![
        "survival plan 需要后续 model intent 补齐 time-to-event 变量、event 变量、censor 规则和 strata 信息。".to_string(),
    ];
    if request.binding_contract.is_none() {
        diagnostics.push(
            "未附带 binding contract；当前只输出 survival schema，不生成 event-level 对账成员。"
                .to_string(),
        );
    }

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Partial,
        dataset_name: request.dataset_name.clone(),
        summary_title: request.summary_contract.intent.title.value.clone(),
        inputs: vec![
            method_input_binding(&request.summary_contract.intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec!["survival".to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            }),
            PluginInputBinding {
                role: PluginInputRole::TimeVariable,
                source_kind: PluginInputSourceKind::Derived,
                key: "time_variable".to_string(),
                label: "Time Variable".to_string(),
                values: Vec::new(),
                required: true,
                origin: Some(ValueOrigin::Derived),
            },
            PluginInputBinding {
                role: PluginInputRole::GroupVariable,
                source_kind: PluginInputSourceKind::IntentGroupBy,
                key: "group_variable".to_string(),
                label: "Group Variable".to_string(),
                values: request
                    .summary_contract
                    .intent
                    .group_by
                    .as_ref()
                    .map(|group_by| group_by.value.clone())
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(
                    request
                        .summary_contract
                        .intent
                        .group_by
                        .as_ref()
                        .map(|_| ValueOrigin::Explicit)
                        .unwrap_or(ValueOrigin::Defaulted),
                ),
            },
        ],
        outputs: vec![
            PluginOutputSchema {
                output_id: "survival_estimates".to_string(),
                semantic_role: PluginOutputSemanticRole::SurvivalEstimate,
                dimensions: vec![
                    PluginOutputDimension {
                        key: "timepoint".to_string(),
                        label: "Timepoint".to_string(),
                        source_kind: PluginDimensionSourceKind::DerivedTerms,
                        dynamic: true,
                        members: Vec::new(),
                    },
                    planned_column_dimension(&request.summary_contract),
                ],
                value_fields: report_value_fields(
                    &request.summary_contract.intent,
                    vec![
                        PluginValueField {
                            key: "estimate".to_string(),
                            label: "Estimate".to_string(),
                            role: PluginValueFieldRole::Estimate,
                            required: true,
                        },
                        PluginValueField {
                            key: "ci_lower".to_string(),
                            label: "CI Lower".to_string(),
                            role: PluginValueFieldRole::ConfidenceIntervalLower,
                            required: false,
                        },
                        PluginValueField {
                            key: "ci_upper".to_string(),
                            label: "CI Upper".to_string(),
                            role: PluginValueFieldRole::ConfidenceIntervalUpper,
                            required: false,
                        },
                    ],
                    &projection_slots,
                ),
                projection_slots: projection_slots.clone(),
            },
            PluginOutputSchema {
                output_id: "hazard_ratios".to_string(),
                semantic_role: PluginOutputSemanticRole::ModelCoefficient,
                dimensions: vec![PluginOutputDimension {
                    key: "contrast".to_string(),
                    label: "Contrast".to_string(),
                    source_kind: PluginDimensionSourceKind::DerivedContrasts,
                    dynamic: true,
                    members: Vec::new(),
                }],
                value_fields: vec![
                    PluginValueField {
                        key: "hazard_ratio".to_string(),
                        label: "Hazard Ratio".to_string(),
                        role: PluginValueFieldRole::HazardRatio,
                        required: true,
                    },
                    PluginValueField {
                        key: "ci_lower".to_string(),
                        label: "CI Lower".to_string(),
                        role: PluginValueFieldRole::ConfidenceIntervalLower,
                        required: false,
                    },
                    PluginValueField {
                        key: "ci_upper".to_string(),
                        label: "CI Upper".to_string(),
                        role: PluginValueFieldRole::ConfidenceIntervalUpper,
                        required: false,
                    },
                    PluginValueField {
                        key: "p_value".to_string(),
                        label: "P Value".to_string(),
                        role: PluginValueFieldRole::PValue,
                        required: false,
                    },
                ],
                projection_slots,
            },
        ],
        diagnostics,
    }
}

fn method_input_binding(intent: &NormalizedSummaryIntent) -> Option<PluginInputBinding> {
    intent
        .method_binding
        .value
        .as_ref()
        .map(|method| PluginInputBinding {
            role: PluginInputRole::Method,
            source_kind: PluginInputSourceKind::Derived,
            key: "method".to_string(),
            label: "Method".to_string(),
            values: vec![method.value.clone()],
            required: true,
            origin: Some(intent.method_binding.origin),
        })
}

fn adjustment_input_binding(intent: &NormalizedSummaryIntent) -> Option<PluginInputBinding> {
    if intent.adjustment.value.is_empty() {
        None
    } else {
        Some(PluginInputBinding {
            role: PluginInputRole::Covariate,
            source_kind: PluginInputSourceKind::IntentVariable,
            key: "adjustment_variables".to_string(),
            label: "Adjustment Variables".to_string(),
            values: intent
                .adjustment
                .value
                .iter()
                .map(|variable| variable.value.clone())
                .collect::<Vec<_>>(),
            required: false,
            origin: Some(intent.adjustment.origin),
        })
    }
}

fn summary_default_value_fields() -> Vec<PluginValueField> {
    vec![
        PluginValueField {
            key: "count".to_string(),
            label: "Count".to_string(),
            role: PluginValueFieldRole::Count,
            required: false,
        },
        PluginValueField {
            key: "percent".to_string(),
            label: "Percent".to_string(),
            role: PluginValueFieldRole::Percent,
            required: false,
        },
    ]
}

fn resolved_method_name(intent: &NormalizedSummaryIntent, fallback: &str) -> String {
    intent
        .method_binding
        .value
        .as_ref()
        .map(|method| method.value.clone())
        .unwrap_or_else(|| fallback.to_string())
}

fn selected_report_item_keys(intent: &NormalizedSummaryIntent) -> Vec<String> {
    intent
        .report_spec
        .value
        .iter()
        .map(|item| item.value.clone())
        .collect::<Vec<_>>()
}

fn report_value_fields(
    intent: &NormalizedSummaryIntent,
    defaults: Vec<PluginValueField>,
    projection_slots: &[PluginProjectionSlot],
) -> Vec<PluginValueField> {
    if intent.report_spec.value.is_empty() {
        return defaults;
    }

    // `report` 现在不仅声明需要哪些统计字段，也默认声明这些字段如何分组到 projection slot。
    // 例如 `lsmean_ci` 对应一个 slot，而 `lsmean, ci` 对应两个 slot。
    // render/export 仍可决定 slot 内部具体格式，但不再需要猜测用户到底想要几列。
    let default_catalog = defaults
        .into_iter()
        .map(|field| (field.key.clone(), field))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut fields = Vec::new();
    for slot in projection_slots {
        for field_key in &slot.field_keys {
            fields.push(
                default_catalog
                    .get(field_key)
                    .cloned()
                    .unwrap_or_else(|| plugin_value_field_from_key(field_key)),
            );
        }
    }

    dedupe_value_fields(fields)
}

fn contrast_method_input_binding(intent: &NormalizedContrastIntent) -> Option<PluginInputBinding> {
    intent
        .method_binding
        .value
        .as_ref()
        .map(|method| PluginInputBinding {
            role: PluginInputRole::Method,
            source_kind: PluginInputSourceKind::Derived,
            key: "method".to_string(),
            label: "Method".to_string(),
            values: vec![method.value.clone()],
            required: true,
            origin: Some(intent.method_binding.origin),
        })
}

fn contrast_adjustment_input_binding(
    intent: &NormalizedContrastIntent,
) -> Option<PluginInputBinding> {
    if intent.adjustment.value.is_empty() {
        None
    } else {
        Some(PluginInputBinding {
            role: PluginInputRole::Covariate,
            source_kind: PluginInputSourceKind::IntentVariable,
            key: "adjustment_variables".to_string(),
            label: "Adjustment Variables".to_string(),
            values: intent
                .adjustment
                .value
                .iter()
                .map(|variable| variable.value.clone())
                .collect::<Vec<_>>(),
            required: false,
            origin: Some(intent.adjustment.origin),
        })
    }
}

fn contrast_report_value_fields(
    intent: &NormalizedContrastIntent,
    defaults: Vec<PluginValueField>,
    projection_slots: &[PluginProjectionSlot],
) -> Vec<PluginValueField> {
    if intent.report_spec.value.is_empty() {
        return defaults;
    }

    let default_catalog = defaults
        .into_iter()
        .map(|field| (field.key.clone(), field))
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut fields = Vec::new();
    for slot in projection_slots {
        for field_key in &slot.field_keys {
            fields.push(
                default_catalog
                    .get(field_key)
                    .cloned()
                    .unwrap_or_else(|| plugin_value_field_from_key(field_key)),
            );
        }
    }

    dedupe_value_fields(fields)
}

fn plugin_value_field(key: &str, label: &str, role: PluginValueFieldRole) -> PluginValueField {
    PluginValueField {
        key: key.to_string(),
        label: label.to_string(),
        role,
        required: false,
    }
}

fn plugin_value_field_from_key(key: &str) -> PluginValueField {
    match key {
        "count" => plugin_value_field("count", "Count", PluginValueFieldRole::Count),
        "percent" => plugin_value_field("percent", "Percent", PluginValueFieldRole::Percent),
        "estimate" => plugin_value_field("estimate", "Estimate", PluginValueFieldRole::Estimate),
        "standard_error" => plugin_value_field(
            "standard_error",
            "Standard Error",
            PluginValueFieldRole::StandardError,
        ),
        "ci" => plugin_value_field("ci", "CI", PluginValueFieldRole::Custom),
        "ci_lower" => plugin_value_field(
            "ci_lower",
            "CI Lower",
            PluginValueFieldRole::ConfidenceIntervalLower,
        ),
        "ci_upper" => plugin_value_field(
            "ci_upper",
            "CI Upper",
            PluginValueFieldRole::ConfidenceIntervalUpper,
        ),
        "p_value" => plugin_value_field("p_value", "P Value", PluginValueFieldRole::PValue),
        "lsmean" => plugin_value_field("lsmean", "LS Mean", PluginValueFieldRole::LsMean),
        "hazard_ratio" => plugin_value_field(
            "hazard_ratio",
            "Hazard Ratio",
            PluginValueFieldRole::HazardRatio,
        ),
        other => plugin_value_field(other, other, PluginValueFieldRole::Custom),
    }
}

fn dedupe_value_fields(fields: Vec<PluginValueField>) -> Vec<PluginValueField> {
    let mut seen = std::collections::BTreeSet::new();
    fields
        .into_iter()
        .filter(|field| seen.insert(field.key.clone()))
        .collect()
}

fn summary_capability() -> PluginCapabilityDescriptor {
    PluginCapabilityDescriptor {
        method_name: "auto".to_string(),
        plugin_key: "summary_simple_comparison".to_string(),
        family: PluginFamily::Summary,
        supported_block_kinds: vec![PluginBlockKind::Summary],
        input_controls: vec![
            PluginInputControl {
                role: PluginInputRole::AnalysisVariable,
                label: "Analysis Variables".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Multiple,
                value_source: PluginValueSourceKind::AnalysisVariables,
                allowed_variable_kinds: vec![
                    "continuous".to_string(),
                    "categorical".to_string(),
                    "binary".to_string(),
                ],
            },
            PluginInputControl {
                role: PluginInputRole::GroupVariable,
                label: "Group Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::GroupVariable,
                allowed_variable_kinds: vec!["categorical".to_string()],
            },
        ],
        parameter_controls: Vec::new(),
        report_items: vec![
            report_item(
                "count",
                "Count",
                PluginReportItemKind::Atomic,
                vec!["count"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示计数",
            ),
            report_item(
                "ci",
                "CI",
                PluginReportItemKind::Composite,
                vec!["ci_lower", "ci_upper"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将置信区间上下界拼接到一个单元格",
            ),
            report_item(
                "percent",
                "Percent",
                PluginReportItemKind::Atomic,
                vec!["percent"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示百分比",
            ),
            report_item(
                "count_pct",
                "Count (%)",
                PluginReportItemKind::Composite,
                vec!["count", "percent"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将计数和百分比合并到一个单元格",
            ),
            report_item(
                "mean",
                "Mean",
                PluginReportItemKind::Atomic,
                vec!["estimate"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示均值",
            ),
            report_item(
                "se",
                "SE",
                PluginReportItemKind::Atomic,
                vec!["standard_error"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示标准误",
            ),
            report_item(
                "mean_se",
                "Mean (SE)",
                PluginReportItemKind::Composite,
                vec!["estimate", "standard_error"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将均值和标准误合并到一个单元格",
            ),
            report_item(
                "estimate",
                "Estimate",
                PluginReportItemKind::Atomic,
                vec!["estimate"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示估计值",
            ),
            report_item(
                "p_value",
                "P Value",
                PluginReportItemKind::Atomic,
                vec!["p_value"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示 P 值",
            ),
        ],
        default_report_items: vec!["count_pct".to_string()],
    }
}

fn trend_capability() -> PluginCapabilityDescriptor {
    PluginCapabilityDescriptor {
        method_name: "trend_test".to_string(),
        plugin_key: "trend_test".to_string(),
        family: PluginFamily::GroupComparison,
        supported_block_kinds: vec![PluginBlockKind::Contrast],
        input_controls: vec![
            PluginInputControl {
                role: PluginInputRole::ResponseVariable,
                label: "Response Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::AnalysisVariables,
                allowed_variable_kinds: vec!["continuous".to_string(), "binary".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::GroupVariable,
                label: "Ordered Group Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::GroupVariable,
                allowed_variable_kinds: vec!["categorical".to_string()],
            },
        ],
        parameter_controls: Vec::new(),
        report_items: vec![
            report_item(
                "estimate",
                "Trend Estimate",
                PluginReportItemKind::Atomic,
                vec!["estimate"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示趋势估计值",
            ),
            report_item(
                "trend_statistic",
                "Trend Statistic",
                PluginReportItemKind::Atomic,
                vec!["test_statistic"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示趋势统计量",
            ),
            report_item(
                "p_value",
                "P Value",
                PluginReportItemKind::Atomic,
                vec!["p_value"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示趋势检验 P 值",
            ),
            report_item(
                "method",
                "Method",
                PluginReportItemKind::Atomic,
                vec!["method"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示趋势检验方法",
            ),
        ],
        default_report_items: vec![
            "estimate".to_string(),
            "trend_statistic".to_string(),
            "p_value".to_string(),
            "method".to_string(),
        ],
    }
}

fn regression_like_capability(
    method_name: &str,
    family: PluginFamily,
) -> PluginCapabilityDescriptor {
    PluginCapabilityDescriptor {
        method_name: method_name.to_string(),
        plugin_key: match method_name {
            "ancova" => "ancova",
            "anova" => "anova",
            "linear" => "linear_regression",
            "logistic" => "logistic_regression",
            "cox" => "cox_regression",
            _ => method_name,
        }
        .to_string(),
        family,
        supported_block_kinds: vec![
            PluginBlockKind::Summary,
            PluginBlockKind::Contrast,
            PluginBlockKind::Model,
        ],
        input_controls: vec![
            PluginInputControl {
                role: PluginInputRole::ResponseVariable,
                label: "Response Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::AnalysisVariables,
                allowed_variable_kinds: vec!["continuous".to_string(), "binary".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::GroupVariable,
                label: "Group Variable".to_string(),
                required: false,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::GroupVariable,
                allowed_variable_kinds: vec!["categorical".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::Covariate,
                label: "Covariates".to_string(),
                required: false,
                selection_mode: PluginSelectionMode::Multiple,
                value_source: PluginValueSourceKind::VariableCatalog,
                allowed_variable_kinds: vec!["continuous".to_string(), "categorical".to_string()],
            },
        ],
        parameter_controls: vec![PluginParameterControl {
            key: "confidence_level".to_string(),
            label: "Confidence Level".to_string(),
            value_type: PluginParameterValueType::Number,
            required: false,
            options: Vec::new(),
            default_value: Some("0.95".to_string()),
        }],
        report_items: vec![
            report_item(
                "estimate",
                "Estimate",
                PluginReportItemKind::Atomic,
                vec!["estimate"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示估计值",
            ),
            report_item(
                "ci",
                "CI",
                PluginReportItemKind::Composite,
                vec!["ci_lower", "ci_upper"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将置信区间上下界拼接到一个单元格",
            ),
            report_item(
                "estimate_ci",
                "Estimate (CI)",
                PluginReportItemKind::Composite,
                vec!["estimate", "ci_lower", "ci_upper"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将估计值和置信区间放到一个单元格",
            ),
            report_item(
                "p_value",
                "P Value",
                PluginReportItemKind::Atomic,
                vec!["p_value"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示 P 值",
            ),
            report_item(
                "standard_error",
                "Standard Error",
                PluginReportItemKind::Atomic,
                vec!["standard_error"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示标准误",
            ),
        ],
        default_report_items: vec!["estimate_ci".to_string(), "p_value".to_string()],
    }
}

fn mixed_effects_capability() -> PluginCapabilityDescriptor {
    PluginCapabilityDescriptor {
        method_name: "mmrm".to_string(),
        plugin_key: "mixed_effects".to_string(),
        family: PluginFamily::MixedEffects,
        supported_block_kinds: vec![
            PluginBlockKind::Summary,
            PluginBlockKind::Contrast,
            PluginBlockKind::Model,
        ],
        input_controls: vec![
            PluginInputControl {
                role: PluginInputRole::ResponseVariable,
                label: "Response Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::AnalysisVariables,
                allowed_variable_kinds: vec!["continuous".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::SubjectVariable,
                label: "Subject Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::VariableCatalog,
                allowed_variable_kinds: vec!["identifier".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::TimeVariable,
                label: "Time Variable".to_string(),
                required: true,
                selection_mode: PluginSelectionMode::Single,
                value_source: PluginValueSourceKind::VariableCatalog,
                allowed_variable_kinds: vec!["categorical".to_string(), "ordinal".to_string()],
            },
            PluginInputControl {
                role: PluginInputRole::Covariate,
                label: "Covariates".to_string(),
                required: false,
                selection_mode: PluginSelectionMode::Multiple,
                value_source: PluginValueSourceKind::VariableCatalog,
                allowed_variable_kinds: vec!["continuous".to_string(), "categorical".to_string()],
            },
        ],
        parameter_controls: vec![
            PluginParameterControl {
                key: "covariance".to_string(),
                label: "Covariance Structure".to_string(),
                value_type: PluginParameterValueType::Enum,
                required: false,
                options: vec!["un".to_string(), "cs".to_string(), "ar1".to_string()],
                default_value: Some("un".to_string()),
            },
            PluginParameterControl {
                key: "ddfm".to_string(),
                label: "DDFM".to_string(),
                value_type: PluginParameterValueType::Enum,
                required: false,
                options: vec!["kr".to_string(), "satterthwaite".to_string()],
                default_value: Some("kr".to_string()),
            },
        ],
        report_items: vec![
            report_item(
                "lsmean",
                "LS Mean",
                PluginReportItemKind::Atomic,
                vec!["lsmean"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示 LS Mean",
            ),
            report_item(
                "ci",
                "CI",
                PluginReportItemKind::Composite,
                vec!["ci_lower", "ci_upper"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将置信区间上下界拼接到一个单元格",
            ),
            report_item(
                "lsmean_ci",
                "LS Mean (CI)",
                PluginReportItemKind::Composite,
                vec!["lsmean", "ci_lower", "ci_upper"],
                PluginProjectionRenderMode::CompositeTextCell,
                "将 LS Mean 与 CI 放到一个单元格",
            ),
            report_item(
                "p_value",
                "P Value",
                PluginReportItemKind::Atomic,
                vec!["p_value"],
                PluginProjectionRenderMode::SingleValueCell,
                "单列展示 P 值",
            ),
        ],
        default_report_items: vec!["lsmean_ci".to_string(), "p_value".to_string()],
    }
}

fn custom_capability(method_name: &str) -> PluginCapabilityDescriptor {
    PluginCapabilityDescriptor {
        method_name: method_name.to_string(),
        plugin_key: method_name.to_string(),
        family: PluginFamily::Custom,
        supported_block_kinds: vec![
            PluginBlockKind::Summary,
            PluginBlockKind::Contrast,
            PluginBlockKind::Model,
        ],
        input_controls: Vec::new(),
        parameter_controls: Vec::new(),
        report_items: Vec::new(),
        default_report_items: Vec::new(),
    }
}

fn report_item(
    key: &str,
    label: &str,
    kind: PluginReportItemKind,
    value_fields: Vec<&str>,
    render_mode: PluginProjectionRenderMode,
    description: &str,
) -> PluginReportItemCapability {
    PluginReportItemCapability {
        key: key.to_string(),
        label: label.to_string(),
        kind,
        value_fields: value_fields
            .into_iter()
            .map(|item| item.to_string())
            .collect(),
        render_mode,
        description: description.to_string(),
    }
}

fn build_custom_plan(
    request: &PluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Blocked,
        dataset_name: request.dataset_name.clone(),
        summary_title: request.summary_contract.intent.title.value.clone(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        diagnostics: vec![
            "当前 plugin key 未注册 builtin descriptor，需先补 manifest/capability registry。"
                .to_string(),
        ],
    }
}

fn build_contrast_regression_like_plan(
    request: &ContrastPluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let contract = &request.contrast_contract;
    let intent = &contract.intent;
    let method_name = contract.plugin_binding_hint.method_name.clone();
    let projection_slots = contract
        .projection_slots
        .iter()
        .map(|slot| PluginProjectionSlot {
            key: slot.key.clone(),
            label: slot.label.clone(),
            source_report_item: slot.source_report_item.clone(),
            field_keys: slot.field_keys.clone(),
            render_mode: match slot.render_mode {
                crate::compiler::CompiledContrastRenderMode::SingleValueCell => {
                    PluginProjectionRenderMode::SingleValueCell
                }
                crate::compiler::CompiledContrastRenderMode::CompositeTextCell => {
                    PluginProjectionRenderMode::CompositeTextCell
                }
            },
        })
        .collect::<Vec<_>>();
    let mut diagnostics = Vec::new();
    if contract.group_members.is_empty() {
        diagnostics.push(
            "contrast plugin plan 当前还没有显式 reference/comparator；后续应在 contrast grammar 中补齐对比成员定义。"
                .to_string(),
        );
    }
    diagnostics.push(
        "当前 contrast plugin plan 先以 compiler contract 中的 group members 和 projection slots 固化结构；后续再补 effect/reference/decision rule。"
            .to_string(),
    );

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Partial,
        dataset_name: request.dataset_name.clone(),
        summary_title: intent.title.value.clone(),
        inputs: vec![
            contrast_method_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec![method_name],
                required: true,
                origin: Some(ValueOrigin::Derived),
            }),
            PluginInputBinding {
                role: PluginInputRole::ResponseVariable,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "response_variable".to_string(),
                label: "Response Variable".to_string(),
                values: vec![intent.response_variable.value.clone()],
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::GroupVariable,
                source_kind: PluginInputSourceKind::IntentGroupBy,
                key: "group_variable".to_string(),
                label: "Group Variable".to_string(),
                values: vec![intent.group_by.value.clone()],
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            contrast_adjustment_input_binding(intent).unwrap_or(PluginInputBinding {
                role: PluginInputRole::Covariate,
                source_kind: PluginInputSourceKind::Derived,
                key: "adjustment_variables".to_string(),
                label: "Adjustment Variables".to_string(),
                values: Vec::new(),
                required: false,
                origin: Some(ValueOrigin::Defaulted),
            }),
            PluginInputBinding {
                role: PluginInputRole::Filter,
                source_kind: PluginInputSourceKind::IntentFilter,
                key: "analysis_filters".to_string(),
                label: "Analysis Filters".to_string(),
                values: intent
                    .filters
                    .iter()
                    .map(|filter| format!("{:?}", filter.value))
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(ValueOrigin::Derived),
            },
        ],
        outputs: vec![PluginOutputSchema {
            output_id: "contrast_estimates".to_string(),
            semantic_role: PluginOutputSemanticRole::ContrastEstimate,
            dimensions: vec![
                contrast_group_dimension(contract),
                PluginOutputDimension {
                    key: "contrast".to_string(),
                    label: "Contrast".to_string(),
                    source_kind: PluginDimensionSourceKind::DerivedContrasts,
                    dynamic: true,
                    members: Vec::new(),
                },
            ],
            value_fields: contrast_report_value_fields(
                intent,
                regression_value_fields(descriptor.family),
                &projection_slots,
            ),
            projection_slots,
        }],
        diagnostics,
    }
}

fn build_contrast_trend_plan(
    request: &ContrastPluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    // trend strategy 先以独立 plugin plan 进入 contrast 主线，
    // 避免 compare strategy 已对象化但执行器仍把 trend 当成 custom/unknown。
    let contract = &request.contrast_contract;
    let intent = &contract.intent;
    let projection_slots = contract
        .projection_slots
        .iter()
        .map(|slot| PluginProjectionSlot {
            key: slot.key.clone(),
            label: slot.label.clone(),
            source_report_item: slot.source_report_item.clone(),
            field_keys: slot.field_keys.clone(),
            render_mode: match slot.render_mode {
                crate::compiler::CompiledContrastRenderMode::SingleValueCell => {
                    PluginProjectionRenderMode::SingleValueCell
                }
                crate::compiler::CompiledContrastRenderMode::CompositeTextCell => {
                    PluginProjectionRenderMode::CompositeTextCell
                }
            },
        })
        .collect::<Vec<_>>();

    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Ready,
        dataset_name: request.dataset_name.clone(),
        summary_title: intent.title.value.clone(),
        inputs: vec![
            PluginInputBinding {
                role: PluginInputRole::Method,
                source_kind: PluginInputSourceKind::Derived,
                key: "method".to_string(),
                label: "Method".to_string(),
                values: vec!["trend_test".to_string()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            },
            PluginInputBinding {
                role: PluginInputRole::ResponseVariable,
                source_kind: PluginInputSourceKind::IntentVariable,
                key: "response_variable".to_string(),
                label: "Response Variable".to_string(),
                values: vec![intent.response_variable.value.clone()],
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::GroupVariable,
                source_kind: PluginInputSourceKind::IntentGroupBy,
                key: "ordered_group_variable".to_string(),
                label: "Ordered Group Variable".to_string(),
                values: vec![intent.group_by.value.clone()],
                required: true,
                origin: Some(ValueOrigin::Explicit),
            },
            PluginInputBinding {
                role: PluginInputRole::Policy,
                source_kind: PluginInputSourceKind::Derived,
                key: "score_variable".to_string(),
                label: "Score Variable".to_string(),
                values: intent
                    .contrast_scope
                    .score_variable
                    .as_ref()
                    .map(|variable| variable.value.clone())
                    .into_iter()
                    .collect::<Vec<_>>(),
                required: false,
                origin: Some(ValueOrigin::Derived),
            },
            PluginInputBinding {
                role: PluginInputRole::Contrast,
                source_kind: PluginInputSourceKind::Derived,
                key: "compare_strategy".to_string(),
                label: "Compare Strategy".to_string(),
                values: vec![contract.compare_strategy.strategy_key.clone()],
                required: true,
                origin: Some(ValueOrigin::Derived),
            },
        ],
        outputs: vec![PluginOutputSchema {
            output_id: "trend_estimates".to_string(),
            semantic_role: PluginOutputSemanticRole::ContrastEstimate,
            dimensions: vec![PluginOutputDimension {
                key: "trend".to_string(),
                label: "Trend".to_string(),
                source_kind: PluginDimensionSourceKind::DerivedContrasts,
                dynamic: false,
                members: vec![PluginDimensionMember {
                    key: "overall_trend".to_string(),
                    label: "Overall Trend".to_string(),
                }],
            }],
            value_fields: contrast_report_value_fields(
                intent,
                vec![
                    PluginValueField {
                        key: "estimate".to_string(),
                        label: "Trend Estimate".to_string(),
                        role: PluginValueFieldRole::Estimate,
                        required: false,
                    },
                    PluginValueField {
                        key: "test_statistic".to_string(),
                        label: "Trend Statistic".to_string(),
                        role: PluginValueFieldRole::TestStatistic,
                        required: true,
                    },
                    PluginValueField {
                        key: "p_value".to_string(),
                        label: "P Value".to_string(),
                        role: PluginValueFieldRole::PValue,
                        required: true,
                    },
                    PluginValueField {
                        key: "method".to_string(),
                        label: "Method".to_string(),
                        role: PluginValueFieldRole::Custom,
                        required: true,
                    },
                ],
                &projection_slots,
            ),
            projection_slots,
        }],
        diagnostics: vec![
            "trend strategy 当前按 group domain 顺序执行趋势检验；后续可继续补 dose score / ordered contrast 系数的显式 authoring。"
                .to_string(),
        ],
    }
}

fn build_contrast_mixed_effects_plan(
    request: &ContrastPluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let mut plan = build_contrast_regression_like_plan(
        request,
        &BuiltinPluginDescriptor {
            key: descriptor.key.clone(),
            family: PluginFamily::MixedEffects,
            route_kind: descriptor.route_kind.clone(),
            registration_source: descriptor.registration_source,
            capability_version: descriptor.capability_version.clone(),
            compatibility_range: descriptor.compatibility_range.clone(),
            input_schema_keys: descriptor.input_schema_keys.clone(),
            output_schema_keys: descriptor.output_schema_keys.clone(),
            diagnostics: descriptor.diagnostics.clone(),
        },
    );
    plan.readiness = PluginPlanReadiness::Partial;
    plan.diagnostics.push(
        "mixed effects contrast 仍需 model 阶段补齐 subject/time/covariance/ddfm 等输入角色。"
            .to_string(),
    );
    plan
}

fn build_contrast_survival_plan(
    request: &ContrastPluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    let mut plan = build_contrast_regression_like_plan(
        request,
        &BuiltinPluginDescriptor {
            key: descriptor.key.clone(),
            family: PluginFamily::Survival,
            route_kind: descriptor.route_kind.clone(),
            registration_source: descriptor.registration_source,
            capability_version: descriptor.capability_version.clone(),
            compatibility_range: descriptor.compatibility_range.clone(),
            input_schema_keys: descriptor.input_schema_keys.clone(),
            output_schema_keys: descriptor.output_schema_keys.clone(),
            diagnostics: descriptor.diagnostics.clone(),
        },
    );
    plan.diagnostics.push(
        "survival contrast 仍需 model 阶段补齐 time-to-event、event 和 censor 规则。".to_string(),
    );
    plan
}

fn build_contrast_custom_plan(
    request: &ContrastPluginExecutionRequest,
    descriptor: &BuiltinPluginDescriptor,
) -> PluginExecutionPlan {
    PluginExecutionPlan {
        plugin_key: descriptor.key.to_string(),
        family: descriptor.family,
        readiness: PluginPlanReadiness::Blocked,
        dataset_name: request.dataset_name.clone(),
        summary_title: request.contrast_contract.intent.title.value.clone(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        diagnostics: vec![
            "当前 contrast method 尚未映射到 builtin plugin descriptor，需先补 capability registry 或 method-family route。"
                .to_string(),
        ],
    }
}

fn contrast_group_dimension(contract: &CompiledContrastContract) -> PluginOutputDimension {
    PluginOutputDimension {
        key: "group_member".to_string(),
        label: "Group Member".to_string(),
        source_kind: PluginDimensionSourceKind::PlannedColumnMembers,
        dynamic: false,
        members: contract
            .group_members
            .iter()
            .map(|member| PluginDimensionMember {
                key: member.value.clone(),
                label: member.label.clone(),
            })
            .collect::<Vec<_>>(),
    }
}

fn builtin_plugin_descriptor(plugin_key: &str) -> BuiltinPluginDescriptor {
    resolve_builtin_executable_descriptor(plugin_key)
}

fn planned_row_dimension(contract: &CompiledSummaryContract) -> PluginOutputDimension {
    PluginOutputDimension {
        key: "row_member".to_string(),
        label: "Row Member".to_string(),
        source_kind: PluginDimensionSourceKind::PlannedRowMembers,
        dynamic: false,
        members: contract
            .axis_resolution
            .row_members
            .iter()
            .map(|member| PluginDimensionMember {
                key: format!(
                    "{}:{}",
                    member.variable.clone().unwrap_or_else(|| "row".to_string()),
                    member.value.clone().unwrap_or_else(|| member.label.clone())
                ),
                label: member.label.clone(),
            })
            .collect::<Vec<_>>(),
    }
}

fn planned_column_dimension(contract: &CompiledSummaryContract) -> PluginOutputDimension {
    PluginOutputDimension {
        key: "column_member".to_string(),
        label: "Column Member".to_string(),
        source_kind: PluginDimensionSourceKind::PlannedColumnMembers,
        dynamic: false,
        members: contract
            .axis_resolution
            .column_members
            .iter()
            .map(|member| PluginDimensionMember {
                key: format!(
                    "{}:{}",
                    member
                        .variable
                        .clone()
                        .unwrap_or_else(|| "column".to_string()),
                    member.value.clone().unwrap_or_else(|| member.label.clone())
                ),
                label: member.label.clone(),
            })
            .collect::<Vec<_>>(),
    }
}

fn regression_value_fields(family: PluginFamily) -> Vec<PluginValueField> {
    let mut fields = vec![
        PluginValueField {
            key: "estimate".to_string(),
            label: "Estimate".to_string(),
            role: PluginValueFieldRole::Estimate,
            required: true,
        },
        PluginValueField {
            key: "standard_error".to_string(),
            label: "Standard Error".to_string(),
            role: PluginValueFieldRole::StandardError,
            required: false,
        },
        PluginValueField {
            key: "ci_lower".to_string(),
            label: "CI Lower".to_string(),
            role: PluginValueFieldRole::ConfidenceIntervalLower,
            required: false,
        },
        PluginValueField {
            key: "ci_upper".to_string(),
            label: "CI Upper".to_string(),
            role: PluginValueFieldRole::ConfidenceIntervalUpper,
            required: false,
        },
        PluginValueField {
            key: "p_value".to_string(),
            label: "P Value".to_string(),
            role: PluginValueFieldRole::PValue,
            required: false,
        },
    ];

    if family == PluginFamily::Regression {
        fields.push(PluginValueField {
            key: "effect_size".to_string(),
            label: "Effect Size".to_string(),
            role: PluginValueFieldRole::EffectSize,
            required: false,
        });
    }

    fields
}

#[cfg(test)]
mod tests {
    use super::{
        build_contrast_plugin_execution_plan, build_plugin_execution_plan,
        describe_plugin_capability, resolve_report_projection, ContrastPluginExecutionRequest,
        PluginExecutionRequest, PluginFamily, PluginPlanReadiness, PluginProjectionRenderMode,
        PluginReportItemKind, PluginValueFieldRole,
    };
    use crate::compiler::dsl_compiler::{compile_dsl, CompileDslRequest};
    use crate::semantics::dataset_semantics::DatasetSemanticProfile;
    use crate::semantics::value_domain::{
        CategoryLevelProfile, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
    };
    use crate::semantics::variable_catalog::VariableCatalogEntry;
    use crate::{execute_and_bind, ExecuteBindingsRequest};
    use std::collections::BTreeMap;

    #[test]
    fn summary_plugin_plan_consumes_summary_and_binding_contracts() {
        let compile_request = demo_compile_request();
        let summary_contract = compile_dsl(&compile_request)
            .summary_contracts
            .into_iter()
            .next()
            .expect("summary contract");
        let binding_contract = execute_and_bind(&ExecuteBindingsRequest {
            compile_request: compile_request.clone(),
            dataset_semantic_profile: demo_semantic_profile(),
            csv_text: "USUBJID,TRT01A,SEX,SAFFL\n01,A,Female,Y\n02,A,Male,Y\n".to_string(),
        })
        .member_contract;

        let plan = build_plugin_execution_plan(&PluginExecutionRequest {
            plugin_key: "summary_simple_comparison".to_string(),
            dataset_name: "ADSL".to_string(),
            summary_contract,
            binding_contract: Some(binding_contract),
        });

        assert_eq!(plan.family, PluginFamily::Summary);
        assert_eq!(plan.readiness, PluginPlanReadiness::Ready);
        assert!(plan.outputs[0]
            .dimensions
            .iter()
            .any(|dimension| dimension.key == "row_member" && !dimension.members.is_empty()));
    }

    #[test]
    fn regression_plugin_plan_exposes_dynamic_term_schema() {
        let compile_request = demo_compile_request();
        let summary_contract = compile_dsl(&compile_request)
            .summary_contracts
            .into_iter()
            .next()
            .expect("summary contract");

        let plan = build_plugin_execution_plan(&PluginExecutionRequest {
            plugin_key: "linear_regression".to_string(),
            dataset_name: "ADSL".to_string(),
            summary_contract,
            binding_contract: None,
        });

        assert_eq!(plan.family, PluginFamily::Regression);
        assert_eq!(plan.readiness, PluginPlanReadiness::Partial);
        assert!(plan.outputs[0]
            .dimensions
            .iter()
            .any(|dimension| dimension.key == "term" && dimension.dynamic));
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.role == PluginValueFieldRole::Estimate));
        assert!(
            plan.outputs[0].projection_slots.is_empty()
                || plan.outputs[0]
                    .projection_slots
                    .iter()
                    .any(|slot| slot.key == "estimate" || slot.key == "estimate_ci")
        );
    }

    #[test]
    fn plugin_plan_consumes_method_adjust_and_report_from_dsl() {
        let compile_request = CompileDslRequest {
            source: "summary CHG by TRT01A\n  use ADLB\n  method ancova\n  adjust BASE, REGION\n  report estimate_ci, p_value\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: Some(demo_semantic_profile()),
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "BASE".to_string(),
                    label: "BASE".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("baseline_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "REGION".to_string(),
                    label: "REGION".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("stratification_factor".to_string()),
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
            )]),
        };
        let summary_contract = compile_dsl(&compile_request)
            .summary_contracts
            .into_iter()
            .next()
            .expect("summary contract");

        let plan = build_plugin_execution_plan(&PluginExecutionRequest {
            plugin_key: "ancova".to_string(),
            dataset_name: "ADLB".to_string(),
            summary_contract,
            binding_contract: None,
        });

        assert!(plan.inputs.iter().any(|input| {
            input.role == super::PluginInputRole::Method && input.values == vec!["ancova"]
        }));
        assert!(plan.inputs.iter().any(|input| {
            input.role == super::PluginInputRole::Covariate
                && input.values == vec!["BASE".to_string(), "REGION".to_string()]
        }));
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.key == "estimate"));
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.key == "ci_lower"));
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.key == "ci_upper"));
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.key == "p_value"));
        assert_eq!(plan.outputs[0].projection_slots.len(), 2);
        assert_eq!(plan.outputs[0].projection_slots[0].key, "estimate_ci");
        assert_eq!(plan.outputs[0].projection_slots[1].key, "p_value");
    }

    #[test]
    fn contrast_plugin_plan_consumes_compiled_plugin_binding_hint() {
        let compile_request = CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  adjust BASE, REGION\n  report estimate_ci, p_value\nend"
                .to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: Some(demo_semantic_profile()),
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "CHG".to_string(),
                    label: "CHG".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("analysis_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "BASE".to_string(),
                    label: "BASE".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("baseline_value".to_string()),
                },
                VariableCatalogEntry {
                    name: "REGION".to_string(),
                    label: "REGION".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("stratification_factor".to_string()),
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
            )]),
        };
        let contrast_contract = compile_dsl(&compile_request)
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");

        let plan = build_contrast_plugin_execution_plan(&ContrastPluginExecutionRequest {
            plugin_key: contrast_contract.plugin_binding_hint.plugin_key.clone(),
            dataset_name: "ADLB".to_string(),
            contrast_contract,
        });

        assert_eq!(plan.family, PluginFamily::GroupComparison);
        assert_eq!(plan.readiness, PluginPlanReadiness::Partial);
        assert!(plan.inputs.iter().any(|input| {
            input.role == super::PluginInputRole::Method && input.values == vec!["ancova"]
        }));
        assert!(plan.inputs.iter().any(|input| {
            input.role == super::PluginInputRole::Covariate
                && input.values == vec!["BASE".to_string(), "REGION".to_string()]
        }));
        assert_eq!(plan.outputs[0].output_id, "contrast_estimates");
        assert!(plan.outputs[0]
            .dimensions
            .iter()
            .any(|dimension| dimension.key == "group_member" && !dimension.members.is_empty()));
        assert_eq!(plan.outputs[0].projection_slots.len(), 3);
        assert_eq!(plan.outputs[0].projection_slots[0].key, "estimate");
        assert_eq!(plan.outputs[0].projection_slots[1].key, "ci95");
        assert_eq!(plan.outputs[0].projection_slots[2].key, "p_value");
    }

    #[test]
    fn trend_strategy_routes_to_trend_plugin_plan() {
        let compile_request = CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  compare strategy trend\nend".to_string(),
            dataset_name: "ADLB".to_string(),
            dataset_semantic_profile: Some(demo_semantic_profile()),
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
                            value: "0".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        CategoryLevelProfile {
                            value: "1".to_string(),
                            label: "Low".to_string(),
                            order: 1,
                        },
                        CategoryLevelProfile {
                            value: "2".to_string(),
                            label: "High".to_string(),
                            order: 2,
                        },
                    ],
                    source: ValueDomainSource::Merged,
                },
            )]),
        };
        let contrast_contract = compile_dsl(&compile_request)
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");

        let plan = build_contrast_plugin_execution_plan(&ContrastPluginExecutionRequest {
            plugin_key: contrast_contract.plugin_binding_hint.plugin_key.clone(),
            dataset_name: "ADLB".to_string(),
            contrast_contract,
        });

        assert_eq!(plan.plugin_key, "trend_test");
        assert_eq!(plan.readiness, PluginPlanReadiness::Ready);
        assert_eq!(plan.outputs[0].output_id, "trend_estimates");
        assert!(plan.outputs[0]
            .value_fields
            .iter()
            .any(|field| field.key == "test_statistic"));
    }

    #[test]
    fn mmrm_capability_exposes_single_slot_and_split_slot_report_items() {
        let capability = describe_plugin_capability("mmrm");
        let lsmean_ci = capability
            .report_items
            .iter()
            .find(|item| item.key == "lsmean_ci")
            .expect("lsmean_ci capability");
        let ci = capability
            .report_items
            .iter()
            .find(|item| item.key == "ci")
            .expect("ci capability");

        assert_eq!(lsmean_ci.kind, PluginReportItemKind::Composite);
        assert_eq!(
            lsmean_ci.value_fields,
            vec!["lsmean", "ci_lower", "ci_upper"]
        );
        assert_eq!(ci.value_fields, vec!["ci_lower", "ci_upper"]);
    }

    #[test]
    fn report_projection_distinguishes_lsmean_ci_from_lsmean_and_ci() {
        let composite = resolve_report_projection("mmrm", &["lsmean_ci".to_string()]);
        let split = resolve_report_projection("mmrm", &["lsmean".to_string(), "ci".to_string()]);

        assert_eq!(composite.len(), 1);
        assert_eq!(
            composite[0].field_keys,
            vec!["lsmean", "ci_lower", "ci_upper"]
        );
        assert_eq!(
            composite[0].render_mode,
            PluginProjectionRenderMode::CompositeTextCell
        );

        assert_eq!(split.len(), 2);
        assert_eq!(split[0].field_keys, vec!["lsmean"]);
        assert_eq!(split[1].field_keys, vec!["ci_lower", "ci_upper"]);
    }

    fn demo_compile_request() -> CompileDslRequest {
        CompileDslRequest {
            source: "summary SEX+AGE by TRT01A\n  use ADSL\n  title \"Demo\"\n  stats categorical=count_pct\n  stats continuous=mean_sd\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: Some(demo_semantic_profile()),
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "SEX".to_string(),
                    label: "SEX".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("baseline_characteristic".to_string()),
                },
                VariableCatalogEntry {
                    name: "AGE".to_string(),
                    label: "AGE".to_string(),
                    technical_type: Some("IntegerLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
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
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        }
    }

    fn demo_semantic_profile() -> DatasetSemanticProfile {
        DatasetSemanticProfile {
            dataset_name: "ADSL".to_string(),
            grain: "subject".to_string(),
            dataset_class: Some("adsl".to_string()),
            subject_id_variable: Some("USUBJID".to_string()),
            treatment_variable: Some("TRT01A".to_string()),
            visit_variable: Some("AVISIT".to_string()),
            population_variables: vec!["SAFFL".to_string()],
        }
    }
}
