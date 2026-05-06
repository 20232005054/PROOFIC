use serde::{Deserialize, Serialize};

use crate::compiler::{CompiledTableContract, TableSpec};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocxExportPlan {
    pub format: String,
    pub table_id: String,
    pub planned_row_members: usize,
    pub planned_column_members: usize,
    pub planned_projection_slots: usize,
    pub bound_value_count: usize,
}

pub fn adapt_docx(table_spec: &TableSpec, contract: &CompiledTableContract) -> DocxExportPlan {
    let (planned_row_members, planned_column_members, planned_projection_slots) = match contract {
        CompiledTableContract::Summary(summary) => (
            summary.axis_resolution.row_members.len(),
            summary.axis_resolution.column_members.len(),
            0,
        ),
        CompiledTableContract::Contrast(contrast) => (
            contrast.row_axis_resolution.row_members.len(),
            contrast.column_axis_resolution.column_members.len(),
            contrast.projection_slots.len(),
        ),
    };

    DocxExportPlan {
        format: "docx".to_string(),
        table_id: table_spec.table_id.clone(),
        planned_row_members,
        planned_column_members,
        planned_projection_slots,
        bound_value_count: table_spec.bindings.bindings.len(),
    }
}
