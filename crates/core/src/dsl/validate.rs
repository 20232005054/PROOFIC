use std::collections::HashSet;

use crate::dsl::ast::{ComparisonOp, FilterExpr, LiteralValue, SourceSpan};
use crate::dsl::diagnostic::{Diagnostic, DiagnosticCode};
use crate::intent::common::{FilterExprWithOrigin, FilterSourceKind};
use crate::intent::normalized_summary_intent::NormalizedSummaryIntent;
use crate::semantics::dataset_semantics::DatasetSemanticProfile;
use crate::semantics::variable_catalog::VariableCatalogEntry;

// 语义校验负责把“变量是否存在”“是否贴近领域候选”“过滤条件是否互相冲突”这些问题
// 收敛成 diagnostics。真正的过滤求值仍然在渲染执行层完成。
pub fn validate_normalized_summary_intent(
    intent: &NormalizedSummaryIntent,
    available_dataset_name: &str,
    variable_catalog: &[VariableCatalogEntry],
    dataset_semantic_profile: Option<&DatasetSemanticProfile>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let dataset_name = intent.dataset.value.as_str();

    if let Some(group_by) = &intent.group_by {
        validate_variable(
            &group_by.value,
            group_by.span,
            dataset_name,
            available_dataset_name,
            variable_catalog,
            "主分组变量",
            &mut diagnostics,
        );
    }

    let mut seen = HashSet::new();
    for variable in &intent.variables {
        if !seen.insert(variable.value.clone()) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::DuplicateValue,
                format!("变量 `{}` 在 summary 主句中重复出现。", variable.value),
                variable.span,
            ));
        }

        validate_variable(
            &variable.value,
            variable.span,
            dataset_name,
            available_dataset_name,
            variable_catalog,
            "统计变量",
            &mut diagnostics,
        );
    }

    for filter in &intent.filters {
        validate_filter_variable(
            filter,
            dataset_name,
            available_dataset_name,
            variable_catalog,
            dataset_semantic_profile,
            &mut diagnostics,
        );
    }

    let allowed_compare_columns = ["statistic", "p_value", "method"];
    for column in &intent.compare_policy.result_columns.value {
        if !allowed_compare_columns.contains(&column.value.as_str()) {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                format!(
                    "compare_columns 项 `{}` 不受支持，当前只支持 statistic / p_value / method。",
                    column.value
                ),
                column.span,
            ));
        }
    }

    let allowed_continuous_policies = [
        "auto_by_distribution",
        "parametric_only",
        "nonparametric_only",
    ];
    if !allowed_continuous_policies
        .contains(&intent.compare_policy.continuous_policy.value.value.as_str())
    {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!(
                "continuous compare policy `{}` 不受支持。",
                intent.compare_policy.continuous_policy.value.value
            ),
            intent.compare_policy.continuous_policy.span,
        ));
    }

    let allowed_categorical_policies = [
        "auto_by_expected_count",
        "chi_square_only",
        "fisher_only",
    ];
    if !allowed_categorical_policies
        .contains(&intent.compare_policy.categorical_policy.value.value.as_str())
    {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!(
                "categorical compare policy `{}` 不受支持。",
                intent.compare_policy.categorical_policy.value.value
            ),
            intent.compare_policy.categorical_policy.span,
        ));
    }

    let allowed_normality_rules = ["jarque_bera", "skip_test"];
    if !allowed_normality_rules.contains(&intent.compare_policy.normality_rule.value.value.as_str())
    {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!(
                "normality_rule `{}` 不受支持。",
                intent.compare_policy.normality_rule.value.value
            ),
            intent.compare_policy.normality_rule.span,
        ));
    }

    validate_numeric_setting(
        "normality_alpha",
        &intent.compare_policy.normality_alpha.value.value,
        intent.compare_policy.normality_alpha.span,
        Some((0.0, 1.0)),
        &mut diagnostics,
    );
    validate_numeric_setting(
        "expected_count_threshold",
        &intent.compare_policy.expected_count_threshold.value.value,
        intent.compare_policy.expected_count_threshold.span,
        Some((0.0, f64::INFINITY)),
        &mut diagnostics,
    );
    validate_numeric_setting(
        "sparse_cell_ratio_threshold",
        &intent.compare_policy.sparse_cell_ratio_threshold.value.value,
        intent.compare_policy.sparse_cell_ratio_threshold.span,
        Some((0.0, 1.0)),
        &mut diagnostics,
    );
    validate_numeric_setting(
        "small_sample_total_threshold",
        &intent.compare_policy.small_sample_total_threshold.value.value,
        intent.compare_policy.small_sample_total_threshold.span,
        Some((0.0, f64::INFINITY)),
        &mut diagnostics,
    );
    validate_numeric_setting(
        "p_value_digits",
        &intent.compare_policy.p_value_digits.value.value,
        intent.compare_policy.p_value_digits.span,
        Some((0.0, 12.0)),
        &mut diagnostics,
    );
    validate_numeric_setting(
        "p_value_floor",
        &intent.compare_policy.p_value_floor.value.value,
        intent.compare_policy.p_value_floor.span,
        Some((0.0, 1.0)),
        &mut diagnostics,
    );
    let allowed_p_value_styles = ["threshold", "fixed"];
    if !allowed_p_value_styles.contains(&intent.compare_policy.p_value_style.value.value.as_str()) {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!(
                "p_value_style `{}` 不受支持。",
                intent.compare_policy.p_value_style.value.value
            ),
            intent.compare_policy.p_value_style.span,
        ));
    }

    diagnostics.extend(validate_filter_conflicts(&intent.filters));
    diagnostics
}

