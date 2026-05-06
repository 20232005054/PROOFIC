use serde::{Deserialize, Serialize};
use tableout_core::{
    compile_table_block, DatasetProfile, LevelPathMemberProfile, LevelPathProfile, LevelProfile,
    TableCompileRequest, VariableProfile, VariableProfileRole,
};

#[test]
fn canonical_safety_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ae-soc-pt".to_string(),
            source,
            dataset_profiles: vec![adae_profile()],
        });

        assert!(
            response.diagnostics.is_empty(),
            "fixture {fixture} diagnostics: {:?}",
            response.diagnostics
        );

        let actual = SafetyProjectionSnapshot::from_response(&response);
        let expected: SafetyProjectionSnapshot =
            serde_json::from_str(&read_fixture_file(fixture, "expected.projection.json"))
                .expect("expected projection json");

        assert_eq!(actual, expected, "fixture {fixture} projection mismatch");
    }
}

fn fixture_cases() -> Vec<&'static str> {
    vec!["soc_pt_rows_group_columns"]
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("canonical_safety")
            .join(case_id)
            .join(file_name),
    )
    .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn adae_profile() -> DatasetProfile {
    DatasetProfile {
        dataset_name: "ADAE".to_string(),
        variables: vec![
            VariableProfile {
                name: "TRT01A".to_string(),
                label: Some("Treatment".to_string()),
                value_type: None,
                role: Some(VariableProfileRole::Treatment),
                levels: vec![level("Placebo", 0), level("Drug A", 1), level("Drug B", 2)],
            },
            VariableProfile {
                name: "AEBODSYS".to_string(),
                label: Some("System Organ Class".to_string()),
                value_type: None,
                role: Some(VariableProfileRole::Custom),
                levels: vec![
                    level("Respiratory disorders", 0),
                    level("Gastrointestinal disorders", 1),
                ],
            },
            VariableProfile {
                name: "AEDECOD".to_string(),
                label: Some("Preferred Term".to_string()),
                value_type: None,
                role: Some(VariableProfileRole::Custom),
                levels: vec![
                    level("Cough", 0),
                    level("Dyspnea", 1),
                    level("Nausea", 2),
                    level("Diarrhea", 3),
                ],
            },
        ],
        level_paths: vec![
            level_path(
                0,
                &[("AEBODSYS", "Respiratory disorders"), ("AEDECOD", "Cough")],
            ),
            level_path(
                1,
                &[
                    ("AEBODSYS", "Respiratory disorders"),
                    ("AEDECOD", "Dyspnea"),
                ],
            ),
            level_path(
                2,
                &[
                    ("AEBODSYS", "Gastrointestinal disorders"),
                    ("AEDECOD", "Nausea"),
                ],
            ),
            level_path(
                3,
                &[
                    ("AEBODSYS", "Gastrointestinal disorders"),
                    ("AEDECOD", "Diarrhea"),
                ],
            ),
        ],
    }
}

fn level(value: &str, order: usize) -> LevelProfile {
    LevelProfile {
        value: value.to_string(),
        label: value.to_string(),
        order,
    }
}

fn level_path(order: usize, members: &[(&str, &str)]) -> LevelPathProfile {
    LevelPathProfile {
        variables: members
            .iter()
            .map(|(variable, _)| (*variable).to_string())
            .collect(),
        members: members
            .iter()
            .map(|(variable, value)| LevelPathMemberProfile {
                variable: (*variable).to_string(),
                value: (*value).to_string(),
                label: (*value).to_string(),
            })
            .collect(),
        order,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct SafetyProjectionSnapshot {
    table_id: String,
    projection_pattern: Option<String>,
    row_axes: Vec<AxisSnapshot>,
    column_axes: Vec<AxisSnapshot>,
    row_paths: Vec<Vec<String>>,
    column_paths: Vec<Vec<String>>,
    execution_node_ids: Vec<String>,
}

impl SafetyProjectionSnapshot {
    fn from_response(response: &tableout_core::TableCompileResponse) -> Self {
        let canonical = &response.canonical;
        Self {
            table_id: canonical.table_id.clone(),
            projection_pattern: canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.clone()),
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
            row_paths: canonical
                .projection
                .cell_slots
                .iter()
                .map(|slot| slot.row_path.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
            column_paths: canonical
                .projection
                .cell_slots
                .iter()
                .map(|slot| slot.column_path.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
            execution_node_ids: canonical
                .execution_plan
                .nodes
                .iter()
                .map(|node| node.node_id.clone())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AxisSnapshot {
    role: String,
    source_dimension: Option<String>,
}

impl AxisSnapshot {
    fn from_axis(axis: &tableout_core::canonical::ProjectionAxisSpec) -> Self {
        Self {
            role: axis.role.clone(),
            source_dimension: axis.source_dimension.clone(),
        }
    }
}
