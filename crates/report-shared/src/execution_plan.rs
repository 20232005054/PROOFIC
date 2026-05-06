use serde::{Deserialize, Serialize};

use crate::{ExecutionLocation, LoadingHint, PluginRuntimeKind, ResultAtomDimension};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub nodes: Vec<ExecutionNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionNode {
    pub node_id: String,
    pub method_key: String,
    pub scope: ExecutionScope,
    pub loading: LoadingHint,
    pub input_roles: Vec<String>,
    pub output_fields: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result_contract: Option<ExecutionResultContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionScope {
    Table,
    Figure,
    Report,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionResultContract {
    pub semantic_unit_id: String,
    pub metrics: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ci_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<ComparisonContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paired: Option<PairedWithinSubjectContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binary_success_values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_effect: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_ci_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_test_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_group_ci_method: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub binary_strata: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binary_standardization: Option<String>,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
    #[serde(default)]
    pub filters: Vec<ExecutionFilter>,
    #[serde(default)]
    pub safety_overview_rules: Vec<SafetyOverviewRuleContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_design: Option<ModelDesignContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mmrm_design: Option<MmrmDesignContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lsmeans: Vec<LsMeanRequestContract>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonContract {
    pub comparison_id: String,
    pub family: String,
    pub group_variable: String,
    pub reference: String,
    pub comparator: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stratifiers: Vec<ComparisonStratifierContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family_size: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonStratifierContract {
    pub variable: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedWithinSubjectContract {
    pub subject_variable: String,
    pub value_mode: PairedValueMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within_variable: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparator: Option<String>,
    pub difference_direction: PairedDifferenceDirection,
    pub missing_pair_strategy: MissingPairStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairedValueMode {
    Wide,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairedDifferenceDirection {
    AfterMinusBefore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingPairStrategy {
    CompletePairs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyOverviewRuleContract {
    pub item: String,
    pub variable: String,
    pub operator: ExecutionFilterOperator,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDesignContract {
    #[serde(default = "default_model_design_contract_version")]
    pub contract_version: String,
    pub response: String,
    #[serde(default = "default_intercept")]
    pub intercept: bool,
    #[serde(default)]
    pub coding: ModelCodingContract,
    pub predictors: Vec<ModelPredictorContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub term_order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MmrmDesignContract {
    #[serde(default = "default_model_design_contract_version")]
    pub contract_version: String,
    pub response: String,
    pub subject: String,
    pub visit: String,
    pub terms: Vec<String>,
    pub fixed_effects: Vec<ModelPredictorContract>,
    #[serde(default)]
    pub coding: ModelCodingContract,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub term_order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_visit_policy: Option<ResponseVisitPolicyContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub covariance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reml: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCodingContract {
    pub scheme: ModelCodingScheme,
    pub intercept: bool,
    pub reference_source: ModelReferenceSource,
}

impl Default for ModelCodingContract {
    fn default() -> Self {
        Self {
            scheme: ModelCodingScheme::Treatment,
            intercept: true,
            reference_source: ModelReferenceSource::ProfileOrder,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCodingScheme {
    Treatment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelReferenceSource {
    ProfileOrder,
    ObservedOrder,
    Explicit,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseVisitPolicyContract {
    pub mode: ResponseVisitPolicyMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseVisitPolicyMode {
    PostBaseline,
    Exclude,
    Include,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPredictorContract {
    pub variable: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub kind: ModelPredictorKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_level_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_source: Option<ModelReferenceSource>,
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_metadata: Vec<ModelLevelContract>,
    pub terms: Vec<ModelTermContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelPredictorKind {
    Continuous,
    Categorical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelTermContract {
    pub term: String,
    pub variable: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    #[serde(default)]
    pub role: ModelTermRole,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_variables: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub factors: Vec<ModelTermFactorContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTermRole {
    Intercept,
    MainEffect,
    Interaction,
}

impl Default for ModelTermRole {
    fn default() -> Self {
        Self::MainEffect
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelLevelContract {
    pub value: String,
    pub label: String,
    pub order: usize,
    #[serde(default)]
    pub is_reference: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelTermFactorContract {
    pub variable: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    pub kind: ModelPredictorKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsMeanRequestContract {
    pub lsmean_id: String,
    pub label: String,
    #[serde(default)]
    pub dimensions: Vec<ResultAtomDimension>,
    #[serde(default)]
    pub at: Vec<LsMeanAtContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_at: Vec<LsMeanAtContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_prefix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_size: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covariate_at: Vec<LsMeanCovariateAtContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provenance_refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub design_row_provenance: Option<DesignRowProvenanceContract>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsMeanAtContract {
    pub variable: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LsMeanCovariateAtContract {
    pub variable: String,
    pub strategy: LsMeanCovariateAtStrategy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CovariateAtSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LsMeanCovariateAtStrategy {
    Mean,
    Reference,
    ObservedMarginal,
    Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CovariateAtSource {
    Dsl,
    ModelDefault,
    ExecutionResolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesignRowProvenanceContract {
    pub provenance_id: String,
    pub row_kind: DesignRowKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub at: Vec<LsMeanAtContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_at: Vec<LsMeanAtContract>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covariate_at: Vec<LsMeanCovariateAtContract>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesignRowKind {
    LsMean,
    Contrast,
    MarginalStandardization,
}

fn default_intercept() -> bool {
    true
}

fn default_model_design_contract_version() -> String {
    "model_design.v1".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionFilter {
    pub variable: String,
    pub operator: ExecutionFilterOperator,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionFilterOperator {
    Eq,
    Ne,
}

pub fn manifest_only_loading() -> LoadingHint {
    LoadingHint {
        runtime_kind: PluginRuntimeKind::ManifestOnly,
        preferred_location: ExecutionLocation::BrowserWasm,
        package: None,
        export_name: None,
    }
}
