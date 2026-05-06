use report_shared::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomComponent, ResultAtomDimension,
    ResultFamilyKind,
};
use serde::{Deserialize, Serialize};
use tableout_core::{
    bind_table, canonical::DecisionRuleFamily, compile_table_block, BoundTableV1, DatasetProfile,
    LevelProfile, TableCompileRequest, VariableProfile, VariableProfileRole,
};

#[test]
fn canonical_contrast_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-all-vs-control-treatment".to_string(),
            source,
            dataset_profiles: vec![adeff_profile()],
        });

        assert!(
            response.diagnostics.is_empty(),
            "fixture {fixture} diagnostics: {:?}",
            response.diagnostics
        );

        let actual = CanonicalContrastSnapshot::from_response(&response);
        let expected: CanonicalContrastSnapshot =
            serde_json::from_str(&read_fixture_file(fixture, "expected.canonical.json"))
                .expect("expected canonical json");

        assert_eq!(actual, expected, "fixture {fixture} canonical mismatch");
    }
}

#[test]
fn bound_table_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-all-vs-control-treatment".to_string(),
            source,
            dataset_profiles: vec![adeff_profile()],
        });
        assert!(
            response.diagnostics.is_empty(),
            "fixture {fixture} diagnostics: {:?}",
            response.diagnostics
        );

        let actual = bind_table(&response.canonical, &contrast_result_bundles());
        let expected: BoundTableV1 =
            serde_json::from_str(&read_fixture_file(fixture, "expected.bound_table.json"))
                .expect("expected bound table json");

        assert_eq!(actual, expected, "fixture {fixture} bound table mismatch");
    }
}

#[test]
fn pairwise_contrast_expands_and_binds_each_level_pair() {
    let response = compile_table_block(TableCompileRequest {
        block_id: "tbl-pairwise-treatment".to_string(),
        source: r#"contrast CHG by TRT01A
  pattern pairwise_contrast
  use ADEFF
  population EFFFL
  title "Pairwise Change from Baseline"
  compare pairwise
  method ttest.independent
  report estimate, ci95, p_value
end
"#
        .to_string(),
        dataset_profiles: vec![adeff_profile()],
    });

    assert!(
        response.diagnostics.is_empty(),
        "pairwise diagnostics: {:?}",
        response.diagnostics
    );
    let row_members = response.canonical.projection.row_axes[0]
        .members
        .iter()
        .map(|member| (member.member_id.as_str(), member.label.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        row_members,
        vec![
            (
                "comparison:TRT01A:Low_Dose_vs_Placebo",
                "Low Dose vs Placebo"
            ),
            (
                "comparison:TRT01A:High_Dose_vs_Placebo",
                "High Dose vs Placebo"
            ),
            (
                "comparison:TRT01A:High_Dose_vs_Low_Dose",
                "High Dose vs Low Dose"
            ),
        ]
    );
    assert_eq!(response.canonical.projection.cell_slots.len(), 27);
    assert_eq!(response.canonical.execution_plan.nodes.len(), 3);
    assert_eq!(
        response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .map(|node| node.node_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "table:ttest.independent:comparison:TRT01A:Low_Dose_vs_Placebo",
            "table:ttest.independent:comparison:TRT01A:High_Dose_vs_Placebo",
            "table:ttest.independent:comparison:TRT01A:High_Dose_vs_Low_Dose",
        ]
    );
    assert_eq!(
        response.canonical.execution_plan.nodes[2]
            .result_contract
            .as_ref()
            .and_then(|contract| {
                contract.comparison.as_ref().map(|comparison| {
                    (
                        comparison.family.as_str(),
                        comparison.reference.as_str(),
                        comparison.comparator.as_str(),
                        comparison.family_size,
                    )
                })
            }),
        Some(("pairwise", "Low Dose", "High Dose", Some(3)))
    );

    let bound = bind_table(
        &response.canonical,
        &pairwise_result_bundles("statement:0:target:CHG:comparison:pairwise"),
    );
    assert_eq!(
        bound.column_header_layers[0],
        vec![
            "Reference",
            "Reference",
            "Reference",
            "Comparator",
            "Comparator",
            "Comparator",
            "Contrast",
            "Contrast",
            "Contrast"
        ]
    );
    assert_eq!(
        bound
            .body_rows
            .iter()
            .map(|row| row.row_headers.clone())
            .collect::<Vec<_>>(),
        vec![
            vec!["Low Dose vs Placebo".to_string()],
            vec!["High Dose vs Placebo".to_string()],
            vec!["High Dose vs Low Dose".to_string()],
        ]
    );
    assert_eq!(bound.body_rows[2].values[0].text, "Low Dose");
    assert_eq!(bound.body_rows[2].values[3].text, "High Dose");
}

#[test]
fn decision_contrast_superiority_carries_margin_alpha_sidedness_and_binds_decision() {
    let response = compile_table_block(TableCompileRequest {
        block_id: "tbl-superiority-decision".to_string(),
        source: r#"contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Superiority Decision"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  superiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
"#
        .to_string(),
        dataset_profiles: vec![adeff_profile()],
    });

    assert!(
        response.diagnostics.is_empty(),
        "superiority diagnostics: {:?}",
        response.diagnostics
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0].family,
        DecisionRuleFamily::Superiority
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0]
            .margin
            .as_deref(),
        Some("5")
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0]
            .alpha
            .as_deref(),
        Some("0.025")
    );
    assert_metric_keys_include(&response, &["margin", "decision"]);

    let bound = bind_table(&response.canonical, &contrast_result_bundles());
    assert_bound_text(&bound, "margin", "5");
    assert_bound_text(&bound, "decision", "Superiority established");
}

