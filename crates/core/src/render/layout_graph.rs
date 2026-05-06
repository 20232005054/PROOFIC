use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// TableLayoutGraph 是后端正式的版式中间层。
// HTML / RTF / Word 都应消费这份结构，而不是各自重新发明表头层级和 merged cell 规则。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableLayoutGraph {
    pub version: String,
    pub table_id: String,
    pub axes: AxisForestBundle,
    pub regions: LayoutRegionMap,
    pub grid: Vec<LayoutCell>,
    pub footnotes: Vec<FootnoteBinding>,
    pub display_rules: Vec<DisplayRuleSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisForestBundle {
    pub row: AxisForest,
    pub column: AxisForest,
    pub page: AxisForest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisForest {
    pub axis: String,
    pub root_ids: Vec<String>,
    pub nodes: BTreeMap<String, AxisNode>,
    pub leaf_ids: Vec<String>,
    pub max_depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisNode {
    pub id: String,
    pub axis: String,
    pub role: String,
    pub label: String,
    pub short_label: Option<String>,
    pub order: usize,
    pub depth: usize,
    pub parent_id: Option<String>,
    pub parent_chain: Vec<String>,
    pub child_ids: Vec<String>,
    pub sibling_key: String,
    pub lineage_key: String,
    pub leaf_span: usize,
    pub header_depth_span: usize,
    pub semantics: AxisNodeSemantics,
    pub render_hints: AxisNodeRenderHints,
    pub provenance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisNodeSemantics {
    pub variable: Option<String>,
    pub level: Option<String>,
    pub measure: Option<String>,
    pub statistic: Option<String>,
    pub unit: Option<String>,
    pub cohort_size: Option<usize>,
    pub cohort_size_mode: String,
    pub population_ref: Option<String>,
    pub visit_ref: Option<String>,
    pub semantic_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisNodeRenderHints {
    pub css_role: String,
    pub sticky: bool,
    pub emphasize: bool,
    pub indentation_level: Option<usize>,
    pub suppress_repeat_label: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutRegionMap {
    pub corner: GridRegion,
    pub column_header: GridRegion,
    pub row_header: GridRegion,
    pub body: GridRegion,
    pub footer: Option<GridRegion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridRegion {
    pub row_start: usize,
    pub row_end: usize,
    pub column_start: usize,
    pub column_end: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutCell {
    pub id: String,
    pub kind: String,
    pub region: String,
    pub grid_row: usize,
    pub grid_column: usize,
    pub rowspan: usize,
    pub colspan: usize,
    pub text: String,
    pub row_axis_path: Vec<String>,
    pub column_axis_path: Vec<String>,
    pub page_axis_path: Vec<String>,
    pub row_leaf_id: Option<String>,
    pub column_leaf_id: Option<String>,
    pub page_leaf_id: Option<String>,
    pub value_ref: Option<ValueRef>,
    pub render_hints: LayoutCellRenderHints,
    pub provenance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutCellRenderHints {
    pub css_class: Option<String>,
    pub text_align: String,
    pub clickable: bool,
    pub emphasize: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueRef {
    pub result_key: String,
    pub value_kind: String,
    pub formatter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FootnoteBinding {
    pub id: String,
    pub marker: String,
    pub text: String,
    pub anchor_cell_ids: Vec<String>,
    pub provenance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayRuleSnapshot {
    pub id: String,
    pub rule_kind: String,
    pub target_ids: Vec<String>,
    pub resolved_value: String,
    pub source: String,
}
