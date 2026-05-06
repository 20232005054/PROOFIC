use serde::{Deserialize, Serialize};

use crate::provenance::ProvenanceIndex;
use crate::render::layout_graph::TableLayoutGraph;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SummaryContextItem {
    pub label: String,
    pub value: String,
    pub provenance_key: String,
}

// ShellSpec 是执行前的正式壳对象。
// 它保留表结构和 provenance 钩子，但不要求当前已经绑定最终统计值。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellSpec {
    pub shell_id: String,
    pub table_id: String,
    pub title: String,
    pub dataset_name: String,
    pub group_by: String,
    pub grain: String,
    pub context_items: Vec<SummaryContextItem>,
    pub layout_graph: TableLayoutGraph,
    pub provenance_index: ProvenanceIndex,
}