#[test]
fn decision_contrast_non_inferiority_adds_margin_and_binds_decision() {
    let response = compile_table_block(TableCompileRequest {
        block_id: "tbl-ni-decision".to_string(),
        source: r#"contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Non-inferiority Decision"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  non_inferiority higher_better 5
end
"#
        .to_string(),
        dataset_profiles: vec![adeff_profile()],
    });

    assert!(
        response.diagnostics.is_empty(),
        "non-inferiority diagnostics: {:?}",
        response.diagnostics
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0].family,
        DecisionRuleFamily::NonInferiority
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0]
            .margin
            .as_deref(),
        Some("-5")
    );
    assert_metric_keys_include(&response, &["margin", "decision"]);
    assert_execution_contract_excludes(&response, &["margin", "decision"]);

    let bound = bind_table(&response.canonical, &contrast_result_bundles());
    assert_bound_text(&bound, "margin", "-5");
    assert_bound_text(&bound, "decision", "Non-inferiority established");
}

#[test]
fn decision_contrast_equivalence_adds_margin_bounds_and_binds_decision() {
    let response = compile_table_block(TableCompileRequest {
        block_id: "tbl-equivalence-decision".to_string(),
        source: r#"contrast CHG by TRT01A
  pattern decision_contrast
  use ADEFF
  population EFFFL
  title "Equivalence Decision"
  compare all_vs_control reference "Placebo"
  method ttest.independent
  equivalence 6
end
"#
        .to_string(),
        dataset_profiles: vec![adeff_profile()],
    });

    assert!(
        response.diagnostics.is_empty(),
        "equivalence diagnostics: {:?}",
        response.diagnostics
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0].family,
        DecisionRuleFamily::Equivalence
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0]
            .margin_lower
            .as_deref(),
        Some("-6")
    );
    assert_eq!(
        response.canonical.semantic.decision_rules[0]
            .margin_upper
            .as_deref(),
        Some("6")
    );
    assert_metric_keys_include(&response, &["margin_lower", "margin_upper", "decision"]);

    let bound = bind_table(&response.canonical, &contrast_result_bundles());
    assert_bound_text(&bound, "margin_lower", "-6");
    assert_bound_text(&bound, "margin_upper", "6");
    assert_bound_text(&bound, "decision", "Equivalence established");
}

