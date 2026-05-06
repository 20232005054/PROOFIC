use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn manifest_json() -> String {
    serde_json::to_string(&stats_survival::manifests()).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn execute_method_json(method_key: &str, request_json: &str) -> String {
    serde_json::to_string(&stats_survival::execute_method(method_key, request_json)).unwrap_or_else(
        |error| {
            serde_json::json!({
                "plugin_key": method_key,
                "atoms": [],
                "diagnostics": [{
                    "severity": "error",
                    "code": "stats.survival.serialization_failed",
                    "message": error.to_string(),
                    "span": null
                }]
            })
            .to_string()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn manifest_json_contains_km() {
        let manifests =
            serde_json::from_str::<Value>(&manifest_json()).expect("valid manifest json");
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "survival.km"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "survival.logrank"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "cox_ph.fit"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "survival.rmst_contrast"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "rmst.regression.fit"));
    }
}
