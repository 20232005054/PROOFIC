use report_core::{
    compile_report, index_report_blocks, BlockEngine, CompileReportRequest, CompiledBlock,
};
use tableout_core::{DatasetProfile, LevelProfile, VariableProfile, VariableProfileRole};

#[test]
fn compiles_mixed_report_fixture() {
    let source = include_str!("fixtures/mixed_report/report.md");
    let response = compile_report(CompileReportRequest {
        source: source.to_string(),
        dataset_profiles: Vec::new(),
    });

    assert_eq!(response.blocks.len(), 2);
    assert!(response.diagnostics.is_empty());

    let table = response
        .blocks
        .iter()
        .find_map(|block| match block {
            CompiledBlock::Table { block, result } => Some((block, result)),
            _ => None,
        })
        .expect("mixed report should include a table block");

    assert_eq!(table.0.block_id, "tbl-week12");
    assert_eq!(
        table.1.canonical.semantic_pattern.as_deref(),
        Some("change_from_baseline_contrast")
    );
    assert_eq!(table.1.canonical.dataset.as_deref(), Some("ADEFF"));
    assert_eq!(
        table.1.canonical.execution_plan.nodes[0].method_key,
        "ancova"
    );
    assert_eq!(
        table.1.canonical.projection.metric_bundles[0]
            .metrics
            .iter()
            .map(|metric| metric.metric_key.as_str())
            .collect::<Vec<_>>(),
        vec!["estimate", "ci95", "p_value"]
    );

    let figure = response
        .blocks
        .iter()
        .find_map(|block| match block {
            CompiledBlock::Figure { block, result } => Some((block, result)),
            _ => None,
        })
        .expect("mixed report should include a figure block");

    assert_eq!(figure.0.block_id, "fig-profile");
    assert_eq!(
        figure.1.canonical.semantic_pattern.as_deref(),
        Some("longitudinal_profile")
    );
    assert_eq!(figure.1.canonical.render_spec.x.as_deref(), Some("AVISIT"));
    assert_eq!(figure.1.canonical.render_spec.y.as_deref(), Some("CHG"));
    assert_eq!(figure.1.canonical.required_plugins, vec!["summary.mean_ci"]);
}

#[test]
fn reports_fixture_diagnostics() {
    let source = include_str!("fixtures/report_with_diagnostics/report.md");
    let response = compile_report(CompileReportRequest {
        source: source.to_string(),
        dataset_profiles: Vec::new(),
    });

    let diagnostic_codes: Vec<&str> = response
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();

    assert!(diagnostic_codes.contains(&"report.block.missing_id"));
    assert!(diagnostic_codes.contains(&"report.block.duplicate_id"));
    assert!(diagnostic_codes.contains(&"tableout.dataset.missing"));
    assert!(diagnostic_codes.contains(&"tableout.statement.unclosed"));
    assert!(diagnostic_codes.contains(&"figureout.dataset.missing"));
}

#[test]
fn passes_dataset_profiles_to_tableout_projection_builder() {
    let response = compile_report(CompileReportRequest {
        source: r#"```{tableout #tbl-control}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  compare all_vs_control reference "Placebo"
  method ttest.independent
  report estimate, ci95, p_value
end
```
"#
        .to_string(),
        dataset_profiles: vec![adeff_profile()],
    });

    let table = response
        .blocks
        .iter()
        .find_map(|block| match block {
            CompiledBlock::Table { result, .. } => Some(result),
            _ => None,
        })
        .expect("report should compile the table block");

    assert!(response.diagnostics.is_empty());
    assert_eq!(
        table.canonical.projection.row_axes[0]
            .members
            .iter()
            .map(|member| member.member_id.as_str())
            .collect::<Vec<_>>(),
        vec![
            "comparison:TRT01A:Low_Dose_vs_Placebo",
            "comparison:TRT01A:High_Dose_vs_Placebo"
        ]
    );
    assert_eq!(table.canonical.projection.cell_slots.len(), 18);
}

fn adeff_profile() -> DatasetProfile {
    DatasetProfile {
        dataset_name: "ADEFF".to_string(),
        level_paths: Vec::new(),
        variables: vec![VariableProfile {
            name: "TRT01A".to_string(),
            label: Some("Actual Treatment".to_string()),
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
    }
}

#[test]
fn indexes_fenced_blocks_from_fixture() {
    let source = include_str!("fixtures/block_index_cases/report.md");
    let index = index_report_blocks(source);

    assert_eq!(index.blocks.len(), 6);
    assert_eq!(index.blocks[0].block_id, "tbl-index");
    assert_eq!(index.blocks[0].engine, BlockEngine::TableOut);
    assert_eq!(index.blocks[0].span.line, 9);
    assert_eq!(index.blocks[0].span.column, 3);
    assert!(index.blocks[0].source.contains("baseline_summary"));
    assert!(!index
        .blocks
        .iter()
        .any(|block| block.info.contains("python")));

    assert_eq!(index.blocks[1].engine, BlockEngine::FigureOut);
    assert!(index.blocks[1].generated_id);
    assert_eq!(index.blocks[1].block_id, "block-2");
    assert_eq!(index.blocks[4].block_id, "tbl-unclosed-before-figure");
    assert_eq!(index.blocks[4].engine, BlockEngine::TableOut);
    assert_eq!(index.blocks[5].block_id, "fig-after-unclosed");
    assert_eq!(index.blocks[5].engine, BlockEngine::FigureOut);

    let diagnostic_codes = index
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(diagnostic_codes.contains(&"report.block.missing_id"));
    assert!(diagnostic_codes.contains(&"report.block.duplicate_id"));
    assert!(index.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == "report.block.unclosed_fence"
            && diagnostic.message.contains("tbl-unclosed-before-figure")
    }));
}

#[test]
fn reports_unclosed_fence_from_fixture() {
    let source = include_str!("fixtures/unclosed_block/report.md");
    let index = index_report_blocks(source);

    assert!(index.blocks.is_empty());
    assert_eq!(index.diagnostics.len(), 1);
    assert_eq!(index.diagnostics[0].code, "report.block.unclosed_fence");
}