fn adeff_profile() -> DatasetProfile {
    DatasetProfile {
        dataset_name: "ADEFF".to_string(),
        variables: vec![VariableProfile {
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
                    value: "Low Dose".to_string(),
                    label: "Low Dose".to_string(),
                    order: 1,
                },
                LevelProfile {
                    value: "High Dose".to_string(),
                    label: "High Dose".to_string(),
                    order: 2,
                },
            ],
        }],
        level_paths: Vec::new(),
    }
}

fn contrast_result_bundles() -> Vec<ResultAtomBundle> {
    vec![
        ResultAtomBundle {
            plugin_key: "ttest.independent".to_string(),
            atoms: contrast_atoms(
                "comparison:TRT01A:Low_Dose_vs_Placebo",
                "Low Dose",
                42.0,
                8.0,
                (6.6, 9.4),
                -2.0,
                (-3.2, -0.8),
                0.0123,
            ),
            diagnostics: Vec::new(),
        },
        ResultAtomBundle {
            plugin_key: "ttest.independent".to_string(),
            atoms: contrast_atoms(
                "comparison:TRT01A:High_Dose_vs_Placebo",
                "High Dose",
                41.0,
                6.0,
                (4.7, 7.3),
                -4.0,
                (-5.2, -2.8),
                0.00003,
            ),
            diagnostics: Vec::new(),
        },
    ]
}

fn pairwise_result_bundles(semantic_unit_id: &str) -> Vec<ResultAtomBundle> {
    vec![
        ResultAtomBundle {
            plugin_key: "ttest.independent".to_string(),
            atoms: contrast_atoms_with_semantic_unit(
                semantic_unit_id,
                "comparison:TRT01A:Low_Dose_vs_Placebo",
                "Placebo",
                "Low Dose",
                40.0,
                10.0,
                (8.5, 11.5),
                42.0,
                8.0,
                (6.6, 9.4),
                -2.0,
                (-3.2, -0.8),
                0.0123,
            ),
            diagnostics: Vec::new(),
        },
        ResultAtomBundle {
            plugin_key: "ttest.independent".to_string(),
            atoms: contrast_atoms_with_semantic_unit(
                semantic_unit_id,
                "comparison:TRT01A:High_Dose_vs_Placebo",
                "Placebo",
                "High Dose",
                40.0,
                10.0,
                (8.5, 11.5),
                41.0,
                6.0,
                (4.7, 7.3),
                -4.0,
                (-5.2, -2.8),
                0.00003,
            ),
            diagnostics: Vec::new(),
        },
        ResultAtomBundle {
            plugin_key: "ttest.independent".to_string(),
            atoms: contrast_atoms_with_semantic_unit(
                semantic_unit_id,
                "comparison:TRT01A:High_Dose_vs_Low_Dose",
                "Low Dose",
                "High Dose",
                42.0,
                8.0,
                (6.6, 9.4),
                41.0,
                6.0,
                (4.7, 7.3),
                -2.0,
                (-3.0, -1.0),
                0.003,
            ),
            diagnostics: Vec::new(),
        },
    ]
}

fn contrast_atoms(
    comparison_id: &str,
    comparator: &str,
    comparator_n: f64,
    comparator_mean: f64,
    comparator_ci: (f64, f64),
    estimate: f64,
    estimate_ci: (f64, f64),
    p_value: f64,
) -> Vec<ResultAtom> {
    contrast_atoms_with_semantic_unit(
        "statement:0:target:CHG:comparison:all_vs_control",
        comparison_id,
        "Placebo",
        comparator,
        40.0,
        10.0,
        (8.5, 11.5),
        comparator_n,
        comparator_mean,
        comparator_ci,
        estimate,
        estimate_ci,
        p_value,
    )
}