fn validate_numeric_setting(
    field_name: &str,
    raw_value: &str,
    span: SourceSpan,
    range: Option<(f64, f64)>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Ok(parsed) = raw_value.parse::<f64>() else {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!("{field_name} 需要合法数字。"),
            span,
        ));
        return;
    };

    if let Some((min_value, max_value)) = range {
        if parsed < min_value || parsed > max_value {
            diagnostics.push(Diagnostic::error(
                DiagnosticCode::UnexpectedToken,
                format!(
                    "{field_name} 超出允许范围，当前要求在 [{min_value}, {max_value}] 内。"
                ),
                span,
            ));
        }
    }
}

fn validate_variable(
    variable_name: &str,
    span: SourceSpan,
    requested_dataset_name: &str,
    available_dataset_name: &str,
    variable_catalog: &[VariableCatalogEntry],
    role_label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let matches: Vec<&VariableCatalogEntry> = variable_catalog
        .iter()
        .filter(|entry| entry.name == variable_name)
        .collect();

    if matches.is_empty() {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::MissingReferencedVariable,
            format!("{role_label} `{variable_name}` 不存在于变量目录中。"),
            span,
        ));
        return;
    }

    if requested_dataset_name != available_dataset_name {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!("{role_label} `{variable_name}` 不属于数据集 `{requested_dataset_name}`。"),
            span,
        ));
    }
}

fn validate_filter_variable(
    filter: &FilterExprWithOrigin,
    requested_dataset_name: &str,
    available_dataset_name: &str,
    variable_catalog: &[VariableCatalogEntry],
    dataset_semantic_profile: Option<&DatasetSemanticProfile>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(variable_name) = extract_filter_variable_name(&filter.value) else {
        return;
    };

    let matches: Vec<&VariableCatalogEntry> = variable_catalog
        .iter()
        .filter(|entry| entry.name == variable_name)
        .collect();

    if matches.is_empty() {
        let message = match filter.source_kind {
            FilterSourceKind::Population => {
                format!("population 变量 `{variable_name}` 当前不存在，保留为 notice。")
            }
            FilterSourceKind::Visit => {
                format!("visit 变量 `{variable_name}` 当前不存在，保留为 notice。")
            }
            FilterSourceKind::Where => {
                format!("where 变量 `{variable_name}` 不存在于变量目录中。")
            }
        };

        let diagnostic = match filter.source_kind {
            FilterSourceKind::Population | FilterSourceKind::Visit => Diagnostic::notice(
                DiagnosticCode::MissingReferencedVariable,
                message,
                filter.span,
            ),
            FilterSourceKind::Where => Diagnostic::error(
                DiagnosticCode::MissingReferencedVariable,
                message,
                filter.span,
            ),
        };
        diagnostics.push(diagnostic);
        return;
    }

    if requested_dataset_name != available_dataset_name {
        diagnostics.push(Diagnostic::error(
            DiagnosticCode::UnexpectedToken,
            format!("过滤变量 `{variable_name}` 不属于数据集 `{requested_dataset_name}`。"),
            filter.span,
        ));
    }

    if let Some(dataset_semantic_profile) = dataset_semantic_profile {
        match filter.source_kind {
            FilterSourceKind::Population => {
                if !dataset_semantic_profile
                    .population_variables
                    .iter()
                    .any(|candidate| candidate == variable_name)
                {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticCode::SemanticCandidateMismatch,
                        format!(
                            "population 变量 `{variable_name}` 存在，但不在当前 profile 的 population 候选中。"
                        ),
                        filter.span,
                    ));
                }
            }
            FilterSourceKind::Visit => {
                if dataset_semantic_profile
                    .visit_variable
                    .as_deref()
                    .filter(|candidate| *candidate == variable_name)
                    .is_none()
                {
                    diagnostics.push(Diagnostic::warning(
                        DiagnosticCode::SemanticCandidateMismatch,
                        format!(
                            "visit 变量 `{variable_name}` 存在，但不等于当前 profile 的主 visit 候选。"
                        ),
                        filter.span,
                    ));
                }
            }
            FilterSourceKind::Where => {}
        }
    }
}

