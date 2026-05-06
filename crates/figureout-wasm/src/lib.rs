use figureout_core::{
    bind_figure, compile_figure_block, registry,
    renderers::svg_static::{render_svg, SvgRenderOptions},
    BindFigureRequest, FigureArtifactV1, FigureCompileRequest,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[wasm_bindgen]
pub fn compile_figure_json(request_json: &str) -> String {
    let request: FigureCompileRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 compile_figure_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&compile_figure_block(request))
        .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
}

#[wasm_bindgen]
pub fn pattern_registry_json() -> String {
    serde_json::to_string(&registry::figure_pattern_registry()).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn bind_figure_json(request_json: &str) -> String {
    let request: BindFigureRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 bind_figure_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&bind_figure(request))
        .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
}

#[wasm_bindgen]
pub fn render_figure_svg_json(request_json: &str) -> String {
    let request: RenderFigureSvgRequest = match serde_json::from_str(request_json) {
        Ok(request) => request,
        Err(error) => {
            return serde_json::json!({
                "error": format!("无法解析 render_figure_svg_json 请求 JSON: {error}")
            })
            .to_string();
        }
    };

    serde_json::to_string(&RenderFigureSvgResponse {
        svg: render_svg(&request.artifact, request.options.unwrap_or_default()),
    })
    .unwrap_or_else(|error| serde_json::json!({ "error": error.to_string() }).to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RenderFigureSvgRequest {
    artifact: FigureArtifactV1,
    options: Option<SvgRenderOptions>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RenderFigureSvgResponse {
    svg: String,
}
