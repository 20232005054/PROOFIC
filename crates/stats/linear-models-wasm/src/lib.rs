use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn manifest_json() -> String {
    serde_json::to_string(&stats_linear_models::manifests()).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn execute_method_json(method_key: &str, request_json: &str) -> String {
    serde_json::to_string(&stats_linear_models::execute_method(
        method_key,
        request_json,
    ))
    .unwrap_or_else(|error| {
        serde_json::json!({
            "plugin_key": method_key,
            "atoms": [],
            "diagnostics": [{
                "severity": "error",
                "code": "stats.linear_model.serialization_failed",
                "message": error.to_string(),
                "span": null
            }]
        })
        .to_string()
    })
}
