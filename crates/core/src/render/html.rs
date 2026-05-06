use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use csv::ReaderBuilder;
use serde::{Deserialize, Serialize};

use crate::binding::{reconcile_shape, BindingMemberContract, BoundCellValue, ResultBindingSpec};
use crate::compiler::dsl_compiler::{compile_dsl, CompileDslRequest, CompileDslResponse};
use crate::compiler::shell_spec::SummaryContextItem;
use crate::compiler::{AxisMember, AxisMemberResolution, CompiledSummaryContract, ShellSpec};
use crate::dsl::ast::{ComparisonOp, FilterExpr, LiteralValue, LogicalOp, ShowItem};
use crate::dsl::normalize::ValueOrigin;
use crate::execution::contrast_executor::{
    build_contrast_table_spec, build_contrast_table_spec_group, ContrastExecutionRequest,
};
use crate::execution::stat_kernel::describe_numeric_values;
use crate::execution::summary_compare_kernel::{
    compare_categorical_two_group, compare_continuous_two_group, compare_ordinal_two_group,
    CategoricalAutoRuleSettings, ContinuousAutoRuleSettings,
};
use crate::intent::common::{FilterExprWithOrigin, FilterSourceKind, MetricRef};
use crate::intent::normalized_summary_intent::{AxisLayerSpec, AxisSpec, NormalizedSummaryIntent};
use crate::provenance::{
    BindingRef, CellProvenance, DatasetRef, DefaultResolutionStep, DslRef, ExecutionNode,
    FilterRef, LayoutDisplayRuleRef, LayoutNodeProvenance, ProvenanceIndex, RuleRefs,
    StructuralRef,
};
use crate::render::layout_graph::{
    AxisForest, AxisForestBundle, AxisNode, AxisNodeRenderHints, AxisNodeSemantics,
    DisplayRuleSnapshot, FootnoteBinding, GridRegion, LayoutCell, LayoutCellRenderHints,
    LayoutRegionMap, TableLayoutGraph, ValueRef,
};
use crate::render::preview_mode::PreviewMode;
use crate::semantics::dataset_semantics::DatasetSemanticProfile;
use crate::semantics::variable_catalog::VariableCatalogEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderHtmlRequest {
    pub compile_request: CompileDslRequest,
    #[serde(default)]
    pub compile_response: Option<CompileDslResponse>,
    #[serde(default)]
    pub active_block_index: Option<usize>,
    pub dataset_semantic_profile: DatasetSemanticProfile,
    pub csv_text: String,
    #[serde(default)]
    pub preview_mode: PreviewMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderHtmlResponse {
    pub html: String,
    pub diagnostics: Vec<String>,
    pub layout_graph: TableLayoutGraph,
    pub provenance_index: ProvenanceIndex,
    pub preview_mode: PreviewMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileShellRequest {
    pub compile_request: CompileDslRequest,
    pub dataset_semantic_profile: DatasetSemanticProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompileShellResponse {
    pub shell: ShellSpec,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecuteBindingsRequest {
    pub compile_request: CompileDslRequest,
    pub dataset_semantic_profile: DatasetSemanticProfile,
    pub csv_text: String,
}

#[derive(Debug, Clone)]
struct SummaryColumn {
    label: String,
    level: Option<String>,
    path_segments: Vec<AxisPathSegment>,
    rows: Vec<RowRef>,
}

#[derive(Debug, Clone)]
struct SummaryValueCell {
    cell_id: String,
    text: String,
    result_key: String,
    provenance: CellProvenance,
}

#[derive(Debug, Clone)]
struct SummaryCompareColumn {
    key: String,
    label: String,
    path_segments: Vec<AxisPathSegment>,
}

#[derive(Debug, Clone)]
struct SummaryCompareRenderResult {
    statistic_label: String,
    statistic_value: String,
    p_value: String,
    method_name: String,
}

#[derive(Debug, Clone)]
struct AxisPathSegment {
    id: String,
    role: String,
    label: String,
    lineage_key: String,
    semantics: AxisNodeSemantics,
    render_hints: AxisNodeRenderHints,
}

#[derive(Debug, Clone)]
struct ColumnPathLeafSpec {
    id: String,
    role: String,
    label: String,
    lineage_key: String,
    level: Option<String>,
    statistic: Option<String>,
    cohort_size: Option<usize>,
    cohort_size_mode: String,
    semantic_tags: Vec<String>,
}

#[derive(Debug, Clone)]
struct AxisPathBuilder {
    segments: Vec<AxisPathSegment>,
}

impl AxisPathBuilder {
    fn new() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    fn push_segment(
        mut self,
        id: String,
        role: &str,
        label: String,
        lineage_key: String,
        semantics: AxisNodeSemantics,
        render_hints: AxisNodeRenderHints,
    ) -> Self {
        self.segments.push(AxisPathSegment {
            id,
            role: role.to_string(),
            label,
            lineage_key,
            semantics,
            render_hints,
        });
        self
    }

    fn into_segments(self) -> Vec<AxisPathSegment> {
        self.segments
    }
}

#[derive(Debug, Clone)]
struct SummaryBodyRow {
    path_segments: Vec<AxisPathSegment>,
    cells: Vec<Option<SummaryValueCell>>,
    compare_cells: Vec<Option<SummaryValueCell>>,
}

#[derive(Debug, Clone)]
struct SummaryTableView {
    table_id: String,
    title: String,
    dataset_name: String,
    group_by: String,
    grain: String,
    context_items: Vec<SummaryContextItem>,
    layout_graph: TableLayoutGraph,
    provenance_index: ProvenanceIndex,
}

fn summary_group_by_name(intent: &NormalizedSummaryIntent) -> Option<&str> {
    intent
        .group_by
        .as_ref()
        .map(|group_by| group_by.value.as_str())
}

fn summary_view_group_by_value(intent: &NormalizedSummaryIntent) -> String {
    summary_group_by_name(intent).unwrap_or("-").to_string()
}

fn summary_provenance_variables(
    intent: &NormalizedSummaryIntent,
    mut variables: Vec<String>,
) -> Vec<String> {
    if let Some(group_by) = &intent.group_by {
        variables.push(group_by.value.clone());
    }
    variables
}

fn summary_view_into_shell(view: SummaryTableView) -> ShellSpec {
    ShellSpec {
        shell_id: format!("shell.{}", view.table_id),
        table_id: view.table_id,
        title: view.title,
        dataset_name: view.dataset_name,
        group_by: view.group_by,
        grain: view.grain,
        context_items: view.context_items,
        layout_graph: view.layout_graph,
        provenance_index: view.provenance_index,
    }
}

fn first_summary_contract<'a>(
    compiled: &'a crate::compiler::dsl_compiler::CompileDslResponse,
    active_block_index: Option<usize>,
) -> Option<&'a CompiledSummaryContract> {
    match active_block_index {
        Some(block_index) => compiled
            .summary_contracts
            .iter()
            .find(|contract| contract.block_index == block_index)
            .or_else(|| compiled.summary_contracts.first()),
        None => compiled.summary_contracts.first(),
    }
}

fn requested_active_block_index(request: &RenderHtmlRequest) -> Option<usize> {
    request.active_block_index.or(request
        .compile_response
        .as_ref()?
        .authoring
        .active_block_index)
}

fn selected_contrast_contracts<'a>(
    compiled: &'a crate::compiler::dsl_compiler::CompileDslResponse,
    active_block_index: Option<usize>,
) -> Vec<&'a crate::compiler::dsl_compiler::CompiledContrastContract> {
    match active_block_index {
        Some(block_index) => {
            let selected = compiled
                .contrast_contracts
                .iter()
                .filter(|contract| contract.block_index == block_index)
                .collect::<Vec<_>>();
            if selected.is_empty() {
                compiled.contrast_contracts.iter().collect()
            } else {
                selected
            }
        }
        None => compiled.contrast_contracts.iter().collect(),
    }
}

fn shell_without_bound_values(shell: &ShellSpec) -> ShellSpec {
    let mut layout_graph = shell.layout_graph.clone();
    for cell in &mut layout_graph.grid {
        if cell.value_ref.is_some() {
            if shell.grain == "contrast" {
                cell.text = contrast_shell_placeholder_for_cell(cell);
            } else {
                cell.text.clear();
            }
        }
    }

    ShellSpec {
        shell_id: shell.shell_id.clone(),
        table_id: shell.table_id.clone(),
        title: shell.title.clone(),
        dataset_name: shell.dataset_name.clone(),
        group_by: shell.group_by.clone(),
        grain: shell.grain.clone(),
        context_items: shell.context_items.clone(),
        layout_graph,
        provenance_index: shell.provenance_index.clone(),
    }
}

fn contrast_shell_placeholder_for_cell(cell: &LayoutCell) -> String {
    let Some(column_leaf_id) = cell.column_leaf_id.as_deref() else {
        return "XX".to_string();
    };

    let slot_key = column_leaf_id.rsplit('.').next().unwrap_or(column_leaf_id);

    // contrast shell 占位要和 projection slot 对齐，这样 shell/final 两态的列语义保持同源。
    // 这里不做前端补值，仍由后端按 slot 语义规划占位文本。
    match slot_key {
        "estimate_ref" | "estimate_cmp" => "XX.X [XX.X, XX.X]".to_string(),
        "estimate" | "difference" | "ratio" | "test_statistic" | "standard_error" | "margin"
        | "margin_lower" | "margin_upper" => "XX.X".to_string(),
        "ci" | "ci95" => "[XX.X, XX.X]".to_string(),
        "p_value" => "0.XXXX".to_string(),
        "method" => "XXX".to_string(),
        "decision" => "Pending".to_string(),
        "n_ref" | "n_cmp" | "count" => "XX".to_string(),
        _ => "XX".to_string(),
    }
}

fn shell_from_value_view(view: &SummaryTableView) -> ShellSpec {
    let mut layout_graph = view.layout_graph.clone();
    for cell in &mut layout_graph.grid {
        if cell.value_ref.is_some() {
            cell.text.clear();
        }
    }

    ShellSpec {
        shell_id: format!("shell.{}", view.table_id),
        table_id: view.table_id.clone(),
        title: view.title.clone(),
        dataset_name: view.dataset_name.clone(),
        group_by: view.group_by.clone(),
        grain: view.grain.clone(),
        context_items: view.context_items.clone(),
        layout_graph,
        provenance_index: view.provenance_index.clone(),
    }
}

type RowRef = BTreeMap<String, String>;

// HTML 渲染层现在先构建正式 layout graph，再把 graph 投影成 HTML。
// 这样 HTML 预览仍然保留，但后续 RTF / Word 可以复用同一份版式语义。
pub fn render_html(request: &RenderHtmlRequest) -> RenderHtmlResponse {
    let compiled = resolved_compile_response(request);
    let active_block_index = requested_active_block_index(request);

    match request.preview_mode {
        PreviewMode::Shell => {
            let compiled_shell =
                compile_shell_from_compiled(request, &compiled, active_block_index);
            let mut response = render_shell_html(&compiled_shell.shell);
            response.diagnostics = compiled_shell.diagnostics;
            response
        }
        PreviewMode::Final => {
            let mut diagnostics = compiled
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.message.clone())
                .collect::<Vec<_>>();

            let mut response = if first_summary_contract(&compiled, active_block_index).is_some() {
                let execute_request = ExecuteBindingsRequest {
                    compile_request: request.compile_request.clone(),
                    dataset_semantic_profile: request.dataset_semantic_profile.clone(),
                    csv_text: request.csv_text.clone(),
                };
                let (view, planned_resolution, mut more_diagnostics) =
                    build_value_backed_summary_view(
                        &execute_request,
                        &compiled,
                        active_block_index,
                    );
                diagnostics.append(&mut more_diagnostics);

                let shell = if let Some(view) = &view {
                    shell_from_value_view(view)
                } else {
                    summary_view_into_shell(build_empty_summary_view(
                        &request.compile_request.dataset_name,
                        PreviewMode::Final,
                        requested_block_kind(&request.compile_request.source),
                    ))
                };
                let bindings =
                    if let (Some(view), Some(planned_members)) = (&view, planned_resolution) {
                        result_bindings_from_view(view, planned_members)
                    } else {
                        ResultBindingSpec {
                            shell_id: shell.shell_id.clone(),
                            bindings: BTreeMap::new(),
                            member_contract: empty_binding_member_contract(),
                            projection_contract: None,
                        }
                    };
                diagnostics.extend(bindings.member_contract.reconciliation.diagnostics.clone());
                if let Some(projection_contract) = &bindings.projection_contract {
                    diagnostics.extend(projection_contract.reconciliation.diagnostics.clone());
                }

                render_bound_table_html(&shell, &bindings)
            } else if !compiled.contrast_contracts.is_empty() {
                let active_contrast_contracts =
                    selected_contrast_contracts(&compiled, active_block_index);
                let table_spec = if active_contrast_contracts.len() == 1 {
                    build_contrast_table_spec(&ContrastExecutionRequest {
                        contract: active_contrast_contracts[0].clone(),
                        csv_text: Some(request.csv_text.clone()),
                    })
                } else {
                    build_contrast_table_spec_group(
                        &active_contrast_contracts
                            .into_iter()
                            .cloned()
                            .collect::<Vec<_>>(),
                        Some(request.csv_text.as_str()),
                    )
                };
                diagnostics.extend(
                    table_spec
                        .bindings
                        .member_contract
                        .reconciliation
                        .diagnostics
                        .clone(),
                );
                if let Some(projection_contract) = &table_spec.bindings.projection_contract {
                    diagnostics.extend(projection_contract.reconciliation.diagnostics.clone());
                }
                render_bound_table_html(&table_spec.shell, &table_spec.bindings)
            } else {
                render_bound_table_html(
                    &summary_view_into_shell(build_empty_summary_view(
                        &request.compile_request.dataset_name,
                        PreviewMode::Final,
                        requested_block_kind(&request.compile_request.source),
                    )),
                    &ResultBindingSpec {
                        shell_id: format!(
                            "shell.summary.{}",
                            slugify(&request.compile_request.dataset_name)
                        ),
                        bindings: BTreeMap::new(),
                        member_contract: empty_binding_member_contract(),
                        projection_contract: None,
                    },
                )
            };
            response.diagnostics = diagnostics;
            response.preview_mode = request.preview_mode;
            response
        }
    }
}

pub fn compile_shell(request: &CompileShellRequest) -> CompileShellResponse {
    let compiled = compile_dsl(&request.compile_request);
    compile_shell_with_compiled_response(request, &compiled, compiled.authoring.active_block_index)
}

fn compile_shell_from_compiled(
    request: &RenderHtmlRequest,
    compiled: &CompileDslResponse,
    active_block_index: Option<usize>,
) -> CompileShellResponse {
    compile_shell_with_compiled_response(
        &CompileShellRequest {
            compile_request: request.compile_request.clone(),
            dataset_semantic_profile: request.dataset_semantic_profile.clone(),
        },
        compiled,
        active_block_index,
    )
}

fn compile_shell_with_compiled_response(
    request: &CompileShellRequest,
    compiled: &CompileDslResponse,
    active_block_index: Option<usize>,
) -> CompileShellResponse {
    let mut diagnostics = compiled
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect::<Vec<_>>();

    let shell = if let Some(summary_contract) =
        first_summary_contract(&compiled, active_block_index)
    {
        diagnostics.extend(summary_contract.axis_resolution.diagnostics.clone());
        build_summary_shell_without_data(
            &summary_contract.intent,
            &request.compile_request.variable_catalog,
            &request.dataset_semantic_profile,
            &summary_contract.axis_resolution,
        )
    } else if !compiled.contrast_contracts.is_empty() {
        let active_contrast_contracts = selected_contrast_contracts(&compiled, active_block_index);
        let table_spec = if active_contrast_contracts.len() == 1 {
            build_contrast_table_spec(&ContrastExecutionRequest {
                contract: active_contrast_contracts[0].clone(),
                csv_text: None,
            })
        } else {
            build_contrast_table_spec_group(
                &active_contrast_contracts
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                None,
            )
        };
        shell_without_bound_values(&table_spec.shell)
    } else {
        summary_view_into_shell(build_empty_summary_view(
            &request.compile_request.dataset_name,
            PreviewMode::Shell,
            requested_block_kind(&request.compile_request.source),
        ))
    };

    CompileShellResponse { shell, diagnostics }
}

pub fn render_shell_html(shell: &ShellSpec) -> RenderHtmlResponse {
    RenderHtmlResponse {
        html: render_summary_section_html(shell),
        diagnostics: Vec::new(),
        layout_graph: shell.layout_graph.clone(),
        provenance_index: shell.provenance_index.clone(),
        preview_mode: PreviewMode::Shell,
    }
}

