use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginFamily {
    Summary,
    Comparison,
    Regression,
    MixedEffects,
    Survival,
    FigureStat,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginRuntimeKind {
    ManifestOnly,
    Builtin,
    WasmPackage,
    NativeSidecar,
    ServerWorker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionLocation {
    BrowserWasm,
    LocalNative,
    ServerWorker,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadingHint {
    pub runtime_kind: PluginRuntimeKind,
    pub preferred_location: ExecutionLocation,
    pub package: Option<String>,
    pub export_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub key: String,
    pub family: PluginFamily,
    pub version: String,
    pub input_roles: Vec<String>,
    pub output_fields: Vec<String>,
    pub loading: LoadingHint,
}
