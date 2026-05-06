use crate::RenderSpec;

pub fn to_plotly_placeholder(spec: &RenderSpec) -> serde_json::Value {
    serde_json::json!({
        "kind": "plotly_placeholder",
        "title": spec.title,
        "layers": spec.layers,
    })
}
