use report_shared::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomDimension, ResultFamilyKind,
};
use tableout_core::{bind_table, compile_table_block, BoundTableV1, TableCompileRequest};

#[test]
fn canonical_listing_fixture_suite() {
    for fixture in fixture_cases() {
        let source = read_fixture_file(fixture.case_id, "dsl.tdsl");
        let response = compile_table_block(TableCompileRequest {
            block_id: fixture.block_id.to_string(),
            source,
            dataset_profiles: Vec::new(),
        });

        assert!(
            response.diagnostics.is_empty(),
            "fixture {} diagnostics: {:?}",
            fixture.case_id,
            response.diagnostics
        );

        let canonical = response.canonical;
        let listing = canonical.listing.expect("listing spec should exist");
        assert_eq!(
            canonical.semantic_pattern.as_deref(),
            Some(fixture.pattern),
            "fixture {} semantic pattern",
            fixture.case_id
        );
        assert_eq!(
            canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some(fixture.projection),
            "fixture {} projection pattern",
            fixture.case_id
        );
        assert_eq!(
            listing
                .columns
                .iter()
                .map(|column| column.key.as_str())
                .collect::<Vec<_>>(),
            fixture.columns,
            "fixture {} listing columns",
            fixture.case_id
        );
        assert_eq!(
            listing
                .sort
                .iter()
                .map(|sort| sort.variable.as_str())
                .collect::<Vec<_>>(),
            fixture.sort,
            "fixture {} listing sort",
            fixture.case_id
        );
        assert_eq!(
            canonical
                .execution_plan
                .nodes
                .iter()
                .map(|node| node.method_key.as_str())
                .collect::<Vec<_>>(),
            vec!["table.listing"],
            "fixture {} execution node",
            fixture.case_id
        );
    }
}

#[test]
fn bound_listing_fixture_suite() {
    let subject = compile_listing_fixture("subject_listing", "lst-subject");
    let subject_bound = bind_table(
        &subject.canonical,
        &[listing_bundle(
            "lst-subject:listing",
            vec![
                listing_row(
                    "P01",
                    0,
                    &[],
                    &[
                        ("USUBJID", "P01"),
                        ("TRT01A", "Placebo"),
                        ("AGE", "46"),
                        ("SEX", "Female"),
                        ("RACE", "White"),
                    ],
                ),
                listing_row(
                    "A01",
                    1,
                    &[],
                    &[
                        ("USUBJID", "A01"),
                        ("TRT01A", "Drug A"),
                        ("AGE", "44"),
                        ("SEX", "Female"),
                        ("RACE", "Asian"),
                    ],
                ),
            ],
        )],
    );
    assert_listing_bound_table(
        &subject_bound,
        "Subject Listing",
        &["Subject ID", "Treatment", "Age", "Sex", "Race"],
        2,
    );
    assert_eq!(subject_bound.row_header_label, "Record");

    let ae = compile_listing_fixture("adverse_event_listing", "lst-ae");
    let ae_bound = bind_table(
        &ae.canonical,
        &[listing_bundle(
            "lst-ae:listing",
            vec![listing_row(
                "P01:1",
                0,
                &[("TRT01A", "Placebo")],
                &[
                    ("USUBJID", "P01"),
                    ("TRT01A", "Placebo"),
                    ("AEBODSYS", "Respiratory disorders"),
                    ("AEDECOD", "Cough"),
                    ("AESTDTC", "2026-01-10"),
                    ("AEENDTC", "2026-01-12"),
                    ("AESEV", "Masked"),
                    ("AESER", "N"),
                ],
            )],
        )],
    );
    assert_listing_bound_table(
        &ae_bound,
        "Adverse Event Listing",
        &[
            "Subject ID",
            "Treatment",
            "System Organ Class",
            "Preferred Term",
            "Start Date",
            "End Date",
            "Severity",
            "Serious",
        ],
        1,
    );
    assert_eq!(ae_bound.row_header_label, "TRT01A");
    assert_eq!(ae_bound.body_rows[0].row_headers, vec!["Placebo"]);
    assert_eq!(
        ae_bound.body_rows[0]
            .values
            .iter()
            .find(|cell| cell.metric_key == "AESEV")
            .map(|cell| cell.text.as_str()),
        Some("Masked")
    );
}

fn compile_listing_fixture(case_id: &str, block_id: &str) -> tableout_core::TableCompileResponse {
    let response = compile_table_block(TableCompileRequest {
        block_id: block_id.to_string(),
        source: read_fixture_file(case_id, "dsl.tdsl"),
        dataset_profiles: Vec::new(),
    });
    assert!(
        response.diagnostics.is_empty(),
        "fixture {case_id} diagnostics: {:?}",
        response.diagnostics
    );
    response
}

fn assert_listing_bound_table(
    bound: &BoundTableV1,
    title: &str,
    columns: &[&str],
    row_count: usize,
) {
    assert_eq!(bound.title, title);
    assert_eq!(bound.column_header_layers, vec![columns]);
    assert_eq!(bound.body_rows.len(), row_count);
}

