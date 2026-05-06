use serde::{Deserialize, Serialize};

use crate::compiler::CompiledContrastContract;
use crate::execution::builtin_registry::resolve_builtin_executable_descriptor;
use crate::execution::contrast_provider_contract::ContrastProviderOutput;
use crate::execution::contrast_raw_provider::ContrastRawDataProvider;
use crate::intent::normalized_contrast_intent::{ContrastEffectType, ContrastPairingKind};
use crate::PluginFamily;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContrastProviderRouteKind {
    Builtin,
    Plugin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastProviderRegistryEntry {
    pub provider_key: String,
    pub provider_label: String,
    pub route_kind: ContrastProviderRouteKind,
    pub plugin_key: String,
    pub plugin_family: PluginFamily,
    pub registration_source: crate::execution::builtin_registry::RegistrationSourceKind,
    pub capability_version: String,
    pub compatibility_range: String,
    pub input_schema_keys: Vec<String>,
    pub output_schema_keys: Vec<String>,
    pub provider_diagnostics: Vec<String>,
    pub method_name: String,
}

// provider registry 负责把 compiled contract 映射到“谁来算”的稳定入口，
// executor 之后只依赖 registry，不再直接硬编码 raw provider 构造逻辑。
pub fn resolve_contrast_provider_entry(
    contract: &CompiledContrastContract,
) -> ContrastProviderRegistryEntry {
    let builtin_descriptor =
        resolve_builtin_executable_descriptor(contract.plugin_binding_hint.plugin_key.as_str());
    let provider_key = if contract.plugin_binding_hint.plugin_key == "trend_test" {
        "trend_test_builtin_v1"
    } else if matches!(
        contract.intent.contrast_scope.pairing,
        ContrastPairingKind::Paired
    ) {
        "paired_continuous_builtin_v1"
    } else if matches!(
        contract.intent.estimand.value.effect_type,
        ContrastEffectType::RiskDifference
            | ContrastEffectType::RiskRatio
            | ContrastEffectType::OddsRatio
    ) {
        "binary_effect_builtin_v1"
    } else if contract.plugin_binding_hint.plugin_key == "logistic_regression" {
        "discrete_contrast_builtin_v1"
    } else {
        "contrast_raw_auto_builtin_v1"
    };

    ContrastProviderRegistryEntry {
        provider_key: provider_key.to_string(),
        provider_label: provider_key.replace('_', " "),
        route_kind: ContrastProviderRouteKind::Builtin,
        plugin_key: contract.plugin_binding_hint.plugin_key.clone(),
        plugin_family: builtin_descriptor.family,
        registration_source: builtin_descriptor.registration_source,
        capability_version: builtin_descriptor.capability_version,
        compatibility_range: builtin_descriptor.compatibility_range,
        input_schema_keys: builtin_descriptor.input_schema_keys,
        output_schema_keys: builtin_descriptor.output_schema_keys,
        provider_diagnostics: builtin_descriptor.diagnostics,
        method_name: contract.plugin_binding_hint.method_name.clone(),
    }
}

pub fn execute_builtin_contrast_provider(
    contract: &CompiledContrastContract,
    csv_text: &str,
) -> Option<ContrastProviderOutput> {
    let provider = ContrastRawDataProvider::from_csv_text(csv_text).ok()?;
    let mut output = provider.compute(&provider.build_input(contract))?;
    let entry = resolve_contrast_provider_entry(contract);
    output.provider_key = entry.provider_key;
    Some(output)
}
