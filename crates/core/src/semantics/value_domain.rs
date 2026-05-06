use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableDomainProfile {
    pub domain_kind: ValueDomainKind,
    pub levels: Vec<CategoryLevelProfile>,
    pub source: ValueDomainSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryLevelProfile {
    pub value: String,
    pub label: String,
    pub order: usize,
}

// resolved domain 只保留编译链真正需要的最小字段；
// observed counts、metadata levels 和 merge notes 都下沉到 evidence 层，避免合同和证据混在一起。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DomainEvidence {
    pub observed_levels: Vec<ObservedLevelEvidence>,
    pub metadata_levels: Vec<MetadataLevelEvidence>,
    pub notes: Vec<String>,
    pub preferred_positive_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservedLevelEvidence {
    pub value: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataLevelEvidence {
    pub value: String,
    pub label: String,
    pub order: usize,
}

// AI review packet 里的 domain_focus 是裁剪视图，不是新的存储主对象。
// 它只携带当前需要复核的变量、其 resolved domain 和对应 evidence。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainFocusItem {
    pub variable: String,
    pub role: String,
    pub domain: VariableDomainProfile,
    pub evidence: DomainEvidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueDomainKind {
    Categorical,
    Ordinal,
    Binary,
    Flag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueDomainSource {
    ProfiledData,
    MetadataCodelist,
    Merged,
}
