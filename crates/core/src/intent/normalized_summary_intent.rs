use crate::dsl::ast::{ShowItem, SourceSpan};
use crate::dsl::normalize::ValueOrigin;
pub use crate::intent::common::{
    AnalysisMethodNameRef, CompareColumnRef, CompareMethodNameRef, ComparePolicyNameRef,
    DatasetRefWithOrigin, FilterExprWithOrigin, FilterSourceKind, MetricRef, NumericValueRef,
    ReportItemRef, TemplateRefWithOrigin, TitleWithOrigin, ValueWithOrigin, VariableRef,
};
use serde::{Deserialize, Serialize};

// 这是 DSL 标准化后的 summary 意图对象，后续 compiler 和 provenance 都应消费这一层。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedSummaryIntent {
    pub dataset: DatasetRefWithOrigin,
    pub variables: Vec<VariableRef>,
    pub group_by: Option<VariableRef>,
    pub ordinal_variables: ValueWithOrigin<Vec<VariableRef>>,
    pub method_binding: ValueWithOrigin<Option<AnalysisMethodNameRef>>,
    pub adjustment: ValueWithOrigin<Vec<VariableRef>>,
    pub report_spec: ValueWithOrigin<Vec<ReportItemRef>>,
    pub template_ref: Option<TemplateRefWithOrigin>,
    pub row_axis_spec: AxisSpec,
    pub column_axis_spec: AxisSpec,
    pub filters: Vec<FilterExprWithOrigin>,
    pub stats_policy: SummaryStatsPolicy,
    pub compare_policy: SummaryComparePolicy,
    pub show_policy: SummaryShowPolicy,
    pub title: TitleWithOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryStatsPolicy {
    pub continuous: ValueWithOrigin<Vec<MetricRef>>,
    pub categorical: ValueWithOrigin<Vec<MetricRef>>,
    pub binary: ValueWithOrigin<Vec<MetricRef>>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryComparePolicy {
    pub enabled: bool,
    pub origin: ValueOrigin,
    pub group_by: Option<VariableRef>,
    pub method: CompareMethodNameRef,
    pub result_columns: ValueWithOrigin<Vec<CompareColumnRef>>,
    pub continuous_policy: ValueWithOrigin<ComparePolicyNameRef>,
    pub categorical_policy: ValueWithOrigin<ComparePolicyNameRef>,
    pub normality_rule: ValueWithOrigin<ComparePolicyNameRef>,
    pub normality_alpha: ValueWithOrigin<NumericValueRef>,
    pub expected_count_threshold: ValueWithOrigin<NumericValueRef>,
    pub sparse_cell_ratio_threshold: ValueWithOrigin<NumericValueRef>,
    pub small_sample_total_threshold: ValueWithOrigin<NumericValueRef>,
    pub p_value_digits: ValueWithOrigin<NumericValueRef>,
    pub p_value_floor: ValueWithOrigin<NumericValueRef>,
    pub p_value_style: ValueWithOrigin<ComparePolicyNameRef>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SummaryShowPolicy {
    pub items: Vec<ShowItem>,
    pub origin: ValueOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisSpec {
    pub axis: AxisKind,
    pub layers: Vec<AxisLayerSpec>,
    pub source_plan: AxisSpecSourcePlan,
    pub origin: ValueOrigin,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisKind {
    Row,
    Column,
    Page,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisLayerSpec {
    pub role: String,
    pub source: ValueOrigin,
    pub source_kind: AxisLayerSourceKind,
    pub variable: Option<VariableRef>,
    pub values: Option<Vec<String>>,
    pub measure_bundle: Option<Vec<String>>,
    pub label: Option<String>,
    pub display_mode: Option<String>,
    pub span: SourceSpan,
}

// AxisSpec 需要同时记录“是谁生成了它”以及“原始 DSL / 模板如何映射到每一层”。
// 这样后续补 axis DSL、模板 preset、UI 向导时，builder 只消费稳定合同，不再反推来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisSpecSourcePlan {
    pub producer: AxisSpecProducerKind,
    pub template_name: Option<String>,
    pub mapping_rules: Vec<AxisMappingRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisSpecProducerKind {
    SummaryDefaults,
    SummaryDsl,
    TemplatePreset,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AxisMappingRule {
    pub source_kind: AxisMappingSourceKind,
    pub source_ref: Option<String>,
    pub target_role: String,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisMappingSourceKind {
    Variables,
    GroupBy,
    Population,
    Visit,
    Stats,
    Show,
    Compare,
    Template,
    Derived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AxisLayerSourceKind {
    VariableList,
    VariableLevels,
    ExplicitValues,
    MeasureBundle,
    DerivedTotal,
    DerivedCompare,
    StaticLabel,
}
