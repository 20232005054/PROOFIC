use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::intent::normalized_contrast_intent::{
    ContrastCompareStrategyKind, ContrastComparisonFamily, ContrastEffectType, ContrastPairingKind,
};

// Provider contract 保持只表达“统计求值输入/输出”，
// 避免把 narrative、shell 或 projection 语义重新混回 provider 层。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastProviderInput {
    pub analysis_variable: String,
    pub group_variable: String,
    pub comparison_family: ContrastComparisonFamily,
    pub effect_type: ContrastEffectType,
    pub compare_strategy: ContrastCompareStrategyKind,
    pub pairing: ContrastPairingKind,
    pub reference_level: Option<String>,
    pub comparator_level: Option<String>,
    pub time_variable: Option<String>,
    pub paired_variable: Option<String>,
    pub time_ref: Option<String>,
    pub time_target: Option<String>,
    pub score_variable: Option<String>,
    pub subject_id_variable: Option<String>,
    pub binary_success_level: Option<String>,
    pub filters: Vec<crate::intent::common::FilterExprWithOrigin>,
    pub decision_margin: Option<String>,
    pub decision_margin_lower: Option<String>,
    pub decision_margin_upper: Option<String>,
    pub method_name: String,
}

// 输出字段继续对齐 projection slot 与 decision binding，
// 这样 builtin provider 和后续 plugin bridge 可以共享同一消费路径。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastProviderOutput {
    pub provider_key: String,
    pub fields: BTreeMap<String, String>,
    pub diagnostics: Vec<String>,
}
