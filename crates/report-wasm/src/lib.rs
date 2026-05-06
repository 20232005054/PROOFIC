use report_core::{compile_report, CompileReportRequest};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn compile_report_json(request_json: &str) -> String {
    let request: CompileReportRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "blocks": [],
                "error": format!("无法解析 compile_report_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&compile_report(request)).unwrap_or_else(|error| {
        serde_json::json!({ "blocks": [], "error": error.to_string() }).to_string()
    })
}
