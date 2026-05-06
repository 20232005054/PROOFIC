use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::compiler::AxisMemberResolution;
use crate::compiler::CompiledContrastProjectionSlot;
use crate::provenance::CellProvenance;

use super::shape_reconciliation::ShapeReconciliation;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundCellValue {
    pub cell_id: String,
    pub text: String,
    pub result_key: String,
    pub provenance: CellProvenance,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultBindingSpec {
    pub shell_id: String,
    pub bindings: BTreeMap<String, BoundCellValue>,
    pub member_contract: BindingMemberContract,
    pub projection_contract: Option<BindingProjectionContract>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingMemberContract {
    pub planned_members: AxisMemberResolution,
    pub actual_members: AxisMemberResolution,
    pub reconciliation: ShapeReconciliation,
}

// contrast/model 这类结果表除了成员对账，还需要把 report 派生出的 projection slot
// 当成正式合同带到 binding/export，避免导出器再临时猜“这一列是 estimate 还是 estimate+ci”。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingProjectionContract {
    pub planned_slots: Vec<BindingProjectionSlot>,
    pub actual_slots: Vec<BindingProjectionSlot>,
    pub reconciliation: ShapeReconciliation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BindingProjectionSlot {
    pub key: String,
    pub label: String,
    pub field_keys: Vec<String>,
    pub render_mode: String,
}

impl From<&CompiledContrastProjectionSlot> for BindingProjectionSlot {
    fn from(slot: &CompiledContrastProjectionSlot) -> Self {
        Self {
            key: slot.key.clone(),
            label: slot.label.clone(),
            field_keys: slot.field_keys.clone(),
            render_mode: format!("{:?}", slot.render_mode),
        }
    }
}