fn validate_filter_conflicts(filters: &[FilterExprWithOrigin]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    for (index, left_filter) in filters.iter().enumerate() {
        let Some((left_variable, left_value)) = extract_eq_filter(left_filter) else {
            continue;
        };

        for right_filter in filters.iter().skip(index + 1) {
            let Some((right_variable, right_value)) = extract_eq_filter(right_filter) else {
                continue;
            };

            if left_variable == right_variable && left_value != right_value {
                diagnostics.push(Diagnostic::error(
                    DiagnosticCode::ConflictingFilter,
                    format!(
                        "过滤条件冲突：`{}` 同时被要求等于 `{}` 和 `{}`。",
                        left_variable, left_value, right_value
                    ),
                    left_filter.span.merge(right_filter.span),
                ));
            }
        }
    }

    diagnostics
}

fn extract_filter_variable_name(expr: &FilterExpr) -> Option<&str> {
    match expr {
        FilterExpr::Identifier(identifier) => Some(identifier.value.as_str()),
        FilterExpr::Comparison { left, .. } => extract_filter_variable_name(left),
        FilterExpr::Not { expr, .. } => extract_filter_variable_name(expr),
        FilterExpr::Logical { .. } => None,
        FilterExpr::Literal(_) => None,
    }
}

fn extract_eq_filter(filter: &FilterExprWithOrigin) -> Option<(String, String)> {
    match &filter.value {
        FilterExpr::Comparison {
            left,
            op: ComparisonOp::Eq,
            right,
            ..
        } => {
            let FilterExpr::Identifier(identifier) = left.as_ref() else {
                return None;
            };
            let FilterExpr::Literal(literal) = right.as_ref() else {
                return None;
            };
            Some((identifier.value.clone(), literal_to_string(literal)))
        }
        _ => None,
    }
}

fn literal_to_string(literal: &LiteralValue) -> String {
    match literal {
        LiteralValue::String { value, .. } | LiteralValue::Number { value, .. } => value.clone(),
    }
}

#[cfg(test)]
mod tests {
    use crate::dsl::{normalize_summary_block, parse_document, NormalizeContext, TableBlock};
    use crate::semantics::dataset_semantics::DatasetSemanticProfile;
    use crate::semantics::variable_catalog::VariableCatalogEntry;

    use super::validate_normalized_summary_intent;

    #[test]
    fn validates_population_missing_variable_as_notice() {
        let doc = parse_document("summary AGE by TRT01A\n  population ITTFL\nend\n").unwrap();
        let TableBlock::Summary(block) = &doc.blocks[0] else {
            panic!("expected summary block");
        };
        let normalized = normalize_summary_block(block, &NormalizeContext::default()).unwrap();
        let diagnostics = validate_normalized_summary_intent(
            &normalized,
            "ADSL",
            &[
                VariableCatalogEntry {
                    name: "AGE".to_string(),
                    label: "AGE".to_string(),
                    technical_type: None,
                    analysis_type: Some("Continuous".to_string()),
                    semantic_role: None,
                },
                VariableCatalogEntry {
                    name: "TRT01A".to_string(),
                    label: "TRT01A".to_string(),
                    technical_type: None,
                    analysis_type: Some("Categorical".to_string()),
                    semantic_role: None,
                },
            ],
            Some(&DatasetSemanticProfile {
                dataset_name: "ADSL".to_string(),
                grain: "subject".to_string(),
                dataset_class: Some("adsl".to_string()),
                subject_id_variable: Some("USUBJID".to_string()),
                treatment_variable: Some("TRT01A".to_string()),
                visit_variable: None,
                population_variables: vec!["SAFFL".to_string()],
            }),
        );

        assert!(diagnostics
            .iter()
            .any(|item| item.message.contains("population 变量 `ITTFL` 当前不存在")));
    }
}