pub fn execute_and_bind(request: &ExecuteBindingsRequest) -> ResultBindingSpec {
    let compiled = compile_dsl(&request.compile_request);
    execute_and_bind_with_compiled(request, &compiled, compiled.authoring.active_block_index)
}

fn execute_and_bind_with_compiled(
    request: &ExecuteBindingsRequest,
    compiled: &CompileDslResponse,
    active_block_index: Option<usize>,
) -> ResultBindingSpec {
    if first_summary_contract(compiled, active_block_index).is_some() {
        let (view, planned_resolution, _) =
            build_value_backed_summary_view(request, compiled, active_block_index);
        if let (Some(view), Some(planned_members)) = (view, planned_resolution) {
            result_bindings_from_view(&view, planned_members)
        } else {
            ResultBindingSpec {
                shell_id: format!(
                    "shell.summary.{}",
                    slugify(&request.compile_request.dataset_name)
                ),
                bindings: BTreeMap::new(),
                member_contract: empty_binding_member_contract(),
                projection_contract: None,
            }
        }
    } else if !compiled.contrast_contracts.is_empty() {
        let active_contrast_contracts = selected_contrast_contracts(compiled, active_block_index);
        if active_contrast_contracts.len() == 1 {
            build_contrast_table_spec(&ContrastExecutionRequest {
                contract: active_contrast_contracts[0].clone(),
                csv_text: Some(request.csv_text.clone()),
            })
            .bindings
        } else {
            build_contrast_table_spec_group(
                &active_contrast_contracts
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>(),
                Some(request.csv_text.as_str()),
            )
            .bindings
        }
    } else {
        ResultBindingSpec {
            shell_id: format!(
                "shell.summary.{}",
                slugify(&request.compile_request.dataset_name)
            ),
            bindings: BTreeMap::new(),
            member_contract: empty_binding_member_contract(),
            projection_contract: None,
        }
    }
}

pub fn render_bound_table_html(
    shell: &ShellSpec,
    bindings: &ResultBindingSpec,
) -> RenderHtmlResponse {
    let mut layout_graph = shell.layout_graph.clone();
    let mut provenance_index = shell.provenance_index.clone();

    apply_result_bindings_to_layout_graph(&mut layout_graph, &mut provenance_index, bindings);

    let bound_shell = ShellSpec {
        shell_id: shell.shell_id.clone(),
        table_id: shell.table_id.clone(),
        title: shell.title.clone(),
        dataset_name: shell.dataset_name.clone(),
        group_by: shell.group_by.clone(),
        grain: shell.grain.clone(),
        context_items: shell.context_items.clone(),
        layout_graph: layout_graph.clone(),
        provenance_index: provenance_index.clone(),
    };

    RenderHtmlResponse {
        html: render_summary_section_html(&bound_shell),
        diagnostics: Vec::new(),
        layout_graph,
        provenance_index,
        preview_mode: PreviewMode::Final,
    }
}

fn build_value_backed_summary_view(
    request: &ExecuteBindingsRequest,
    compiled: &CompileDslResponse,
    active_block_index: Option<usize>,
) -> (
    Option<SummaryTableView>,
    Option<AxisMemberResolution>,
    Vec<String>,
) {
    let mut diagnostics = compiled
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.clone())
        .collect::<Vec<_>>();

    let (view, planned_resolution) =
        if let Some(summary_contract) = first_summary_contract(compiled, active_block_index) {
            diagnostics.extend(summary_contract.axis_resolution.diagnostics.clone());
            match parse_rows(&request.csv_text) {
                Ok(rows) => (
                    Some(build_summary_table_view(
                        &summary_contract.intent,
                        &request.compile_request.variable_catalog,
                        &request.dataset_semantic_profile,
                        &summary_contract.axis_resolution,
                        &rows,
                        &mut diagnostics,
                        PreviewMode::Final,
                    )),
                    Some(summary_contract.axis_resolution.clone()),
                ),
                Err(error) => {
                    diagnostics.push(error);
                    (None, None)
                }
            }
        } else {
            (None, None)
        };

    (view, planned_resolution, diagnostics)
}

fn resolved_compile_response(request: &RenderHtmlRequest) -> CompileDslResponse {
    request
        .compile_response
        .clone()
        .unwrap_or_else(|| compile_dsl(&request.compile_request))
}

fn build_summary_table_view(
    intent: &NormalizedSummaryIntent,
    variable_catalog: &[VariableCatalogEntry],
    dataset_semantic_profile: &DatasetSemanticProfile,
    axis_resolution: &AxisMemberResolution,
    rows: &[RowRef],
    diagnostics: &mut Vec<String>,
    _preview_mode: PreviewMode,
) -> SummaryTableView {
    let filtered_rows = apply_filters(rows, &intent.filters);
    let columns = build_columns(
        &filtered_rows,
        intent,
        &intent.show_policy.items,
        axis_resolution,
    );
    let body_rows = build_body_rows(
        intent,
        variable_catalog,
        &filtered_rows,
        &columns,
        axis_resolution,
        diagnostics,
    );
    let compare_columns = build_compare_columns(intent);

    let title = intent
        .title
        .value
        .clone()
        .unwrap_or_else(|| "Summary Table".to_string());

    let mut provenance_index = ProvenanceIndex::default();
    let layout_graph = build_layout_graph(
        intent,
        &title,
        &columns,
        &compare_columns,
        &body_rows,
        &mut provenance_index,
    );

    SummaryTableView {
        table_id: "summary.current".to_string(),
        title,
        dataset_name: intent.dataset.value.clone(),
        group_by: summary_view_group_by_value(intent),
        grain: dataset_semantic_profile.grain.clone(),
        context_items: build_summary_context_items(intent, dataset_semantic_profile),
        layout_graph,
        provenance_index,
    }
}

fn build_empty_summary_view(
    dataset_name: &str,
    preview_mode: PreviewMode,
    block_kind: &str,
) -> SummaryTableView {
    let is_contrast = block_kind == "contrast";
    SummaryTableView {
        table_id: "summary.empty".to_string(),
        title: format!(
            "{} Table ({})",
            if is_contrast { "Contrast" } else { "Summary" },
            preview_mode_label(preview_mode)
        ),
        dataset_name: dataset_name.to_string(),
        group_by: "-".to_string(),
        grain: "-".to_string(),
        context_items: vec![SummaryContextItem {
            label: if is_contrast {
                "Compare".to_string()
            } else {
                "By".to_string()
            },
            value: if is_contrast {
                "No contrast block compiled".to_string()
            } else {
                "-".to_string()
            },
            provenance_key: if is_contrast {
                "contrast.context.compare".to_string()
            } else {
                "summary.context.group_by".to_string()
            },
        }],
        layout_graph: build_empty_layout_graph(dataset_name, block_kind),
        provenance_index: ProvenanceIndex::default(),
    }
}

fn build_summary_shell_without_data(
    intent: &NormalizedSummaryIntent,
    variable_catalog: &[VariableCatalogEntry],
    dataset_semantic_profile: &DatasetSemanticProfile,
    axis_resolution: &AxisMemberResolution,
) -> ShellSpec {
    let columns = build_shell_columns_from_resolution(intent, axis_resolution);
    let body_rows =
        build_shell_body_rows_from_resolution(intent, variable_catalog, &columns, axis_resolution);
    let compare_columns = build_compare_columns(intent);

    let title = intent
        .title
        .value
        .clone()
        .unwrap_or_else(|| "Summary Table".to_string());

    let mut provenance_index = ProvenanceIndex::default();
    let layout_graph = build_layout_graph(
        intent,
        &title,
        &columns,
        &compare_columns,
        &body_rows,
        &mut provenance_index,
    );

    ShellSpec {
        shell_id: format!("shell.summary.{}", slugify(&title)),
        table_id: "summary.current".to_string(),
        title,
        dataset_name: intent.dataset.value.clone(),
        group_by: summary_view_group_by_value(intent),
        grain: dataset_semantic_profile.grain.clone(),
        context_items: build_summary_context_items(intent, dataset_semantic_profile),
        layout_graph,
        provenance_index,
    }
}

fn preview_mode_label(preview_mode: PreviewMode) -> &'static str {
    match preview_mode {
        PreviewMode::Shell => "shell",
        PreviewMode::Final => "final",
    }
}

fn build_empty_layout_graph(dataset_name: &str, block_kind: &str) -> TableLayoutGraph {
    let is_contrast = block_kind == "contrast";
    TableLayoutGraph {
        version: "table-layout-v1".to_string(),
        table_id: format!("summary.empty.{}", slugify(dataset_name)),
        axes: AxisForestBundle {
            row: empty_axis_forest("row"),
            column: empty_axis_forest("column"),
            page: empty_axis_forest("page"),
        },
        regions: LayoutRegionMap {
            corner: GridRegion {
                row_start: 0,
                row_end: 0,
                column_start: 0,
                column_end: 0,
            },
            column_header: GridRegion {
                row_start: 0,
                row_end: 0,
                column_start: 1,
                column_end: 1,
            },
            row_header: GridRegion {
                row_start: 1,
                row_end: 1,
                column_start: 0,
                column_end: 0,
            },
            body: GridRegion {
                row_start: 1,
                row_end: 1,
                column_start: 1,
                column_end: 1,
            },
            footer: None,
        },
        grid: vec![LayoutCell {
            id: "layout.empty.notice".to_string(),
            kind: "note".to_string(),
            region: "body".to_string(),
            grid_row: 1,
            grid_column: 1,
            rowspan: 1,
            colspan: 1,
            text: if is_contrast {
                format!("No contrast block compiled for dataset {dataset_name}.")
            } else {
                format!("No summary block compiled for dataset {dataset_name}.")
            },
            row_axis_path: Vec::new(),
            column_axis_path: Vec::new(),
            page_axis_path: Vec::new(),
            row_leaf_id: None,
            column_leaf_id: None,
            page_leaf_id: None,
            value_ref: None,
            render_hints: LayoutCellRenderHints {
                css_class: Some("empty-layout-note".to_string()),
                text_align: "left".to_string(),
                clickable: false,
                emphasize: false,
            },
            provenance_id: "layout.empty.notice".to_string(),
        }],
        footnotes: Vec::new(),
        display_rules: Vec::new(),
    }
}

fn requested_block_kind(source: &str) -> &'static str {
    if source.trim_start().starts_with("contrast ") {
        "contrast"
    } else {
        "summary"
    }
}

fn build_body_rows(
    intent: &NormalizedSummaryIntent,
    variable_catalog: &[VariableCatalogEntry],
    filtered_rows: &[&RowRef],
    columns: &[SummaryColumn],
    axis_resolution: &AxisMemberResolution,
    diagnostics: &mut Vec<String>,
) -> Vec<SummaryBodyRow> {
    let mut body_rows = Vec::new();
    append_special_rows(
        &mut body_rows,
        columns,
        filtered_rows,
        &intent.show_policy.items,
        intent,
    );

    for variable in &intent.variables {
        let analysis_type = variable_catalog
            .iter()
            .find(|entry| entry.name == variable.value)
            .and_then(|entry| entry.analysis_type.as_deref())
            .unwrap_or("Categorical");

        if analysis_type.eq_ignore_ascii_case("Continuous") {
            body_rows.push(render_continuous_row(
                &variable.value,
                columns,
                filtered_rows,
                &intent.stats_policy.continuous.value,
                intent.compare_policy.enabled,
                intent,
            ));
        } else {
            let categorical_rows = render_categorical_rows(
                &variable.value,
                columns,
                filtered_rows,
                if analysis_type.eq_ignore_ascii_case("Binary") {
                    &intent.stats_policy.binary.value
                } else {
                    &intent.stats_policy.categorical.value
                },
                intent.compare_policy.enabled,
                intent,
                axis_resolution,
            );

            if categorical_rows.is_empty() {
                diagnostics.push(format!(
                    "变量 `{}` 在当前过滤条件下没有可展示的分类水平。",
                    variable.value
                ));
            } else {
                body_rows.extend(categorical_rows);
            }
        }
    }

    body_rows
}

