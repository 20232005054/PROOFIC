use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tableout_core::execution::contrast_executor::build_contrast_table_spec_group;
use tableout_core::semantics::variable_catalog::VariableCatalogEntry;
use tableout_core::{
    build_contrast_table_spec, build_semantic_judge_packet, compile_dsl,
    render_table_snapshot_from_spec, CategoryLevelProfile, CompileDslRequest,
    ContrastExecutionRequest, RenderedTableSemanticJudgePacket, RenderedTableSnapshot,
    ValueDomainKind, ValueDomainSource, VariableDomainProfile,
};

#[test]
fn contrast_render_fixture_suite() {
    for fixture in fixture_cases() {
        let dsl = read_fixture_file(&fixture, "dsl.tdsl");
        let csv = read_fixture_file(&fixture, "dataset.csv");

        let compile_response = compile_dsl(&CompileDslRequest {
            source: dsl,
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: None,
            variable_catalog: demo_contrast_variable_catalog(),
            variable_domains: demo_contrast_variable_domains(),
        });

        assert!(
            !compile_response.contrast_contracts.is_empty(),
            "fixture {} did not compile any contrast contract",
            fixture
        );

        let table_spec = if compile_response.contrast_contracts.len() == 1 {
            build_contrast_table_spec(&ContrastExecutionRequest {
                contract: compile_response.contrast_contracts[0].clone(),
                csv_text: Some(csv),
            })
        } else {
            build_contrast_table_spec_group(
                &compile_response.contrast_contracts,
                Some(csv.as_str()),
            )
        };

        let actual = render_table_snapshot_from_spec(&table_spec);
        let expected_path = fixture_dir(&fixture).join("expected.snapshot.json");
        if !expected_path.exists() {
            panic!(
                "missing expected snapshot for fixture {}.\nactual snapshot:\n{}",
                fixture,
                serde_json::to_string_pretty(&actual).expect("serialize actual snapshot"),
            );
        }
        let expected: RenderedTableSnapshot = serde_json::from_str(
            &fs::read_to_string(&expected_path).expect("expected snapshot text"),
        )
        .expect("expected snapshot json");
        assert_eq!(actual, expected, "fixture {} snapshot mismatch", fixture);

        let expectation_path = fixture_dir(&fixture).join("expectation.md");
        if expectation_path.exists() {
            let expectation = fs::read_to_string(&expectation_path).expect("expectation text");
            let packet = build_semantic_judge_packet(
                &read_fixture_file(&fixture, "dsl.tdsl"),
                &expectation,
                &actual,
            );
            let expected_packet_path = fixture_dir(&fixture).join("expected.judge_packet.json");
            if !expected_packet_path.exists() {
                panic!(
                    "missing expected judge packet for fixture {}.\nactual packet:\n{}",
                    fixture,
                    serde_json::to_string_pretty(&packet).expect("serialize semantic packet"),
                );
            }
            let expected_packet: RenderedTableSemanticJudgePacket = serde_json::from_str(
                &fs::read_to_string(&expected_packet_path).expect("expected judge packet text"),
            )
            .expect("expected judge packet json");
            assert_eq!(
                packet, expected_packet,
                "fixture {} judge packet mismatch",
                fixture
            );
        }
    }
}

fn fixture_cases() -> Vec<&'static str> {
    vec![
        "all_vs_control_inline_basic",
        "all_vs_control_decision_superiority",
        "pairwise_inline_basic",
        "visit_axis_all_vs_control",
        "trend_basic",
        "trend_basic_with_explicit_score",
        "non_inferiority_decision",
        "equivalence_decision",
    ]
}

fn fixture_dir(case_id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("contrast_render")
        .join(case_id)
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    fs::read_to_string(fixture_dir(case_id).join(file_name))
        .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn demo_contrast_variable_catalog() -> Vec<VariableCatalogEntry> {
    vec![
        VariableCatalogEntry {
            name: "USUBJID".to_string(),
            label: "Unique Subject Identifier".to_string(),
            technical_type: Some("IdentifierLike".to_string()),
            analysis_type: Some("Categorical".to_string()),
            semantic_role: Some("subject_id".to_string()),
        },
        VariableCatalogEntry {
            name: "TRT01A".to_string(),
            label: "Treatment".to_string(),
            technical_type: Some("StringLike".to_string()),
            analysis_type: Some("Categorical".to_string()),
            semantic_role: Some("treatment_variable".to_string()),
        },
        VariableCatalogEntry {
            name: "ITTFL".to_string(),
            label: "ITT Flag".to_string(),
            technical_type: Some("StringLike".to_string()),
            analysis_type: Some("Binary".to_string()),
            semantic_role: Some("population_flag".to_string()),
        },
        VariableCatalogEntry {
            name: "AGE".to_string(),
            label: "Age".to_string(),
            technical_type: Some("FloatLike".to_string()),
            analysis_type: Some("Continuous".to_string()),
            semantic_role: Some("analysis_value".to_string()),
        },
        VariableCatalogEntry {
            name: "AVISIT".to_string(),
            label: "Visit".to_string(),
            technical_type: Some("StringLike".to_string()),
            analysis_type: Some("Categorical".to_string()),
            semantic_role: Some("visit_variable".to_string()),
        },
        VariableCatalogEntry {
            name: "DOSE".to_string(),
            label: "Dose Score".to_string(),
            technical_type: Some("FloatLike".to_string()),
            analysis_type: Some("Continuous".to_string()),
            semantic_role: Some("analysis_value".to_string()),
        },
    ]
}

fn demo_contrast_variable_domains() -> BTreeMap<String, VariableDomainProfile> {
    BTreeMap::from([
        (
            "TRT01A".to_string(),
            VariableDomainProfile {
                domain_kind: ValueDomainKind::Categorical,
                levels: vec![
                    CategoryLevelProfile {
                        value: "Placebo".to_string(),
                        label: "Placebo".to_string(),
                        order: 0,
                    },
                    CategoryLevelProfile {
                        value: "Low Dose".to_string(),
                        label: "Low Dose".to_string(),
                        order: 1,
                    },
                    CategoryLevelProfile {
                        value: "High Dose".to_string(),
                        label: "High Dose".to_string(),
                        order: 2,
                    },
                ],
                source: ValueDomainSource::Merged,
            },
        ),
        (
            "ITTFL".to_string(),
            VariableDomainProfile {
                domain_kind: ValueDomainKind::Binary,
                levels: vec![
                    CategoryLevelProfile {
                        value: "Y".to_string(),
                        label: "Y".to_string(),
                        order: 0,
                    },
                    CategoryLevelProfile {
                        value: "N".to_string(),
                        label: "N".to_string(),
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
    ])
}
