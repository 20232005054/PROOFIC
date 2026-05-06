use report_shared::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use tableout_core::{
    bind_table, compile_table_block, BoundTableV1, DatasetProfile, LevelProfile,
    TableCompileRequest, VariableProfile, VariableProfileRole,
};

#[test]
fn canonical_summary_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-visit-summary".to_string(),
            source,
            dataset_profiles: vec![adeff_profile()],
        });

        assert!(
            response.diagnostics.is_empty(),
            "fixture {fixture} diagnostics: {:?}",
            response.diagnostics
        );

        let actual = CanonicalSummarySnapshot::from_response(&response);
        let expected: CanonicalSummarySnapshot =
            serde_json::from_str(&read_fixture_file(fixture, "expected.canonical.json"))
                .expect("expected canonical json");

        assert_eq!(actual, expected, "fixture {fixture} canonical mismatch");
    }
}

#[test]
fn bound_summary_table_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-visit-summary".to_string(),
            source,
            dataset_profiles: vec![adeff_profile()],
        });
        assert!(
            response.diagnostics.is_empty(),
            "fixture {fixture} diagnostics: {:?}",
            response.diagnostics
        );

        let actual = bind_table(&response.canonical, &summary_result_bundles());
        let expected: BoundTableV1 =
            serde_json::from_str(&read_fixture_file(fixture, "expected.bound_table.json"))
                .expect("expected bound table json");

        assert_eq!(actual, expected, "fixture {fixture} bound table mismatch");
    }
}

fn fixture_cases() -> Vec<&'static str> {
    vec!["visit_rows_group_columns_summary"]
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("canonical_summary")
            .join(case_id)
            .join(file_name),
    )
    .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn adeff_profile() -> DatasetProfile {
    DatasetProfile {
        dataset_name: "ADEFF".to_string(),
        variables: vec![
            VariableProfile {
                name: "AVISIT".to_string(),
                label: Some("Visit".to_string()),
                value_type: None,
                role: Some(VariableProfileRole::Visit),
                levels: vec![
                    LevelProfile {
                        value: "Baseline".to_string(),
                        label: "Baseline".to_string(),
                        order: 0,
                    },
                    LevelProfile {
                        value: "Week 4".to_string(),
                        label: "Week 4".to_string(),
                        order: 4,
                    },
                ],
            },
            VariableProfile {
                name: "TRT01A".to_string(),
                label: Some("Treatment".to_string()),
                value_type: None,
                role: Some(VariableProfileRole::Treatment),
                levels: vec![
                    LevelProfile {
                        value: "Placebo".to_string(),
                        label: "Placebo".to_string(),
                        order: 0,
                    },
                    LevelProfile {
                        value: "Drug".to_string(),
                        label: "Drug".to_string(),
                        order: 1,
                    },
                ],
            },
        ],
        level_paths: Vec::new(),
    }
}

fn summary_result_bundles() -> Vec<ResultAtomBundle> {
    vec![ResultAtomBundle {
        plugin_key: "summary.mean_ci".to_string(),
        atoms: vec![
            summary_atom("Baseline", "Placebo", "n", 10.0),
            summary_atom("Baseline", "Placebo", "mean", 1.25),
            summary_atom("Baseline", "Drug", "n", 12.0),
            summary_atom("Baseline", "Drug", "mean", 1.10),
            summary_atom("Week 4", "Placebo", "n", 9.0),
            summary_atom("Week 4", "Placebo", "mean", 1.80),
            summary_atom("Week 4", "Drug", "n", 11.0),
            summary_atom("Week 4", "Drug", "mean", 2.40),
        ],
        diagnostics: Vec::new(),
    }]
}

