use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::data_bridge::SharedColumnData as ColumnData;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenamePair {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FillMissingConfig {
    #[serde(default)]
    pub strategy: Option<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub value: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameColumnsConfig {
    #[serde(default)]
    pub renames: Vec<RenamePair>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterCondition {
    pub column: String,
    pub operator: String,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub value2: Option<Value>,
    #[serde(default)]
    pub case_sensitive: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterRowsConfig {
    #[serde(default)]
    pub logic: Option<String>,
    #[serde(default)]
    pub conditions: Vec<FilterCondition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleRowsConfig {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub count: Option<usize>,
    #[serde(default)]
    pub fraction: Option<f64>,
    #[serde(default)]
    pub stratify_column: Option<String>,
    #[serde(default)]
    pub strata_columns: Vec<String>,
    #[serde(default)]
    pub allocation: Option<String>,
    #[serde(default)]
    pub min_per_stratum: Option<bool>,
    #[serde(default)]
    pub missing_strategy: Option<String>,
    #[serde(default)]
    pub insufficient_strategy: Option<String>,
    #[serde(default)]
    pub replace: Option<bool>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub keep_order: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppendDatasetsConfig {
    #[serde(default)]
    pub align_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JoinDatasetsConfig {
    #[serde(default)]
    pub join_type: Option<String>,
    #[serde(default)]
    pub key_mode: Option<String>,
    #[serde(default)]
    pub left_keys: Vec<String>,
    #[serde(default)]
    pub right_keys: Vec<String>,
    #[serde(default)]
    pub include_join_indicator: Option<bool>,
    #[serde(default)]
    pub indicator_column_name: Option<String>,
    #[serde(default)]
    pub duplicate_key_strategy: Option<String>,
    #[serde(default)]
    pub column_conflict: Option<String>,
    #[serde(default)]
    pub left_suffix: Option<String>,
    #[serde(default)]
    pub right_suffix: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingRequest {
    pub operation: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessingSummary {
    pub operation: String,
    pub before_rows: usize,
    pub after_rows: usize,
    pub columns_used: usize,
    pub affected_cells: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_columns: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after_columns: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affected_rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affected_columns: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProcessingResult {
    pub preview_columns: Vec<ColumnData>,
    pub summary: ProcessingSummary,
    pub warnings: Vec<String>,
    pub diagnostics: Value,
}

impl ProcessingSummary {
    pub fn new(
        operation: &str,
        before_rows: usize,
        after_rows: usize,
        columns_used: usize,
        affected_cells: usize,
    ) -> Self {
        Self {
            operation: operation.to_string(),
            before_rows,
            after_rows,
            columns_used,
            affected_cells,
            before_columns: None,
            after_columns: None,
            affected_rows: None,
            affected_columns: None,
        }
    }
}
