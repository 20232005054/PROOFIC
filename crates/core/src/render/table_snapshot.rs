use serde::{Deserialize, Serialize};

use crate::binding::ResultBindingSpec;
use crate::compiler::{ShellSpec, TableSpec};
use crate::provenance::ProvenanceIndex;
use crate::render::layout_graph::{GridRegion, LayoutCell, TableLayoutGraph, ValueRef};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenderedContextItemSnapshot {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenderedBodyRowSnapshot {
    pub row_headers: Vec<String>,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenderedTableSnapshot {
    pub table_id: String,
    pub title: String,
    pub dataset_name: String,
    pub block_kind: String,
    pub context: Vec<RenderedContextItemSnapshot>,
    pub column_header_layers: Vec<Vec<String>>,
    pub body_rows: Vec<RenderedBodyRowSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenderedTableSemanticJudgePacket {
    pub table_id: String,
    pub block_kind: String,
    pub rubric_version: String,
    pub dsl_source: String,
    pub expectation: String,
    pub snapshot: RenderedTableSnapshot,
}

pub fn render_table_snapshot_from_spec(table_spec: &TableSpec) -> RenderedTableSnapshot {
    render_table_snapshot(&table_spec.shell, &table_spec.bindings)
}

pub fn render_table_snapshot(
    shell: &ShellSpec,
    bindings: &ResultBindingSpec,
) -> RenderedTableSnapshot {
    let mut layout_graph = shell.layout_graph.clone();
    let mut provenance_index = shell.provenance_index.clone();
    apply_result_bindings_to_snapshot_graph(&mut layout_graph, &mut provenance_index, bindings);

    RenderedTableSnapshot {
        table_id: shell.table_id.clone(),
        title: shell.title.clone(),
        dataset_name: shell.dataset_name.clone(),
        block_kind: if shell.grain == "contrast" {
            "contrast".to_string()
        } else {
            "summary".to_string()
        },
        context: shell
            .context_items
            .iter()
            .map(|item| RenderedContextItemSnapshot {
                label: item.label.clone(),
                value: item.value.clone(),
            })
            .collect(),
        column_header_layers: build_region_matrix_rows(
            &layout_graph,
            &layout_graph.regions.column_header,
            0,
        ),
        body_rows: build_body_rows(&layout_graph),
    }
}

pub fn build_semantic_judge_packet(
    dsl_source: &str,
    expectation: &str,
    snapshot: &RenderedTableSnapshot,
) -> RenderedTableSemanticJudgePacket {
    RenderedTableSemanticJudgePacket {
        table_id: snapshot.table_id.clone(),
        block_kind: snapshot.block_kind.clone(),
        rubric_version: "rendered-table-semantic-judge-v1".to_string(),
        dsl_source: dsl_source.trim_end().to_string(),
        expectation: expectation.to_string(),
        snapshot: snapshot.clone(),
    }
}

fn apply_result_bindings_to_snapshot_graph(
    layout_graph: &mut TableLayoutGraph,
    provenance_index: &mut ProvenanceIndex,
    bindings: &ResultBindingSpec,
) {
    for cell in &mut layout_graph.grid {
        if let Some(bound_value) = bindings.bindings.get(&cell.provenance_id) {
            cell.text = bound_value.text.clone();
            cell.value_ref = Some(ValueRef {
                result_key: bound_value.result_key.clone(),
                value_kind: "analysis_value".to_string(),
                formatter: None,
            });
            provenance_index
                .cells
                .insert(bound_value.cell_id.clone(), bound_value.provenance.clone());
            provenance_index
                .value_cells
                .insert(bound_value.cell_id.clone(), bound_value.provenance.clone());
        }
    }
}

fn build_body_rows(graph: &TableLayoutGraph) -> Vec<RenderedBodyRowSnapshot> {
    let row_header_region = &graph.regions.row_header;
    let body_region = &graph.regions.body;

    (body_region.row_start..=body_region.row_end)
        .map(|grid_row| RenderedBodyRowSnapshot {
            row_headers: extract_region_row_values(graph, row_header_region, grid_row),
            values: extract_region_row_values(graph, body_region, grid_row),
        })
        .collect()
}

fn build_region_matrix_rows(
    graph: &TableLayoutGraph,
    region: &GridRegion,
    trim_leading_columns: usize,
) -> Vec<Vec<String>> {
    (region.row_start..=region.row_end)
        .map(|grid_row| {
            (region.column_start + trim_leading_columns..=region.column_end)
                .map(|grid_column| text_for_coordinate(&graph.grid, grid_row, grid_column))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn extract_region_row_values(
    graph: &TableLayoutGraph,
    region: &GridRegion,
    grid_row: usize,
) -> Vec<String> {
    (region.column_start..=region.column_end)
        .map(|grid_column| text_for_coordinate(&graph.grid, grid_row, grid_column))
        .collect()
}

fn text_for_coordinate(cells: &[LayoutCell], grid_row: usize, grid_column: usize) -> String {
    cells
        .iter()
        .find(|cell| covers(cell, grid_row, grid_column))
        .map(|cell| cell.text.clone())
        .unwrap_or_default()
}

fn covers(cell: &LayoutCell, grid_row: usize, grid_column: usize) -> bool {
    let row_end = cell.grid_row + cell.rowspan.saturating_sub(1);
    let column_end = cell.grid_column + cell.colspan.saturating_sub(1);
    (cell.grid_row..=row_end).contains(&grid_row)
        && (cell.grid_column..=column_end).contains(&grid_column)
}
