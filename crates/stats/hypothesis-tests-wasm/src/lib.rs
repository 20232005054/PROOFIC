use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn manifest_json() -> String {
    serde_json::to_string(&stats_hypothesis_tests::manifests()).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn execute_method_json(method_key: &str, request_json: &str) -> String {
    serde_json::to_string(&stats_hypothesis_tests::execute_method(
        method_key,
        request_json,
    ))
    .unwrap_or_else(|error| {
        serde_json::json!({
            "plugin_key": method_key,
            "atoms": [],
            "diagnostics": [{
                "severity": "error",
                "code": "stats.method.serialization_failed",
                "message": error.to_string(),
                "span": null
            }]
        })
        .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn manifest_json_contains_t_test_methods() {
        let manifests =
            serde_json::from_str::<Value>(&manifest_json()).expect("valid manifest json");

        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "ttest.one_sample"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "ttest.paired"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "binary.risk_difference"));
        assert!(manifests
            .as_array()
            .expect("manifest array")
            .iter()
            .any(|manifest| manifest["key"] == "binary.fisher_exact"));
    }

    #[test]
    fn execute_method_json_routes_to_hypothesis_tests() {
        let result = serde_json::from_str::<Value>(&execute_method_json(
            "ttest.one_sample",
            r#"{"values":[2,4,6,8],"mu":0,"ci_level":0.95,"tail":"two_sided"}"#,
        ))
        .expect("valid result json");

        assert_eq!(result["plugin_key"], "ttest.one_sample");
        assert!(result["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .is_empty());
    }
}