fn build_layout_graph(
    intent: &NormalizedSummaryIntent,
    title: &str,
    columns: &[SummaryColumn],
    compare_columns: &[SummaryCompareColumn],
    body_rows: &[SummaryBodyRow],
    provenance_index: &mut ProvenanceIndex,
) -> TableLayoutGraph {
    let mut grid = Vec::new();
    let mut display_rules = Vec::new();

    let dataset_ref = dataset_ref_for_intent(intent);
    let dsl_ref = DslRef {
        document_id: "dsl:summary:001".to_string(),
        statement_refs: build_statement_refs(intent),
    };
    let filter_refs = build_filter_refs(intent);
    let shared_execution_nodes = build_execution_nodes(intent, "layout.summary");
    let mut column_paths = columns
        .iter()
        .map(|column| column.path_segments.clone())
        .collect::<Vec<_>>();
    column_paths.extend(
        compare_columns
            .iter()
            .map(|column| column.path_segments.clone()),
    );
    let column_forest = build_axis_forest_from_paths("column", &column_paths);
    let row_paths = body_rows
        .iter()
        .map(|row| row.path_segments.clone())
        .collect::<Vec<_>>();
    let row_forest = build_axis_forest_from_paths("row", &row_paths);
    let column_header_depth = column_forest.max_depth.max(1);
    let row_header_depth = row_forest.max_depth.max(1);
    let column_leaf_order = index_map(&column_forest.leaf_ids);
    let row_leaf_order = index_map(&row_forest.leaf_ids);

    for node in column_forest.nodes.values() {
        insert_layout_provenance(
            provenance_index,
            build_axis_node_provenance(
                node,
                &dsl_ref,
                &dataset_ref,
                &filter_refs,
                &shared_execution_nodes,
                &display_rules,
            ),
        );
        if node.semantics.cohort_size.is_some() {
            display_rules.push(DisplayRuleSnapshot {
                id: format!("display.cohort.{}", node.id),
                rule_kind: "show_cohort_size".to_string(),
                target_ids: vec![node.id.clone()],
                resolved_value: node.semantics.cohort_size_mode.clone(),
                source: "summary.layout.column_header".to_string(),
            });
        }
    }
    for node in row_forest.nodes.values() {
        insert_layout_provenance(
            provenance_index,
            build_axis_node_provenance(
                node,
                &dsl_ref,
                &dataset_ref,
                &filter_refs,
                &shared_execution_nodes,
                &display_rules,
            ),
        );
    }

    let corner_provenance_id = "layout.corner.statistic".to_string();
    insert_layout_provenance(
        provenance_index,
        LayoutNodeProvenance {
            id: corner_provenance_id.clone(),
            object_kind: "layout_cell".to_string(),
            axis: None,
            role: "corner".to_string(),
            dsl_ref: dsl_ref.clone(),
            dataset_ref: dataset_ref.clone(),
            filter_refs: filter_refs.clone(),
            structural_ref: StructuralRef {
                node_id: None,
                parent_id: None,
                parent_chain: Vec::new(),
                lineage_key: Some("corner|statistic".to_string()),
                row_axis_path: Vec::new(),
                column_axis_path: Vec::new(),
                page_axis_path: Vec::new(),
            },
            display_rules: Vec::new(),
            execution_nodes: shared_execution_nodes.clone(),
        },
    );
    grid.push(LayoutCell {
        id: "layout.corner.statistic".to_string(),
        kind: "corner".to_string(),
        region: "corner".to_string(),
        grid_row: 0,
        grid_column: 0,
        rowspan: column_header_depth,
        colspan: row_header_depth,
        text: "Statistic".to_string(),
        row_axis_path: Vec::new(),
        column_axis_path: Vec::new(),
        page_axis_path: Vec::new(),
        row_leaf_id: None,
        column_leaf_id: None,
        page_leaf_id: None,
        value_ref: None,
        render_hints: LayoutCellRenderHints {
            css_class: Some("corner-cell".to_string()),
            text_align: "left".to_string(),
            clickable: true,
            emphasize: true,
        },
        provenance_id: corner_provenance_id,
    });

    grid.extend(build_column_header_layout_cells(
        &column_forest,
        &column_leaf_order,
        row_header_depth,
        &dsl_ref,
        &dataset_ref,
        &filter_refs,
        &shared_execution_nodes,
        provenance_index,
    ));

    let body_row_start = column_header_depth;
    grid.extend(build_row_stub_layout_cells(
        &row_forest,
        &row_leaf_order,
        body_row_start,
        row_header_depth,
        &dsl_ref,
        &dataset_ref,
        &filter_refs,
        &shared_execution_nodes,
        provenance_index,
    ));

    for (row_index, row) in body_rows.iter().enumerate() {
        let grid_row = body_row_start + row_index;
        let row_leaf_id = row.path_segments.last().map(|segment| segment.id.clone());
        let row_axis_path = row
            .path_segments
            .iter()
            .map(|segment| segment.id.clone())
            .collect::<Vec<_>>();

        for (column_index, cell) in row.cells.iter().enumerate() {
            let layout_cell = build_body_layout_cell(
                grid_row,
                row_header_depth + column_index,
                row_leaf_id.clone(),
                row_axis_path.clone(),
                columns
                    .get(column_index)
                    .map(|column| {
                        column
                            .path_segments
                            .iter()
                            .map(|segment| segment.id.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
                cell.clone(),
                provenance_index,
            );
            grid.push(layout_cell);
        }

        for (compare_index, compare_slot) in row.compare_cells.iter().enumerate() {
            let layout_cell = build_body_layout_cell(
                grid_row,
                row_header_depth + columns.len() + compare_index,
                row_leaf_id.clone(),
                row_axis_path.clone(),
                compare_columns
                    .get(compare_index)
                    .map(|column| {
                        column
                            .path_segments
                            .iter()
                            .map(|segment| segment.id.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default(),
                compare_slot.clone(),
                provenance_index,
            );
            grid.push(layout_cell);
        }
    }

    let body_column_end = row_header_depth + column_forest.leaf_ids.len().saturating_sub(1);
    let body_row_end = body_row_start + body_rows.len().saturating_sub(1);
    TableLayoutGraph {
        version: "table-layout-v1".to_string(),
        table_id: format!("summary.{}", slugify(title)),
        axes: AxisForestBundle {
            row: row_forest,
            column: column_forest,
            page: empty_axis_forest("page"),
        },
        regions: LayoutRegionMap {
            corner: GridRegion {
                row_start: 0,
                row_end: 0,
                column_start: 0,
                column_end: 0,
            },
            column_header: GridRegion {
                row_start: 0,
                row_end: column_header_depth.saturating_sub(1),
                column_start: row_header_depth,
                column_end: body_column_end.max(1),
            },
            row_header: GridRegion {
                row_start: body_row_start,
                row_end: body_row_end,
                column_start: 0,
                column_end: row_header_depth.saturating_sub(1),
            },
            body: GridRegion {
                row_start: body_row_start,
                row_end: body_row_end,
                column_start: row_header_depth,
                column_end: body_column_end.max(1),
            },
            footer: None,
        },
        grid,
        footnotes: Vec::<FootnoteBinding>::new(),
        display_rules,
    }
}

fn build_body_layout_cell(
    grid_row: usize,
    grid_column: usize,
    row_leaf_id: Option<String>,
    row_axis_path: Vec<String>,
    column_axis_path: Vec<String>,
    cell: Option<SummaryValueCell>,
    provenance_index: &mut ProvenanceIndex,
) -> LayoutCell {
    match cell {
        Some(cell) => {
            insert_value_provenance(provenance_index, cell.provenance.clone());
            LayoutCell {
                id: format!("layout.value.{}", cell.cell_id),
                kind: "data".to_string(),
                region: "body".to_string(),
                grid_row,
                grid_column,
                rowspan: 1,
                colspan: 1,
                text: cell.text.clone(),
                row_axis_path,
                column_axis_path,
                page_axis_path: Vec::new(),
                row_leaf_id,
                column_leaf_id: None,
                page_leaf_id: None,
                value_ref: Some(ValueRef {
                    result_key: cell.result_key.clone(),
                    value_kind: "analysis_value".to_string(),
                    formatter: None,
                }),
                render_hints: LayoutCellRenderHints {
                    css_class: None,
                    text_align: "left".to_string(),
                    clickable: true,
                    emphasize: false,
                },
                provenance_id: cell.cell_id,
            }
        }
        None => {
            let row_key = row_leaf_id
                .clone()
                .unwrap_or_else(|| "unknown-row".to_string());
            let provenance_id = format!("layout.cell.spacer.{}.{}", row_key, grid_column);
            insert_layout_provenance(
                provenance_index,
                LayoutNodeProvenance {
                    id: provenance_id.clone(),
                    object_kind: "layout_cell".to_string(),
                    axis: None,
                    role: "spacer".to_string(),
                    dsl_ref: DslRef {
                        document_id: "dsl:summary:001".to_string(),
                        statement_refs: Vec::new(),
                    },
                    dataset_ref: DatasetRef {
                        dataset_name: String::new(),
                        subset: None,
                    },
                    filter_refs: Vec::new(),
                    structural_ref: StructuralRef {
                        node_id: None,
                        parent_id: None,
                        parent_chain: row_axis_path
                            .iter()
                            .take(row_axis_path.len().saturating_sub(1))
                            .cloned()
                            .collect::<Vec<_>>(),
                        lineage_key: Some(format!("layout|spacer|{}|{}", row_key, grid_column)),
                        row_axis_path: row_axis_path.clone(),
                        column_axis_path: column_axis_path.clone(),
                        page_axis_path: Vec::new(),
                    },
                    display_rules: Vec::new(),
                    execution_nodes: Vec::new(),
                },
            );
            LayoutCell {
                id: provenance_id.clone(),
                kind: "spacer".to_string(),
                region: "body".to_string(),
                grid_row,
                grid_column,
                rowspan: 1,
                colspan: 1,
                text: String::new(),
                row_axis_path,
                column_axis_path,
                page_axis_path: Vec::new(),
                row_leaf_id,
                column_leaf_id: None,
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: None,
                    text_align: "left".to_string(),
                    clickable: false,
                    emphasize: false,
                },
                provenance_id,
            }
        }
    }
}

fn build_axis_forest_from_paths(axis: &str, paths: &[Vec<AxisPathSegment>]) -> AxisForest {
    let mut nodes = BTreeMap::new();
    let mut root_ids = Vec::new();
    let mut leaf_ids = Vec::new();
    let mut sibling_orders: BTreeMap<String, usize> = BTreeMap::new();

    for path in paths {
        let mut parent_id: Option<String> = None;
        let mut parent_chain = Vec::new();
        for (depth, segment) in path.iter().enumerate() {
            if !nodes.contains_key(&segment.id) {
                let sibling_scope = parent_id.clone().unwrap_or_else(|| format!("{axis}:root"));
                let order = sibling_orders.entry(sibling_scope).or_insert(0);
                nodes.insert(
                    segment.id.clone(),
                    AxisNode {
                        id: segment.id.clone(),
                        axis: axis.to_string(),
                        role: segment.role.clone(),
                        label: segment.label.clone(),
                        short_label: None,
                        order: *order,
                        depth,
                        parent_id: parent_id.clone(),
                        parent_chain: parent_chain.clone(),
                        child_ids: Vec::new(),
                        sibling_key: slugify(&segment.label),
                        lineage_key: segment.lineage_key.clone(),
                        leaf_span: 0,
                        header_depth_span: 1,
                        semantics: segment.semantics.clone(),
                        render_hints: segment.render_hints.clone(),
                        provenance_id: format!("layout.node.{}", segment.id),
                    },
                );
                *order += 1;
            }

            if let Some(parent) = parent_id.as_ref() {
                let parent_node = nodes.get_mut(parent).expect("parent node should exist");
                if !parent_node
                    .child_ids
                    .iter()
                    .any(|child| child == &segment.id)
                {
                    parent_node.child_ids.push(segment.id.clone());
                }
            } else if !root_ids.iter().any(|root| root == &segment.id) {
                root_ids.push(segment.id.clone());
            }

            parent_id = Some(segment.id.clone());
            parent_chain.push(segment.id.clone());
        }

        if let Some(last) = path.last() {
            leaf_ids.push(last.id.clone());
        }
    }

    leaf_ids.dedup();
    let max_depth = paths.iter().map(Vec::len).max().unwrap_or(0);
    for root_id in root_ids.clone() {
        compute_axis_node_spans(&root_id, max_depth, &mut nodes);
    }

    AxisForest {
        axis: axis.to_string(),
        root_ids,
        nodes,
        leaf_ids,
        max_depth,
    }
}

fn compute_axis_node_spans(
    node_id: &str,
    max_depth: usize,
    nodes: &mut BTreeMap<String, AxisNode>,
) -> usize {
    let child_ids = nodes
        .get(node_id)
        .map(|node| node.child_ids.clone())
        .unwrap_or_default();

    let leaf_span = if child_ids.is_empty() {
        1
    } else {
        child_ids
            .iter()
            .map(|child_id| compute_axis_node_spans(child_id, max_depth, nodes))
            .sum()
    };

    if let Some(node) = nodes.get_mut(node_id) {
        node.leaf_span = leaf_span;
        node.header_depth_span = if child_ids.is_empty() {
            max_depth.saturating_sub(node.depth)
        } else {
            1
        };
    }

    leaf_span
}

fn index_map(ids: &[String]) -> BTreeMap<String, usize> {
    ids.iter()
        .enumerate()
        .map(|(index, id)| (id.clone(), index))
        .collect()
}

// 列路径 builder 现在优先消费 normalized AxisSpec。
// 当前先把默认 spec 映射回现有 `group -> leaf` 结构，后续再继续放开 visit / arm / measure 多段组合。
fn build_summary_column_path(
    intent: &NormalizedSummaryIntent,
    leaf: ColumnPathLeafSpec,
) -> Vec<AxisPathSegment> {
    let mut builder =
        build_column_prefix_segments(&intent.column_axis_spec, summary_group_by_name(intent));
    builder = builder.push_segment(
        leaf.id,
        &leaf.role,
        leaf.label,
        leaf.lineage_key,
        AxisNodeSemantics {
            variable: resolve_primary_column_variable(
                &intent.column_axis_spec,
                summary_group_by_name(intent),
            ),
            level: leaf.level,
            measure: None,
            statistic: leaf.statistic,
            unit: None,
            cohort_size: leaf.cohort_size,
            cohort_size_mode: leaf.cohort_size_mode,
            population_ref: None,
            visit_ref: None,
            semantic_tags: leaf.semantic_tags,
        },
        AxisNodeRenderHints {
            css_role: "column-header".to_string(),
            sticky: false,
            emphasize: true,
            indentation_level: Some(intent.column_axis_spec.layers.len()),
            suppress_repeat_label: false,
        },
    );

    builder.into_segments()
}

fn build_column_prefix_segments(
    axis_spec: &AxisSpec,
    fallback_group_by: Option<&str>,
) -> AxisPathBuilder {
    let mut builder = AxisPathBuilder::new();
    let mut pushed_any = false;

    for (index, layer) in axis_spec.layers.iter().enumerate() {
        if let Some(segment) = build_column_prefix_segment(layer, index, fallback_group_by) {
            builder = builder.push_segment(
                segment.id,
                &segment.role,
                segment.label,
                segment.lineage_key,
                segment.semantics,
                segment.render_hints,
            );
            pushed_any = true;
        }
    }

    if pushed_any {
        builder
    } else if let Some(fallback_group_by) = fallback_group_by {
        let group_by_slug = slugify(fallback_group_by);
        builder.push_segment(
            format!("col.axis.group-by.{group_by_slug}"),
            "group",
            fallback_group_by.to_string(),
            format!("column|group_by:{group_by_slug}"),
            AxisNodeSemantics {
                variable: Some(fallback_group_by.to_string()),
                level: None,
                measure: None,
                statistic: None,
                unit: None,
                cohort_size: None,
                cohort_size_mode: "not_applicable".to_string(),
                population_ref: None,
                visit_ref: None,
                semantic_tags: vec!["group-root".to_string()],
            },
            AxisNodeRenderHints {
                css_role: "column-header".to_string(),
                sticky: false,
                emphasize: true,
                indentation_level: None,
                suppress_repeat_label: false,
            },
        )
    } else {
        builder
    }
}

fn build_column_prefix_segment(
    layer: &AxisLayerSpec,
    depth: usize,
    fallback_group_by: Option<&str>,
) -> Option<AxisPathSegment> {
    let variable_name = layer
        .variable
        .as_ref()
        .map(|variable| variable.value.as_str())
        .or(fallback_group_by)
        .unwrap_or("Overall");
    let variable_slug = slugify(variable_name);
    let role_slug = slugify(&layer.role);

    Some(AxisPathSegment {
        id: format!("col.axis.{role_slug}.{variable_slug}"),
        role: layer.role.clone(),
        label: variable_name.to_string(),
        lineage_key: format!("column|{role_slug}:{variable_slug}"),
        semantics: AxisNodeSemantics {
            variable: Some(variable_name.to_string()),
            level: None,
            measure: None,
            statistic: None,
            unit: None,
            cohort_size: None,
            cohort_size_mode: "not_applicable".to_string(),
            population_ref: None,
            visit_ref: None,
            semantic_tags: vec![format!("axis-layer:{}", layer.role)],
        },
        render_hints: AxisNodeRenderHints {
            css_role: "column-header".to_string(),
            sticky: false,
            emphasize: true,
            indentation_level: Some(depth),
            suppress_repeat_label: false,
        },
    })
}

fn resolve_primary_column_variable(
    axis_spec: &AxisSpec,
    fallback_group_by: Option<&str>,
) -> Option<String> {
    axis_spec
        .layers
        .iter()
        .find_map(|layer| {
            layer
                .variable
                .as_ref()
                .map(|variable| variable.value.clone())
        })
        .or_else(|| fallback_group_by.map(str::to_string))
}

fn build_variable_row_path(
    intent: &NormalizedSummaryIntent,
    variable_name: &str,
) -> Vec<AxisPathSegment> {
    let mut builder = build_row_prefix_segments(&intent.row_axis_spec, variable_name);
    if builder.segments.is_empty() {
        builder = builder.push_segment(
            format!("row.variable.{}", slugify(variable_name)),
            "variable",
            variable_name.to_string(),
            format!("row|variable:{}", slugify(variable_name)),
            AxisNodeSemantics {
                variable: Some(variable_name.to_string()),
                level: None,
                measure: None,
                statistic: Some("variable".to_string()),
                unit: None,
                cohort_size: None,
                cohort_size_mode: "not_applicable".to_string(),
                population_ref: None,
                visit_ref: None,
                semantic_tags: vec!["variable".to_string()],
            },
            AxisNodeRenderHints {
                css_role: "row-header".to_string(),
                sticky: false,
                emphasize: true,
                indentation_level: None,
                suppress_repeat_label: false,
            },
        );
    }

    builder.into_segments()
}

fn build_variable_level_row_path(
    intent: &NormalizedSummaryIntent,
    variable_name: &str,
    level: &str,
) -> Vec<AxisPathSegment> {
    let mut segments = build_variable_row_path(intent, variable_name);
    segments.push(AxisPathSegment {
        id: format!(
            "row.variable.{}.level.{}",
            slugify(variable_name),
            slugify(level)
        ),
        role: "level".to_string(),
        label: level.to_string(),
        lineage_key: format!(
            "row|variable:{}/level:{}",
            slugify(variable_name),
            slugify(level)
        ),
        semantics: AxisNodeSemantics {
            variable: Some(variable_name.to_string()),
            level: Some(level.to_string()),
            measure: None,
            statistic: Some("level".to_string()),
            unit: None,
            cohort_size: None,
            cohort_size_mode: "not_applicable".to_string(),
            population_ref: None,
            visit_ref: None,
            semantic_tags: vec!["level".to_string()],
        },
        render_hints: AxisNodeRenderHints {
            css_role: "row-header".to_string(),
            sticky: false,
            emphasize: false,
            indentation_level: Some(segments.len()),
            suppress_repeat_label: false,
        },
    });

    segments
}

fn build_row_prefix_segments(axis_spec: &AxisSpec, variable_name: &str) -> AxisPathBuilder {
    let mut builder = AxisPathBuilder::new();

    for (index, layer) in axis_spec.layers.iter().enumerate() {
        if let Some(segment) = build_row_prefix_segment(layer, index, variable_name) {
            builder = builder.push_segment(
                segment.id,
                &segment.role,
                segment.label,
                segment.lineage_key,
                segment.semantics,
                segment.render_hints,
            );
        }
    }

    builder
}

fn build_row_prefix_segment(
    layer: &AxisLayerSpec,
    depth: usize,
    variable_name: &str,
) -> Option<AxisPathSegment> {
    if layer.role != "variable" {
        return None;
    }

    Some(AxisPathSegment {
        id: format!("row.variable.{}", slugify(variable_name)),
        role: "variable".to_string(),
        label: variable_name.to_string(),
        lineage_key: format!("row|variable:{}", slugify(variable_name)),
        semantics: AxisNodeSemantics {
            variable: Some(variable_name.to_string()),
            level: None,
            measure: None,
            statistic: Some("variable".to_string()),
            unit: None,
            cohort_size: None,
            cohort_size_mode: "not_applicable".to_string(),
            population_ref: None,
            visit_ref: None,
            semantic_tags: vec![format!("axis-layer:{}", layer.role)],
        },
        render_hints: AxisNodeRenderHints {
            css_role: "row-header".to_string(),
            sticky: false,
            emphasize: true,
            indentation_level: Some(depth),
            suppress_repeat_label: false,
        },
    })
}

fn build_column_header_layout_cells(
    forest: &AxisForest,
    leaf_order: &BTreeMap<String, usize>,
    row_header_depth: usize,
    dsl_ref: &DslRef,
    dataset_ref: &DatasetRef,
    filter_refs: &[FilterRef],
    execution_nodes: &[ExecutionNode],
    provenance_index: &mut ProvenanceIndex,
) -> Vec<LayoutCell> {
    let mut cells = forest
        .nodes
        .values()
        .map(|node| {
            let header_provenance_id = format!("layout.cell.header.{}", node.id);
            insert_layout_provenance(
                provenance_index,
                LayoutNodeProvenance {
                    id: header_provenance_id.clone(),
                    object_kind: "layout_cell".to_string(),
                    axis: Some("column".to_string()),
                    role: "column_header".to_string(),
                    dsl_ref: dsl_ref.clone(),
                    dataset_ref: dataset_ref.clone(),
                    filter_refs: filter_refs.to_vec(),
                    structural_ref: StructuralRef {
                        node_id: Some(node.id.clone()),
                        parent_id: node.parent_id.clone(),
                        parent_chain: node.parent_chain.clone(),
                        lineage_key: Some(node.lineage_key.clone()),
                        row_axis_path: Vec::new(),
                        column_axis_path: build_axis_path(node.id.as_str(), &forest.nodes),
                        page_axis_path: Vec::new(),
                    },
                    display_rules: Vec::new(),
                    execution_nodes: execution_nodes.to_vec(),
                },
            );

            LayoutCell {
                id: format!("layout.header.{}", node.id),
                kind: "header".to_string(),
                region: "column_header".to_string(),
                grid_row: node.depth,
                grid_column: row_header_depth + first_leaf_index(node, forest, leaf_order),
                rowspan: node.header_depth_span.max(1),
                colspan: node.leaf_span.max(1),
                text: node.label.clone(),
                row_axis_path: Vec::new(),
                column_axis_path: build_axis_path(node.id.as_str(), &forest.nodes),
                page_axis_path: Vec::new(),
                row_leaf_id: None,
                column_leaf_id: if node.child_ids.is_empty() {
                    Some(node.id.clone())
                } else {
                    None
                },
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some(match node.depth {
                        0 => "column-header-group-cell".to_string(),
                        _ => "column-header-cell".to_string(),
                    }),
                    text_align: "center".to_string(),
                    clickable: true,
                    emphasize: node.render_hints.emphasize,
                },
                provenance_id: header_provenance_id,
            }
        })
        .collect::<Vec<_>>();

    cells.sort_by_key(|cell| (cell.grid_row, cell.grid_column));
    cells
}

fn build_row_stub_layout_cells(
    forest: &AxisForest,
    leaf_order: &BTreeMap<String, usize>,
    body_row_start: usize,
    row_header_depth: usize,
    dsl_ref: &DslRef,
    dataset_ref: &DatasetRef,
    filter_refs: &[FilterRef],
    execution_nodes: &[ExecutionNode],
    provenance_index: &mut ProvenanceIndex,
) -> Vec<LayoutCell> {
    let mut cells = forest
        .nodes
        .values()
        .map(|node| {
            let stub_provenance_id = format!("layout.cell.stub.{}", node.id);
            let row_axis_path = build_axis_path(node.id.as_str(), &forest.nodes);
            insert_layout_provenance(
                provenance_index,
                LayoutNodeProvenance {
                    id: stub_provenance_id.clone(),
                    object_kind: "layout_cell".to_string(),
                    axis: Some("row".to_string()),
                    role: "row_header".to_string(),
                    dsl_ref: dsl_ref.clone(),
                    dataset_ref: dataset_ref.clone(),
                    filter_refs: filter_refs.to_vec(),
                    structural_ref: StructuralRef {
                        node_id: Some(node.id.clone()),
                        parent_id: node.parent_id.clone(),
                        parent_chain: node.parent_chain.clone(),
                        lineage_key: Some(node.lineage_key.clone()),
                        row_axis_path: row_axis_path.clone(),
                        column_axis_path: Vec::new(),
                        page_axis_path: Vec::new(),
                    },
                    display_rules: Vec::new(),
                    execution_nodes: execution_nodes.to_vec(),
                },
            );

            LayoutCell {
                id: format!("layout.stub.{}", node.id),
                kind: "stub".to_string(),
                region: "row_header".to_string(),
                grid_row: body_row_start + first_leaf_index(node, forest, leaf_order),
                grid_column: node.depth,
                rowspan: node.leaf_span.max(1),
                colspan: if node.child_ids.is_empty() {
                    row_header_depth.saturating_sub(node.depth).max(1)
                } else {
                    1
                },
                text: node.label.clone(),
                row_axis_path,
                column_axis_path: Vec::new(),
                page_axis_path: Vec::new(),
                row_leaf_id: if node.child_ids.is_empty() {
                    Some(node.id.clone())
                } else {
                    None
                },
                column_leaf_id: None,
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some(match node.depth {
                        0 => "variable-label".to_string(),
                        _ => "level-label".to_string(),
                    }),
                    text_align: "left".to_string(),
                    clickable: true,
                    emphasize: node.render_hints.emphasize,
                },
                provenance_id: stub_provenance_id,
            }
        })
        .collect::<Vec<_>>();

    cells.sort_by_key(|cell| (cell.grid_row, cell.grid_column));
    cells
}

fn first_leaf_index(
    node: &AxisNode,
    forest: &AxisForest,
    leaf_order: &BTreeMap<String, usize>,
) -> usize {
    if node.child_ids.is_empty() {
        return *leaf_order.get(&node.id).unwrap_or(&0);
    }

    node.child_ids
        .iter()
        .filter_map(|child_id| forest.nodes.get(child_id))
        .map(|child| first_leaf_index(child, forest, leaf_order))
        .min()
        .unwrap_or(0)
}

fn build_axis_path(node_id: &str, nodes: &BTreeMap<String, AxisNode>) -> Vec<String> {
    let mut path = Vec::new();
    let mut cursor = Some(node_id.to_string());
    while let Some(current) = cursor {
        if let Some(node) = nodes.get(&current) {
            path.push(node.id.clone());
            cursor = node.parent_id.clone();
        } else {
            break;
        }
    }
    path.reverse();
    path
}

fn render_summary_section_html(shell: &ShellSpec) -> String {
    let table_html = render_table_html_from_graph(&shell.layout_graph);
    let context_html = render_summary_context_html(&shell.context_items);
    let is_contrast = shell.grain == "contrast";
    let render_kind = if is_contrast { "contrast" } else { "summary" };
    let eyebrow = if is_contrast {
        format!("Dataset {} · Contrast", shell.dataset_name)
    } else {
        format!("Dataset {}", shell.dataset_name)
    };
    format!(
        concat!(
            "<section class=\"rendered-summary\" data-render-kind=\"{render_kind}\" data-table-id=\"{table_id}\">",
            "<header>",
            "<p class=\"eyebrow\">{eyebrow}</p>",
            "<h2>{title}</h2>",
            "{context_html}",
            "</header>",
            "{table_html}",
            "</section>"
        ),
        render_kind = render_kind,
        table_id = escape_html(&shell.table_id),
        eyebrow = escape_html(&eyebrow),
        title = escape_html(&shell.title),
        context_html = context_html,
        table_html = table_html,
    )
}

fn render_summary_context_html(items: &[SummaryContextItem]) -> String {
    let item_html = items
        .iter()
        .map(|item| {
            format!(
                "<p class=\"summary-meta\" data-provenance-key=\"{provenance_key}\"><span class=\"summary-context-label\">{label}</span><strong>{value}</strong></p>",
                provenance_key = escape_html(&item.provenance_key),
                label = escape_html(&item.label),
                value = escape_html(&item.value),
            )
        })
        .collect::<Vec<_>>()
        .join("");
    format!("<div class=\"summary-context\">{item_html}</div>")
}

fn result_bindings_from_view(
    view: &SummaryTableView,
    planned_members: AxisMemberResolution,
) -> ResultBindingSpec {
    let mut bindings = BTreeMap::new();
    for cell in &view.layout_graph.grid {
        if let Some(value_ref) = &cell.value_ref {
            if let Some(provenance) = view.provenance_index.value_cells.get(&cell.provenance_id) {
                bindings.insert(
                    cell.provenance_id.clone(),
                    BoundCellValue {
                        cell_id: cell.provenance_id.clone(),
                        text: cell.text.clone(),
                        result_key: value_ref.result_key.clone(),
                        provenance: provenance.clone(),
                    },
                );
            }
        }
    }

    let actual_members = actual_axis_members_from_view(view);
    let reconciliation = reconcile_shape(&planned_members, &actual_members);

    ResultBindingSpec {
        shell_id: format!("shell.{}", view.table_id),
        bindings,
        member_contract: BindingMemberContract {
            planned_members,
            actual_members,
            reconciliation,
        },
        projection_contract: None,
    }
}

fn actual_axis_members_from_view(view: &SummaryTableView) -> AxisMemberResolution {
    let mut row_nodes = view
        .layout_graph
        .axes
        .row
        .nodes
        .values()
        .filter(|node| matches!(node.role.as_str(), "variable" | "level"))
        .cloned()
        .collect::<Vec<_>>();
    row_nodes.sort_by_key(|node| (node.depth, node.order));
    let row_members = row_nodes
        .iter()
        .map(|node| AxisMember {
            axis: "row".to_string(),
            role: node.role.clone(),
            variable: node.semantics.variable.clone(),
            value: node.semantics.level.clone(),
            label: node.label.clone(),
            order: node.order,
            source: "actual".to_string(),
        })
        .collect::<Vec<_>>();

    let column_members = view
        .layout_graph
        .axes
        .column
        .leaf_ids
        .iter()
        .filter_map(|node_id| view.layout_graph.axes.column.nodes.get(node_id))
        .filter(|node| node.role == "group")
        .map(|node| AxisMember {
            axis: "column".to_string(),
            role: node.role.clone(),
            variable: node.semantics.variable.clone(),
            value: node
                .semantics
                .level
                .clone()
                .or_else(|| Some(node.label.clone())),
            label: node.label.clone(),
            order: node.order,
            source: "actual".to_string(),
        })
        .collect::<Vec<_>>();

    AxisMemberResolution {
        row_members,
        column_members,
        diagnostics: Vec::new(),
    }
}

fn apply_result_bindings_to_layout_graph(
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

fn empty_axis_member_resolution() -> AxisMemberResolution {
    AxisMemberResolution {
        row_members: Vec::new(),
        column_members: Vec::new(),
        diagnostics: Vec::new(),
    }
}

fn empty_binding_member_contract() -> BindingMemberContract {
    let planned_members = empty_axis_member_resolution();
    let actual_members = empty_axis_member_resolution();
    let reconciliation = reconcile_shape(&planned_members, &actual_members);

    BindingMemberContract {
        planned_members,
        actual_members,
        reconciliation,
    }
}

fn render_table_html_from_graph(graph: &TableLayoutGraph) -> String {
    let mut rows_by_index: BTreeMap<usize, Vec<&LayoutCell>> = BTreeMap::new();
    for cell in &graph.grid {
        rows_by_index.entry(cell.grid_row).or_default().push(cell);
    }

    let header_rows = rows_by_index
        .iter()
        .filter(|(row_index, _)| {
            **row_index >= graph.regions.column_header.row_start
                && **row_index <= graph.regions.column_header.row_end
        })
        .map(|(_, cells)| render_html_row(cells))
        .collect::<Vec<_>>()
        .join("");

    let body_rows = rows_by_index
        .iter()
        .filter(|(row_index, _)| **row_index >= graph.regions.body.row_start)
        .map(|(_, cells)| render_html_row(cells))
        .collect::<Vec<_>>()
        .join("");

    format!(
        "<table class=\"summary-table\" data-provenance-scope=\"summary-table\"><thead>{header_rows}</thead><tbody>{body_rows}</tbody></table>"
    )
}

fn render_html_row(cells: &[&LayoutCell]) -> String {
    let mut sorted = cells.to_vec();
    sorted.sort_by_key(|cell| cell.grid_column);
    let cells_html = sorted
        .iter()
        .map(|cell| render_html_cell(cell))
        .collect::<Vec<_>>()
        .join("");
    format!("<tr>{cells_html}</tr>")
}

fn render_html_cell(cell: &LayoutCell) -> String {
    let tag = if cell.region == "corner" || cell.region == "column_header" {
        "th"
    } else {
        "td"
    };
    let mut attrs = Vec::new();
    if cell.rowspan > 1 {
        attrs.push(format!("rowspan=\"{}\"", cell.rowspan));
    }
    if cell.colspan > 1 {
        attrs.push(format!("colspan=\"{}\"", cell.colspan));
    }
    if let Some(css_class) = &cell.render_hints.css_class {
        attrs.push(format!("class=\"{}\"", escape_html(css_class)));
    }
    if cell.render_hints.clickable {
        let inspector_kind = if cell.value_ref.is_some() {
            "value_cell"
        } else {
            "layout_node"
        };
        attrs.push(format!(
            "data-inspector-kind=\"{}\" data-inspector-id=\"{}\"",
            inspector_kind,
            escape_html(&cell.provenance_id)
        ));
    }
    if let Some(value_ref) = &cell.value_ref {
        attrs.push(format!(
            "data-cell-id=\"{}\" data-provenance-key=\"{}\"",
            escape_html(&cell.provenance_id),
            escape_html(&value_ref.result_key)
        ));
    } else if cell.render_hints.clickable {
        attrs.push(format!(
            "data-provenance-key=\"{}\"",
            escape_html(&cell.provenance_id)
        ));
    }

    format!(
        "<{tag} {attrs}>{text}</{tag}>",
        tag = tag,
        attrs = attrs.join(" "),
        text = escape_html(&cell.text),
    )
}

fn append_special_rows(
    body_rows: &mut Vec<SummaryBodyRow>,
    columns: &[SummaryColumn],
    filtered_rows: &[&RowRef],
    show_items: &[ShowItem],
    intent: &NormalizedSummaryIntent,
) {
    if show_items.contains(&ShowItem::N) {
        body_rows.push(render_simple_count_row(
            "N",
            "summary.show.n",
            columns,
            filtered_rows,
            false,
            intent,
        ));
    }

    if show_items.contains(&ShowItem::Missing) {
        body_rows.push(render_simple_count_row(
            "Missing Cells",
            "summary.show.missing",
            columns,
            filtered_rows,
            true,
            intent,
        ));
    }
}

fn render_simple_count_row(
    label: &str,
    provenance_key: &str,
    columns: &[SummaryColumn],
    filtered_rows: &[&RowRef],
    count_missing_cells: bool,
    intent: &NormalizedSummaryIntent,
) -> SummaryBodyRow {
    let row_id = format!("row.special.{}", slugify(label));
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let cell_id = format!("special-{index}-{}", slugify(label));
            let value = if count_missing_cells {
                column
                    .rows
                    .iter()
                    .flat_map(|row| row.values())
                    .filter(|value| value.trim().is_empty())
                    .count()
                    .to_string()
            } else {
                column.rows.len().to_string()
            };

            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: value,
                result_key: provenance_key.to_string(),
                provenance: build_cell_provenance(
                    &cell_id,
                    provenance_key,
                    intent,
                    Vec::new(),
                    "special".to_string(),
                    Vec::new(),
                    vec![label.to_string()],
                    vec![column.label.clone()],
                ),
            })
        })
        .collect::<Vec<_>>();

    let total = if count_missing_cells {
        filtered_rows
            .iter()
            .flat_map(|row| row.values())
            .filter(|value| value.trim().is_empty())
            .count()
            .to_string()
    } else {
        filtered_rows.len().to_string()
    };

    SummaryBodyRow {
        path_segments: vec![AxisPathSegment {
            id: row_id,
            role: "special".to_string(),
            label: format!("{label} (all={total})"),
            lineage_key: format!("row|special:{}", slugify(label)),
            semantics: AxisNodeSemantics {
                variable: Some(label.to_string()),
                level: None,
                measure: None,
                statistic: Some("special".to_string()),
                unit: None,
                cohort_size: None,
                cohort_size_mode: "not_applicable".to_string(),
                population_ref: None,
                visit_ref: None,
                semantic_tags: vec!["special".to_string()],
            },
            render_hints: AxisNodeRenderHints {
                css_role: "row-header".to_string(),
                sticky: false,
                emphasize: true,
                indentation_level: None,
                suppress_repeat_label: false,
            },
        }],
        cells,
        compare_cells: Vec::new(),
    }
}

