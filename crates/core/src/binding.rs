pub mod cell_binding;
pub mod result_binding;
pub mod scope_mapping;
pub mod shape_reconciliation;

pub use result_binding::{
    BindingMemberContract, BindingProjectionContract, BindingProjectionSlot, BoundCellValue,
    ResultBindingSpec,
};
pub use shape_reconciliation::{
    reconcile_shape, MemberDiff, ReconciliationStatus, ShapeReconciliation,
};

#[derive(Debug, Clone)]
pub struct CellBinding {
    pub cell_id: String,
    pub result_key: String,
}