fn summary_atom(visit: &str, treatment: &str, metric_key: &str, value: f64) -> ResultAtom {
    let semantic_unit_id = "statement:0:target:AVAL";
    ResultAtom {
        atom_id: format!("summary:{visit}:{treatment}:{metric_key}"),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: ResultFamilyKind::Descriptive,
        value: AtomValue::Number(value),
        components: Vec::new(),
        unit: None,
        dimensions: vec![
            ResultAtomDimension {
                key: "AVISIT".to_string(),
                value: visit.to_string(),
            },
            ResultAtomDimension {
                key: "TRT01A".to_string(),
                value: treatment.to_string(),
            },
        ],
        provenance_refs: Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CanonicalSummarySnapshot {
    table_id: String,
    grammar_kind: String,
    projection_pattern: Option<String>,
    semantic_unit_ids: Vec<String>,
    row_axes: Vec<AxisSnapshot>,
    column_axes: Vec<AxisSnapshot>,
    metric_keys: Vec<String>,
    cell_slots: Vec<CellSlotSnapshot>,
    execution_nodes: Vec<ExecutionNodeSnapshot>,
}

impl CanonicalSummarySnapshot {
    fn from_response(response: &tableout_core::TableCompileResponse) -> Self {
        let canonical = &response.canonical;

        Self {
            table_id: canonical.table_id.clone(),
            grammar_kind: serde_json::to_value(canonical.semantic.grammar_kind)
                .expect("grammar kind json")
                .as_str()
                .unwrap_or("missing")
                .to_string(),
            projection_pattern: canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.clone()),
            semantic_unit_ids: canonical
                .semantic
                .semantic_units
                .iter()
                .map(|unit| unit.semantic_unit_id.clone())
                .collect(),
            row_axes: canonical
                .projection
                .row_axes
                .iter()
                .map(AxisSnapshot::from_axis)
                .collect(),
            column_axes: canonical
                .projection
                .column_axes
                .iter()
                .map(AxisSnapshot::from_axis)
                .collect(),
            metric_keys: canonical
                .projection
                .metric_bundles
                .iter()
                .flat_map(|bundle| bundle.metrics.iter())
                .map(|metric| metric.metric_key.clone())
                .collect(),
            cell_slots: canonical
                .projection
                .cell_slots
                .iter()
                .map(|slot| CellSlotSnapshot {
                    slot_id: slot.slot_id.clone(),
                    row_path: slot.row_path.clone(),
                    column_path: slot.column_path.clone(),
                    metric_key: slot.metric_key.clone(),
                    semantic_unit_id: slot.expected_result.semantic_unit_id.clone(),
                    method_key: slot.expected_result.method_key.clone(),
                    dimensions: slot
                        .expected_result
                        .dimensions
                        .iter()
                        .map(|dimension| ResultDimensionSnapshot {
                            key: dimension.key.clone(),
                            value: dimension.value.clone(),
                        })
                        .collect(),
                })
                .collect(),
            execution_nodes: canonical
                .execution_plan
                .nodes
                .iter()
                .map(|node| ExecutionNodeSnapshot {
                    node_id: node.node_id.clone(),
                    method_key: node.method_key.clone(),
                    package: node.loading.package.clone(),
                    result_contract: node.result_contract.as_ref().map(|contract| {
                        ExecutionResultContractSnapshot {
                            semantic_unit_id: contract.semantic_unit_id.clone(),
                            metrics: contract.metrics.clone(),
                            dimensions: contract
                                .dimensions
                                .iter()
                                .map(|dimension| ResultDimensionSnapshot {
                                    key: dimension.key.clone(),
                                    value: dimension.value.clone(),
                                })
                                .collect(),
                        }
                    }),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AxisSnapshot {
    role: String,
    source_dimension: Option<String>,
    members: Vec<AxisMemberSnapshot>,
}

impl AxisSnapshot {
    fn from_axis(axis: &tableout_core::canonical::ProjectionAxisSpec) -> Self {
        Self {
            role: axis.role.clone(),
            source_dimension: axis.source_dimension.clone(),
            members: axis
                .members
                .iter()
                .map(|member| AxisMemberSnapshot {
                    member_id: member.member_id.clone(),
                    label: member.label.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AxisMemberSnapshot {
    member_id: String,
    label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CellSlotSnapshot {
    slot_id: String,
    row_path: Vec<String>,
    column_path: Vec<String>,
    metric_key: String,
    semantic_unit_id: String,
    method_key: Option<String>,
    dimensions: Vec<ResultDimensionSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ResultDimensionSnapshot {
    key: String,
    value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ExecutionNodeSnapshot {
    node_id: String,
    method_key: String,
    package: Option<String>,
    result_contract: Option<ExecutionResultContractSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ExecutionResultContractSnapshot {
    semantic_unit_id: String,
    metrics: Vec<String>,
    dimensions: Vec<ResultDimensionSnapshot>,
}
