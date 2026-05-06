pub mod audit;
pub mod binding;
pub mod compiler;
pub mod domain;
pub mod dsl;
pub mod execution;
pub mod formats;
pub mod grammar;
pub mod intent;
pub mod policy;
pub mod profiling;
pub mod provenance;
pub mod render;
pub mod semantics;
pub mod templates;

pub use audit::AuditPackage;
pub use binding::{
    reconcile_shape, BindingMemberContract, BindingProjectionContract, BindingProjectionSlot,
    BoundCellValue, CellBinding, MemberDiff, ReconciliationStatus, ResultBindingSpec,
    ShapeReconciliation,
};
pub use compiler::{
    apply_authoring_mutation, apply_authoring_mutation_and_compile,
    dsl_compiler::{compile_dsl, CompileDslRequest, CompileDslResponse},
    resolve_axis_members, ApplyAuthoringMutationCompileRequest,
    ApplyAuthoringMutationCompileResponse, ApplyAuthoringMutationRequest,
    ApplyAuthoringMutationResponse, AuthoringBindingSnapshot, AuthoringBlockKind,
    AuthoringCompileContext, AuthoringMutationAction, AxisMember, AxisMemberResolution,
    CompileDslAuthoringSnapshot, CompiledContrastContract, CompiledContrastGroupMember,
    CompiledContrastMethodFamily, CompiledContrastPluginBindingHint,
    CompiledContrastProjectionSlot, CompiledContrastRenderMode, CompiledSummaryContract,
    CompiledTableContract, ContrastAuthoringSnapshot, ShellSpec, SummaryAuthoringSnapshot,
    TablePlan, TableSpec,
};
pub use domain::TableIntentKind;
pub use dsl::{parse_document as parse_dsl_document, Diagnostic as DslDiagnostic};
pub use execution::builtin_registry::{
    resolve_builtin_executable_descriptor, ExecutionRegistrationDescriptor, ExecutionRouteKind,
    RegistrationSourceKind,
};
pub use execution::contrast_executor::{
    build_contrast_execution_plan, build_contrast_table_spec, ContrastBoundResultTable,
    ContrastExecutionPlan, ContrastExecutionRequest,
};
pub use execution::contrast_provider_contract::{ContrastProviderInput, ContrastProviderOutput};
pub use execution::contrast_provider_registry::{
    execute_builtin_contrast_provider, resolve_contrast_provider_entry,
    ContrastProviderRegistryEntry, ContrastProviderRouteKind,
};
pub use execution::plugin_executor::{
    build_contrast_plugin_execution_plan, build_plugin_execution_plan, describe_plugin_capability,
    resolve_report_projection, ContrastPluginExecutionRequest, PluginBlockKind,
    PluginCapabilityDescriptor, PluginDimensionMember, PluginExecutionPlan, PluginExecutionRequest,
    PluginFamily, PluginInputBinding, PluginInputControl, PluginInputRole, PluginInputSourceKind,
    PluginOutputDimension, PluginOutputSchema, PluginOutputSemanticRole, PluginParameterControl,
    PluginParameterValueType, PluginPlanReadiness, PluginProjectionRenderMode,
    PluginProjectionSlot, PluginReportItemCapability, PluginReportItemKind, PluginSelectionMode,
    PluginValueField, PluginValueFieldRole, PluginValueSourceKind,
};
pub use intent::normalized_contrast_intent::NormalizedContrastIntent;
pub use intent::normalized_summary_intent::NormalizedSummaryIntent;
pub use profiling::{
    apply_override_patch, build_profile_review_packet, profile_dataset,
    suggestions_to_override_patch, ProfileDatasetCommand, ProfileDatasetResult, ProfileNotice,
    ProfileOverridePatch, ProfileReviewPacket, ProfileSampleRow, ProfileSuggestionBatch,
    StoredProfile,
};
pub use provenance::{
    BindingRef, CellProvenance, DatasetRef, DefaultResolutionStep, DslRef, ExecutionNode,
    LayoutDisplayRuleRef, LayoutNodeProvenance, ProvenanceIndex, RuleRefs, StructuralRef,
};
pub use render::html::{
    compile_shell, execute_and_bind, render_bound_table_html, render_html, render_shell_html,
    CompileShellRequest, CompileShellResponse, ExecuteBindingsRequest, RenderHtmlRequest,
    RenderHtmlResponse,
};
pub use render::layout_graph::{
    AxisForest, AxisForestBundle, AxisNode, AxisNodeRenderHints, AxisNodeSemantics,
    DisplayRuleSnapshot, FootnoteBinding, GridRegion, LayoutCell, LayoutCellRenderHints,
    LayoutRegionMap, TableLayoutGraph, ValueRef,
};
pub use render::preview_mode::PreviewMode;
pub use render::table_snapshot::{
    build_semantic_judge_packet, render_table_snapshot, render_table_snapshot_from_spec,
    RenderedBodyRowSnapshot, RenderedContextItemSnapshot, RenderedTableSemanticJudgePacket,
    RenderedTableSnapshot,
};
pub use semantics::controlled_terminology::{
    ProjectDatasetSemantics, ProjectMetadata, ProjectVariableMetadata,
};
pub use semantics::value_domain::{
    CategoryLevelProfile, DomainEvidence, DomainFocusItem, MetadataLevelEvidence,
    ObservedLevelEvidence, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
};
pub use templates::{
    get_summary_template_preset, SummaryTemplatePreset, SummaryTemplatePresetRegistry,
};
