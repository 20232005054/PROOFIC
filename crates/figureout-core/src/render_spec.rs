use report_shared::ExecutionFilter;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderSpec {
    pub title: Option<String>,
    pub stat: Option<String>,
    pub method: Option<String>,
    pub model_formula: Option<String>,
    pub term: Option<String>,
    pub x: Option<String>,
    pub y: Option<String>,
    pub series: Option<String>,
    pub color: Option<String>,
    pub response: Option<String>,
    pub reference: Option<String>,
    pub comparator: Option<String>,
    pub start: Option<String>,
    pub linetype: Option<String>,
    pub shape: Option<String>,
    pub size: Option<String>,
    pub alpha: Option<String>,
    pub jitter: Option<String>,
    pub event: Option<String>,
    pub overall: Option<String>,
    pub sort: Option<FigureSortSpec>,
    pub facet: Vec<String>,
    pub filters: Vec<ExecutionFilter>,
    pub panels: Vec<FigurePanelSpec>,
    pub layers: Vec<FigureLayerSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureSortSpec {
    pub field: String,
    pub direction: FigureSortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureSortDirection {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureLayerSpec {
    pub geom: String,
    pub stat: Option<String>,
    pub x: Option<String>,
    pub y: Option<String>,
    pub color: Option<String>,
    pub series: Option<String>,
    pub linetype: Option<String>,
    pub shape: Option<String>,
    pub size: Option<String>,
    pub alpha: Option<String>,
    pub jitter: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePanelSpec {
    pub kind: String,
    pub times: Vec<String>,
    pub columns: Vec<String>,
}
