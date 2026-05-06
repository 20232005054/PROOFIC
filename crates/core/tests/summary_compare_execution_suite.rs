use std::collections::BTreeMap;

use tableout_core::semantics::dataset_semantics::DatasetSemanticProfile;
use tableout_core::semantics::variable_catalog::VariableCatalogEntry;
use tableout_core::{
    execute_and_bind, CategoryLevelProfile, CompileDslRequest, ExecuteBindingsRequest,
    ValueDomainKind, ValueDomainSource, VariableDomainProfile,
};

#[test]
fn summary_compare_execution_suite() {
    let compile_request = CompileDslRequest {
        source: "summary AGE+SEX+AVALCAT by TRT01A\n  use ADSL\n  stats continuous=mean_sd\n  stats categorical=count_pct\n  ordinal AVALCAT\n  compare\n  compare_columns p_value, method, statistic\n  compare_policy continuous=nonparametric_only\n  compare_policy categorical=fisher_only\n  p_value_digits 3\n  p_value_floor 0.2\n  p_value_style threshold\n  show total\nend".to_string(),
        dataset_name: "ADSL".to_string(),
        dataset_semantic_profile: Some(demo_summary_semantic_profile()),
        variable_catalog: demo_summary_variable_catalog(),
        variable_domains: demo_summary_variable_domains(),
    };

    let bindings = execute_and_bind(&ExecuteBindingsRequest {
        compile_request,
        dataset_semantic_profile: demo_summary_semantic_profile(),
        csv_text: "USUBJID,TRT01A,AGE,SEX,AVALCAT\nSUBJ01,A,34,Male,Low\nSUBJ02,A,42,Female,Low\nSUBJ03,B,51,Male,High\nSUBJ04,B,47,Female,Medium\n".to_string(),
    });

    let age_p_value = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AGE.p_value")
        .expect("age p-value binding");
    assert_eq!(age_p_value.text, "<0.200");

    let age_method = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AGE.method")
        .expect("age method binding");
    assert_eq!(age_method.text, "wilcoxon");

    let age_statistic = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AGE.statistic")
        .expect("age statistic binding");
    assert_eq!(age_statistic.text, "z=-1.549");

    let sex_p_value = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.SEX.Male.p_value")
        .expect("sex p-value binding");
    assert_eq!(sex_p_value.text, "1.000");

    let sex_method = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.SEX.Male.method")
        .expect("sex method binding");
    assert_eq!(sex_method.text, "fisher");

    let sex_statistic = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.SEX.Male.statistic")
        .expect("sex statistic binding");
    assert_eq!(sex_statistic.text, "fisher=0.000");

    let ordinal_p_value = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AVALCAT.Low.p_value")
        .expect("ordinal p-value binding");
    assert_eq!(ordinal_p_value.text, "1.000");

    let ordinal_method = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AVALCAT.Low.method")
        .expect("ordinal method binding");
    assert_eq!(ordinal_method.text, "wilcoxon");

    let ordinal_statistic = bindings
        .bindings
        .values()
        .find(|binding| binding.result_key == "summary.compare.AVALCAT.Low.statistic")
        .expect("ordinal statistic binding");
    assert_eq!(ordinal_statistic.text, "z=0.000");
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
        VariableCatalogEntry {
            name: "AVALCAT".to_string(),
            label: "Analysis Category".to_string(),
            technical_type: Some("StringLike".to_string()),
            analysis_type: Some("Ordinal".to_string()),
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
        (
            "AVALCAT".to_string(),
            VariableDomainProfile {
                domain_kind: ValueDomainKind::Ordinal,
                levels: vec![
                    CategoryLevelProfile {
                        value: "Low".to_string(),
                        label: "Low".to_string(),
                        order: 0,
                    },
                    CategoryLevelProfile {
                        value: "Medium".to_string(),
                        label: "Medium".to_string(),
                        order: 1,
                    },
                    CategoryLevelProfile {
                        value: "High".to_string(),
                        label: "High".to_string(),
                        order: 2,
                    },
                ],
                source: ValueDomainSource::Merged,
            },
        ),
    ])
}
