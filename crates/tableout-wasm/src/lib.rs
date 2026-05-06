use report_shared::ResultAtomBundle;
use serde::{Deserialize, Serialize};
use tableout_core::{
    bind_table, compile_table_block, plugins, registry, CanonicalTable, TableCompileRequest,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn compile_table_json(request_json: &str) -> String {
    let request: TableCompileRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 compile_table_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&compile_table_block(request))
        .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
}

#[wasm_bindgen]
pub fn plugin_manifest_json() -> String {
    serde_json::to_string(&plugins::builtin_manifests()).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn pattern_registry_json() -> String {
    serde_json::to_string(&registry::semantic_pattern_registry())
        .unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn bind_table_json(request_json: &str) -> String {
    let request: BindTableRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 bind_table_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&bind_table(&request.canonical, &request.result_bundles))
        .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
}

#[wasm_bindgen]
pub fn metric_format_registry_json() -> String {
    serde_json::to_string(&vec![
        tableout_core::metric_format_spec("reference_group"),
        tableout_core::metric_format_spec("reference_n"),
        tableout_core::metric_format_spec("reference_value_ci95"),
        tableout_core::metric_format_spec("comparator_group"),
        tableout_core::metric_format_spec("comparator_n"),
        tableout_core::metric_format_spec("comparator_value_ci95"),
        tableout_core::metric_format_spec("summary_value"),
        tableout_core::metric_format_spec("effect_size"),
        tableout_core::metric_format_spec("method"),
        tableout_core::metric_format_spec("statistic"),
        tableout_core::metric_format_spec("estimate"),
        tableout_core::metric_format_spec("beta"),
        tableout_core::metric_format_spec("ci95"),
        tableout_core::metric_format_spec("odds_ratio_ci95"),
        tableout_core::metric_format_spec("p_value"),
        tableout_core::metric_format_spec("n"),
        tableout_core::metric_format_spec("mean"),
        tableout_core::metric_format_spec("sd"),
        tableout_core::metric_format_spec("se"),
        tableout_core::metric_format_spec("z_value"),
        tableout_core::metric_format_spec("odds_ratio"),
        tableout_core::metric_format_spec("median"),
        tableout_core::metric_format_spec("q1"),
        tableout_core::metric_format_spec("q3"),
    ])
    .unwrap_or_else(|_| "[]".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BindTableRequest {
    canonical: CanonicalTable,
    #[serde(default)]
    result_bundles: Vec<ResultAtomBundle>,
}
