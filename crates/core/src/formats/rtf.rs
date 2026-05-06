use serde::{Deserialize, Serialize};

use crate::compiler::{CompiledTableContract, TableSpec};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RtfExportPlan {
    pub format: String,
    pub table_id: String,
    pub planned_row_members: usize,
    pub planned_column_members: usize,
    pub planned_projection_slots: usize,
}

pub fn adapt_rtf(table_spec: &TableSpec, contract: &CompiledTableContract) -> RtfExportPlan {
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

    RtfExportPlan {
        format: "rtf".to_string(),
        table_id: table_spec.table_id.clone(),
        planned_row_members,
        planned_column_members,
        planned_projection_slots,
    }
}
