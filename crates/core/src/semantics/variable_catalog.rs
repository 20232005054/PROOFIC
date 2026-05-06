use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableCatalogEntry {
    // dataset 上下文由 request / profile payload 顶层统一携带，避免在变量级重复存储。
    pub name: String,
    pub label: String,
    pub technical_type: Option<String>,
    pub analysis_type: Option<String>,
    pub semantic_role: Option<String>,
}