fn render_shell_count_row(
    label: &str,
    provenance_key: &str,
    columns: &[SummaryColumn],
    intent: &NormalizedSummaryIntent,
) -> SummaryBodyRow {
    let row_id = format!("row.special.{}", slugify(label));
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let cell_id = format!("shell-special-{index}-{}", slugify(label));
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: shell_special_placeholder(label),
                result_key: provenance_key.to_string(),
                provenance: build_cell_provenance(
                    &cell_id,
                    provenance_key,
                    intent,
                    Vec::new(),
                    "special".to_string(),
                    Vec::new(),
                    vec![label.to_string()],
                    vec![column.label.clone()],
                ),
            })
        })
        .collect::<Vec<_>>();

    SummaryBodyRow {
        path_segments: vec![AxisPathSegment {
            id: row_id,
            role: "special".to_string(),
            label: label.to_string(),
            lineage_key: format!("row|special:{}", slugify(label)),
            semantics: AxisNodeSemantics {
                variable: Some(label.to_string()),
                level: None,
                measure: None,
                statistic: Some("special".to_string()),
                unit: None,
                cohort_size: None,
                cohort_size_mode: "unknown".to_string(),
                population_ref: None,
                visit_ref: None,
                semantic_tags: vec!["shell-special".to_string()],
            },
            render_hints: AxisNodeRenderHints {
                css_role: "row-header".to_string(),
                sticky: false,
                emphasize: true,
                indentation_level: None,
                suppress_repeat_label: false,
            },
        }],
        cells,
        compare_cells: Vec::new(),
    }
}

