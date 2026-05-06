pub mod cell_provenance;
pub mod provenance_graph;
pub mod provenance_summary;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CellProvenance {
    pub cell_id: String,
    pub result_key: String,
    pub dsl_ref: DslRef,
    pub dataset_ref: DatasetRef,
    pub filter_refs: Vec<FilterRef>,
    pub variable_refs: Vec<String>,
    pub rule_refs: RuleRefs,
    pub binding_ref: BindingRef,
    pub default_resolution_trace: Vec<DefaultResolutionStep>,
    pub execution_nodes: Vec<ExecutionNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNodeProvenance {
    pub id: String,
    pub object_kind: String,
    pub axis: Option<String>,
    pub role: String,
    pub dsl_ref: DslRef,
    pub dataset_ref: DatasetRef,
    pub filter_refs: Vec<FilterRef>,
    pub structural_ref: StructuralRef,
    pub display_rules: Vec<LayoutDisplayRuleRef>,
    pub execution_nodes: Vec<ExecutionNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DslRef {
    pub document_id: String,
    pub statement_refs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetRef {
    pub dataset_name: String,
    pub subset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterRef {
    pub source_kind: String,
    pub expression: String,
    pub statement_ref: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleRefs {
    pub summary_kind: String,
    pub metrics: Vec<String>,
    pub compare: Option<String>,
    pub rule_origin: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingRef {
    pub row_path: Vec<String>,
    pub column_path: Vec<String>,
    pub page_path: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultResolutionStep {
    pub field: String,
    pub resolved_value: String,
    pub origin: String,
    pub reason: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionNode {
    pub node_id: String,
    pub stage: String,
    pub label: String,
    pub engine: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuralRef {
    pub node_id: Option<String>,
    pub parent_id: Option<String>,
    pub parent_chain: Vec<String>,
    pub lineage_key: Option<String>,
    pub row_axis_path: Vec<String>,
    pub column_axis_path: Vec<String>,
    pub page_axis_path: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDisplayRuleRef {
    pub rule_kind: String,
    pub target_ids: Vec<String>,
    pub resolved_value: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProvenanceIndex {
    pub cells: BTreeMap<String, CellProvenance>,
    pub value_cells: BTreeMap<String, CellProvenance>,
    pub layout_nodes: BTreeMap<String, LayoutNodeProvenance>,
}