fn contrast_atoms_with_semantic_unit(
    semantic_unit_id: &str,
    comparison_id: &str,
    reference: &str,
    comparator: &str,
    reference_n: f64,
    reference_mean: f64,
    reference_ci: (f64, f64),
    comparator_n: f64,
    comparator_mean: f64,
    comparator_ci: (f64, f64),
    estimate: f64,
    estimate_ci: (f64, f64),
    p_value: f64,
) -> Vec<ResultAtom> {
    vec![
        text_atom(
            semantic_unit_id,
            comparison_id,
            "reference_group",
            reference,
        ),
        number_atom(
            semantic_unit_id,
            comparison_id,
            "reference_n",
            reference_n,
            ResultFamilyKind::Descriptive,
        ),
        interval_value_atom(
            semantic_unit_id,
            comparison_id,
            "reference_value_ci95",
            reference_mean,
            reference_ci,
            ResultFamilyKind::Descriptive,
        ),
        text_atom(
            semantic_unit_id,
            comparison_id,
            "comparator_group",
            comparator,
        ),
        number_atom(
            semantic_unit_id,
            comparison_id,
            "comparator_n",
            comparator_n,
            ResultFamilyKind::Descriptive,
        ),
        interval_value_atom(
            semantic_unit_id,
            comparison_id,
            "comparator_value_ci95",
            comparator_mean,
            comparator_ci,
            ResultFamilyKind::Descriptive,
        ),
        number_atom(
            semantic_unit_id,
            comparison_id,
            "estimate",
            estimate,
            ResultFamilyKind::Inference,
        ),
        interval_value_atom(
            semantic_unit_id,
            comparison_id,
            "ci95",
            f64::NAN,
            estimate_ci,
            ResultFamilyKind::Inference,
        ),
        number_atom(
            semantic_unit_id,
            comparison_id,
            "p_value",
            p_value,
            ResultFamilyKind::Inference,
        ),
    ]
}

fn text_atom(
    semantic_unit_id: &str,
    comparison_id: &str,
    metric_key: &str,
    value: &str,
) -> ResultAtom {
    result_atom(
        semantic_unit_id,
        comparison_id,
        metric_key,
        AtomValue::Text(value.to_string()),
        Vec::new(),
        ResultFamilyKind::Descriptive,
    )
}

fn number_atom(
    semantic_unit_id: &str,
    comparison_id: &str,
    metric_key: &str,
    value: f64,
    family: ResultFamilyKind,
) -> ResultAtom {
    result_atom(
        semantic_unit_id,
        comparison_id,
        metric_key,
        AtomValue::Number(value),
        Vec::new(),
        family,
    )
}

fn interval_value_atom(
    semantic_unit_id: &str,
    comparison_id: &str,
    metric_key: &str,
    value: f64,
    interval: (f64, f64),
    family: ResultFamilyKind,
) -> ResultAtom {
    result_atom(
        semantic_unit_id,
        comparison_id,
        metric_key,
        if value.is_finite() {
            AtomValue::Number(value)
        } else {
            AtomValue::Missing
        },
        vec![
            ResultAtomComponent {
                key: "lower".to_string(),
                value: AtomValue::Number(interval.0),
                label: Some("Lower".to_string()),
            },
            ResultAtomComponent {
                key: "upper".to_string(),
                value: AtomValue::Number(interval.1),
                label: Some("Upper".to_string()),
            },
        ],
        family,
    )
}

fn result_atom(
    semantic_unit_id: &str,
    comparison_id: &str,
    metric_key: &str,
    value: AtomValue,
    components: Vec<ResultAtomComponent>,
    family: ResultFamilyKind,
) -> ResultAtom {
    ResultAtom {
        atom_id: format!("{semantic_unit_id}:comparison_id={comparison_id}:{metric_key}"),
        semantic_unit_id: semantic_unit_id.to_string(),
        metric_key: metric_key.to_string(),
        result_family: family,
        value,
        components,
        unit: None,
        dimensions: vec![ResultAtomDimension {
            key: "comparison_id".to_string(),
            value: comparison_id.to_string(),
        }],
        provenance_refs: Vec::new(),
    }
}

