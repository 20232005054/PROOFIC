//! TableOut 新主线核心。
//!
//! 这里放 TableOut DSL、CanonicalTable、projection 和 plugin 绑定。
//! 浏览器导出必须放到 `tableout-wasm`，不要在 core 中写 wasm API。

pub mod bound_table;
pub mod canonical;
pub mod compiler;
pub mod dsl;
pub mod metric_format;
pub mod plugins;
pub mod profile;
pub mod registry;

pub use bound_table::{
    bind_table, BoundTableBodyRowV1, BoundTableCellAlignmentV1, BoundTableCellStatus,
    BoundTableCellV1, BoundTableDisplayV1, BoundTableKindV1, BoundTableRowHeaderLayoutV1,
    BoundTableV1,
};
pub use canonical::{
    CanonicalListingSpec, CanonicalTable, ListingColumnSpec, ListingSortDirection, ListingSortSpec,
};
pub use compiler::{compile_table_block, TableCompileRequest, TableCompileResponse};
pub use dsl::TableDslDocument;
pub use metric_format::{
    format_metric_atom, metric_format_spec, MetricFormatKind, MetricFormatSpec,
};
pub use profile::{
    DatasetProfile, LevelPathMemberProfile, LevelPathProfile, LevelProfile, VariableProfile,
    VariableProfileRole, VariableValueType,
};
