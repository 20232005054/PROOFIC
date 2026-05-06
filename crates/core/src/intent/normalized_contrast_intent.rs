use crate::dsl::ast::SourceSpan;
use crate::dsl::normalize::ValueOrigin;
use crate::intent::common::{
    AnalysisMethodNameRef, DatasetRefWithOrigin, FilterExprWithOrigin, ReportItemRef,
    TitleWithOrigin, ValueWithOrigin, VariableRef,
};
use serde::{Deserialize, Serialize};

// contrast 进入对象层升级后，intent 不再只承接 response/group/method，
// 而是开始显式承接 endpoint / scope / estimand / decision / layout 等语义。
// 当前实现仍保留 response_variable/report_spec 等字段，作为 parser/插件链路兼容桥接。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedContrastIntent {
    pub dataset: DatasetRefWithOrigin,
    pub endpoint_variable: VariableRef,
    pub analysis_variable: VariableRef,
    // 下一版建议显式加入 derivation_mode，区分“直接使用 analysis_variable”
    // 与“基于 time_ref/time_target 现场推导”；不要从时间 scope 反推是否需要求差。
    // 兼容当前 plugin executor / renderer / tests 的过渡字段。
    pub response_variable: VariableRef,
    pub group_by: VariableRef,
    pub filters: Vec<FilterExprWithOrigin>,
    pub population_ref: ValueWithOrigin<Option<VariableRef>>,
    // subject 与 binary success level 升级为正式 authoring 输入，
    // provider 不再把这些关键语义主要建立在启发式猜测上。
    pub subject_variable: ValueWithOrigin<Option<VariableRef>>,
    pub binary_success_level: ValueWithOrigin<Option<String>>,
    pub contrast_scope: ContrastScopeSpec,
    pub estimand: ValueWithOrigin<ContrastEstimandSpec>,
    pub method_binding: ValueWithOrigin<Option<AnalysisMethodNameRef>>,
    pub adjustment: ValueWithOrigin<Vec<VariableRef>>,
    pub decision_rule: ValueWithOrigin<Option<ContrastDecisionRuleSpec>>,
    pub report_bundle: ValueWithOrigin<ContrastReportBundle>,
    pub report_spec: ValueWithOrigin<Vec<ReportItemRef>>,
    pub layout: ValueWithOrigin<Option<ContrastShellKind>>,
    pub title: TitleWithOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastScopeSpec {
    pub comparison_family: ContrastComparisonFamily,
    pub compare_strategy: ContrastCompareStrategyKind,
    pub score_variable: Option<VariableRef>,
    pub visit_axis: Option<VariableRef>,
    pub reference: Option<ContrastMemberScopeRef>,
    pub comparators: Vec<ContrastMemberScopeRef>,
    pub paired_variable: Option<VariableRef>,
    pub paired_compare_strategy: Option<ContrastCompareStrategyKind>,
    pub paired_reference: Option<ContrastTimeScopeRef>,
    pub paired_comparators: Vec<ContrastTimeScopeRef>,
    pub time_ref: Option<ContrastTimeScopeRef>,
    pub time_target: Option<ContrastTimeScopeRef>,
    pub pairing: ContrastPairingKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastMemberScopeRef {
    pub group_variable: VariableRef,
    pub level_value: String,
    pub level_label: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastTimeScopeRef {
    pub time_variable: VariableRef,
    pub level_value: String,
    pub level_label: Option<String>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastComparisonFamily {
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
pub enum ContrastCompareStrategyKind {
    Auto,
    ReferenceVs,
    AllVsControl,
    Pairwise,
    Trend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastPairingKind {
    Unpaired,
    Paired,
    Auto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastEstimandSpec {
    pub effect_type: ContrastEffectType,
    pub scale: ContrastEffectScale,
    pub unit: ContrastEffectUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectType {
    Difference,
    ChangeDifference,
    Ratio,
    RiskDifference,
    RiskRatio,
    OddsRatio,
    HazardRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectScale {
    Raw,
    PercentChange,
    Log,
    Logit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastEffectUnit {
    Original,
    Percent,
    Ratio,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContrastDecisionRuleSpec {
    pub family: ContrastDecisionFamily,
    pub alpha: Option<String>,
    pub sidedness: Option<ContrastSidedness>,
    pub direction: Option<ContrastDecisionDirection>,
    pub outcome_preference: Option<ContrastOutcomePreference>,
    pub margin: Option<String>,
    pub margin_lower: Option<String>,
    pub margin_upper: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastDecisionFamily {
    DescriptiveOnly,
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastSidedness {
    OneSided,
    TwoSided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastDecisionDirection {
    Lower,
    Upper,
    TwoSided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastOutcomePreference {
    HigherBetter,
    LowerBetter,
    Neutral,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastReportBundle {
    ContrastBasic,
    ContrastWithDescriptives,
    DecisionSuperiority,
    DecisionNonInferiority,
    DecisionEquivalence,
    TrendBasic,
    BinaryEffectBasic,
    TimeToEventBasic,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastShellKind {
    InlineContrast,
    VisitContrast,
    DecisionContrast,
    SubgroupContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastProjectionSlotKind {
    NRef,
    NCmp,
    EstimateRef,
    EstimateCmp,
    Estimate,
    Difference,
    Ratio,
    Ci,
    Ci95,
    PValue,
    Method,
    StandardError,
    TestStatistic,
    DegreesOfFreedom,
    Margin,
    MarginLower,
    MarginUpper,
    Decision,
}

impl NormalizedContrastIntent {
    pub fn default_method(
        response_variable: VariableRef,
        group_by: VariableRef,
        span: SourceSpan,
    ) -> Self {
        Self {
            dataset: DatasetRefWithOrigin {
                value: "ADSL".to_string(),
                origin: ValueOrigin::Defaulted,
                span,
            },
            endpoint_variable: response_variable.clone(),
            analysis_variable: response_variable.clone(),
            response_variable,
            group_by,
            filters: Vec::new(),
            population_ref: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            subject_variable: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            binary_success_level: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            contrast_scope: ContrastScopeSpec {
                comparison_family: ContrastComparisonFamily::BetweenGroup,
                compare_strategy: ContrastCompareStrategyKind::Auto,
                score_variable: None,
                visit_axis: None,
                reference: None,
                comparators: Vec::new(),
                paired_variable: None,
                paired_compare_strategy: None,
                paired_reference: None,
                paired_comparators: Vec::new(),
                time_ref: None,
                time_target: None,
                pairing: ContrastPairingKind::Auto,
            },
            estimand: ValueWithOrigin {
                value: ContrastEstimandSpec {
                    effect_type: ContrastEffectType::Difference,
                    scale: ContrastEffectScale::Raw,
                    unit: ContrastEffectUnit::Original,
                },
                origin: ValueOrigin::Defaulted,
                span,
            },
            method_binding: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            adjustment: ValueWithOrigin {
                value: Vec::new(),
                origin: ValueOrigin::Defaulted,
                span,
            },
            decision_rule: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            report_bundle: ValueWithOrigin {
                value: ContrastReportBundle::ContrastBasic,
                origin: ValueOrigin::Defaulted,
                span,
            },
            report_spec: ValueWithOrigin {
                value: Vec::new(),
                origin: ValueOrigin::Defaulted,
                span,
            },
            layout: ValueWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            title: TitleWithOrigin {
                value: None,
                origin: ValueOrigin::Defaulted,
                span,
            },
            span,
        }
    }
}
