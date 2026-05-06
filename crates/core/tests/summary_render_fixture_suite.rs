use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tableout_core::semantics::dataset_semantics::DatasetSemanticProfile;
use tableout_core::semantics::variable_catalog::VariableCatalogEntry;
use tableout_core::{
    compile_shell, execute_and_bind, render_table_snapshot, CategoryLevelProfile,
    CompileDslRequest, CompileShellRequest, ExecuteBindingsRequest, RenderedTableSnapshot,
    ValueDomainKind, ValueDomainSource, VariableDomainProfile,
};

#[test]
fn summary_render_fixture_suite() {
    for fixture in fixture_cases() {
        let dsl = read_fixture_file(&fixture, "dsl.tdsl");
        let csv = read_fixture_file(&fixture, "dataset.csv");

        let compile_request = CompileDslRequest {
            source: dsl,
            dataset_name: "ADSL".to_string(),
            dataset_semantic_profile: Some(demo_summary_semantic_profile()),
            variable_catalog: demo_summary_variable_catalog(),
            variable_domains: demo_summary_variable_domains(),
        };

        let shell = compile_shell(&CompileShellRequest {
            compile_request: compile_request.clone(),
            dataset_semantic_profile: demo_summary_semantic_profile(),
        })
        .shell;

        let bindings = execute_and_bind(&ExecuteBindingsRequest {
            compile_request,
            dataset_semantic_profile: demo_summary_semantic_profile(),
            csv_text: csv,
        });

        let actual = render_table_snapshot(&shell, &bindings);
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
    }
}

fn fixture_cases() -> Vec<&'static str> {
    vec![
        "group_with_total",
        "overall_without_by",
        "extended_stats_metrics",
        "simple_comparison_auto",
    ]
}

fn fixture_dir(case_id: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("summary_render")
        .join(case_id)
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    fs::read_to_string(fixture_dir(case_id).join(file_name))
        .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn demo_summary_semantic_profile() -> DatasetSemanticProfile {
    DatasetSemanticProfile {
        dataset_name: "ADSL".to_string(),
        grain: "subject".to_string(),
        dataset_class: Some("adsl".to_string()),
        subject_id_variable: Some("USUBJID".to_string()),
        treatment_variable: Some("TRT01A".to_string()),
        visit_variable: None,
        population_variables: vec!["SAFFL".to_string()],
    }
}

fn demo_summary_variable_catalog() -> Vec<VariableCatalogEntry> {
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
            name: "AGE".to_string(),
            label: "Age".to_string(),
            technical_type: Some("FloatLike".to_string()),
            analysis_type: Some("Continuous".to_string()),
            semantic_role: Some("analysis_value".to_string()),
        },
        VariableCatalogEntry {
            name: "SEX".to_string(),
            label: "Sex".to_string(),
            technical_type: Some("StringLike".to_string()),
            analysis_type: Some("Categorical".to_string()),
            semantic_role: Some("analysis_value".to_string()),
        },
    ]
}

fn demo_summary_variable_domains() -> BTreeMap<String, VariableDomainProfile> {
    BTreeMap::from([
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
    ])
}