fn render_shell_variable_row(
    variable_name: &str,
    columns: &[SummaryColumn],
    summary_kind: &str,
    metrics: &[MetricRef],
    intent: &NormalizedSummaryIntent,
    compare_enabled: bool,
) -> SummaryBodyRow {
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let cell_id = format!("shell-{variable_name}-{index}");
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: shell_metric_placeholder_bundle(summary_kind, metrics),
                result_key: format!("summary.variable.{variable_name}"),
                provenance: build_cell_provenance(
                    &cell_id,
                    &format!("summary.variable.{variable_name}"),
                    intent,
                    summary_provenance_variables(intent, vec![variable_name.to_string()]),
                    summary_kind.to_string(),
                    metrics.iter().map(|metric| metric.value.clone()).collect(),
                    vec![variable_name.to_string()],
                    vec![column.label.clone()],
                ),
            })
        })
        .collect::<Vec<_>>();

    let compare_cells = if compare_enabled {
        build_shell_compare_cells(
            &build_compare_columns(intent),
            &format!("summary.compare.{variable_name}"),
            intent,
            vec![variable_name.to_string()],
        )
    } else {
        Vec::new()
    };

    SummaryBodyRow {
        path_segments: build_variable_row_path(intent, variable_name),
        cells,
        compare_cells,
    }
}

fn render_shell_variable_group_row(
    variable_name: &str,
    intent: &NormalizedSummaryIntent,
) -> SummaryBodyRow {
    SummaryBodyRow {
        path_segments: build_variable_row_path(intent, variable_name),
        cells: Vec::new(),
        compare_cells: Vec::new(),
    }
}

fn render_shell_level_row(
    variable_name: &str,
    member: &AxisMember,
    columns: &[SummaryColumn],
    metrics: &[MetricRef],
    intent: &NormalizedSummaryIntent,
    compare_enabled: bool,
) -> SummaryBodyRow {
    let level_label = member.label.clone();
    let level_value = member.value.clone().unwrap_or_else(|| member.label.clone());
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let cell_id = format!("shell-{variable_name}-{index}-{}", slugify(&level_value));
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: shell_metric_placeholder_bundle("categorical", metrics),
                result_key: format!("summary.variable.{variable_name}.{level_value}"),
                provenance: build_cell_provenance(
                    &cell_id,
                    &format!("summary.variable.{variable_name}.{level_value}"),
                    intent,
                    summary_provenance_variables(intent, vec![variable_name.to_string()]),
                    "categorical".to_string(),
                    metrics.iter().map(|metric| metric.value.clone()).collect(),
                    vec![variable_name.to_string(), level_value.clone()],
                    vec![column.label.clone()],
                ),
            })
        })
        .collect::<Vec<_>>();

    let compare_cells = if compare_enabled {
        build_shell_compare_cells(
            &build_compare_columns(intent),
            &format!("summary.compare.{variable_name}.{level_value}"),
            intent,
            vec![variable_name.to_string(), level_value.clone()],
        )
    } else {
        Vec::new()
    };

    SummaryBodyRow {
        path_segments: build_variable_level_row_path(intent, variable_name, &level_label),
        cells,
        compare_cells,
    }
}

fn shell_special_placeholder(label: &str) -> String {
    match label {
        "N" => "XX".to_string(),
        "Missing Cells" => "XX".to_string(),
        _ => "XX".to_string(),
    }
}

fn shell_metric_placeholder_bundle(summary_kind: &str, metrics: &[MetricRef]) -> String {
    let rendered = metrics
        .iter()
        .map(|metric| shell_metric_placeholder(summary_kind, metric.value.as_str()))
        .collect::<Vec<_>>()
        .join(" | ");

    if rendered.is_empty() {
        match summary_kind {
            "continuous" => "XX.X".to_string(),
            "categorical" => "XX (XX.X%)".to_string(),
            _ => "XX".to_string(),
        }
    } else {
        rendered
    }
}

fn shell_metric_placeholder(summary_kind: &str, metric_name: &str) -> String {
    match (summary_kind, metric_name) {
        ("continuous", "n") => "XX".to_string(),
        ("continuous", "mean") => "XX.X".to_string(),
        ("continuous", "sd") => "XX.X".to_string(),
        ("continuous", "mean_sd") => "XX.X (XX.X)".to_string(),
        ("continuous", "median") => "XX.X".to_string(),
        ("continuous", "q1") => "XX.X".to_string(),
        ("continuous", "q3") => "XX.X".to_string(),
        ("continuous", "median_q1q3") => "XX.X (XX.X, XX.X)".to_string(),
        ("continuous", "min") => "XX.X".to_string(),
        ("continuous", "max") => "XX.X".to_string(),
        ("continuous", "min_max") => "XX.X, XX.X".to_string(),
        (_, "count_pct") => "XX (XX.X%)".to_string(),
        (_, "count") => "XX".to_string(),
        (_, "pct") => "XX.X%".to_string(),
        ("continuous", _) => "XX.X".to_string(),
        _ => "XX".to_string(),
    }
}

fn shell_compare_placeholder(column_key: &str, compare_method: Option<&str>) -> String {
    let method = compare_method.unwrap_or("auto");
    match column_key {
        "statistic" => "stat=XX.X".to_string(),
        "p_value" => "0.XXX".to_string(),
        "method" => method.to_string(),
        _ => "NA".to_string(),
    }
}

fn build_shell_compare_cells(
    compare_columns: &[SummaryCompareColumn],
    result_key_prefix: &str,
    intent: &NormalizedSummaryIntent,
    variable_refs: Vec<String>,
) -> Vec<Option<SummaryValueCell>> {
    compare_columns
        .iter()
        .map(|column| {
            let cell_id = format!("shell-{}-{}", slugify(result_key_prefix), slugify(&column.key));
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: shell_compare_placeholder(&column.key, Some(intent.compare_policy.method.value.as_str())),
                result_key: format!("{result_key_prefix}.{}", column.key),
                provenance: build_cell_provenance(
                    &cell_id,
                    &format!("{result_key_prefix}.{}", column.key),
                    intent,
                    summary_provenance_variables(intent, variable_refs.clone()),
                    "compare".to_string(),
                    vec![column.key.clone()],
                    variable_refs.clone(),
                    vec![column.label.clone()],
                ),
            })
        })
        .collect()
}

fn build_compare_cells(
    compare_columns: &[SummaryCompareColumn],
    result_key_prefix: &str,
    compare_result: Option<&SummaryCompareRenderResult>,
    intent: &NormalizedSummaryIntent,
    variable_refs: Vec<String>,
) -> Vec<Option<SummaryValueCell>> {
    compare_columns
        .iter()
        .map(|column| {
            let cell_id = format!("{}-{}", slugify(result_key_prefix), slugify(&column.key));
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: render_compare_value_by_column(&column.key, compare_result),
                result_key: format!("{result_key_prefix}.{}", column.key),
                provenance: build_cell_provenance(
                    &cell_id,
                    &format!("{result_key_prefix}.{}", column.key),
                    intent,
                    summary_provenance_variables(intent, variable_refs.clone()),
                    "compare".to_string(),
                    vec![column.key.clone()],
                    variable_refs.clone(),
                    vec![column.label.clone()],
                ),
            })
        })
        .collect()
}

fn render_continuous_row(
    variable_name: &str,
    columns: &[SummaryColumn],
    filtered_rows: &[&RowRef],
    metrics: &[MetricRef],
    compare_enabled: bool,
    intent: &NormalizedSummaryIntent,
) -> SummaryBodyRow {
    let cells = columns
        .iter()
        .enumerate()
        .map(|(index, column)| {
            let values = numeric_values(&column.rows, variable_name);
            let rendered = render_metric_bundle(&values, metrics);
            let cell_id = format!("{variable_name}-{index}");
            Some(SummaryValueCell {
                cell_id: cell_id.clone(),
                text: rendered,
                result_key: format!("summary.variable.{variable_name}"),
                provenance: build_cell_provenance(
                    &cell_id,
                    &format!("summary.variable.{variable_name}"),
                    intent,
                    summary_provenance_variables(intent, vec![variable_name.to_string()]),
                    "continuous".to_string(),
                    metrics.iter().map(|metric| metric.value.clone()).collect(),
                    vec![variable_name.to_string()],
                    vec![column.label.clone()],
                ),
            })
        })
        .collect::<Vec<_>>();

    let compare_cells = if compare_enabled {
        let compare_result = render_summary_compare_result(
            filtered_rows,
            variable_name,
            summary_group_levels(columns),
            "continuous",
            intent,
        );
        build_compare_cells(
            &build_compare_columns(intent),
            &format!("summary.compare.{variable_name}"),
            compare_result.as_ref(),
            intent,
            vec![variable_name.to_string()],
        )
    } else {
        Vec::new()
    };

    SummaryBodyRow {
        path_segments: build_variable_row_path(intent, variable_name),
        cells,
        compare_cells,
    }
}

fn render_categorical_rows(
    variable_name: &str,
    columns: &[SummaryColumn],
    filtered_rows: &[&RowRef],
    metrics: &[MetricRef],
    compare_enabled: bool,
    intent: &NormalizedSummaryIntent,
    axis_resolution: &AxisMemberResolution,
) -> Vec<SummaryBodyRow> {
    // final binding 和 shell 现在复用同一份 axis member resolution，
    // 避免执行期再次从观测数据临时推一遍分类 levels，造成壳与结果结构漂移。
    let resolved_levels = resolved_row_levels(axis_resolution, variable_name);
    let levels = if resolved_levels.is_empty() {
        collect_levels(filtered_rows, variable_name)
            .into_iter()
            .enumerate()
            .map(|(order, level)| AxisMember {
                axis: "row".to_string(),
                role: "level".to_string(),
                variable: Some(variable_name.to_string()),
                value: Some(level.clone()),
                label: level,
                order,
                source: "observed-fallback".to_string(),
            })
            .collect::<Vec<_>>()
    } else {
        resolved_levels
    };

    if levels.is_empty() {
        return Vec::new();
    }

    let mut rows = Vec::new();

    for level in levels {
        let level_value = level.value.clone().unwrap_or_else(|| level.label.clone());
        let cells = columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let rendered = render_count_pct(&column.rows, variable_name, &level_value, metrics);
                let cell_id = format!("{variable_name}-{index}-{level_value}");
                Some(SummaryValueCell {
                    cell_id: cell_id.clone(),
                    text: rendered,
                    result_key: format!("summary.variable.{variable_name}.{level_value}"),
                    provenance: build_cell_provenance(
                        &cell_id,
                        &format!("summary.variable.{variable_name}.{level_value}"),
                        intent,
                        summary_provenance_variables(intent, vec![variable_name.to_string()]),
                        "categorical".to_string(),
                        metrics.iter().map(|metric| metric.value.clone()).collect(),
                        vec![variable_name.to_string(), level_value.clone()],
                        vec![column.label.clone()],
                    ),
                })
            })
            .collect::<Vec<_>>();

        let compare_cells = if compare_enabled {
            let compare_result = render_summary_compare_result(
                filtered_rows,
                variable_name,
                summary_group_levels(columns),
                "categorical",
                intent,
            );
            build_compare_cells(
                &build_compare_columns(intent),
                &format!("summary.compare.{variable_name}.{level_value}"),
                compare_result.as_ref(),
                intent,
                vec![variable_name.to_string(), level_value.clone()],
            )
        } else {
            Vec::new()
        };

        rows.push(SummaryBodyRow {
            path_segments: build_variable_level_row_path(intent, variable_name, &level.label),
            cells,
            compare_cells,
        });
    }

    rows
}

fn summary_group_levels(columns: &[SummaryColumn]) -> Option<(&str, &str)> {
    let levels = columns
        .iter()
        .filter_map(|column| column.level.as_deref())
        .take(2)
        .collect::<Vec<_>>();
    if levels.len() < 2 {
        None
    } else {
        Some((levels[0], levels[1]))
    }
}

fn is_summary_ordinal_variable(intent: &NormalizedSummaryIntent, variable_name: &str) -> bool {
    intent
        .ordinal_variables
        .value
        .iter()
        .any(|variable| variable.value == variable_name)
}

fn render_summary_compare_result(
    filtered_rows: &[&RowRef],
    variable_name: &str,
    group_levels: Option<(&str, &str)>,
    analysis_kind: &str,
    intent: &NormalizedSummaryIntent,
) -> Option<SummaryCompareRenderResult> {
    let group_by = match intent.group_by.as_ref() {
        Some(group_by) => group_by.value.as_str(),
        None => return None,
    };
    let (reference_level, comparator_level) = match group_levels {
        Some(levels) => levels,
        None => return None,
    };
    let result = if analysis_kind == "continuous" {
        let method_name = resolve_continuous_compare_policy(intent);
        compare_continuous_two_group(
            filtered_rows,
            variable_name,
            group_by,
            reference_level,
            comparator_level,
            method_name,
            Some(ContinuousAutoRuleSettings {
                normality_rule: intent.compare_policy.normality_rule.value.value.as_str(),
                normality_alpha: parse_compare_numeric_setting(
                    &intent.compare_policy.normality_alpha.value.value,
                    0.05,
                ),
            }),
        )
    } else if is_summary_ordinal_variable(intent, variable_name) {
        let method_name = resolve_ordinal_compare_policy(intent);
        compare_ordinal_two_group(
            filtered_rows,
            variable_name,
            group_by,
            reference_level,
            comparator_level,
            method_name,
        )
    } else {
        let method_name = resolve_categorical_compare_policy(intent);
        compare_categorical_two_group(
            filtered_rows,
            variable_name,
            group_by,
            reference_level,
            comparator_level,
            method_name,
            Some(CategoricalAutoRuleSettings {
                expected_count_threshold: parse_compare_numeric_setting(
                    &intent.compare_policy.expected_count_threshold.value.value,
                    5.0,
                ),
                sparse_cell_ratio_threshold: parse_compare_numeric_setting(
                    &intent.compare_policy.sparse_cell_ratio_threshold.value.value,
                    0.2,
                ),
                small_sample_total_threshold: parse_compare_numeric_setting(
                    &intent.compare_policy.small_sample_total_threshold.value.value,
                    40.0,
                ) as usize,
            }),
        )
    };

    result.map(|result| SummaryCompareRenderResult {
        statistic_label: result.statistic_label,
        statistic_value: format!("{:.3}", result.statistic_value),
        p_value: format_p_value(
            result.p_value,
            parse_compare_numeric_setting(&intent.compare_policy.p_value_digits.value.value, 4.0)
                as usize,
            parse_compare_numeric_setting(&intent.compare_policy.p_value_floor.value.value, 0.0001),
            intent.compare_policy.p_value_style.value.value.as_str(),
        ),
        method_name: result.method_name,
    })
}

fn parse_compare_numeric_setting(raw_value: &str, fallback: f64) -> f64 {
    raw_value.parse::<f64>().unwrap_or(fallback)
}

