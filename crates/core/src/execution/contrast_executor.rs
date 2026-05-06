use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::binding::{
    reconcile_shape, BindingMemberContract, BindingProjectionContract, BindingProjectionSlot,
    BoundCellValue, ResultBindingSpec,
};
use crate::compiler::{
    AxisMember, AxisMemberResolution, CompiledContrastContract, ShellSpec, TableSpec,
};
use crate::execution::contrast_provider_registry::{
    execute_builtin_contrast_provider, resolve_contrast_provider_entry, ContrastProviderRouteKind,
};
use crate::execution::plugin_executor::{
    build_contrast_plugin_execution_plan, ContrastPluginExecutionRequest, PluginExecutionPlan,
};
use crate::provenance::{
    BindingRef, CellProvenance, DatasetRef, DefaultResolutionStep, DslRef, ExecutionNode,
    ProvenanceIndex, RuleRefs,
};
use crate::render::layout_graph::{
    AxisForest, AxisForestBundle, AxisNode, AxisNodeRenderHints, AxisNodeSemantics, GridRegion,
    LayoutCell, LayoutCellRenderHints, LayoutRegionMap, TableLayoutGraph, ValueRef,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastBoundResultTable {
    pub title: String,
    pub column_labels: Vec<String>,
    pub row_labels: Vec<String>,
    pub row_header_layers: Vec<Vec<String>>,
    pub values: Vec<Vec<String>>,
}

#[derive(Debug, Clone)]
struct ContrastColumnLeafSpec {
    leaf_id: String,
    section_label: String,
    section_key: String,
    section_role: String,
    section_order: usize,
    slot_key: String,
    slot_label: String,
    field_keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastExecutionRequest {
    pub contract: CompiledContrastContract,
    pub csv_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContrastExecutionPlan {
    pub dataset_name: String,
    pub endpoint_variable: String,
    pub analysis_variable: String,
    pub group_variable: String,
    pub method_name: Option<String>,
    pub plugin_key: String,
    pub provider_key: String,
    pub provider_route: ContrastProviderRouteKind,
    pub provider_registration_source: crate::execution::builtin_registry::RegistrationSourceKind,
    pub provider_capability_version: String,
    pub provider_compatibility_range: String,
    pub provider_input_schema_keys: Vec<String>,
    pub provider_output_schema_keys: Vec<String>,
    pub report_bundle_key: String,
    pub shell_key: String,
    pub group_members: Vec<String>,
    pub row_members: Vec<String>,
    pub column_members: Vec<String>,
    pub projection_slots: Vec<String>,
    pub plugin_plan: PluginExecutionPlan,
    pub diagnostics: Vec<String>,
}

// contrast core executor 现在负责消费 compiler contract 里的 method-family route，
// 再把统一结构合同移交给 plugin executor，避免执行阶段重新猜 plugin 和 report slot。
pub fn build_contrast_execution_plan(request: &ContrastExecutionRequest) -> ContrastExecutionPlan {
    let contract = &request.contract;
    let mut diagnostics = Vec::new();
    let provider_entry = resolve_contrast_provider_entry(contract);

    if contract.group_members.is_empty() {
        diagnostics.push(
            "contrast contract 当前未解析到 group members；后续执行可能需要 observed fallback 或显式 reference/comparator。"
                .to_string(),
        );
    }

    if contract.projection_slots.is_empty() {
        diagnostics.push(
            "contrast contract 当前未显式声明 projection slots；后续应由 capability 默认 report items 补齐。"
                .to_string(),
        );
    }

    let plugin_plan = build_contrast_plugin_execution_plan(&ContrastPluginExecutionRequest {
        plugin_key: contract.plugin_binding_hint.plugin_key.clone(),
        dataset_name: contract.intent.dataset.value.clone(),
        contrast_contract: contract.clone(),
    });
    diagnostics.extend(plugin_plan.diagnostics.iter().cloned());
    diagnostics.extend(contract.diagnostics.iter().cloned());
    diagnostics.extend(provider_entry.provider_diagnostics.iter().cloned());

    ContrastExecutionPlan {
        dataset_name: contract.intent.dataset.value.clone(),
        endpoint_variable: contract.intent.endpoint_variable.value.clone(),
        analysis_variable: contract.intent.analysis_variable.value.clone(),
        group_variable: contract.intent.group_by.value.clone(),
        method_name: Some(contract.plugin_binding_hint.method_name.clone()),
        plugin_key: contract.plugin_binding_hint.plugin_key.clone(),
        provider_key: provider_entry.provider_key,
        provider_route: provider_entry.route_kind,
        provider_registration_source: provider_entry.registration_source,
        provider_capability_version: provider_entry.capability_version,
        provider_compatibility_range: provider_entry.compatibility_range,
        provider_input_schema_keys: provider_entry.input_schema_keys,
        provider_output_schema_keys: provider_entry.output_schema_keys,
        report_bundle_key: contract.report_bundle.bundle_key.clone(),
        shell_key: contract.shell_binding.shell_key.clone(),
        group_members: contract
            .group_members
            .iter()
            .map(|member| member.label.clone())
            .collect(),
        row_members: contract
            .row_axis_resolution
            .row_members
            .iter()
            .map(|member| member.label.clone())
            .collect(),
        column_members: contract
            .column_axis_resolution
            .column_members
            .iter()
            .map(|member| member.label.clone())
            .collect(),
        projection_slots: contract
            .projection_slots
            .iter()
            .map(|slot| slot.key.clone())
            .collect(),
        plugin_plan,
        diagnostics,
    }
}

pub fn execute_contrast() -> &'static str {
    "contrast_result"
}

fn build_contrast_bound_result_table(
    request: &ContrastExecutionRequest,
    column_leaf_specs: &[ContrastColumnLeafSpec],
) -> ContrastBoundResultTable {
    let title = request
        .contract
        .intent
        .title
        .value
        .clone()
        .unwrap_or_else(|| {
            format!(
                "Contrast {} by {}",
                request.contract.intent.endpoint_variable.value,
                request.contract.intent.group_by.value
            )
        });
    let column_labels = request
        .contract
        .column_axis_resolution
        .column_members
        .iter()
        .map(|member| member.label.clone())
        .collect::<Vec<_>>();
    let row_labels = request
        .contract
        .row_axis_resolution
        .row_members
        .iter()
        .map(|member| member.label.clone())
        .collect::<Vec<_>>();
    let row_header_layers = row_labels
        .iter()
        .map(|label| vec![label.clone()])
        .collect::<Vec<_>>();
    let values = request
        .contract
        .row_axis_resolution
        .row_members
        .iter()
        .map(|row_member| {
            column_leaf_specs
                .iter()
                .map(|leaf| {
                    let result_fields = build_contrast_result_fields(
                        request.csv_text.as_deref(),
                        &request.contract,
                        row_member.label.as_str(),
                        leaf,
                    );
                    contrast_bound_cell_text(
                        &request.contract,
                        row_member.label.as_str(),
                        leaf,
                        &result_fields,
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    ContrastBoundResultTable {
        title,
        column_labels,
        row_labels,
        row_header_layers,
        values,
    }
}

// 当前 contrast 先把 plugin plan 的 output schema 投影到一个正式 TableSpec，
// 这样 final/export 可以先复用同一份壳对象和 binding/projection 合同。
// 等真实插件结果接入后，只需要替换 cell text/result_key 的填充值，不需要再改表结构链路。
pub fn build_contrast_table_spec(request: &ContrastExecutionRequest) -> TableSpec {
    let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
    let bound_table = build_contrast_bound_result_table(request, &column_leaf_specs);
    let shell = build_contrast_shell(&request.contract, &bound_table, &column_leaf_specs);
    let bindings =
        build_contrast_bindings(&request.contract, &bound_table, &shell, &column_leaf_specs);

    TableSpec {
        table_id: shell.table_id.clone(),
        shell,
        bindings,
    }
}

pub fn build_contrast_table_spec_group(
    contracts: &[CompiledContrastContract],
    csv_text: Option<&str>,
) -> TableSpec {
    let primary = combine_contrast_contracts_for_group(contracts);
    let column_leaf_specs = build_contrast_column_leaf_specs(&primary);
    let bound_table =
        build_contrast_bound_result_table_group(contracts, &primary, csv_text, &column_leaf_specs);
    let shell = build_contrast_shell(&primary, &bound_table, &column_leaf_specs);
    let bindings = build_contrast_bindings(&primary, &bound_table, &shell, &column_leaf_specs);

    TableSpec {
        table_id: shell.table_id.clone(),
        shell,
        bindings,
    }
}

fn build_contrast_shell(
    contract: &CompiledContrastContract,
    bound_table: &ContrastBoundResultTable,
    column_leaf_specs: &[ContrastColumnLeafSpec],
) -> ShellSpec {
    let table_id = format!(
        "contrast.{}.{}",
        slugify(&contract.intent.analysis_variable.value),
        slugify(&contract.intent.group_by.value)
    );
    let layout_graph =
        build_contrast_layout_graph(&table_id, contract, bound_table, column_leaf_specs);

    ShellSpec {
        shell_id: format!("shell.{table_id}"),
        table_id,
        title: bound_table.title.clone(),
        dataset_name: contract.intent.dataset.value.clone(),
        group_by: contract.intent.group_by.value.clone(),
        grain: "contrast".to_string(),
        context_items: vec![
            crate::compiler::shell_spec::SummaryContextItem {
                label: "Method".to_string(),
                value: contract.plugin_binding_hint.method_name.clone(),
                provenance_key: format!(
                    "context.method.{}",
                    contract.plugin_binding_hint.method_name
                ),
            },
            crate::compiler::shell_spec::SummaryContextItem {
                label: "Response".to_string(),
                value: contract.intent.endpoint_variable.value.clone(),
                provenance_key: format!(
                    "context.response.{}",
                    contract.intent.endpoint_variable.value
                ),
            },
            crate::compiler::shell_spec::SummaryContextItem {
                label: "Shell".to_string(),
                value: contract.shell_binding.shell_label.clone(),
                provenance_key: format!("context.shell.{}", contract.shell_binding.shell_key),
            },
            crate::compiler::shell_spec::SummaryContextItem {
                label: "Compare Strategy".to_string(),
                value: contract.compare_strategy.strategy_label.clone(),
                provenance_key: format!(
                    "context.compare_strategy.{}",
                    contract.compare_strategy.strategy_key
                ),
            },
            crate::compiler::shell_spec::SummaryContextItem {
                label: "Decision Rule".to_string(),
                value: contract
                    .decision_binding
                    .as_ref()
                    .map(|binding| binding.conclusion_rule_label.clone())
                    .unwrap_or_else(|| "None".to_string()),
                provenance_key: format!(
                    "context.decision_rule.{}",
                    contract
                        .decision_binding
                        .as_ref()
                        .map(|binding| binding.conclusion_rule_key.as_str())
                        .unwrap_or("none")
                ),
            },
        ],
        provenance_index: ProvenanceIndex::default(),
        layout_graph,
    }
}

fn build_contrast_layout_graph(
    table_id: &str,
    contract: &CompiledContrastContract,
    bound_table: &ContrastBoundResultTable,
    column_leaf_specs: &[ContrastColumnLeafSpec],
) -> TableLayoutGraph {
    let row_count = bound_table.row_labels.len();
    let row_header_width = bound_table
        .row_header_layers
        .iter()
        .map(|labels| labels.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let column_count = column_leaf_specs.len();
    let column_header_depth = if uses_section_measure_columns(contract) {
        2
    } else {
        1
    };
    let mut grid = Vec::new();

    let row_axis_roles = normalized_row_axis_role_labels(contract, row_header_width);
    for (index, role_label) in row_axis_roles.iter().enumerate() {
        grid.push(LayoutCell {
            id: format!("{table_id}.corner.{index}"),
            kind: "stub".to_string(),
            region: "corner".to_string(),
            grid_row: 0,
            grid_column: index,
            rowspan: column_header_depth,
            colspan: 1,
            text: role_label.clone(),
            row_axis_path: Vec::new(),
            column_axis_path: Vec::new(),
            page_axis_path: Vec::new(),
            row_leaf_id: None,
            column_leaf_id: None,
            page_leaf_id: None,
            value_ref: None,
            render_hints: LayoutCellRenderHints {
                css_class: Some("contrast-corner".to_string()),
                text_align: "left".to_string(),
                clickable: false,
                emphasize: true,
            },
            provenance_id: format!("{table_id}.corner.{index}"),
        });
    }

    if uses_section_measure_columns(contract) {
        let mut start_index = 0usize;
        for (section_key, section_label, span, _) in contrast_column_sections(column_leaf_specs) {
            grid.push(LayoutCell {
                id: format!("{table_id}.column.section.{section_key}"),
                kind: "header".to_string(),
                region: "column_header".to_string(),
                grid_row: 0,
                grid_column: start_index + row_header_width,
                rowspan: 1,
                colspan: span,
                text: section_label,
                row_axis_path: Vec::new(),
                column_axis_path: vec![format!("column.section.{section_key}")],
                page_axis_path: Vec::new(),
                row_leaf_id: None,
                column_leaf_id: None,
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some("contrast-column-group-header".to_string()),
                    text_align: "center".to_string(),
                    clickable: false,
                    emphasize: true,
                },
                provenance_id: format!("{table_id}.column.section.{section_key}"),
            });
            start_index += span;
        }

        for (index, leaf) in column_leaf_specs.iter().enumerate() {
            grid.push(LayoutCell {
                id: format!("{table_id}.column.leaf.{index}"),
                kind: "header".to_string(),
                region: "column_header".to_string(),
                grid_row: 1,
                grid_column: index + row_header_width,
                rowspan: 1,
                colspan: 1,
                text: leaf.slot_label.clone(),
                row_axis_path: Vec::new(),
                column_axis_path: vec![leaf.leaf_id.clone()],
                page_axis_path: Vec::new(),
                row_leaf_id: None,
                column_leaf_id: Some(leaf.leaf_id.clone()),
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some("contrast-column-header".to_string()),
                    text_align: "center".to_string(),
                    clickable: false,
                    emphasize: true,
                },
                provenance_id: format!("{table_id}.column.leaf.{index}"),
            });
        }
    } else {
        for (index, leaf) in column_leaf_specs.iter().enumerate() {
            grid.push(LayoutCell {
                id: format!("{table_id}.column.leaf.{index}"),
                kind: "header".to_string(),
                region: "column_header".to_string(),
                grid_row: 0,
                grid_column: index + row_header_width,
                rowspan: 1,
                colspan: 1,
                text: leaf.slot_label.clone(),
                row_axis_path: Vec::new(),
                column_axis_path: vec![leaf.leaf_id.clone()],
                page_axis_path: Vec::new(),
                row_leaf_id: None,
                column_leaf_id: Some(leaf.leaf_id.clone()),
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some("contrast-column-header".to_string()),
                    text_align: "center".to_string(),
                    clickable: false,
                    emphasize: true,
                },
                provenance_id: format!("{table_id}.column.leaf.{index}"),
            });
        }
    }

    for (row_index, _) in bound_table.row_labels.iter().enumerate() {
        for (header_index, header_label) in bound_table.row_header_layers[row_index]
            .iter()
            .enumerate()
        {
            grid.push(LayoutCell {
                id: format!("{table_id}.row.{row_index}.header.{header_index}"),
                kind: "stub".to_string(),
                region: "row_header".to_string(),
                grid_row: row_index + column_header_depth,
                grid_column: header_index,
                rowspan: 1,
                colspan: 1,
                text: header_label.clone(),
                row_axis_path: vec![format!("row.{}", row_index)],
                column_axis_path: Vec::new(),
                page_axis_path: Vec::new(),
                row_leaf_id: Some(format!("row.{}", row_index)),
                column_leaf_id: None,
                page_leaf_id: None,
                value_ref: None,
                render_hints: LayoutCellRenderHints {
                    css_class: Some("contrast-row-header".to_string()),
                    text_align: "left".to_string(),
                    clickable: false,
                    emphasize: false,
                },
                provenance_id: format!("{table_id}.row.{row_index}.header.{header_index}"),
            });
        }

        for (column_index, text) in bound_table.values[row_index].iter().enumerate() {
            let provenance_id = format!("{table_id}.value.{row_index}.{column_index}");
            grid.push(LayoutCell {
                id: provenance_id.clone(),
                kind: "value".to_string(),
                region: "body".to_string(),
                grid_row: row_index + column_header_depth,
                grid_column: column_index + row_header_width,
                rowspan: 1,
                colspan: 1,
                text: String::new(),
                row_axis_path: vec![format!("row.{}", row_index)],
                column_axis_path: vec![column_leaf_specs[column_index].leaf_id.clone()],
                page_axis_path: Vec::new(),
                row_leaf_id: Some(format!("row.{}", row_index)),
                column_leaf_id: Some(column_leaf_specs[column_index].leaf_id.clone()),
                page_leaf_id: None,
                value_ref: Some(ValueRef {
                    result_key: format!("{table_id}.result.{row_index}.{column_index}"),
                    value_kind: "contrast_estimate".to_string(),
                    formatter: formatter_key_for_slot(contract, &column_leaf_specs[column_index]),
                }),
                render_hints: LayoutCellRenderHints {
                    css_class: Some("contrast-value".to_string()),
                    text_align: "center".to_string(),
                    clickable: true,
                    emphasize: false,
                },
                provenance_id,
            });
            let _ = text;
        }
    }

    TableLayoutGraph {
        version: "1".to_string(),
        table_id: table_id.to_string(),
        axes: AxisForestBundle {
            row: build_axis_forest("row", &contract.row_axis_resolution.row_members),
            column: build_contrast_column_forest(contract, &column_leaf_specs),
            page: AxisForest {
                axis: "page".to_string(),
                root_ids: Vec::new(),
                nodes: BTreeMap::new(),
                leaf_ids: Vec::new(),
                max_depth: 0,
            },
        },
        regions: LayoutRegionMap {
            corner: GridRegion {
                row_start: 0,
                row_end: column_header_depth - 1,
                column_start: 0,
                column_end: row_header_width - 1,
            },
            column_header: GridRegion {
                row_start: 0,
                row_end: column_header_depth - 1,
                column_start: row_header_width,
                column_end: row_header_width + column_count - 1,
            },
            row_header: GridRegion {
                row_start: column_header_depth,
                row_end: row_count + column_header_depth - 1,
                column_start: 0,
                column_end: row_header_width - 1,
            },
            body: GridRegion {
                row_start: column_header_depth,
                row_end: row_count + column_header_depth - 1,
                column_start: row_header_width,
                column_end: row_header_width + column_count - 1,
            },
            footer: None,
        },
        grid,
        footnotes: Vec::new(),
        display_rules: Vec::new(),
    }
}

fn normalized_row_axis_role_labels(
    contract: &CompiledContrastContract,
    row_header_width: usize,
) -> Vec<String> {
    let mut labels = contract
        .shell_binding
        .row_axis_roles
        .iter()
        .map(|role| match role.as_str() {
            "visit" => "Visit".to_string(),
            "comparison" | "contrast_member" => "Comparison".to_string(),
            "endpoint" => "Endpoint".to_string(),
            "subgroup" => "Subgroup".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>();
    while labels.len() < row_header_width {
        labels.push(
            labels
                .last()
                .cloned()
                .unwrap_or_else(|| "Row".to_string()),
        );
    }
    labels.truncate(row_header_width);
    labels
}

fn combine_contrast_contracts_for_group(
    contracts: &[CompiledContrastContract],
) -> CompiledContrastContract {
    let mut primary = contracts
        .first()
        .cloned()
        .expect("at least one contrast contract");

    if contracts.len() <= 1 {
        return primary;
    }

    primary.row_axis_resolution = combined_group_row_axis_resolution(contracts, &primary);

    primary
}

fn build_contrast_bound_result_table_group(
    contracts: &[CompiledContrastContract],
    primary: &CompiledContrastContract,
    csv_text: Option<&str>,
    column_leaf_specs: &[ContrastColumnLeafSpec],
) -> ContrastBoundResultTable {
    let title = primary.intent.title.value.clone().unwrap_or_else(|| {
        format!(
            "Contrast {} by {}",
            primary.intent.endpoint_variable.value, primary.intent.group_by.value
        )
    });
    let column_labels = primary
        .column_axis_resolution
        .column_members
        .iter()
        .map(|member| member.label.clone())
        .collect::<Vec<_>>();
    let row_specs = group_row_specs(contracts, primary);
    let row_labels = row_specs
        .iter()
        .map(|spec| spec.row_label.clone())
        .collect::<Vec<_>>();
    let row_header_layers = row_specs
        .iter()
        .map(|spec| spec.header_labels.clone())
        .collect::<Vec<_>>();

    let values = row_specs
        .iter()
        .map(|row_spec| {
            column_leaf_specs
                .iter()
                .map(|leaf| {
                    let source_contract = contracts
                        .get(row_spec.contract_index)
                        .unwrap_or(primary);
                    let result_fields =
                        build_contrast_result_fields(csv_text, source_contract, &row_spec.row_label, leaf);
                    contrast_bound_cell_text(
                        source_contract,
                        &row_spec.row_label,
                        leaf,
                        &result_fields,
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    ContrastBoundResultTable {
        title,
        column_labels,
        row_labels,
        row_header_layers,
        values,
    }
}

fn build_axis_forest(axis: &str, members: &[AxisMember]) -> AxisForest {
    let mut nodes = BTreeMap::new();
    let mut root_ids = Vec::new();
    let mut leaf_ids = Vec::new();

    for (index, member) in members.iter().enumerate() {
        let id = format!("{axis}.leaf.{index}");
        root_ids.push(id.clone());
        leaf_ids.push(id.clone());
        nodes.insert(
            id.clone(),
            AxisNode {
                id: id.clone(),
                axis: axis.to_string(),
                role: member.role.clone(),
                label: member.label.clone(),
                short_label: None,
                order: index,
                depth: 0,
                parent_id: None,
                parent_chain: Vec::new(),
                child_ids: Vec::new(),
                sibling_key: member.value.clone().unwrap_or_else(|| member.label.clone()),
                lineage_key: format!("{axis}.{}", member.label),
                leaf_span: 1,
                header_depth_span: 1,
                semantics: AxisNodeSemantics {
                    variable: member.variable.clone(),
                    level: member.value.clone(),
                    measure: (member.role == "measure").then(|| member.label.clone()),
                    statistic: None,
                    unit: None,
                    cohort_size: None,
                    cohort_size_mode: "none".to_string(),
                    population_ref: None,
                    visit_ref: None,
                    semantic_tags: vec![member.role.clone()],
                },
                render_hints: AxisNodeRenderHints {
                    css_role: member.role.clone(),
                    sticky: axis == "row",
                    emphasize: axis == "column",
                    indentation_level: None,
                    suppress_repeat_label: false,
                },
                provenance_id: format!("{axis}.member.{index}"),
            },
        );
    }

    AxisForest {
        axis: axis.to_string(),
        root_ids,
        nodes,
        leaf_ids,
        max_depth: usize::from(!members.is_empty()),
    }
}

fn build_contrast_column_leaf_specs(
    contract: &CompiledContrastContract,
) -> Vec<ContrastColumnLeafSpec> {
    if uses_section_measure_columns(contract) {
        build_single_contract_section_leaf_specs(contract)
    } else {
        contract
            .projection_slots
            .iter()
            .map(|slot| ContrastColumnLeafSpec {
                leaf_id: format!("column.measure.{}", slot.key),
                section_label: "measure".to_string(),
                section_key: "measure".to_string(),
                section_role: "measure".to_string(),
                section_order: 0,
                slot_key: slot.key.clone(),
                slot_label: slot.label.clone(),
                field_keys: slot.field_keys.clone(),
            })
            .collect()
    }
}

fn contrast_column_slot_order(slot_key: &str) -> usize {
    match slot_key {
        "group_ref" | "group_cmp" => 0,
        "n" => 0,
        "value_ci" => 1,
        "estimate" => 2,
        "ci95" | "ci" => 3,
        "p_value" => 4,
        "margin" => 5,
        "margin_lower" => 6,
        "margin_upper" => 7,
        "decision" => 8,
        _ => 99,
    }
}

fn build_single_contract_section_leaf_specs(
    contract: &CompiledContrastContract,
) -> Vec<ContrastColumnLeafSpec> {
    let mut leaf_specs = Vec::new();
    let reference = contract.scope_resolution.reference.as_ref();
    let comparator = contract.scope_resolution.comparators.first();

    if reference.is_some() {
        append_group_section_leaf_specs(
            &mut leaf_specs,
            0,
            "Reference",
            "ref",
            contract,
        );
    }

    if comparator.is_some() {
        append_group_section_leaf_specs(
            &mut leaf_specs,
            1,
            "Comparator",
            "cmp",
            contract,
        );
    }

    append_contrast_section_leaf_specs(
        &mut leaf_specs,
        2,
        "Contrast",
        &contract.comparison_unit.comparison_label,
        contract,
    );

    leaf_specs.sort_by_key(|leaf| (leaf.section_order, contrast_column_slot_order(&leaf.slot_key)));
    leaf_specs
}

fn append_group_section_leaf_specs(
    leaf_specs: &mut Vec<ContrastColumnLeafSpec>,
    section_order: usize,
    section_label: &str,
    side: &str,
    contract: &CompiledContrastContract,
) {
    leaf_specs.push(ContrastColumnLeafSpec {
        leaf_id: format!("column.{side}.group"),
        section_label: section_label.to_string(),
        section_key: side.to_string(),
        section_role: "group".to_string(),
        section_order,
        slot_key: format!("group_{side}"),
        slot_label: "Group".to_string(),
        field_keys: vec![format!("group_label_{side}")],
    });

    if contract
        .projection_slots
        .iter()
        .any(|slot| matches!(slot.key.as_str(), "n_ref" | "n_cmp"))
    {
        leaf_specs.push(ContrastColumnLeafSpec {
            leaf_id: format!("column.{side}.n"),
            section_label: section_label.to_string(),
            section_key: side.to_string(),
            section_role: "group".to_string(),
            section_order,
            slot_key: "n".to_string(),
            slot_label: "N".to_string(),
            field_keys: vec![format!("n_{side}")],
        });
    }

    if contract
        .projection_slots
        .iter()
        .any(|slot| matches!(slot.key.as_str(), "estimate_ref" | "estimate_cmp"))
    {
        leaf_specs.push(ContrastColumnLeafSpec {
            leaf_id: format!("column.{side}.value_ci"),
            section_label: section_label.to_string(),
            section_key: side.to_string(),
            section_role: "group".to_string(),
            section_order,
            slot_key: "value_ci".to_string(),
            slot_label: "Value (95% CI)".to_string(),
            field_keys: vec![
                format!("estimate_{side}"),
                format!("ci_lower_{side}"),
                format!("ci_upper_{side}"),
            ],
        });
    }
}

fn append_contrast_section_leaf_specs(
    leaf_specs: &mut Vec<ContrastColumnLeafSpec>,
    section_order: usize,
    section_label: &str,
    section_key_seed: &str,
    contract: &CompiledContrastContract,
) {
    for slot in contract.projection_slots.iter().filter(|slot| {
        !matches!(
            slot.key.as_str(),
            "n_ref" | "n_cmp" | "estimate_ref" | "estimate_cmp"
        )
    }) {
        leaf_specs.push(ContrastColumnLeafSpec {
            leaf_id: format!("column.contrast.{}.{}", slugify(section_key_seed), slot.key),
            section_label: section_label.to_string(),
            section_key: "contrast".to_string(),
            section_role: "contrast".to_string(),
            section_order,
            slot_key: slot.key.clone(),
            slot_label: slot.label.clone(),
            field_keys: slot.field_keys.clone(),
        });
    }
}

fn combined_group_row_axis_resolution(
    contracts: &[CompiledContrastContract],
    primary: &CompiledContrastContract,
) -> AxisMemberResolution {
    let row_members = group_row_specs(contracts, primary)
        .into_iter()
        .enumerate()
        .map(|(index, spec)| AxisMember {
            axis: "row".to_string(),
            role: if spec.header_labels.len() > 1 {
                "comparison".to_string()
            } else {
                "contrast_member".to_string()
            },
            variable: Some(primary.intent.group_by.value.clone()),
            value: Some(spec.row_label.clone()),
            label: spec.row_label,
            order: index,
            source: "planned".to_string(),
        })
        .collect::<Vec<_>>();

    AxisMemberResolution {
        row_members,
        column_members: Vec::new(),
        diagnostics: Vec::new(),
    }
}

#[derive(Debug, Clone)]
struct ContrastGroupRowSpec {
    row_label: String,
    header_labels: Vec<String>,
    contract_index: usize,
}

fn group_row_specs(
    contracts: &[CompiledContrastContract],
    primary: &CompiledContrastContract,
) -> Vec<ContrastGroupRowSpec> {
    contracts
        .iter()
        .enumerate()
        .map(|(index, contract)| {
            let group_label = derived_group_label(contract);
            let visit_label = contract
                .scope_resolution
                .time_target
                .as_ref()
                .map(|scope| scope.label.clone())
                .or_else(|| derived_visit_label(contract));
            let comparison_label = contract.comparison_unit.comparison_label.clone();
            let row_label = if matches!(
                contract.intent.contrast_scope.comparison_family,
                crate::intent::normalized_contrast_intent::ContrastComparisonFamily::WithinGroupTime
            ) {
                format!(
                    "{} / {}",
                    group_label.clone().unwrap_or_else(|| primary.intent.group_by.value.clone()),
                    comparison_label
                )
            } else {
                visit_label
                    .as_ref()
                    .map(|visit| format!("{visit} / {comparison_label}"))
                    .unwrap_or_else(|| comparison_label.clone())
            };
            let header_labels = match primary.shell_binding.shell_key.as_str() {
                "visit_contrast" => vec![
                    visit_label.unwrap_or_else(|| primary.intent.endpoint_variable.value.clone()),
                    comparison_label,
                ],
                _ if matches!(
                    contract.intent.contrast_scope.comparison_family,
                    crate::intent::normalized_contrast_intent::ContrastComparisonFamily::WithinGroupTime
                ) => vec![
                    group_label.unwrap_or_else(|| primary.intent.group_by.value.clone()),
                    comparison_label,
                ],
                _ => vec![comparison_label],
            };

            ContrastGroupRowSpec {
                row_label,
                header_labels,
                contract_index: index,
            }
        })
        .collect()
}

fn derived_group_label(contract: &CompiledContrastContract) -> Option<String> {
    contract
        .intent
        .filters
        .iter()
        .find(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Where
            )
        })
        .and_then(|filter| match &filter.value {
            crate::dsl::FilterExpr::Comparison { left, right, .. } => match (left.as_ref(), right.as_ref()) {
                (
                    crate::dsl::FilterExpr::Identifier(identifier),
                    crate::dsl::FilterExpr::Literal(crate::dsl::LiteralValue::String { value, .. }),
                )
                | (
                    crate::dsl::FilterExpr::Identifier(identifier),
                    crate::dsl::FilterExpr::Literal(crate::dsl::LiteralValue::Number { value, .. }),
                ) if identifier.value == contract.intent.group_by.value => Some(value.clone()),
                _ => None,
            },
            _ => None,
        })
}

fn derived_visit_label(contract: &CompiledContrastContract) -> Option<String> {
    contract
        .intent
        .filters
        .iter()
        .find(|filter| {
            matches!(
                filter.source_kind,
                crate::intent::common::FilterSourceKind::Visit
            )
        })
        .and_then(|filter| match &filter.value {
            crate::dsl::FilterExpr::Comparison { left, right, .. } => match (left.as_ref(), right.as_ref()) {
                (
                    crate::dsl::FilterExpr::Identifier(_),
                    crate::dsl::FilterExpr::Literal(crate::dsl::LiteralValue::String { value, .. }),
                )
                | (
                    crate::dsl::FilterExpr::Identifier(_),
                    crate::dsl::FilterExpr::Literal(crate::dsl::LiteralValue::Number { value, .. }),
                ) => Some(value.clone()),
                _ => None,
            },
            _ => None,
        })
}

fn build_contrast_column_forest(
    contract: &CompiledContrastContract,
    leaf_specs: &[ContrastColumnLeafSpec],
) -> AxisForest {
    if !uses_section_measure_columns(contract) {
        return build_axis_forest("column", &contract.column_axis_resolution.column_members);
    }

    let mut nodes = BTreeMap::new();
    let mut root_ids = Vec::new();
    let mut leaf_ids = Vec::new();

    for (order, (section_key, section_label, _, section_role)) in contrast_column_sections(leaf_specs)
        .into_iter()
        .enumerate()
    {
        let root_id = format!("column.section.{section_key}");
        root_ids.push(root_id.clone());
        let child_ids = leaf_specs
            .iter()
            .filter(|leaf| leaf.section_key == section_key)
            .map(|leaf| leaf.leaf_id.clone())
            .collect::<Vec<_>>();

        nodes.insert(
            root_id.clone(),
            AxisNode {
                id: root_id.clone(),
                axis: "column".to_string(),
                role: section_role.clone(),
                label: section_label.clone(),
                short_label: None,
                order,
                depth: 0,
                parent_id: None,
                parent_chain: Vec::new(),
                child_ids: child_ids.clone(),
                sibling_key: section_key.clone(),
                lineage_key: format!("column.section.{section_label}"),
                leaf_span: child_ids.len(),
                header_depth_span: 1,
                semantics: AxisNodeSemantics {
                    variable: None,
                    level: Some(section_key.clone()),
                    measure: None,
                    statistic: None,
                    unit: None,
                    cohort_size: None,
                    cohort_size_mode: "none".to_string(),
                    population_ref: None,
                    visit_ref: None,
                    semantic_tags: vec![section_role.clone()],
                },
                render_hints: AxisNodeRenderHints {
                    css_role: section_role.clone(),
                    sticky: false,
                    emphasize: true,
                    indentation_level: None,
                    suppress_repeat_label: false,
                },
                provenance_id: format!("column.section.{order}"),
            },
        );
    }

    for (index, leaf) in leaf_specs.iter().enumerate() {
        let parent_id = Some(format!("column.section.{}", leaf.section_key));
        leaf_ids.push(leaf.leaf_id.clone());
        nodes.insert(
            leaf.leaf_id.clone(),
            AxisNode {
                id: leaf.leaf_id.clone(),
                axis: "column".to_string(),
                role: "measure".to_string(),
                label: leaf.slot_label.clone(),
                short_label: None,
                order: index,
                depth: 1,
                parent_id: parent_id.clone(),
                parent_chain: parent_id.clone().into_iter().collect(),
                child_ids: Vec::new(),
                sibling_key: leaf.slot_key.clone(),
                lineage_key: format!(
                    "column.{}.{}",
                    leaf.section_label,
                    leaf.slot_label
                ),
                leaf_span: 1,
                header_depth_span: 1,
                semantics: AxisNodeSemantics {
                    variable: None,
                    level: Some(leaf.section_label.clone()),
                    measure: Some(leaf.slot_key.clone()),
                    statistic: None,
                    unit: None,
                    cohort_size: None,
                    cohort_size_mode: "none".to_string(),
                    population_ref: None,
                    visit_ref: None,
                    semantic_tags: vec!["measure".to_string()],
                },
                render_hints: AxisNodeRenderHints {
                    css_role: "measure".to_string(),
                    sticky: false,
                    emphasize: true,
                    indentation_level: None,
                    suppress_repeat_label: false,
                },
                provenance_id: format!("column.leaf.{index}"),
            },
        );
    }

    AxisForest {
        axis: "column".to_string(),
        root_ids,
        nodes,
        leaf_ids,
        max_depth: 2,
    }
}

fn uses_section_measure_columns(contract: &CompiledContrastContract) -> bool {
    contract.shell_binding.column_axis_roles.len() >= 2
        && contract.shell_binding.column_axis_roles[0] == "section"
}

fn contrast_column_sections(
    leaf_specs: &[ContrastColumnLeafSpec],
) -> Vec<(String, String, usize, String)> {
    let mut sections = Vec::<(String, String, usize, String)>::new();
    for leaf in leaf_specs {
        if let Some(existing) = sections
            .iter_mut()
            .find(|(section_key, _, _, _)| *section_key == leaf.section_key)
        {
            existing.2 += 1;
        } else {
            sections.push((
                leaf.section_key.clone(),
                leaf.section_label.clone(),
                1,
                leaf.section_role.clone(),
            ));
        }
    }
    sections
}

fn build_contrast_bindings(
    contract: &CompiledContrastContract,
    bound_table: &ContrastBoundResultTable,
    shell: &ShellSpec,
    column_leaf_specs: &[ContrastColumnLeafSpec],
) -> ResultBindingSpec {
    let planned_members = contrast_member_resolution(contract);
    let actual_members = planned_members.clone();
    let member_reconciliation = reconcile_shape(&planned_members, &actual_members);
    let planned_slots = contract
        .projection_slots
        .iter()
        .map(BindingProjectionSlot::from)
        .collect::<Vec<_>>();
    let actual_slots = planned_slots.clone();
    let projection_reconciliation = reconcile_shape(
        &contrast_projection_axis_resolution(&planned_slots),
        &contrast_projection_axis_resolution(&actual_slots),
    );
    let mut bindings = BTreeMap::new();

    for (row_index, row_label) in bound_table.row_labels.iter().enumerate() {
        for (column_index, leaf) in column_leaf_specs.iter().enumerate() {
            let provenance_id = format!("{}.value.{row_index}.{column_index}", shell.table_id);
            let result_key = format!(
                "contrast.{}.{}.{}.{}",
                slugify(&contract.intent.analysis_variable.value),
                slugify(row_label),
                slugify(&leaf.section_label),
                leaf.slot_key
            );
            bindings.insert(
                provenance_id.clone(),
                BoundCellValue {
                    cell_id: provenance_id.clone(),
                    text: bound_table.values[row_index][column_index].clone(),
                    result_key: result_key.clone(),
                    provenance: CellProvenance {
                        cell_id: provenance_id.clone(),
                        result_key,
                        dsl_ref: DslRef {
                            document_id: "contrast".to_string(),
                            statement_refs: vec!["contrast".to_string()],
                        },
                        dataset_ref: DatasetRef {
                            dataset_name: contract.intent.dataset.value.clone(),
                            subset: None,
                        },
                        filter_refs: Vec::new(),
                        variable_refs: vec![
                            contract.intent.analysis_variable.value.clone(),
                            contract.intent.group_by.value.clone(),
                        ],
                        rule_refs: RuleRefs {
                            summary_kind: "contrast".to_string(),
                            metrics: leaf.field_keys.clone(),
                            compare: Some(contract.plugin_binding_hint.method_name.clone()),
                            rule_origin: vec!["contrast.plugin_plan".to_string()],
                        },
                        binding_ref: BindingRef {
                            row_path: vec![row_label.clone()],
                            column_path: vec![leaf.leaf_id.clone()],
                            page_path: Vec::new(),
                        },
                        default_resolution_trace: vec![DefaultResolutionStep {
                            field: "report".to_string(),
                            resolved_value: leaf.slot_key.clone(),
                            origin: "contrast_contract".to_string(),
                            reason: "使用 compiler 产出的 projection slot 作为默认列结构。"
                                .to_string(),
                            source: "contrast.binding".to_string(),
                        }],
                        execution_nodes: vec![ExecutionNode {
                            node_id: format!("plugin.{}", contract.plugin_binding_hint.plugin_key),
                            stage: "plugin_plan".to_string(),
                            label: contract.plugin_binding_hint.method_name.clone(),
                            engine: contract.plugin_binding_hint.plugin_key.clone(),
                            detail: format!(
                                "row={row_label}, section={}, slot={}, decision_rule={}",
                                leaf.section_label,
                                leaf.slot_key,
                                contract
                                    .decision_binding
                                    .as_ref()
                                    .map(|binding| binding.conclusion_rule_key.as_str())
                                    .unwrap_or("none")
                            ),
                        }],
                    },
                },
            );
        }
    }

    ResultBindingSpec {
        shell_id: shell.shell_id.clone(),
        bindings,
        member_contract: BindingMemberContract {
            planned_members,
            actual_members,
            reconciliation: member_reconciliation,
        },
        projection_contract: Some(BindingProjectionContract {
            planned_slots,
            actual_slots,
            reconciliation: projection_reconciliation,
        }),
    }
}

fn contrast_member_resolution(contract: &CompiledContrastContract) -> AxisMemberResolution {
    AxisMemberResolution {
        row_members: contract.row_axis_resolution.row_members.clone(),
        column_members: contract.column_axis_resolution.column_members.clone(),
        diagnostics: contract
            .row_axis_resolution
            .diagnostics
            .iter()
            .chain(contract.column_axis_resolution.diagnostics.iter())
            .cloned()
            .collect(),
    }
}

fn contrast_projection_axis_resolution(slots: &[BindingProjectionSlot]) -> AxisMemberResolution {
    AxisMemberResolution {
        row_members: Vec::new(),
        column_members: slots
            .iter()
            .enumerate()
            .map(|(index, slot)| AxisMember {
                axis: "column".to_string(),
                role: "projection_slot".to_string(),
                variable: Some("report".to_string()),
                value: Some(slot.key.clone()),
                label: slot.label.clone(),
                order: index,
                source: "projection".to_string(),
            })
            .collect::<Vec<_>>(),
        diagnostics: Vec::new(),
    }
}

fn contrast_bound_cell_text(
    contract: &CompiledContrastContract,
    row_label: &str,
    leaf: &ContrastColumnLeafSpec,
    result_fields: &BTreeMap<String, String>,
) -> String {
    match leaf.slot_key.as_str() {
        "group_ref" | "group_cmp" => leaf
            .field_keys
            .first()
            .and_then(|key| result_fields.get(key))
            .cloned()
            .unwrap_or_else(|| "NA".to_string()),
        "decision" => render_decision_narrative(contract, row_label, result_fields),
        "ci95" | "ci" => format!(
            "[{}, {}]",
            result_fields
                .get("ci_lower")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("ci_upper")
                .cloned()
                .unwrap_or_else(|| "NA".to_string())
        ),
        "value_ci" => render_field_bundle_cell(result_fields, &leaf.field_keys),
        key => {
            if let Some(value) = result_fields.get(key) {
                value.clone()
            } else if leaf.field_keys.len() == 1 {
                result_fields
                    .get(&leaf.field_keys[0])
                    .cloned()
                    .unwrap_or_else(|| format!("{row_label} {}", leaf.slot_label))
            } else {
                format!("{} [{}]", row_label, leaf.field_keys.join(" / "))
            }
        }
    }
}

fn render_field_bundle_cell(
    result_fields: &BTreeMap<String, String>,
    field_keys: &[String],
) -> String {
    let Some(estimate_key) = field_keys.first() else {
        return "NA".to_string();
    };
    let Some(estimate) = result_fields.get(estimate_key) else {
        return "NA".to_string();
    };
    let lower = field_keys.get(1).and_then(|key| result_fields.get(key));
    let upper = field_keys.get(2).and_then(|key| result_fields.get(key));

    match (lower, upper) {
        (Some(lower), Some(upper)) => format!("{estimate} [{lower}, {upper}]"),
        _ => estimate.clone(),
    }
}

fn formatter_key_for_slot(
    contract: &CompiledContrastContract,
    leaf: &ContrastColumnLeafSpec,
) -> Option<String> {
    if leaf.slot_key == "decision" {
        return contract
            .decision_binding
            .as_ref()
            .map(|binding| binding.formatter_key.clone());
    }
    if leaf.slot_key == "ci95" || leaf.slot_key == "ci" {
        return Some("contrast.ci".to_string());
    }
    None
}

fn build_contrast_result_fields(
    csv_text: Option<&str>,
    contract: &CompiledContrastContract,
    row_label: &str,
    leaf: &ContrastColumnLeafSpec,
) -> BTreeMap<String, String> {
    if let Some(csv_text) = csv_text {
        if let Some(output) = execute_builtin_contrast_provider(contract, csv_text) {
            let mut fields = output.fields;
            fields.insert(
                "group_label_ref".to_string(),
                contract
                    .scope_resolution
                    .reference
                    .as_ref()
                    .map(|scope| scope.label.clone())
                    .unwrap_or_else(|| "Reference".to_string()),
            );
            fields.insert(
                "group_label_cmp".to_string(),
                contract
                    .scope_resolution
                    .comparators
                    .first()
                    .map(|scope| scope.label.clone())
                    .unwrap_or_else(|| "Comparator".to_string()),
            );
            let decision = render_decision_narrative(contract, row_label, &fields);
            fields.insert("decision".to_string(), decision);
            return fields;
        }
    }
    // 当前执行层先统一构建 result field map，再由各 slot/decision formatter 消费。
    // 这样后续无论接 raw-data 结果还是 plugin 真值，都可以沿同一条 narrative/render 主线替换字段值。
    let mut fields = BTreeMap::new();
    let row_seed = (row_label.len() + leaf.slot_key.len()) as f64;
    let estimate = if contract.plugin_binding_hint.plugin_key == "trend_test" {
        format!("{:.3}", 0.100 + row_seed / 1000.0)
    } else {
        format!("{:.3}", -0.050 + row_seed / 1000.0)
    };
    let ci_lower = if contract.plugin_binding_hint.plugin_key == "trend_test" {
        format!("{:.3}", row_seed / 1000.0)
    } else {
        format!("{:.3}", -0.120 + row_seed / 1000.0)
    };
    let ci_upper = if contract.plugin_binding_hint.plugin_key == "trend_test" {
        format!("{:.3}", 0.200 + row_seed / 1000.0)
    } else {
        format!("{:.3}", 0.020 + row_seed / 1000.0)
    };

    fields.insert("estimate".to_string(), estimate);
    fields.insert("n_ref".to_string(), "48".to_string());
    fields.insert("n_cmp".to_string(), "52".to_string());
    fields.insert(
        "group_label_ref".to_string(),
        contract
            .scope_resolution
            .reference
            .as_ref()
            .map(|scope| scope.label.clone())
            .unwrap_or_else(|| "Reference".to_string()),
    );
    fields.insert(
        "group_label_cmp".to_string(),
        contract
            .scope_resolution
            .comparators
            .first()
            .map(|scope| scope.label.clone())
            .unwrap_or_else(|| "Comparator".to_string()),
    );
    fields.insert("estimate_ref".to_string(), "12.300".to_string());
    fields.insert("ci_lower_ref".to_string(), "11.400".to_string());
    fields.insert("ci_upper_ref".to_string(), "13.200".to_string());
    fields.insert("estimate_cmp".to_string(), "11.800".to_string());
    fields.insert("ci_lower_cmp".to_string(), "10.900".to_string());
    fields.insert("ci_upper_cmp".to_string(), "12.700".to_string());
    fields.insert("ci_lower".to_string(), ci_lower);
    fields.insert("ci_upper".to_string(), ci_upper);
    fields.insert("p_value".to_string(), "0.032".to_string());
    fields.insert("standard_error".to_string(), "0.041".to_string());
    fields.insert("test_statistic".to_string(), "2.140".to_string());
    fields.insert(
        "method".to_string(),
        if contract.plugin_binding_hint.plugin_key == "trend_test" {
            "Trend Test".to_string()
        } else {
            contract.plugin_binding_hint.method_name.clone()
        },
    );
    if let Some(rule) = contract.intent.decision_rule.value.as_ref() {
        if let Some(value) = rule.margin.clone() {
            fields.insert("margin".to_string(), value);
        }
        if let Some(value) = rule.margin_lower.clone() {
            fields.insert("margin_lower".to_string(), value);
        }
        if let Some(value) = rule.margin_upper.clone() {
            fields.insert("margin_upper".to_string(), value);
        }
    }
    fields.insert(
        "decision".to_string(),
        render_decision_narrative(contract, row_label, &fields),
    );
    fields
}

fn render_decision_narrative(
    contract: &CompiledContrastContract,
    row_label: &str,
    result_fields: &BTreeMap<String, String>,
) -> String {
    let Some(binding) = contract.decision_binding.as_ref() else {
        return result_fields
            .get("decision")
            .cloned()
            .unwrap_or_else(|| format!("{row_label} decision pending"));
    };

    let positive = decision_rule_holds(binding, result_fields);
    let message = if positive {
        binding.positive_conclusion_text.clone()
    } else {
        binding.negative_conclusion_text.clone()
    };

    match binding.conclusion_rule_key.as_str() {
        "lower_ci_ge_margin" => format!(
            "{}: lower CI {} vs margin {}.",
            message,
            result_fields
                .get("ci_lower")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("margin")
                .cloned()
                .unwrap_or_else(|| "NA".to_string())
        ),
        "upper_ci_le_margin" => format!(
            "{}: upper CI {} vs margin {}.",
            message,
            result_fields
                .get("ci_upper")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("margin")
                .cloned()
                .unwrap_or_else(|| "NA".to_string())
        ),
        "ci_within_bounds" => format!(
            "{}: CI [{}, {}] vs bounds [{}, {}].",
            message,
            result_fields
                .get("ci_lower")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("ci_upper")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("margin_lower")
                .cloned()
                .unwrap_or_else(|| "NA".to_string()),
            result_fields
                .get("margin_upper")
                .cloned()
                .unwrap_or_else(|| "NA".to_string())
        ),
        _ => message,
    }
}

fn decision_rule_holds(
    binding: &crate::compiler::dsl_compiler::CompiledContrastDecisionBinding,
    result_fields: &BTreeMap<String, String>,
) -> bool {
    let ci_lower = parse_numeric_field(result_fields, "ci_lower");
    let ci_upper = parse_numeric_field(result_fields, "ci_upper");
    let margin = parse_numeric_field(result_fields, "margin");
    let margin_lower = parse_numeric_field(result_fields, "margin_lower");
    let margin_upper = parse_numeric_field(result_fields, "margin_upper");

    match binding.conclusion_rule_key.as_str() {
        "lower_ci_gt_zero" => ci_lower.is_some_and(|value| value > 0.0),
        "upper_ci_lt_zero" => ci_upper.is_some_and(|value| value < 0.0),
        "lower_ci_ge_margin" => ci_lower.zip(margin).is_some_and(|(ci, m)| ci >= m),
        "upper_ci_le_margin" => ci_upper.zip(margin).is_some_and(|(ci, m)| ci <= m),
        "ci_within_bounds" => ci_lower
            .zip(ci_upper)
            .zip(margin_lower.zip(margin_upper))
            .is_some_and(|((lower, upper), (bound_lower, bound_upper))| {
                lower >= bound_lower && upper <= bound_upper
            }),
        _ => false,
    }
}

fn parse_numeric_field(result_fields: &BTreeMap<String, String>, key: &str) -> Option<f64> {
    result_fields
        .get(key)
        .and_then(|value| value.parse::<f64>().ok())
}

fn slugify(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::{
        build_contrast_bound_result_table, build_contrast_column_leaf_specs,
        build_contrast_execution_plan, build_contrast_table_spec_group,
        build_contrast_table_spec, ContrastExecutionRequest,
    };
    use crate::compiler::dsl_compiler::{compile_dsl, CompileDslRequest};
    use crate::execution::builtin_registry::RegistrationSourceKind;
    use crate::execution::contrast_provider_registry::ContrastProviderRouteKind;
    use crate::execution::plugin_executor::PluginFamily;
    use crate::formats::docx::adapt_docx;
    use crate::render::html::render_bound_table_html;
    use crate::semantics::value_domain::{
        CategoryLevelProfile, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
    };
    use crate::semantics::variable_catalog::VariableCatalogEntry;
    use crate::{CompiledTableContract, ReconciliationStatus};
    use std::collections::BTreeMap;

    #[test]
    fn contrast_execution_plan_reuses_compiled_contrast_contract() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  adjust BASE\n  report estimate_ci, p_value\nend"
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
                    name: "BASE".to_string(),
                    label: "BASE".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("baseline_value".to_string()),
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
                    source: ValueDomainSource::Merged,
                },
            )]),
        });

        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");
        let plan = build_contrast_execution_plan(&ContrastExecutionRequest {
            contract,
            csv_text: None,
        });

        assert_eq!(plan.dataset_name, "ADLB");
        assert_eq!(plan.endpoint_variable, "CHG");
        assert_eq!(plan.analysis_variable, "CHG");
        assert_eq!(plan.group_variable, "TRT01A");
        assert_eq!(plan.method_name.as_deref(), Some("ancova"));
        assert_eq!(plan.plugin_key, "ancova");
        assert_eq!(plan.provider_key, "contrast_raw_auto_builtin_v1");
        assert_eq!(plan.provider_route, ContrastProviderRouteKind::Builtin);
        assert_eq!(
            plan.provider_registration_source,
            RegistrationSourceKind::CoreBuiltin
        );
        assert_eq!(plan.provider_capability_version, "builtin-v1");
        assert_eq!(plan.provider_compatibility_range, "tableout-core>=0.1");
        assert!(plan
            .provider_input_schema_keys
            .contains(&"analysis_variable".to_string()));
        assert!(plan
            .provider_output_schema_keys
            .contains(&"estimate".to_string()));
        assert_eq!(plan.report_bundle_key, "contrast_basic");
        assert_eq!(plan.shell_key, "inline_contrast");
        assert_eq!(
            plan.group_members,
            vec!["Placebo".to_string(), "Active".to_string()]
        );
        assert_eq!(plan.row_members, vec!["CHG".to_string()]);
        assert_eq!(
            plan.projection_slots,
            vec![
                "estimate".to_string(),
                "ci95".to_string(),
                "p_value".to_string()
            ]
        );
        assert_eq!(plan.plugin_plan.family, PluginFamily::GroupComparison);
        assert_eq!(plan.plugin_plan.outputs[0].output_id, "contrast_estimates");
    }

    #[test]
    fn contrast_table_spec_reuses_projection_contract_for_final_render() {
        let compile_response = compile_dsl(&demo_contrast_compile_request());
        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: None,
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);
        let table_spec = build_contrast_table_spec(&request);
        let response = render_bound_table_html(&table_spec.shell, &table_spec.bindings);

        assert_eq!(bound_table.row_labels.len(), 1);
        assert_eq!(bound_table.column_labels.len(), 3);
        assert_eq!(
            table_spec
                .bindings
                .projection_contract
                .as_ref()
                .expect("projection contract")
                .reconciliation
                .status,
            ReconciliationStatus::Exact
        );
        assert!(response.html.contains("Estimate"));
        assert!(response.html.contains("95% CI"));
        assert!(response.html.contains("[-0."));
    }

    #[test]
    fn decision_narrative_uses_result_values_instead_of_static_contract_text() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  compare reference \"Placebo\" vs \"Drug A\"\n  non_inferiority higher_better 0.12\nend"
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
                            value: "A".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        CategoryLevelProfile {
                            value: "B".to_string(),
                            label: "Drug A".to_string(),
                            order: 1,
                        },
                    ],
                    source: ValueDomainSource::Merged,
                },
            )]),
        });

        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: None,
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);

        assert!(bound_table
            .column_labels
            .iter()
            .any(|label| label == "Decision"));
        assert!(bound_table.values[0]
            .iter()
            .any(|value| value.contains("lower CI") && value.contains("margin")));
    }

    #[test]
    fn raw_data_provider_replaces_synthetic_continuous_fields() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  compare reference \"A\" vs \"B\"\nend"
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
                    "AVISIT".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Week 12".to_string(),
                                label: "Week 12".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        });

        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: Some(
                "USUBJID,TRT01A,CHG\n01,A,1.0\n02,A,2.0\n03,B,3.0\n04,B,4.0\n".to_string(),
            ),
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);

        assert_eq!(bound_table.values[0][0], "A");
        assert_eq!(bound_table.values[0][1], "2");
        assert!(bound_table.values[0][2].starts_with("1.500 ["));
        assert_eq!(bound_table.values[0][3], "B");
        assert_eq!(bound_table.values[0][4], "2");
        assert!(bound_table.values[0][5].starts_with("3.500 ["));
        assert_eq!(bound_table.values[0][6], "2.000");
        assert!(bound_table.values[0][7].starts_with("[0."));
        assert_eq!(bound_table.values[0][8], "0.0047");
    }

    #[test]
    fn raw_data_provider_supports_paired_continuous_change() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  subject USUBJID\n  paired AVISIT\n  paired strategy all_vs_control reference \"Baseline\"\nend"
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
                VariableCatalogEntry {
                    name: "AVISIT".to_string(),
                    label: "AVISIT".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: Some("visit_variable".to_string()),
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
                    "AVISIT".to_string(),
                    VariableDomainProfile {
                        domain_kind: ValueDomainKind::Categorical,
                        levels: vec![
                            CategoryLevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            CategoryLevelProfile {
                                value: "Week 12".to_string(),
                                label: "Week 12".to_string(),
                                order: 1,
                            },
                        ],
                        source: ValueDomainSource::Merged,
                    },
                ),
            ]),
        });
        let table_spec = build_contrast_table_spec_group(
            &compile_response.contrast_contracts,
            Some("USUBJID,TRT01A,AVISIT,CHG\n01,A,Baseline,10\n01,A,Week 12,11\n02,A,Baseline,12\n02,A,Week 12,13\n03,B,Baseline,20\n03,B,Week 12,22\n04,B,Baseline,18\n04,B,Week 12,20\n"),
        );
        let snapshot = crate::render::table_snapshot::render_table_snapshot_from_spec(&table_spec);

        assert_eq!(snapshot.body_rows[0].row_headers, vec!["A".to_string(), "Week 12 vs Baseline".to_string()]);
        assert_eq!(snapshot.body_rows[0].values[0], "Baseline");
        assert_eq!(snapshot.body_rows[0].values[1], "2");
        assert!(snapshot.body_rows[0].values[2].starts_with("11.000 ["));
        assert_eq!(snapshot.body_rows[0].values[3], "Week 12");
        assert_eq!(snapshot.body_rows[0].values[4], "2");
        assert!(snapshot.body_rows[0].values[5].starts_with("12.000 ["));
        assert_eq!(snapshot.body_rows[0].values[6], "1.000");
    }

    #[test]
    fn raw_data_provider_supports_binary_effects() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast RESP by TRT01A\n  use ADSL\n  compare reference \"A\" vs \"B\"\n  effect risk_difference\n  success level \"Y\"\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "RESP".to_string(),
                    label: "RESP".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Binary".to_string()),
                    semantic_role: Some("response_flag".to_string()),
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
            )]),
        });
        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: Some(
                "USUBJID,TRT01A,RESP\n01,A,Y\n02,A,Y\n03,A,N\n04,A,N\n05,B,Y\n06,B,Y\n07,B,Y\n08,B,N\n".to_string(),
            ),
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);

        assert_eq!(bound_table.values[0][0], "A");
        assert_eq!(bound_table.values[0][1], "4");
        assert!(bound_table.values[0][2].starts_with("2 (50.0%) ["));
        assert_eq!(bound_table.values[0][3], "B");
        assert_eq!(bound_table.values[0][4], "4");
        assert!(bound_table.values[0][5].starts_with("3 (75.0%) ["));
        assert_eq!(bound_table.values[0][6], "0.250");
    }

    #[test]
    fn raw_data_provider_supports_binary_ratio_methods() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast RESP by TRT01A\n  use ADSL\n  compare reference \"A\" vs \"B\"\n  effect odds_ratio\n  success level \"Y\"\n  method exact\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: vec![
                VariableCatalogEntry {
                    name: "RESP".to_string(),
                    label: "RESP".to_string(),
                    technical_type: Some("StringLike".to_string()),
                    analysis_type: Some("Binary".to_string()),
                    semantic_role: Some("response_flag".to_string()),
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
            )]),
        });
        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: Some(
                "USUBJID,TRT01A,RESP\n01,A,Y\n02,A,N\n03,A,N\n04,A,N\n05,B,Y\n06,B,Y\n07,B,Y\n08,B,N\n".to_string(),
            ),
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);

        assert_eq!(bound_table.values[0][6], "9.000");
        assert!(bound_table.values[0][7].starts_with("["));
        assert_ne!(bound_table.values[0][8], "0.032");
    }

    #[test]
    fn raw_data_provider_supports_categorical_distribution() {
        let compile_response = compile_dsl(&CompileDslRequest {
            source: "contrast SEX by TRT01A\n  use ADSL\n  compare reference \"A\" vs \"B\"\n  report p_value\nend"
                .to_string(),
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: None,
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
                    source: ValueDomainSource::Merged,
                },
            )]),
        });
        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contract");
        let request = ContrastExecutionRequest {
            contract,
            csv_text: Some(
                "USUBJID,TRT01A,SEX\n01,A,M\n02,A,F\n03,A,F\n04,B,M\n05,B,M\n06,B,F\n".to_string(),
            ),
        };
        let column_leaf_specs = build_contrast_column_leaf_specs(&request.contract);
        let bound_table = build_contrast_bound_result_table(&request, &column_leaf_specs);

        assert_eq!(bound_table.values[0][0], "A");
        assert_eq!(bound_table.values[0][1], "B");
        assert_eq!(bound_table.values[0][2], "0.7165");
    }

    #[test]
    fn contrast_export_plan_consumes_projection_slots() {
        let compile_response = compile_dsl(&demo_contrast_compile_request());
        let contract = compile_response
            .contrast_contracts
            .into_iter()
            .next()
            .expect("contrast contract");
        let request = ContrastExecutionRequest {
            contract: contract.clone(),
            csv_text: None,
        };
        let table_spec = build_contrast_table_spec(&request);
        let export_plan = adapt_docx(&table_spec, &CompiledTableContract::Contrast(contract));

        assert_eq!(export_plan.planned_row_members, 1);
        assert_eq!(export_plan.planned_column_members, 3);
        assert_eq!(export_plan.planned_projection_slots, 3);
        assert_eq!(export_plan.bound_value_count, 5);
    }

    fn demo_contrast_compile_request() -> CompileDslRequest {
        CompileDslRequest {
            source: "contrast CHG by TRT01A\n  use ADLB\n  method ancova\n  adjust BASE\n  report estimate_ci, p_value\nend"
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
                    name: "BASE".to_string(),
                    label: "BASE".to_string(),
                    technical_type: Some("FloatLike".to_string()),
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: Some("baseline_value".to_string()),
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
                    source: ValueDomainSource::Merged,
                },
            )]),
        }
    }
}
