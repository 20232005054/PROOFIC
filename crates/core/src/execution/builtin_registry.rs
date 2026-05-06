use serde::{Deserialize, Serialize};

use crate::execution::plugin_executor::PluginFamily;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionRouteKind {
    Builtin,
    Plugin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistrationSourceKind {
    CoreBuiltin,
    ExternalPlugin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRegistrationDescriptor {
    pub key: String,
    pub family: PluginFamily,
    pub route_kind: ExecutionRouteKind,
    pub registration_source: RegistrationSourceKind,
    pub capability_version: String,
    pub compatibility_range: String,
    pub input_schema_keys: Vec<String>,
    pub output_schema_keys: Vec<String>,
    pub diagnostics: Vec<String>,
}

// builtin registry 先收口“当前 core 内置可执行能力”的最小注册信息。
// plugin executor 与 contrast provider registry 都通过这里解析 family/key，
// 后续再扩展到外部 plugin registration 时，不需要重复维护映射表。
pub fn resolve_builtin_executable_descriptor(plugin_key: &str) -> ExecutionRegistrationDescriptor {
    match plugin_key {
        "summary_simple_comparison" => ExecutionRegistrationDescriptor {
            key: "summary_simple_comparison".to_string(),
            family: PluginFamily::Summary,
            route_kind: ExecutionRouteKind::Builtin,
            registration_source: RegistrationSourceKind::CoreBuiltin,
            capability_version: "builtin-v1".to_string(),
            compatibility_range: "tableout-core>=0.1".to_string(),
            input_schema_keys: vec!["summary_contract".to_string()],
            output_schema_keys: vec!["count".to_string(), "percent".to_string()],
            diagnostics: Vec::new(),
        },
        "trend_test" => ExecutionRegistrationDescriptor {
            key: "trend_test".to_string(),
            family: PluginFamily::GroupComparison,
            route_kind: ExecutionRouteKind::Builtin,
            registration_source: RegistrationSourceKind::CoreBuiltin,
            capability_version: "builtin-v1".to_string(),
            compatibility_range: "tableout-core>=0.1".to_string(),
            input_schema_keys: vec![
                "analysis_variable".to_string(),
                "group_variable".to_string(),
                "compare_strategy".to_string(),
                "score_variable".to_string(),
            ],
            output_schema_keys: vec![
                "estimate".to_string(),
                "test_statistic".to_string(),
                "p_value".to_string(),
                "method".to_string(),
            ],
            diagnostics: Vec::new(),
        },
        "ancova" | "anova" => ExecutionRegistrationDescriptor {
            key: plugin_key.to_string(),
            family: PluginFamily::GroupComparison,
            route_kind: ExecutionRouteKind::Builtin,
            registration_source: RegistrationSourceKind::CoreBuiltin,
            capability_version: "builtin-v1".to_string(),
            compatibility_range: "tableout-core>=0.1".to_string(),
            input_schema_keys: vec![
                "analysis_variable".to_string(),
                "group_variable".to_string(),
                "effect_type".to_string(),
                "filters".to_string(),
            ],
            output_schema_keys: vec![
                "estimate".to_string(),
                "ci_lower".to_string(),
                "ci_upper".to_string(),
                "p_value".to_string(),
            ],
            diagnostics: Vec::new(),
        },
        "linear_regression" | "logistic_regression" | "cox_regression" => {
            ExecutionRegistrationDescriptor {
                key: plugin_key.to_string(),
                family: PluginFamily::Regression,
                route_kind: ExecutionRouteKind::Builtin,
                registration_source: RegistrationSourceKind::CoreBuiltin,
                capability_version: "builtin-v1".to_string(),
                compatibility_range: "tableout-core>=0.1".to_string(),
                input_schema_keys: vec![
                    "analysis_variable".to_string(),
                    "group_variable".to_string(),
                    "effect_type".to_string(),
                    "filters".to_string(),
                ],
                output_schema_keys: vec![
                    "estimate".to_string(),
                    "ci_lower".to_string(),
                    "ci_upper".to_string(),
                    "p_value".to_string(),
                ],
                diagnostics: Vec::new(),
            }
        }
        "mixed_effects" => ExecutionRegistrationDescriptor {
            key: "mixed_effects".to_string(),
            family: PluginFamily::MixedEffects,
            route_kind: ExecutionRouteKind::Builtin,
            registration_source: RegistrationSourceKind::CoreBuiltin,
            capability_version: "builtin-v1".to_string(),
            compatibility_range: "tableout-core>=0.1".to_string(),
            input_schema_keys: vec![
                "analysis_variable".to_string(),
                "subject_id_variable".to_string(),
                "time_variable".to_string(),
            ],
            output_schema_keys: vec![
                "lsmean".to_string(),
                "ci_lower".to_string(),
                "ci_upper".to_string(),
                "p_value".to_string(),
            ],
            diagnostics: vec![
                "mixed effects builtin descriptor 当前只声明 contract，真实 provider 仍待后续接入。"
                    .to_string(),
            ],
        },
        "survival" => ExecutionRegistrationDescriptor {
            key: "survival".to_string(),
            family: PluginFamily::Survival,
            route_kind: ExecutionRouteKind::Builtin,
            registration_source: RegistrationSourceKind::CoreBuiltin,
            capability_version: "builtin-v1".to_string(),
            compatibility_range: "tableout-core>=0.1".to_string(),
            input_schema_keys: vec![
                "analysis_variable".to_string(),
                "time_variable".to_string(),
                "group_variable".to_string(),
            ],
            output_schema_keys: vec![
                "estimate".to_string(),
                "ci_lower".to_string(),
                "ci_upper".to_string(),
                "hazard_ratio".to_string(),
                "p_value".to_string(),
            ],
            diagnostics: vec![
                "survival builtin descriptor 当前只声明 contract，真实 provider 仍待后续接入。"
                    .to_string(),
            ],
        },
        _ => ExecutionRegistrationDescriptor {
            key: plugin_key.to_string(),
            family: PluginFamily::Custom,
            route_kind: ExecutionRouteKind::Plugin,
            registration_source: RegistrationSourceKind::ExternalPlugin,
            capability_version: "plugin-bridge-v1".to_string(),
            compatibility_range: "plugin-bridge>=0.1".to_string(),
            input_schema_keys: vec!["custom_contract".to_string()],
            output_schema_keys: vec!["custom_output".to_string()],
            diagnostics: vec![
                "当前 plugin key 未命中 builtin executable registry，后续应由外部 plugin registration 接管。"
                    .to_string(),
            ],
        },
    }
}
