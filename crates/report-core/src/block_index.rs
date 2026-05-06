use report_shared::{Diagnostic, SourceSpan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockEngine {
    TableOut,
    FigureOut,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportBlock {
    pub block_id: String,
    pub engine: BlockEngine,
    pub info: String,
    pub source: String,
    pub span: SourceSpan,
    pub generated_id: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockIndex {
    pub blocks: Vec<ReportBlock>,
    pub diagnostics: Vec<Diagnostic>,
}