fn listing_bundle(semantic_unit_id: &str, rows: Vec<Vec<ResultAtom>>) -> ResultAtomBundle {
    ResultAtomBundle {
        plugin_key: "table.listing".to_string(),
        atoms: rows.into_iter().flatten().collect(),
        diagnostics: Vec::new(),
    }
    .with_semantic_unit_id(semantic_unit_id)
}

fn listing_row(
    record_id: &str,
    order: usize,
    groups: &[(&str, &str)],
    values: &[(&str, &str)],
) -> Vec<ResultAtom> {
    values
        .iter()
        .map(|(metric_key, value)| ResultAtom {
            atom_id: format!("listing:{record_id}:{metric_key}"),
            semantic_unit_id: "pending".to_string(),
            metric_key: (*metric_key).to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Text((*value).to_string()),
            components: Vec::new(),
            unit: None,
            dimensions: listing_dimensions(record_id, order, groups),
            provenance_refs: Vec::new(),
        })
        .collect()
}

fn listing_dimensions(
    record_id: &str,
    order: usize,
    groups: &[(&str, &str)],
) -> Vec<ResultAtomDimension> {
    let mut dimensions = vec![
        ResultAtomDimension {
            key: "listing_record_id".to_string(),
            value: record_id.to_string(),
        },
        ResultAtomDimension {
            key: "listing_order".to_string(),
            value: order.to_string(),
        },
    ];
    dimensions.extend(groups.iter().map(|(key, value)| ResultAtomDimension {
        key: format!("listing_group:{key}"),
        value: (*value).to_string(),
    }));
    dimensions
}

trait ResultAtomBundleExt {
    fn with_semantic_unit_id(self, semantic_unit_id: &str) -> Self;
}

impl ResultAtomBundleExt for ResultAtomBundle {
    fn with_semantic_unit_id(mut self, semantic_unit_id: &str) -> Self {
        for atom in &mut self.atoms {
            atom.semantic_unit_id = semantic_unit_id.to_string();
        }
        self
    }
}

fn read_fixture_file(case_id: &str, file_name: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("canonical_listing")
            .join(case_id)
            .join(file_name),
    )
    .unwrap_or_else(|error| panic!("failed to read fixture {case_id}/{file_name}: {error}"))
}

fn fixture_cases() -> Vec<ListingFixtureCase> {
    vec![
        ListingFixtureCase {
            case_id: "subject_listing",
            block_id: "lst-subject",
            pattern: "subject_listing",
            projection: "subject_record_listing",
            columns: &["USUBJID", "TRT01A", "AGE", "SEX", "RACE"],
            sort: &["USUBJID"],
        },
        ListingFixtureCase {
            case_id: "adverse_event_listing",
            block_id: "lst-ae",
            pattern: "adverse_event_listing",
            projection: "subject_event_listing",
            columns: &[
                "USUBJID", "TRT01A", "AEBODSYS", "AEDECOD", "AESTDTC", "AEENDTC", "AESEV", "AESER",
            ],
            sort: &["USUBJID", "AESTDTC", "AEDECOD"],
        },
        ListingFixtureCase {
            case_id: "conmed_listing",
            block_id: "lst-cm",
            pattern: "conmed_listing",
            projection: "subject_event_listing",
            columns: &["USUBJID", "TRT01A", "CMDECOD", "CMSTDTC", "CMENDTC"],
            sort: &["USUBJID", "CMSTDTC", "CMDECOD"],
        },
        ListingFixtureCase {
            case_id: "lab_abnormal_listing",
            block_id: "lst-lb-abn",
            pattern: "lab_abnormal_listing",
            projection: "subject_visit_record_listing",
            columns: &["USUBJID", "TRT01A", "AVISIT", "PARAM", "AVAL", "ANRIND"],
            sort: &["USUBJID", "AVISITN", "PARAM"],
        },
        ListingFixtureCase {
            case_id: "protocol_deviation_listing",
            block_id: "lst-pd",
            pattern: "protocol_deviation_listing",
            projection: "subject_event_listing",
            columns: &["USUBJID", "TRT01A", "DVTERM", "DVSTDTC", "DVDECOD"],
            sort: &["USUBJID", "DVSTDTC", "DVTERM"],
        },
        ListingFixtureCase {
            case_id: "disposition_listing",
            block_id: "lst-ds",
            pattern: "disposition_listing",
            projection: "subject_record_listing",
            columns: &["USUBJID", "TRT01A", "EOSSTT", "EOSDTC", "DCSREAS"],
            sort: &["USUBJID"],
        },
    ]
}

struct ListingFixtureCase {
    case_id: &'static str,
    block_id: &'static str,
    pattern: &'static str,
    projection: &'static str,
    columns: &'static [&'static str],
    sort: &'static [&'static str],
}
