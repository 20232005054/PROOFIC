use report_shared::ExecutionPlan;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalTable {
    pub table_id: String,
    pub version: String,
    pub semantic_pattern: Option<String>,
    pub dataset: Option<String>,
    pub population: Option<String>,
    pub semantic: CanonicalTableSemantic,
    pub projection: CanonicalTableProjection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listing: Option<CanonicalListingSpec>,
    pub provenance: CanonicalTableProvenance,
    pub execution_plan: ExecutionPlan,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalListingSpec {
    pub columns: Vec<ListingColumnSpec>,
    pub sort: Vec<ListingSortSpec>,
    pub group: Vec<String>,
    pub mask: Vec<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListingColumnSpec {
    pub key: String,
    pub label: String,
    pub masked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListingSortSpec {
    pub variable: String,
    pub direction: ListingSortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListingSortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalTableSemantic {
    pub grammar_kind: Option<TableGrammarKind>,
    pub semantic_pattern: Option<SemanticPatternRef>,
    pub title: Option<String>,
    pub dataset_scope: Option<DatasetScopeRef>,
    pub population_scope: Option<PopulationScopeRef>,
    pub semantic_units: Vec<SemanticUnitRef>,
    pub analysis_variables: Vec<AnalysisVariableRef>,
    pub grouping_dimensions: Vec<GroupingDimensionRef>,
    pub filters: Vec<FilterPredicateRef>,
    pub comparison_units: Vec<ComparisonUnitRef>,
    #[serde(default)]
    pub decision_rules: Vec<DecisionRuleRef>,
    pub methods: Vec<MethodRef>,
    pub report_items: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableGrammarKind {
    Summary,
    Contrast,
    Listing,
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticPatternRef {
    pub key: String,
    pub label: Option<String>,
    pub source: PatternSourceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatternSourceKind {
    ExplicitDsl,
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetScopeRef {
    pub dataset_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PopulationScopeRef {
    pub variable: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisVariableRef {
    pub name: String,
    pub role: AnalysisVariableRole,
    pub source_statement_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticUnitRef {
    pub semantic_unit_id: String,
    pub label: String,
    pub analysis_variable: Option<String>,
    pub source_statement_index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisVariableRole {
    Analysis,
    Formula,
    ListingColumn,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupingDimensionRef {
    pub variable: String,
    pub role: GroupingRole,
    pub source_statement_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonUnitRef {
    pub comparison_unit_id: String,
    pub family: ComparisonFamily,
    pub group_variable: Option<String>,
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comparison_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_size: Option<usize>,
    pub source_statement_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonFamily {
    Pairwise,
    AllVsControl,
    ReferenceVsComparator,
    Trend,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionRuleRef {
    pub rule_id: String,
    pub family: DecisionRuleFamily,
    pub direction: Option<DecisionDirection>,
    pub alpha: Option<String>,
    pub sidedness: Option<DecisionSidedness>,
    pub ci_level: Option<String>,
    pub margin: Option<String>,
    pub margin_lower: Option<String>,
    pub margin_upper: Option<String>,
    pub source_statement_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionRuleFamily {
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionDirection {
    HigherBetter,
    LowerBetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionSidedness {
    OneSided,
    TwoSided,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupingRole {
    Group,
    Treatment,
    Visit,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterPredicateRef {
    pub variable: String,
    pub operator: FilterOperator,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterOperator {
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MethodRef {
    pub method_key: String,
    pub source_statement_index: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalTableProjection {
    pub projection_pattern: Option<ProjectionPatternRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_header_layout: Option<ProjectionRowHeaderLayout>,
    pub row_axes: Vec<ProjectionAxisSpec>,
    pub column_axes: Vec<ProjectionAxisSpec>,
    pub metric_bundles: Vec<MetricBundleSpec>,
    pub cell_slots: Vec<CellSlotSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionRowHeaderLayout {
    Inline,
    Cascade,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionPatternRef {
    pub key: String,
    pub source: PatternSourceKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionAxisSpec {
    pub axis: ProjectionAxisKind,
    pub role: String,
    pub source_dimension: Option<String>,
    pub members: Vec<ProjectionAxisMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectionAxisKind {
    Row,
    Column,
    Page,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionAxisMember {
    pub member_id: String,
    pub label: String,
    pub value: Option<String>,
    pub order: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricBundleSpec {
    pub bundle_id: String,
    pub label: String,
    pub metrics: Vec<MetricSlotSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetricSlotSpec {
    pub metric_key: String,
    pub label: String,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellSlotSpec {
    pub slot_id: String,
    pub row_path: Vec<String>,
    pub column_path: Vec<String>,
    pub metric_key: String,
    pub expected_result: ResultAtomSelector,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultAtomSelector {
    pub semantic_unit_id: String,
    pub metric_key: String,
    pub method_key: Option<String>,
    pub dimensions: Vec<ResultAtomDimensionSelector>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultAtomDimensionSelector {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalTableProvenance {
    pub source_refs: Vec<CanonicalSourceRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalSourceRef {
    pub source_kind: String,
    pub source_id: String,
    pub line: usize,
}