fn resolve_continuous_compare_policy(intent: &NormalizedSummaryIntent) -> &str {
    match intent.compare_policy.continuous_policy.value.value.as_str() {
        "parametric_only" => "t_test",
        "nonparametric_only" => "wilcoxon",
        _ => "auto",
    }
}

fn resolve_categorical_compare_policy(intent: &NormalizedSummaryIntent) -> &str {
    match intent.compare_policy.categorical_policy.value.value.as_str() {
        "chi_square_only" => "chi_square",
        "fisher_only" => "fisher",
        _ => "auto",
    }
}

fn resolve_ordinal_compare_policy(intent: &NormalizedSummaryIntent) -> &str {
    match intent.compare_policy.categorical_policy.value.value.as_str() {
        "chi_square_only" => "chi_square",
        _ => "auto",
    }
}

fn render_compare_value_by_column(
    column_key: &str,
    result: Option<&SummaryCompareRenderResult>,
) -> String {
    let Some(result) = result else {
        return "NA".to_string();
    };

    match column_key {
        "statistic" => format!("{}={}", result.statistic_label, result.statistic_value),
        "p_value" => result.p_value.clone(),
        "method" => result.method_name.clone(),
        _ => "NA".to_string(),
    }
}

fn format_p_value(p_value: f64, digits: usize, floor: f64, style: &str) -> String {
    match style {
        "fixed" => format!("{:.*}", digits, p_value),
        _ => {
            if p_value < floor {
                format!("<{:.*}", digits, floor)
            } else {
                format!("{:.*}", digits, p_value)
            }
        }
    }
}

fn render_metric_bundle(values: &[f64], metrics: &[MetricRef]) -> String {
    let rendered = metrics
        .iter()
        .map(|metric| render_continuous_metric(values, &metric.value))
        .collect::<Vec<_>>()
        .join(" | ");

    if rendered.is_empty() {
        "NA".to_string()
    } else {
        rendered
    }
}

fn render_continuous_metric(values: &[f64], metric_name: &str) -> String {
    let stats = match describe_numeric_values(values) {
        Some(stats) => stats,
        None => return "NA".to_string(),
    };

    match metric_name {
        "n" => stats.n.to_string(),
        "mean" => format!("{:.1}", stats.mean),
        "sd" => format!("{:.1}", stats.sample_variance.sqrt()),
        "mean_sd" => format!("{:.1} ({:.1})", stats.mean, stats.sample_variance.sqrt()),
        "median" => format!("{:.1}", stats.median),
        "q1" => format!("{:.1}", stats.q1),
        "q3" => format!("{:.1}", stats.q3),
        "median_q1q3" => format!("{:.1} ({:.1}, {:.1})", stats.median, stats.q1, stats.q3),
        "min" => format!("{:.1}", stats.min),
        "max" => format!("{:.1}", stats.max),
        "min_max" => format!("{:.1}, {:.1}", stats.min, stats.max),
        _ => format!("unsupported:{metric_name}"),
    }
}

fn render_count_pct(
    rows: &[RowRef],
    variable_name: &str,
    level: &str,
    metrics: &[MetricRef],
) -> String {
    if rows.is_empty() {
        return "0".to_string();
    }

    let count = rows
        .iter()
        .filter(|row| {
            row.get(variable_name)
                .map(|value| value == level)
                .unwrap_or(false)
        })
        .count();
    let pct = (count as f64 / rows.len() as f64) * 100.0;

    let rendered = metrics
        .iter()
        .map(|metric| match metric.value.as_str() {
            "count_pct" => format!("{count} ({pct:.1}%)"),
            "count" => count.to_string(),
            "pct" => format!("{pct:.1}%"),
            _ => format!("unsupported:{}", metric.value),
        })
        .collect::<Vec<_>>()
        .join(" | ");

    if rendered.is_empty() {
        format!("{count} ({pct:.1}%)")
    } else {
        rendered
    }
}

fn build_shell_columns_from_resolution(
    intent: &NormalizedSummaryIntent,
    axis_resolution: &AxisMemberResolution,
) -> Vec<SummaryColumn> {
    let has_group_by = summary_group_by_name(intent).is_some();
    let group_by =
        resolve_primary_column_variable(&intent.column_axis_spec, summary_group_by_name(intent))
            .unwrap_or_else(|| "overall".to_string());
    let mut columns = axis_resolution
        .column_members
        .iter()
        .enumerate()
        .map(|(index, member)| SummaryColumn {
            label: member.label.clone(),
            level: member.value.clone(),
            path_segments: build_summary_column_path(
                intent,
                ColumnPathLeafSpec {
                    id: format!(
                        "col.group.shell.{}.{}",
                        slugify(member.value.as_deref().unwrap_or(&member.label)),
                        index
                    ),
                    role: member.role.clone(),
                    label: member.label.clone(),
                    lineage_key: format!(
                        "column|group_by:{}/member:{}",
                        slugify(&group_by),
                        slugify(member.value.as_deref().unwrap_or(&member.label))
                    ),
                    level: member.value.clone(),
                    statistic: None,
                    cohort_size: None,
                    cohort_size_mode: "unknown".to_string(),
                    semantic_tags: vec![
                        "shell-column".to_string(),
                        format!("source:{}", member.source),
                    ],
                },
            ),
            rows: Vec::new(),
        })
        .collect::<Vec<_>>();

    if has_group_by && intent.show_policy.items.contains(&ShowItem::Total) {
        columns.push(SummaryColumn {
            label: "Total".to_string(),
            level: None,
            path_segments: build_summary_column_path(
                intent,
                ColumnPathLeafSpec {
                    id: "col.total".to_string(),
                    role: "total".to_string(),
                    label: "Total".to_string(),
                    lineage_key: format!("column|group_by:{}/total", slugify(&group_by)),
                    level: None,
                    statistic: None,
                    cohort_size: None,
                    cohort_size_mode: "unknown".to_string(),
                    semantic_tags: vec!["shell-column".to_string()],
                },
            ),
            rows: Vec::new(),
        });
    }

    columns
}

fn compare_column_label(column_key: &str) -> &str {
    match column_key {
        "statistic" => "Statistics",
        "p_value" => "P-value",
        "method" => "Method",
        _ => "Compare",
    }
}

fn build_compare_column_path(column_key: &str, index: usize) -> Vec<AxisPathSegment> {
    let compare_root = AxisPathSegment {
        id: "col.compare".to_string(),
        role: "measure-group".to_string(),
        label: "Between-Group Comparison".to_string(),
        lineage_key: "column|compare".to_string(),
        semantics: AxisNodeSemantics {
            variable: None,
            level: None,
            measure: Some("compare".to_string()),
            statistic: None,
            unit: None,
            cohort_size: None,
            cohort_size_mode: "not_applicable".to_string(),
            population_ref: None,
            visit_ref: None,
            semantic_tags: vec!["compare-root".to_string()],
        },
        render_hints: AxisNodeRenderHints {
            css_role: "measure-header".to_string(),
            sticky: false,
            emphasize: true,
            indentation_level: None,
            suppress_repeat_label: false,
        },
    };
    let label = compare_column_label(column_key).to_string();
    let key_slug = slugify(column_key);
    let compare_leaf = AxisPathSegment {
        id: format!("col.compare.{key_slug}.{index}"),
        role: "measure".to_string(),
        label,
        lineage_key: format!("column|compare:{key_slug}"),
        semantics: AxisNodeSemantics {
            variable: None,
            level: None,
            measure: Some("compare".to_string()),
            statistic: Some(column_key.to_string()),
            unit: None,
            cohort_size: None,
            cohort_size_mode: "not_applicable".to_string(),
            population_ref: None,
            visit_ref: None,
            semantic_tags: vec!["compare-column".to_string(), format!("compare:{column_key}")],
        },
        render_hints: AxisNodeRenderHints {
            css_role: "measure-header".to_string(),
            sticky: false,
            emphasize: true,
            indentation_level: Some(1),
            suppress_repeat_label: false,
        },
    };

    vec![compare_root, compare_leaf]
}

fn build_compare_columns(intent: &NormalizedSummaryIntent) -> Vec<SummaryCompareColumn> {
    if !intent.compare_policy.enabled {
        return Vec::new();
    }

    intent
        .compare_policy
        .result_columns
        .value
        .iter()
        .enumerate()
        .map(|(index, column)| SummaryCompareColumn {
            key: column.value.clone(),
            label: compare_column_label(&column.value).to_string(),
            path_segments: build_compare_column_path(&column.value, index),
        })
        .collect()
}

fn build_shell_body_rows_from_resolution(
    intent: &NormalizedSummaryIntent,
    variable_catalog: &[VariableCatalogEntry],
    columns: &[SummaryColumn],
    axis_resolution: &AxisMemberResolution,
) -> Vec<SummaryBodyRow> {
    let mut body_rows = Vec::new();

    if intent.show_policy.items.contains(&ShowItem::N) {
        body_rows.push(render_shell_count_row(
            "N",
            "summary.show.n",
            columns,
            intent,
        ));
    }

    if intent.show_policy.items.contains(&ShowItem::Missing) {
        body_rows.push(render_shell_count_row(
            "Missing Cells",
            "summary.show.missing",
            columns,
            intent,
        ));
    }

    for variable in &intent.variables {
        let analysis_type = variable_catalog
            .iter()
            .find(|entry| entry.name == variable.value)
            .and_then(|entry| entry.analysis_type.as_deref())
            .unwrap_or("Categorical");

        if analysis_type.eq_ignore_ascii_case("Continuous") {
            body_rows.push(render_shell_variable_row(
                &variable.value,
                columns,
                "continuous",
                &intent.stats_policy.continuous.value,
                intent,
                intent.compare_policy.enabled,
            ));
        } else {
            let variable_members = axis_resolution
                .row_members
                .iter()
                .filter(|member| {
                    member.variable.as_deref() == Some(variable.value.as_str())
                        && member.role == "level"
                })
                .collect::<Vec<_>>();

            if variable_members.is_empty() {
                body_rows.push(render_shell_variable_row(
                    &variable.value,
                    columns,
                    "categorical",
                    if analysis_type.eq_ignore_ascii_case("Binary") {
                        &intent.stats_policy.binary.value
                    } else {
                        &intent.stats_policy.categorical.value
                    },
                    intent,
                    intent.compare_policy.enabled,
                ));
            } else {
                body_rows.push(render_shell_variable_group_row(&variable.value, intent));
                body_rows.extend(variable_members.iter().map(|member| {
                    render_shell_level_row(
                        &variable.value,
                        member,
                        columns,
                        if analysis_type.eq_ignore_ascii_case("Binary") {
                            &intent.stats_policy.binary.value
                        } else {
                            &intent.stats_policy.categorical.value
                        },
                        intent,
                        intent.compare_policy.enabled,
                    )
                }));
            }
        }
    }

    body_rows
}

fn build_columns(
    filtered_rows: &[&RowRef],
    intent: &NormalizedSummaryIntent,
    show_items: &[ShowItem],
    axis_resolution: &AxisMemberResolution,
) -> Vec<SummaryColumn> {
    let mut columns = Vec::new();
    let has_group_by = summary_group_by_name(intent).is_some();
    let group_by =
        resolve_primary_column_variable(&intent.column_axis_spec, summary_group_by_name(intent));
    let planned_columns = if let Some(group_by) = group_by.clone() {
        // 先消费 resolver 给出的正式列 members；只有 formal domain 缺失时才回退到观测值。
        let resolved_columns = resolved_column_levels(axis_resolution, &group_by);
        let observed_columns = collect_levels(filtered_rows, &group_by)
            .into_iter()
            .enumerate()
            .map(|(order, level)| AxisMember {
                axis: "column".to_string(),
                role: "group".to_string(),
                variable: Some(group_by.clone()),
                value: Some(level.clone()),
                label: level,
                order,
                source: "observed-fallback".to_string(),
            })
            .collect::<Vec<_>>();

        if resolved_columns.is_empty() {
            observed_columns
        } else {
            resolved_columns
        }
    } else {
        vec![AxisMember {
            axis: "column".to_string(),
            role: "overall".to_string(),
            variable: None,
            value: None,
            label: "Overall".to_string(),
            order: 0,
            source: "summary-overall".to_string(),
        }]
    };
    let group_slug = group_by
        .as_deref()
        .map(slugify)
        .unwrap_or_else(|| "overall".to_string());

    for (index, member) in planned_columns.iter().enumerate() {
        let level_value = member.value.clone().unwrap_or_else(|| member.label.clone());
        let rows = if let Some(group_by) = group_by.as_ref() {
            filtered_rows
                .iter()
                .filter(|row| {
                    row.get(group_by)
                        .map(|value| value.trim() == level_value)
                        .unwrap_or(false)
                })
                .map(|row| (*row).clone())
                .collect::<Vec<_>>()
        } else {
            filtered_rows
                .iter()
                .map(|row| (*row).clone())
                .collect::<Vec<_>>()
        };
        let cohort_size = rows.len();
        let column_id = format!("col.group.{}.{}", slugify(&level_value), index);
        let lineage_key = format!(
            "column|group_by:{}/level:{}",
            group_slug,
            slugify(&level_value)
        );
        let column_label = format!("{} (N={cohort_size})", member.label);

        columns.push(SummaryColumn {
            label: column_label.clone(),
            level: Some(level_value.clone()),
            path_segments: build_summary_column_path(
                intent,
                ColumnPathLeafSpec {
                    id: column_id,
                    role: "group".to_string(),
                    label: column_label,
                    lineage_key,
                    level: Some(level_value),
                    statistic: None,
                    cohort_size: Some(cohort_size),
                    cohort_size_mode: "shown".to_string(),
                    semantic_tags: vec!["column-header".to_string()],
                },
            ),
            rows,
        });
    }

    if has_group_by && show_items.contains(&ShowItem::Total) {
        let total_label = format!("Total (N={})", filtered_rows.len());
        columns.push(SummaryColumn {
            label: total_label.clone(),
            level: None,
            path_segments: build_summary_column_path(
                intent,
                ColumnPathLeafSpec {
                    id: "col.total".to_string(),
                    role: "total".to_string(),
                    label: total_label,
                    lineage_key: format!("column|group_by:{}/total", group_slug),
                    level: None,
                    statistic: Some("total".to_string()),
                    cohort_size: Some(filtered_rows.len()),
                    cohort_size_mode: "shown".to_string(),
                    semantic_tags: vec!["total".to_string()],
                },
            ),
            rows: filtered_rows.iter().map(|row| (*row).clone()).collect(),
        });
    }

    columns
}

fn collect_levels(rows: &[&RowRef], variable_name: &str) -> Vec<String> {
    let mut levels = BTreeSet::new();
    for row in rows {
        if let Some(value) = row.get(variable_name) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                levels.insert(trimmed.to_string());
            }
        }
    }
    levels.into_iter().collect()
}

fn resolved_row_levels(
    axis_resolution: &AxisMemberResolution,
    variable_name: &str,
) -> Vec<AxisMember> {
    let mut members = axis_resolution
        .row_members
        .iter()
        .filter(|member| {
            member.role == "level" && member.variable.as_deref() == Some(variable_name)
        })
        .cloned()
        .collect::<Vec<_>>();
    members.sort_by_key(|member| member.order);
    members
}

fn resolved_column_levels(
    axis_resolution: &AxisMemberResolution,
    group_by: &str,
) -> Vec<AxisMember> {
    let mut members = axis_resolution
        .column_members
        .iter()
        .filter(|member| {
            member.role == "group"
                && member.variable.as_deref() == Some(group_by)
                && member.value.is_some()
        })
        .cloned()
        .collect::<Vec<_>>();
    members.sort_by_key(|member| member.order);
    members
}

fn numeric_values(rows: &[RowRef], variable_name: &str) -> Vec<f64> {
    rows.iter()
        .filter_map(|row| row.get(variable_name))
        .filter_map(|value| value.parse::<f64>().ok())
        .collect()
}

fn apply_filters<'a>(
    rows: &'a [RowRef],
    filters: &[crate::intent::common::FilterExprWithOrigin],
) -> Vec<&'a RowRef> {
    if filters.is_empty() {
        return rows.iter().collect();
    }

    rows.iter()
        .filter(|row| filters.iter().all(|filter| eval_filter(row, &filter.value)))
        .collect()
}

