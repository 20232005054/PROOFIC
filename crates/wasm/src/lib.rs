#![allow(dead_code)]

mod bridge;
mod codecs;
mod facades;

use tableout_core::{
    ApplyAuthoringMutationCompileRequest, ApplyAuthoringMutationRequest, CompileDslRequest,
    CompileDslResponse, ProfileDatasetCommand, RenderHtmlRequest,
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    "0.1.0".to_string()
}

#[wasm_bindgen]
pub fn compile_dsl(request_json: &str) -> String {
    let request: CompileDslRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            let response = CompileDslResponse {
                document: None,
                authoring: tableout_core::CompileDslAuthoringSnapshot::empty(),
                normalized_summaries: Vec::new(),
                normalized_contrasts: Vec::new(),
                summary_contracts: Vec::new(),
                contrast_contracts: Vec::new(),
                diagnostics: vec![tableout_core::DslDiagnostic::error(
                    tableout_core::dsl::diagnostic::DiagnosticCode::UnexpectedToken,
                    format!("无法解析 compile_dsl 请求 JSON: {error}"),
                    tableout_core::dsl::SourceSpan::default(),
                )],
            };
            return serde_json::to_string(&response).unwrap_or_else(|_| {
                "{\"document\":null,\"authoring\":{\"active_block_kind\":null,\"active_block_index\":null,\"summary_snapshots\":[],\"contrast_snapshots\":[]},\"normalized_summaries\":[],\"normalized_contrasts\":[],\"summary_contracts\":[],\"contrast_contracts\":[],\"diagnostics\":[]}".to_string()
            });
        }
    };

    let response = facades::workbench::compile_and_normalize(&request);
    serde_json::to_string(&response).unwrap_or_else(|_| {
        "{\"document\":null,\"authoring\":{\"active_block_kind\":null,\"active_block_index\":null,\"summary_snapshots\":[],\"contrast_snapshots\":[]},\"normalized_summaries\":[],\"normalized_contrasts\":[],\"summary_contracts\":[],\"contrast_contracts\":[],\"diagnostics\":[]}".to_string()
    })
}

#[wasm_bindgen]
pub fn apply_authoring_mutation(request_json: &str) -> String {
    let request: ApplyAuthoringMutationRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 apply_authoring_mutation 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    match facades::workbench::mutate_authoring(&request) {
        Some(response) => serde_json::to_string(&response)
            .unwrap_or_else(|_| "{\"error\":\"无法序列化 authoring mutation 响应\"}".to_string()),
        None => serde_json::json!({ "error": "authoring mutation 未生成有效变更" }).to_string(),
    }
}

#[wasm_bindgen]
pub fn apply_authoring_mutation_and_compile(request_json: &str) -> String {
    let request: ApplyAuthoringMutationCompileRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 apply_authoring_mutation_and_compile 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    match facades::workbench::mutate_authoring_and_compile(&request) {
        Some(response) => serde_json::to_string(&response).unwrap_or_else(|_| {
            "{\"error\":\"无法序列化 authoring mutation+compile 响应\"}".to_string()
        }),
        None => {
            serde_json::json!({ "error": "authoring mutation+compile 未生成有效结果" }).to_string()
        }
    }
}

#[wasm_bindgen]
pub fn describe_plugin_capability(method_name: &str) -> String {
    let response = facades::workbench::describe_method_capability(method_name);
    serde_json::to_string(&response)
        .unwrap_or_else(|_| "{\"method_name\":\"custom\",\"plugin_key\":\"custom\"}".to_string())
}

#[wasm_bindgen]
pub fn profile_dataset(request_json: &str) -> String {
    let request: ProfileDatasetCommand = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 profile_dataset 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    match facades::workbench::profile_imported_dataset(&request) {
        Ok(response) => serde_json::to_string(&response)
            .unwrap_or_else(|_| "{\"error\":\"无法序列化 profiling 响应\"}".to_string()),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

#[wasm_bindgen]
pub fn render_html(request_json: &str) -> String {
    let request: RenderHtmlRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 render_html 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    let response = facades::preview::render_preview(&request);
    serde_json::to_string(&response)
        .unwrap_or_else(|_| "{\"error\":\"无法序列化 render_html 响应\"}".to_string())
}