fn fixture_cases() -> Vec<&'static str> {
    vec!["all_vs_control_treatment_contrast"]
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("canonical_contrast")
            .join(case_id)
            .join(file_name),
    )
    .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn assert_metric_keys_include(
    response: &tableout_core::TableCompileResponse,
    expected_keys: &[&str],
) {
    let metric_keys = response
        .canonical
        .projection
        .metric_bundles
        .iter()
        .flat_map(|bundle| bundle.metrics.iter())
        .map(|metric| metric.metric_key.as_str())
        .collect::<Vec<_>>();
    for expected_key in expected_keys {
        assert!(
            metric_keys.contains(expected_key),
            "metric keys {metric_keys:?} did not include {expected_key}"
        );
    }
}

fn assert_bound_text(bound: &BoundTableV1, metric_key: &str, expected_text: &str) {
    assert!(
        bound.body_rows.iter().any(|row| {
            row.values
                .iter()
                .any(|cell| cell.metric_key == metric_key && cell.text == expected_text)
        }),
        "bound table did not include {metric_key}={expected_text}: {:?}",
        bound.body_rows
    );
}

fn assert_execution_contract_excludes(
    response: &tableout_core::TableCompileResponse,
    excluded_keys: &[&str],
) {
    let contract_metrics = response
        .canonical
        .execution_plan
        .nodes
        .iter()
        .filter_map(|node| node.result_contract.as_ref())
        .flat_map(|contract| contract.metrics.iter())
        .map(|metric| metric.as_str())
        .collect::<Vec<_>>();
    for excluded_key in excluded_keys {
        assert!(
            !contract_metrics.contains(excluded_key),
            "execution contract metrics {contract_metrics:?} unexpectedly included {excluded_key}"
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CanonicalContrastSnapshot {
    table_id: String,
    grammar_kind: String,
    semantic_unit_ids: Vec<String>,
    comparison_units: Vec<ComparisonUnitSnapshot>,
    row_axes: Vec<RowAxisSnapshot>,
    metric_keys: Vec<String>,
    cell_slots: Vec<CellSlotSnapshot>,
    execution_nodes: Vec<ExecutionNodeSnapshot>,
}

impl CanonicalContrastSnapshot {
    fn from_response(response: &tableout_core::TableCompileResponse) -> Self {
        let canonical = &response.canonical;

        Self {
            table_id: canonical.table_id.clone(),
            grammar_kind: serde_json::to_value(canonical.semantic.grammar_kind)
                .expect("grammar kind json")
                .as_str()
                .unwrap_or("missing")
                .to_string(),
            semantic_unit_ids: canonical
                .semantic
                .semantic_units
                .iter()
                .map(|unit| unit.semantic_unit_id.clone())
                .collect(),
            comparison_units: canonical
                .semantic
                .comparison_units
                .iter()
                .map(|unit| ComparisonUnitSnapshot {
                    comparison_unit_id: unit.comparison_unit_id.clone(),
                    family: serde_json::to_value(unit.family)
                        .expect("comparison family json")
                        .as_str()
                        .unwrap_or("missing")
                        .to_string(),
                    group_variable: unit.group_variable.clone(),
                    reference: unit.reference.clone(),
                })
                .collect(),
            row_axes: canonical
                .projection
                .row_axes
                .iter()
                .map(|axis| RowAxisSnapshot {
                    role: axis.role.clone(),
                    source_dimension: axis.source_dimension.clone(),
                    members: axis
                        .members
                        .iter()
                        .map(|member| RowAxisMemberSnapshot {
                            member_id: member.member_id.clone(),
                            label: member.label.clone(),
                        })
                        .collect(),
                })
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
struct ComparisonUnitSnapshot {
    comparison_unit_id: String,
    family: String,
    group_variable: Option<String>,
    reference: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RowAxisSnapshot {
    role: String,
    source_dimension: Option<String>,
    members: Vec<RowAxisMemberSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RowAxisMemberSnapshot {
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
