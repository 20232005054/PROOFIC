//! Report 系统共享合同。
//!
//! 这个 crate 只能放跨 TableOut / FigureOut / Report 都成立的稳定类型。
//! 不要在这里放具体 DSL AST、图表渲染细节或 UI 状态。

pub mod diagnostics;
pub mod execution_plan;
pub mod plugin_manifest;
pub mod result_atom;
pub mod source_span;

pub use diagnostics::{Diagnostic, DiagnosticSeverity};
pub use execution_plan::{
    manifest_only_loading, ComparisonContract, ComparisonStratifierContract, CovariateAtSource,
    DesignRowKind, DesignRowProvenanceContract, ExecutionFilter, ExecutionFilterOperator,
    ExecutionNode, ExecutionPlan, ExecutionResultContract, ExecutionScope, LsMeanAtContract,
    LsMeanCovariateAtContract, LsMeanCovariateAtStrategy, LsMeanRequestContract,
    MissingPairStrategy, MmrmDesignContract, ModelCodingContract, ModelCodingScheme,
    ModelDesignContract, ModelLevelContract, ModelPredictorContract, ModelPredictorKind,
    ModelReferenceSource, ModelTermContract, ModelTermFactorContract, ModelTermRole,
    PairedDifferenceDirection, PairedValueMode, PairedWithinSubjectContract,
    ResponseVisitPolicyContract, ResponseVisitPolicyMode, SafetyOverviewRuleContract,
};
pub use plugin_manifest::{
    ExecutionLocation, LoadingHint, PluginFamily, PluginManifest, PluginRuntimeKind,
};
pub use result_atom::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomComponent, ResultAtomDimension,
    ResultFamilyKind,
};
pub use source_span::{SourceRange, SourceSpan};