fn eval_filter(row: &RowRef, expr: &FilterExpr) -> bool {
    match expr {
        FilterExpr::Identifier(identifier) => row
            .get(&identifier.value)
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false),
        FilterExpr::Literal(LiteralValue::String { value, .. }) => !value.is_empty(),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.parse::<f64>().is_ok(),
        FilterExpr::Comparison {
            left, op, right, ..
        } => {
            let left_value = resolve_filter_value(row, left);
            let right_value = resolve_filter_value(row, right);
            compare_filter_values(&left_value, &right_value, *op)
        }
        FilterExpr::Not { expr, .. } => !eval_filter(row, expr),
        FilterExpr::Logical {
            left, op, right, ..
        } => match op {
            LogicalOp::And => eval_filter(row, left) && eval_filter(row, right),
            LogicalOp::Or => eval_filter(row, left) || eval_filter(row, right),
        },
    }
}

fn resolve_filter_value(row: &RowRef, expr: &FilterExpr) -> String {
    match expr {
        FilterExpr::Identifier(identifier) => {
            row.get(&identifier.value).cloned().unwrap_or_default()
        }
        FilterExpr::Literal(LiteralValue::String { value, .. }) => value.clone(),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.clone(),
        FilterExpr::Comparison { .. } | FilterExpr::Not { .. } | FilterExpr::Logical { .. } => {
            eval_filter(row, expr).to_string()
        }
    }
}

fn compare_filter_values(left: &str, right: &str, op: ComparisonOp) -> bool {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left_number), Ok(right_number)) => match op {
            ComparisonOp::Eq => left_number == right_number,
            ComparisonOp::NotEq => left_number != right_number,
            ComparisonOp::Gt => left_number > right_number,
            ComparisonOp::Gte => left_number >= right_number,
            ComparisonOp::Lt => left_number < right_number,
            ComparisonOp::Lte => left_number <= right_number,
        },
        _ => match op {
            ComparisonOp::Eq => left == right,
            ComparisonOp::NotEq => left != right,
            ComparisonOp::Gt => left > right,
            ComparisonOp::Gte => left >= right,
            ComparisonOp::Lt => left < right,
            ComparisonOp::Lte => left <= right,
        },
    }
}

fn parse_rows(csv_text: &str) -> Result<Vec<RowRef>, String> {
    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(Cursor::new(csv_text.as_bytes()));
    let headers = reader
        .headers()
        .map_err(|error| format!("无法解析 render_html 输入 CSV: {error}"))?
        .clone();

    let header_names = headers
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>();
    let mut rows = Vec::new();

    for record in reader.records() {
        let record = record.map_err(|error| format!("无法解析 render_html 输入 CSV: {error}"))?;
        let mut row = BTreeMap::new();
        for (index, header) in header_names.iter().enumerate() {
            row.insert(
                header.clone(),
                record.get(index).unwrap_or("").trim().to_string(),
            );
        }
        rows.push(row);
    }

    Ok(rows)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn build_cell_provenance(
    cell_id: &str,
    result_key: &str,
    intent: &NormalizedSummaryIntent,
    variable_refs: Vec<String>,
    summary_kind: String,
    metrics: Vec<String>,
    row_path: Vec<String>,
    column_path: Vec<String>,
) -> CellProvenance {
    CellProvenance {
        cell_id: cell_id.to_string(),
        result_key: result_key.to_string(),
        dsl_ref: DslRef {
            document_id: "dsl:summary:001".to_string(),
            statement_refs: build_statement_refs(intent),
        },
        dataset_ref: dataset_ref_for_intent(intent),
        filter_refs: build_filter_refs(intent),
        variable_refs,
        rule_refs: RuleRefs {
            summary_kind,
            metrics,
            compare: if intent.compare_policy.enabled {
                Some(format!(
                    "columns={}; continuous={}; categorical={}",
                    intent
                        .compare_policy
                        .result_columns
                        .value
                        .iter()
                        .map(|column| column.value.clone())
                        .collect::<Vec<_>>()
                        .join(","),
                    intent.compare_policy.continuous_policy.value.value,
                    intent.compare_policy.categorical_policy.value.value,
                ))
            } else {
                None
            },
            rule_origin: build_rule_origins(intent),
        },
        binding_ref: BindingRef {
            row_path,
            column_path,
            page_path: Vec::new(),
        },
        default_resolution_trace: build_default_resolution_trace(intent),
        execution_nodes: build_execution_nodes(intent, result_key),
    }
}

fn build_axis_node_provenance(
    node: &AxisNode,
    dsl_ref: &DslRef,
    dataset_ref: &DatasetRef,
    filter_refs: &[FilterRef],
    execution_nodes: &[ExecutionNode],
    display_rules: &[DisplayRuleSnapshot],
) -> LayoutNodeProvenance {
    LayoutNodeProvenance {
        id: node.provenance_id.clone(),
        object_kind: "axis_node".to_string(),
        axis: Some(node.axis.clone()),
        role: node.role.clone(),
        dsl_ref: dsl_ref.clone(),
        dataset_ref: dataset_ref.clone(),
        filter_refs: filter_refs.to_vec(),
        structural_ref: StructuralRef {
            node_id: Some(node.id.clone()),
            parent_id: node.parent_id.clone(),
            parent_chain: node.parent_chain.clone(),
            lineage_key: Some(node.lineage_key.clone()),
            row_axis_path: if node.axis == "row" {
                vec![node.id.clone()]
            } else {
                Vec::new()
            },
            column_axis_path: if node.axis == "column" {
                vec![node.id.clone()]
            } else {
                Vec::new()
            },
            page_axis_path: Vec::new(),
        },
        display_rules: display_rules
            .iter()
            .filter(|rule| rule.target_ids.iter().any(|target| target == &node.id))
            .map(|rule| LayoutDisplayRuleRef {
                rule_kind: rule.rule_kind.clone(),
                target_ids: rule.target_ids.clone(),
                resolved_value: rule.resolved_value.clone(),
                source: rule.source.clone(),
            })
            .collect(),
        execution_nodes: execution_nodes.to_vec(),
    }
}

fn insert_value_provenance(index: &mut ProvenanceIndex, provenance: CellProvenance) {
    index
        .cells
        .insert(provenance.cell_id.clone(), provenance.clone());
    index
        .value_cells
        .insert(provenance.cell_id.clone(), provenance);
}

fn insert_layout_provenance(index: &mut ProvenanceIndex, provenance: LayoutNodeProvenance) {
    index.layout_nodes.insert(provenance.id.clone(), provenance);
}

fn dataset_ref_for_intent(intent: &NormalizedSummaryIntent) -> DatasetRef {
    DatasetRef {
        dataset_name: intent.dataset.value.clone(),
        subset: if intent.filters.is_empty() {
            None
        } else {
            Some(render_filter_refs(intent))
        },
    }
}

fn build_statement_refs(intent: &NormalizedSummaryIntent) -> Vec<String> {
    let mut refs = vec!["stmt:summary:head".to_string()];
    if intent.dataset.origin == crate::dsl::normalize::ValueOrigin::Explicit {
        refs.push("stmt:summary:use".to_string());
    }
    if intent
        .filters
        .iter()
        .any(|filter| filter.source_kind == FilterSourceKind::Where)
    {
        refs.push("stmt:summary:where".to_string());
    }
    if intent
        .filters
        .iter()
        .any(|filter| filter.source_kind == FilterSourceKind::Population)
    {
        refs.push("stmt:summary:population".to_string());
    }
    if intent
        .filters
        .iter()
        .any(|filter| filter.source_kind == FilterSourceKind::Visit)
    {
        refs.push("stmt:summary:visit".to_string());
    }
    refs.push("stmt:summary:stats".to_string());
    if intent.compare_policy.enabled {
        refs.push("stmt:summary:compare".to_string());
    }
    refs
}

fn build_rule_origins(intent: &NormalizedSummaryIntent) -> Vec<String> {
    let mut origins = Vec::new();
    origins.push(format!("dataset.{:?}", intent.dataset.origin));
    origins.push(format!(
        "stats.continuous.{:?}",
        intent.stats_policy.continuous.origin
    ));
    origins.push(format!(
        "stats.categorical.{:?}",
        intent.stats_policy.categorical.origin
    ));
    origins.push(format!("show.{:?}", intent.show_policy.origin));
    if intent.compare_policy.enabled {
        origins.push(format!("compare.{:?}", intent.compare_policy.origin));
    }
    origins
}

fn render_filter_refs(intent: &NormalizedSummaryIntent) -> String {
    intent
        .filters
        .iter()
        .map(render_single_filter_ref)
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn build_filter_refs(intent: &NormalizedSummaryIntent) -> Vec<FilterRef> {
    intent
        .filters
        .iter()
        .map(|filter| FilterRef {
            source_kind: filter_source_kind_label(filter.source_kind).to_string(),
            expression: render_single_filter_ref(filter),
            statement_ref: statement_ref_for_filter(filter.source_kind).to_string(),
        })
        .collect()
}

#[derive(Debug, Default)]
struct SummaryFilterContext {
    population: Option<String>,
    visit: Option<String>,
    residual_where_filters: Vec<String>,
}

fn build_summary_context_items(
    intent: &NormalizedSummaryIntent,
    dataset_semantic_profile: &DatasetSemanticProfile,
) -> Vec<SummaryContextItem> {
    let filter_context = derive_summary_filter_context(intent, dataset_semantic_profile);
    let mut items = Vec::new();

    if let Some(group_by) = &intent.group_by {
        items.push(SummaryContextItem {
            label: "By".to_string(),
            value: group_by.value.clone(),
            provenance_key: "summary.context.group_by".to_string(),
        });
    }

    // Preview 只展示会影响当前表解释的上下文，不再把 profile 候选或 dataset metadata 塞进表旁边。
    // 这样用户在读表时看到的是“本表实际用了什么”，而不是“数据集里还可能有什么”。
    if let Some(population) = filter_context.population {
        items.push(SummaryContextItem {
            label: "Population".to_string(),
            value: population,
            provenance_key: "summary.context.population".to_string(),
        });
    }
    if let Some(visit) = filter_context.visit {
        items.push(SummaryContextItem {
            label: "Visit".to_string(),
            value: visit,
            provenance_key: "summary.context.visit".to_string(),
        });
    }
    if !filter_context.residual_where_filters.is_empty() {
        items.push(SummaryContextItem {
            label: "Filter".to_string(),
            value: filter_context.residual_where_filters.join(" AND "),
            provenance_key: "summary.context.where".to_string(),
        });
    }

    items
}

fn derive_summary_filter_context(
    intent: &NormalizedSummaryIntent,
    dataset_semantic_profile: &DatasetSemanticProfile,
) -> SummaryFilterContext {
    let mut context = SummaryFilterContext::default();
    let mut consumed_where_indexes = BTreeSet::new();

    if let Some(filter) = intent
        .filters
        .iter()
        .find(|filter| filter.source_kind == FilterSourceKind::Population)
    {
        context.population = Some(render_filter_expr(&filter.value));
    } else {
        for (index, filter) in intent.filters.iter().enumerate() {
            if filter.source_kind != FilterSourceKind::Where {
                continue;
            }

            let is_population_filter = extract_filter_identifier(&filter.value)
                .map(|name| {
                    dataset_semantic_profile
                        .population_variables
                        .iter()
                        .any(|candidate| candidate == name)
                })
                .unwrap_or(false);
            if is_population_filter {
                context.population = Some(render_filter_expr(&filter.value));
                consumed_where_indexes.insert(index);
                break;
            }
        }
    }

    if let Some(filter) = intent
        .filters
        .iter()
        .find(|filter| filter.source_kind == FilterSourceKind::Visit)
    {
        context.visit = Some(render_filter_expr(&filter.value));
    } else if let Some(visit_variable) = dataset_semantic_profile.visit_variable.as_deref() {
        for (index, filter) in intent.filters.iter().enumerate() {
            if filter.source_kind != FilterSourceKind::Where
                || consumed_where_indexes.contains(&index)
            {
                continue;
            }

            let is_visit_filter = extract_filter_identifier(&filter.value)
                .map(|name| name == visit_variable)
                .unwrap_or(false);
            if is_visit_filter {
                context.visit = Some(render_filter_expr(&filter.value));
                consumed_where_indexes.insert(index);
                break;
            }
        }
    }

    context.residual_where_filters = intent
        .filters
        .iter()
        .enumerate()
        .filter(|(index, filter)| {
            filter.source_kind == FilterSourceKind::Where && !consumed_where_indexes.contains(index)
        })
        .map(|(_, filter)| render_filter_expr(&filter.value))
        .collect();

    context
}

fn build_default_resolution_trace(intent: &NormalizedSummaryIntent) -> Vec<DefaultResolutionStep> {
    let mut trace = Vec::new();

    trace.push(DefaultResolutionStep {
        field: "dataset".to_string(),
        resolved_value: intent.dataset.value.clone(),
        origin: value_origin_label(intent.dataset.origin).to_string(),
        reason: if intent.dataset.origin == ValueOrigin::Explicit {
            "作者显式给出了 use 数据集。".to_string()
        } else {
            "summary block 未显式指定 use，系统补入默认数据集。".to_string()
        },
        source: "summary-normalization-v0.1.dataset".to_string(),
    });

    trace.push(DefaultResolutionStep {
        field: "stats.continuous".to_string(),
        resolved_value: intent
            .stats_policy
            .continuous
            .value
            .iter()
            .map(|metric| metric.value.clone())
            .collect::<Vec<_>>()
            .join(", "),
        origin: value_origin_label(intent.stats_policy.continuous.origin).to_string(),
        reason: if intent.stats_policy.continuous.origin == ValueOrigin::Explicit {
            "作者显式指定了 continuous 指标。".to_string()
        } else {
            "continuous 变量未显式指定指标，系统补入默认统计描述。".to_string()
        },
        source: "summary-normalization-v0.1.stats.continuous".to_string(),
    });

    trace.push(DefaultResolutionStep {
        field: "stats.categorical".to_string(),
        resolved_value: intent
            .stats_policy
            .categorical
            .value
            .iter()
            .map(|metric| metric.value.clone())
            .collect::<Vec<_>>()
            .join(", "),
        origin: value_origin_label(intent.stats_policy.categorical.origin).to_string(),
        reason: if intent.stats_policy.categorical.origin == ValueOrigin::Explicit {
            "作者显式指定了 categorical 指标。".to_string()
        } else {
            "categorical 变量未显式指定指标，系统补入默认统计描述。".to_string()
        },
        source: "summary-normalization-v0.1.stats.categorical".to_string(),
    });

    trace.push(DefaultResolutionStep {
        field: "show".to_string(),
        resolved_value: intent
            .show_policy
            .items
            .iter()
            .map(show_item_label)
            .collect::<Vec<_>>()
            .join(", "),
        origin: value_origin_label(intent.show_policy.origin).to_string(),
        reason: if intent.show_policy.origin == ValueOrigin::Explicit {
            "作者显式指定了 show 选项。".to_string()
        } else {
            "作者未显式指定 show，系统补入默认 Total 列。".to_string()
        },
        source: "summary-normalization-v0.1.show".to_string(),
    });

    trace.push(DefaultResolutionStep {
        field: "compare".to_string(),
        resolved_value: if intent.compare_policy.enabled {
            format!(
                "columns={}; continuous={}; categorical={}",
                intent
                    .compare_policy
                    .result_columns
                    .value
                    .iter()
                    .map(|column| column.value.clone())
                    .collect::<Vec<_>>()
                    .join(","),
                intent.compare_policy.continuous_policy.value.value,
                intent.compare_policy.categorical_policy.value.value,
            )
        } else {
            "disabled".to_string()
        },
        origin: value_origin_label(intent.compare_policy.origin).to_string(),
        reason: if intent.compare_policy.enabled {
            "作者启用了 compare，系统带入指定或推断的方法。".to_string()
        } else {
            "作者未启用 compare，系统保持关闭。".to_string()
        },
        source: "summary-normalization-v0.1.compare".to_string(),
    });

    trace
}

fn show_item_label(item: &ShowItem) -> String {
    match item {
        ShowItem::Total => "total".to_string(),
        ShowItem::N => "n".to_string(),
        ShowItem::Missing => "missing".to_string(),
    }
}

fn build_execution_nodes(intent: &NormalizedSummaryIntent, result_key: &str) -> Vec<ExecutionNode> {
    vec![
        ExecutionNode {
            node_id: "node.normalize.summary".to_string(),
            stage: "normalize".to_string(),
            label: "Summary Intent Normalize".to_string(),
            engine: "tableout-core".to_string(),
            detail: format!("标准化 summary block，并补齐默认规则。result_key={result_key}"),
        },
        ExecutionNode {
            node_id: "node.render.filter".to_string(),
            stage: "subset".to_string(),
            label: "Subset Resolution".to_string(),
            engine: "tableout-core".to_string(),
            detail: if intent.filters.is_empty() {
                "无 population / visit / where 过滤，直接使用当前数据集。".to_string()
            } else {
                format!("按过滤管线生成子集：{}", render_filter_refs(intent))
            },
        },
        ExecutionNode {
            node_id: "node.render.summary".to_string(),
            stage: "summarize".to_string(),
            label: "Summary Aggregation".to_string(),
            engine: "builtin.summary.renderer".to_string(),
            detail: if let Some(group_by) = &intent.group_by {
                format!(
                    "按 `{}` 分组，对目标变量执行 {}。",
                    group_by.value,
                    if intent.compare_policy.enabled {
                        "分层汇总与 compare 占位计算"
                    } else {
                        "分层汇总"
                    }
                )
            } else {
                "未声明 by，对全部数据执行整体汇总。".to_string()
            },
        },
        ExecutionNode {
            node_id: "node.render.layout_graph".to_string(),
            stage: "layout".to_string(),
            label: "Layout Graph Assembly".to_string(),
            engine: "builtin.layout.summary".to_string(),
            detail: "生成 table layout graph、结构节点 provenance 与 HTML 投影。".to_string(),
        },
    ]
}

fn value_origin_label(origin: ValueOrigin) -> &'static str {
    match origin {
        ValueOrigin::Explicit => "explicit",
        ValueOrigin::Defaulted => "defaulted",
        ValueOrigin::Derived => "derived",
    }
}

fn render_single_filter_ref(filter: &FilterExprWithOrigin) -> String {
    format!(
        "{}: {}",
        filter_source_kind_label(filter.source_kind),
        render_filter_expr(&filter.value)
    )
}

fn render_filter_expr(expr: &FilterExpr) -> String {
    match expr {
        FilterExpr::Identifier(identifier) => identifier.value.clone(),
        FilterExpr::Literal(LiteralValue::String { value, .. }) => format!("\"{value}\""),
        FilterExpr::Literal(LiteralValue::Number { value, .. }) => value.clone(),
        FilterExpr::Comparison {
            left, op, right, ..
        } => format!(
            "{} {} {}",
            render_filter_expr(left),
            comparison_label(*op),
            render_filter_expr(right)
        ),
        FilterExpr::Not { expr, .. } => format!("not ({})", render_filter_expr(expr)),
        FilterExpr::Logical {
            left, op, right, ..
        } => format!(
            "({}) {} ({})",
            render_filter_expr(left),
            match op {
                LogicalOp::And => "and",
                LogicalOp::Or => "or",
            },
            render_filter_expr(right)
        ),
    }
}

fn extract_filter_identifier(expr: &FilterExpr) -> Option<&str> {
    match expr {
        FilterExpr::Identifier(identifier) => Some(identifier.value.as_str()),
        FilterExpr::Comparison { left, .. } => extract_filter_identifier(left),
        FilterExpr::Not { expr, .. } => extract_filter_identifier(expr),
        FilterExpr::Logical { .. } => None,
        FilterExpr::Literal(_) => None,
    }
}

fn comparison_label(op: ComparisonOp) -> &'static str {
    match op {
        ComparisonOp::Eq => "==",
        ComparisonOp::NotEq => "!=",
        ComparisonOp::Gt => ">",
        ComparisonOp::Gte => ">=",
        ComparisonOp::Lt => "<",
        ComparisonOp::Lte => "<=",
    }
}

fn filter_source_kind_label(kind: FilterSourceKind) -> &'static str {
    match kind {
        FilterSourceKind::Where => "where",
        FilterSourceKind::Population => "population",
        FilterSourceKind::Visit => "visit",
    }
}

fn statement_ref_for_filter(kind: FilterSourceKind) -> &'static str {
    match kind {
        FilterSourceKind::Where => "stmt:summary:where",
        FilterSourceKind::Population => "stmt:summary:population",
        FilterSourceKind::Visit => "stmt:summary:visit",
    }
}

fn slugify(value: &str) -> String {
    let mut slug = String::new();
    let mut last_was_separator = false;
    for ch in value.chars() {
        let mapped = if ch.is_ascii_alphanumeric() {
            ch.to_ascii_lowercase()
        } else {
            '-'
        };
        if mapped == '-' {
            if !last_was_separator && !slug.is_empty() {
                slug.push('-');
            }
            last_was_separator = true;
        } else {
            slug.push(mapped);
            last_was_separator = false;
        }
    }
    slug.trim_matches('-').to_string()
}

fn empty_axis_forest(axis: &str) -> AxisForest {
    AxisForest {
        axis: axis.to_string(),
        root_ids: Vec::new(),
        nodes: BTreeMap::new(),
        leaf_ids: Vec::new(),
        max_depth: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        compile_shell, execute_and_bind, render_html, CompileShellRequest, ExecuteBindingsRequest,
        RenderHtmlRequest,
    };
    use crate::binding::ReconciliationStatus;
    use crate::compiler::dsl_compiler::CompileDslRequest;
    use crate::render::preview_mode::PreviewMode;
    use crate::semantics::dataset_semantics::DatasetSemanticProfile;
    use crate::semantics::value_domain::{
        CategoryLevelProfile, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
    };
    use crate::semantics::variable_catalog::VariableCatalogEntry;
    use std::collections::BTreeMap;

    #[test]
    fn renders_summary_html_with_group_results() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "summary AGE+SEX by TRT01A\n  use ADSL\n  stats continuous=mean_sd\n  stats categorical=count_pct\n  show total\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["ITTFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "AGE".to_string(),
                        label: "AGE".to_string(),
                        technical_type: Some("IntegerLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "SEX".to_string(),
                        label: "SEX".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([
                    ("TRT01A".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "A".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "B".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    }),
                    ("SEX".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    }),
                ]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: None,
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,TRT01A,AGE,SEX,SAFFL\n01,A,40,Male,Y\n02,A,50,Female,Y\n03,B,60,Female,Y\n".to_string(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("Total (N=3)"));
        assert!(response.html.contains("45.0"));
        assert!(response.html.contains("Female"));
        assert!(response.html.contains("data-provenance-key"));
        assert!(response.html.contains("summary.context.group_by"));
        assert!(!response.html.contains("Profile Population Variables"));
        assert!(!response.html.contains("Metadata Treatment"));
        assert_eq!(response.layout_graph.version, "table-layout-v1");
        assert!(!response.layout_graph.grid.is_empty());
        assert!(!response.provenance_index.value_cells.is_empty());
        assert_eq!(response.preview_mode, PreviewMode::Final);
    }

    #[test]
    fn renders_summary_html_without_group_by_as_overall_table() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "summary AGE+SEX\n  use ADSL\n  stats continuous=mean_sd\n  stats categorical=count_pct\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: None,
                    population_variables: vec!["SAFFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "AGE".to_string(),
                        label: "AGE".to_string(),
                        technical_type: Some("IntegerLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "SEX".to_string(),
                        label: "SEX".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "SEX".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: None,
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,AGE,SEX\n01,40,Male\n02,50,Female\n03,60,Female\n".to_string(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("Overall (N=3)"));
        assert!(response.html.contains("50.0"));
        assert!(!response.html.contains("summary.context.group_by"));
    }

    #[test]
    fn renders_only_table_relevant_context_items() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "summary AGE by TRT01A\n  use ADSL\n  population SAFFL\n  visit AVISIT = \"Baseline\"\n  where AGE >= 18\n  stats continuous=mean_sd\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["SAFFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "AGE".to_string(),
                        label: "AGE".to_string(),
                        technical_type: Some("IntegerLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "SAFFL".to_string(),
                        label: "SAFFL".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Binary".to_string()),
                        semantic_role: Some("population_flag".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "AVISIT".to_string(),
                        label: "AVISIT".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("visit_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "A".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "B".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,TRT01A,AGE,SAFFL,AVISIT\n01,A,40,Y,Baseline\n02,A,50,Y,Baseline\n03,B,60,N,Week 4\n".to_string(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("summary.context.group_by"));
        assert!(response.html.contains("summary.context.population"));
        assert!(response.html.contains("summary.context.visit"));
        assert!(response.html.contains("summary.context.where"));
        assert!(response.html.contains("SAFFL == &quot;Y&quot;"));
        assert!(response.html.contains("AVISIT == &quot;Baseline&quot;"));
        assert!(response.html.contains("AGE &gt;= 18"));
        assert!(!response.html.contains("Metadata Treatment"));
        assert!(!response.html.contains("Profile Population Variables"));
    }

    #[test]
    fn promotes_where_derived_population_out_of_generic_filter() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "summary AGE by TRT01A\n  use ADSL\n  where SAFFL == \"Y\"\n  stats continuous=mean_sd\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["SAFFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "AGE".to_string(),
                        label: "AGE".to_string(),
                        technical_type: Some("IntegerLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "SAFFL".to_string(),
                        label: "SAFFL".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Binary".to_string()),
                        semantic_role: Some("population_flag".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![CategoryLevelProfile {
                            value: "A".to_string(),
                            label: "A".to_string(),
                            order: 0,
                        }],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,TRT01A,AGE,SAFFL\n01,A,40,Y\n02,A,50,Y\n".to_string(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("summary.context.population"));
        assert!(!response.html.contains("summary.context.where"));
    }

    #[test]
    fn renders_final_table_from_resolved_domain_members() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "summary SEX by TRT01A\n  use ADSL\n  stats categorical=count_pct\n  show total\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["ITTFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "SEX".to_string(),
                        label: "SEX".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([
                    ("TRT01A".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "A".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "B".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    }),
                    ("SEX".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    }),
                ]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: None,
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,TRT01A,SEX,SAFFL\n01,A,Male,Y\n02,A,Male,Y\n".to_string(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("A (N=2)"));
        assert!(response.html.contains("B (N=0)"));
        assert!(response.html.contains("Male"));
        assert!(response.html.contains("Female"));
        assert!(response.html.contains("0 (0.0%)"));
    }

    #[test]
    fn binding_contract_reuses_resolved_members() {
        let bindings = execute_and_bind(&ExecuteBindingsRequest {
            compile_request: CompileDslRequest {
                source:
                    "summary SEX by TRT01A\n  use ADSL\n  stats categorical=count_pct\n  show total\nend"
                        .to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["ITTFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "SEX".to_string(),
                        label: "SEX".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([
                    (
                        "TRT01A".to_string(),
                        VariableDomainProfile {
                            domain_kind: ValueDomainKind::Categorical,
                            levels: vec![
                                CategoryLevelProfile {
                                    value: "A".to_string(),
                                    label: "A".to_string(),
                                    order: 0,
                                },
                                CategoryLevelProfile {
                                    value: "B".to_string(),
                                    label: "B".to_string(),
                                    order: 1,
                                },
                            ],
                            source: ValueDomainSource::Merged,
                        },
                    ),
                    (
                        "SEX".to_string(),
                        VariableDomainProfile {
                            domain_kind: ValueDomainKind::Categorical,
                            levels: vec![
                                CategoryLevelProfile {
                                    value: "Male".to_string(),
                                    label: "Male".to_string(),
                                    order: 0,
                                },
                                CategoryLevelProfile {
                                    value: "Female".to_string(),
                                    label: "Female".to_string(),
                                    order: 1,
                                },
                            ],
                            source: ValueDomainSource::Merged,
                        },
                    ),
                ]),
            },
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: None,
                population_variables: vec!["SAFFL".to_string()],
            },
            csv_text: "USUBJID,TRT01A,SEX,SAFFL\n01,A,Male,Y\n02,A,Male,Y\n".to_string(),
        });

        assert!(bindings
            .member_contract
            .planned_members
            .column_members
            .iter()
            .any(|member| member.value.as_deref() == Some("B")));
        assert!(bindings
            .member_contract
            .planned_members
            .row_members
            .iter()
            .any(|member| member.value.as_deref() == Some("Female")));
        assert_eq!(
            bindings.member_contract.reconciliation.status,
            ReconciliationStatus::Compatible
        );
    }

    #[test]
    fn compiles_shell_without_csv_rows() {
        let response = compile_shell(&CompileShellRequest {
            compile_request: CompileDslRequest {
                source: "summary AGE+SEX by TRT01A\n  use ADSL\n  stats continuous=mean_sd\n  stats categorical=count_pct\n  show total\nend".to_string(),
                dataset_name: "ADSL".to_string(),
                dataset_semantic_profile: Some(DatasetSemanticProfile {
                    dataset_name: "ADSL".to_string(),
                    grain: "subject".to_string(),
                    dataset_class: Some("adsl".to_string()),
                    subject_id_variable: Some("USUBJID".to_string()),
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: vec!["ITTFL".to_string()],
                }),
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "AGE".to_string(),
                        label: "AGE".to_string(),
                        technical_type: Some("IntegerLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "SEX".to_string(),
                        label: "SEX".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("baseline_characteristic".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([
                    ("TRT01A".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "A".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "B".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    }),
                    ("SEX".to_string(), VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    }),
                ]),
            },
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["ITTFL".to_string()],
            },
        });

        assert!(response.diagnostics.is_empty());
        assert!(!response.shell.layout_graph.grid.is_empty());
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .filter(|cell| cell.value_ref.is_some())
            .all(|cell| !cell.text.is_empty()));
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .any(|cell| cell.text.contains("XX")));
    }

    #[test]
    fn compiles_contrast_shell_without_bound_values() {
        let response = compile_shell(&CompileShellRequest {
            compile_request: CompileDslRequest {
                source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  report estimate_ci, p_value\nend".to_string(),
                dataset_name: "ADLB".to_string(),
                dataset_semantic_profile: None,
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "CHG".to_string(),
                        label: "CHG".to_string(),
                        technical_type: Some("FloatLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("analysis_value".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "Active".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADLB".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adlb".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["ITTFL".to_string()],
            },
        });

        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .filter(|cell| cell.value_ref.is_some())
            .all(|cell| !cell.text.is_empty()));
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .any(|cell| cell.text == "Estimate"));
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .any(|cell| cell.text == "95% CI"));
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .any(|cell| cell.text == "XX.X"));
        assert!(response
            .shell
            .layout_graph
            .grid
            .iter()
            .any(|cell| cell.text == "[XX.X, XX.X]"));
    }

    #[test]
    fn renders_contrast_final_preview_from_projection_contract() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  report estimate_ci, p_value\nend".to_string(),
                dataset_name: "ADLB".to_string(),
                dataset_semantic_profile: None,
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "CHG".to_string(),
                        label: "CHG".to_string(),
                        technical_type: Some("FloatLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("analysis_value".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "Active".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADLB".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adlb".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["ITTFL".to_string()],
            },
            csv_text: String::new(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("[-0."));
        assert!(response.html.contains("Estimate"));
        assert!(response.html.contains("95% CI"));
        assert!(response.html.contains("P Value"));
    }

    #[test]
    fn renders_fanout_equivalence_contrast_as_single_decision_table() {
        let response = render_html(&RenderHtmlRequest {
            compile_request: CompileDslRequest {
                source: "contrast CHG by TRT01A\n  use ADLB\n  compare reference \"Placebo\" vs \"Drug A\", \"Drug B\"\n  equivalence 0.1\nend"
                    .to_string(),
                dataset_name: "ADLB".to_string(),
                dataset_semantic_profile: None,
                variable_catalog: vec![
                    VariableCatalogEntry {
                        name: "CHG".to_string(),
                        label: "CHG".to_string(),
                        technical_type: Some("FloatLike".to_string()),
                        analysis_type: Some("Continuous".to_string()),
                        semantic_role: Some("analysis_value".to_string()),
                    },
                    VariableCatalogEntry {
                        name: "TRT01A".to_string(),
                        label: "TRT01A".to_string(),
                        technical_type: Some("StringLike".to_string()),
                        analysis_type: Some("Categorical".to_string()),
                        semantic_role: Some("treatment_variable".to_string()),
                    },
                ],
                variable_domains: BTreeMap::from([(
                    "TRT01A".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "PBO".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "A".to_string(),
                                label: "Drug A".to_string(),
                                order: 1,
                            },
                            CategoryLevelProfile {
                                value: "B".to_string(),
                                label: "Drug B".to_string(),
                                order: 2,
                            },
                        ],
                        source: ValueDomainSource::ProfiledData,
                    },
                )]),
            },
            compile_response: None,
            active_block_index: None,
            dataset_semantic_profile: DatasetSemanticProfile {
                dataset_name: "ADLB".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adlb".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: Some("AVISIT".to_string()),
                population_variables: vec!["ITTFL".to_string()],
            },
            csv_text: String::new(),
            preview_mode: PreviewMode::Final,
        });

        assert!(response.html.contains("Drug A vs Placebo"));
        assert!(response.html.contains("Drug B vs Placebo"));
        assert!(response.html.contains("Margin Lower"));
        assert!(response.html.contains("Margin Upper"));
    }
}
