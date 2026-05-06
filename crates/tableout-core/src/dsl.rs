use report_shared::{Diagnostic, SourceSpan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableDslDocument {
    pub block_id: String,
    pub source: String,
    pub pattern: Option<String>,
    pub dataset: Option<String>,
    pub population: Option<String>,
    pub filters: Vec<TableFilterExpression>,
    pub safety_overview_rules: Vec<SafetyOverviewRule>,
    pub visit: Option<String>,
    pub event: Option<String>,
    pub layout: Option<String>,
    pub row_header_layout: Option<TableRowHeaderLayout>,
    pub listing: ListingDslConfig,
    pub title: Option<String>,
    pub statements: Vec<TableStatement>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListingDslConfig {
    pub columns: Vec<String>,
    pub sort: Vec<String>,
    pub group: Vec<String>,
    pub mask: Vec<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableRowHeaderLayout {
    Inline,
    Cascade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableStatementKind {
    Summary,
    Contrast,
    Listing,
    Model,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableStatement {
    pub kind: TableStatementKind,
    pub target: Option<String>,
    pub by: Vec<String>,
    pub compare: Option<String>,
    pub reference: Option<String>,
    pub comparators: Vec<String>,
    pub pair: Option<TablePairSpec>,
    pub decision_rule: Option<TableDecisionRule>,
    pub alpha: Option<String>,
    pub sidedness: Option<TableDecisionSidedness>,
    pub method: Option<String>,
    pub method_span: Option<SourceSpan>,
    pub subject: Option<String>,
    pub repeated: Option<String>,
    pub response_visits: Option<TableResponseVisitSpec>,
    pub strata: Vec<String>,
    pub adjust: Vec<String>,
    pub success_values: Vec<String>,
    pub binary_effect: Option<String>,
    pub binary_ci_method: Option<String>,
    pub binary_test_method: Option<String>,
    pub binary_group_ci_method: Option<String>,
    pub binary_standardization: Option<String>,
    pub report_items: Vec<String>,
    pub compare_items: Vec<String>,
    pub raw_lines: Vec<String>,
    pub closed: bool,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableResponseVisitSpec {
    pub mode: TableResponseVisitMode,
    pub levels: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableResponseVisitMode {
    PostBaseline,
    Exclude,
    Include,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TablePairSpec {
    pub mode: TablePairMode,
    pub before: Option<String>,
    pub after: Option<String>,
    pub within_variable: Option<String>,
    pub reference: Option<String>,
    pub comparator: Option<String>,
    pub direction: TablePairDirection,
    pub missing_pair_strategy: TableMissingPairStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TablePairMode {
    Wide,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TablePairDirection {
    AfterMinusBefore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableMissingPairStrategy {
    CompletePairs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableDecisionRule {
    pub family: TableDecisionFamily,
    pub direction: Option<TableDecisionDirection>,
    pub margin: Option<String>,
    pub margin_lower: Option<String>,
    pub margin_upper: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableDecisionFamily {
    Superiority,
    NonInferiority,
    Equivalence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableDecisionDirection {
    HigherBetter,
    LowerBetter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableDecisionSidedness {
    OneSided,
    TwoSided,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableFilterExpression {
    pub variable: String,
    pub operator: TableFilterOperator,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyOverviewRule {
    pub item: String,
    pub variable: String,
    pub operator: TableFilterOperator,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableFilterOperator {
    Eq,
    Ne,
}

impl TableDslDocument {
    pub fn from_source(block_id: impl Into<String>, source: impl Into<String>) -> Self {
        let source = source.into();
        let parsed = parse_document(&source);
        Self {
            block_id: block_id.into(),
            pattern: parsed.pattern,
            dataset: parsed.dataset,
            population: parsed.population,
            filters: parsed.filters,
            safety_overview_rules: parsed.safety_overview_rules,
            visit: parsed.visit,
            event: parsed.event,
            layout: parsed.layout,
            row_header_layout: parsed.row_header_layout,
            listing: parsed.listing,
            title: parsed.title,
            statements: parsed.statements,
            diagnostics: parsed.diagnostics,
            source,
        }
    }
}

#[derive(Debug, Default)]
struct ParsedTableDocument {
    pattern: Option<String>,
    dataset: Option<String>,
    population: Option<String>,
    filters: Vec<TableFilterExpression>,
    safety_overview_rules: Vec<SafetyOverviewRule>,
    visit: Option<String>,
    event: Option<String>,
    layout: Option<String>,
    row_header_layout: Option<TableRowHeaderLayout>,
    listing: ListingDslConfig,
    title: Option<String>,
    statements: Vec<TableStatement>,
    diagnostics: Vec<Diagnostic>,
}

fn parse_document(source: &str) -> ParsedTableDocument {
    let mut parsed = ParsedTableDocument::default();
    let mut active: Option<TableStatement> = None;

    for line in source_lines(source) {
        let trimmed = line.text.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let span = line.trimmed_span();

        if trimmed == "end" {
            if let Some(mut statement) = active.take() {
                statement.closed = true;
                parsed.statements.push(statement);
            } else {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "tableout.end.stray",
                        "TableOut parser 遇到没有对应主语句的 end，已跳过该行。",
                    )
                    .with_span(span),
                );
            }
            continue;
        }

        if let Some((kind, rest)) = parse_statement_start(trimmed) {
            if let Some(statement) = active.take() {
                parsed.diagnostics.push(
                    Diagnostic::error(
                        "tableout.statement.unclosed",
                        "TableOut 主语句在新的主语句开始前没有 end；parser 已恢复并继续解析新语句。",
                    )
                    .with_span(statement.span),
                );
                parsed.statements.push(statement);
            }
            active = Some(TableStatement {
                kind,
                target: parse_statement_target(rest),
                by: parse_inline_by(rest),
                compare: None,
                reference: None,
                comparators: Vec::new(),
                pair: None,
                decision_rule: None,
                alpha: None,
                sidedness: None,
                method: None,
                method_span: None,
                subject: None,
                repeated: None,
                response_visits: None,
                strata: Vec::new(),
                adjust: Vec::new(),
                success_values: Vec::new(),
                binary_effect: None,
                binary_ci_method: None,
                binary_test_method: None,
                binary_group_ci_method: None,
                binary_standardization: None,
                report_items: Vec::new(),
                compare_items: Vec::new(),
                raw_lines: vec![trimmed.to_string()],
                closed: false,
                span,
            });
            continue;
        }

        if let Some(statement) = active.as_mut() {
            statement.raw_lines.push(trimmed.to_string());
            if let Some(method) = command_rest(trimmed, "method") {
                statement.method_span = Some(span);
                if method.trim().is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.method.empty",
                            "TableOut method 语句缺少 method key。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.method = Some(method.trim().to_string());
                }
                continue;
            }
            if let Some(subject) = command_rest(trimmed, "subject") {
                let subject = parse_command_value(subject);
                if subject.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.subject.empty",
                            "TableOut subject 语句缺少受试者变量。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.subject = Some(subject);
                }
                continue;
            }
            if let Some(repeated) = command_rest(trimmed, "repeated") {
                let repeated = parse_command_value(repeated);
                if repeated.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.repeated.empty",
                            "TableOut repeated 语句缺少重复测量规格。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.repeated = Some(repeated);
                }
                continue;
            }
            if let Some(response_visits) = command_rest(trimmed, "response_visits") {
                match parse_response_visits(response_visits) {
                    Some(response_visits) => statement.response_visits = Some(response_visits),
                    None => parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.response_visits.invalid",
                            "TableOut response_visits 语句需要使用 `post_baseline`、`exclude \"Baseline\"` 或 `include \"Baseline\"`。",
                        )
                        .with_span(span),
                    ),
                }
                continue;
            }
            if let Some(adjust) = command_rest(trimmed, "adjust") {
                statement.adjust = parse_csv_words(adjust);
                if statement.adjust.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.adjust.empty",
                            "TableOut adjust 语句缺少校正变量。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(covariates) = command_rest(trimmed, "covariates") {
                statement.adjust = parse_csv_words(covariates);
                if statement.adjust.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.covariates.empty",
                            "TableOut covariates 语句缺少校正变量。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(success) = command_rest(trimmed, "success") {
                match parse_success_spec(success) {
                    Some(values) => statement.success_values = values,
                    None => parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.success.invalid",
                            "TableOut success 支持 `success level \"Y\"` 或 `success values \"CR\", \"PR\"`。",
                        )
                        .with_span(span),
                    ),
                }
                continue;
            }
            if let Some(effect) = command_rest(trimmed, "effect") {
                let effect = parse_command_value(effect);
                if effect.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.effect.empty",
                            "TableOut effect 语句缺少效应类型。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.binary_effect = Some(effect);
                }
                continue;
            }
            if let Some(ci) = command_rest(trimmed, "ci") {
                if let Some(method) = parse_method_option(ci) {
                    statement.binary_ci_method = Some(method);
                } else {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.ci.invalid",
                            "TableOut ci 语句当前支持 `ci method <name>`。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(group_ci) = command_rest(trimmed, "group_ci") {
                if let Some(method) = parse_method_option(group_ci) {
                    statement.binary_group_ci_method = Some(method);
                } else {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.group_ci.invalid",
                            "TableOut group_ci 语句当前支持 `group_ci method <name>`。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(test) = command_rest(trimmed, "test") {
                let test = parse_command_value(test);
                if test.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.test.empty",
                            "TableOut test 语句缺少检验方法。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.binary_test_method = Some(test);
                }
                continue;
            }
            if let Some(standardize) = command_rest(trimmed, "standardize") {
                let standardize = parse_command_value(standardize);
                if standardize.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.standardize.empty",
                            "TableOut standardize 语句缺少标准化方法。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.binary_standardization = Some(standardize);
                }
                continue;
            }
            if let Some(compare) = command_rest(trimmed, "compare") {
                let (family, reference, comparators) = parse_compare(compare);
                statement.compare = Some(family);
                if let Some(reference) = reference {
                    statement.reference = Some(reference);
                }
                statement.comparators = comparators;
                continue;
            }
            if let Some(reference) = command_rest(trimmed, "reference") {
                let reference = parse_command_value(reference);
                if reference.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.reference.empty",
                            "TableOut reference 语句缺少参照组。",
                        )
                        .with_span(span),
                    );
                } else {
                    statement.reference = Some(reference);
                }
                continue;
            }
            if let Some(pair) = command_rest(trimmed, "pair") {
                match parse_pair_spec(pair) {
                    Some(pair) => statement.pair = Some(pair),
                    None => parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.pair.invalid",
                            "TableOut pair 语句需要使用 `pair BEFORE vs AFTER` 形式。",
                        )
                        .with_span(span),
                    ),
                }
                continue;
            }
            if parse_decision_line(trimmed, statement, &mut parsed.diagnostics, span) {
                continue;
            }
            if let Some(report) = command_rest(trimmed, "report") {
                statement.report_items = parse_csv_words(report);
                if statement.report_items.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.report.empty",
                            "TableOut report 语句缺少输出字段。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(compare_columns) = command_rest(trimmed, "compare_columns") {
                statement.compare_items = parse_csv_words(compare_columns);
                if statement.compare_items.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.compare_columns.empty",
                            "TableOut compare_columns 语句缺少输出字段。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(stats) = command_rest(trimmed, "stats") {
                if stats.trim().is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.stats.empty",
                            "TableOut stats 语句缺少统计规格。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(strata) = command_rest(trimmed, "strata") {
                statement.strata = parse_csv_words(strata);
                if statement.strata.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.strata.empty",
                            "TableOut strata 语句缺少分层变量。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(weight) = command_rest(trimmed, "weight") {
                if weight.trim().is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.weight.empty",
                            "TableOut weight 语句缺少加权 log-rank 规格。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(ties) = command_rest(trimmed, "ties") {
                let normalized = ties.trim().to_ascii_lowercase();
                if normalized.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.ties.empty",
                            "TableOut ties 语句缺少 Cox ties method。",
                        )
                        .with_span(span),
                    );
                } else if !matches!(normalized.as_str(), "efron" | "breslow") {
                    parsed.diagnostics.push(
                        Diagnostic::warning(
                            "tableout.ties.unsupported",
                            "TableOut 当前 Cox ties method 支持 efron 或 breslow；执行层会默认使用 efron。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(cluster) = command_rest(trimmed, "cluster") {
                if parse_command_value(cluster).is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.cluster.empty",
                            "TableOut cluster 语句缺少稳健标准误聚类变量。",
                        )
                        .with_span(span),
                    );
                }
                continue;
            }
            if let Some(tau) = command_rest(trimmed, "tau") {
                if tau.trim().is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error("tableout.tau.empty", "TableOut tau 语句缺少截断时间。")
                            .with_span(span),
                    );
                }
                continue;
            }
            if let Some(event) = command_rest(trimmed, "event") {
                let event = parse_command_value(event);
                if event.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "tableout.event.empty",
                            "TableOut event 语句缺少事件变量。",
                        )
                        .with_span(span),
                    );
                } else {
                    parsed.event = Some(event);
                }
                continue;
            }
            if parse_row_header_line(
                trimmed,
                &mut parsed.row_header_layout,
                &mut parsed.diagnostics,
                span,
            ) {
                continue;
            }
            if parse_listing_config_line(
                trimmed,
                &mut parsed.listing,
                &mut parsed.diagnostics,
                span,
            ) {
                continue;
            }
            if let Some(filter) = command_rest(trimmed, "where") {
                parse_where_filter(filter, &mut parsed.filters, &mut parsed.diagnostics, span);
                continue;
            }
            if let Some(rule) = command_rest(trimmed, "overview") {
                parse_safety_overview_rule(
                    rule,
                    &mut parsed.safety_overview_rules,
                    &mut parsed.diagnostics,
                    span,
                );
                continue;
            }
            if let Some(by) = command_rest(trimmed, "by") {
                let by_dimensions = parse_by_words(by);
                statement.by.extend(by_dimensions.clone());
                if by_dimensions.is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error("tableout.by.empty", "TableOut by 语句缺少分组变量。")
                            .with_span(span),
                    );
                }
                continue;
            }
            if apply_header_line(
                &mut parsed.pattern,
                &mut parsed.dataset,
                &mut parsed.population,
                &mut parsed.visit,
                &mut parsed.layout,
                &mut parsed.title,
                &mut parsed.diagnostics,
                trimmed,
                span,
            ) {
                continue;
            }
            parsed.diagnostics.push(
                Diagnostic::warning(
                    "tableout.statement.line.unknown",
                    "TableOut 主语句内遇到无法识别的行，已保留 raw line 并继续解析。",
                )
                .with_span(span),
            );
            continue;
        }

        if apply_header_line(
            &mut parsed.pattern,
            &mut parsed.dataset,
            &mut parsed.population,
            &mut parsed.visit,
            &mut parsed.layout,
            &mut parsed.title,
            &mut parsed.diagnostics,
            trimmed,
            span,
        ) {
            continue;
        }
        if let Some(filter) = command_rest(trimmed, "where") {
            parse_where_filter(filter, &mut parsed.filters, &mut parsed.diagnostics, span);
            continue;
        }
        if let Some(rule) = command_rest(trimmed, "overview") {
            parse_safety_overview_rule(
                rule,
                &mut parsed.safety_overview_rules,
                &mut parsed.diagnostics,
                span,
            );
            continue;
        }
        if let Some(event) = command_rest(trimmed, "event") {
            let event = parse_command_value(event);
            if event.is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error("tableout.event.empty", "TableOut event 语句缺少事件变量。")
                        .with_span(span),
                );
            } else {
                parsed.event = Some(event);
            }
            continue;
        }
        if parse_row_header_line(
            trimmed,
            &mut parsed.row_header_layout,
            &mut parsed.diagnostics,
            span,
        ) {
            continue;
        }
        if parse_listing_config_line(trimmed, &mut parsed.listing, &mut parsed.diagnostics, span) {
            continue;
        }

        parsed.diagnostics.push(
            Diagnostic::warning(
                "tableout.line.unknown",
                "TableOut parser 遇到无法识别的顶层行，已跳过该行并继续解析。",
            )
            .with_span(span),
        );
    }

    if let Some(statement) = active {
        parsed.diagnostics.push(
            Diagnostic::error("tableout.statement.unclosed", "TableOut 主语句缺少 end。")
                .with_span(statement.span),
        );
        parsed.statements.push(statement);
    }

    parsed
}

fn parse_decision_line(
    line: &str,
    statement: &mut TableStatement,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> bool {
    if line == "superiority" || line.starts_with("superiority ") {
        let rest = command_rest(line, "superiority").unwrap_or_default();
        statement.decision_rule = Some(parse_superiority_rule(rest, diagnostics, span));
        return true;
    }
    if line == "non_inferiority" || line.starts_with("non_inferiority ") {
        let rest = command_rest(line, "non_inferiority").unwrap_or_default();
        statement.decision_rule = Some(parse_non_inferiority_rule(rest, diagnostics, span));
        return true;
    }
    if line == "noninferiority" || line.starts_with("noninferiority ") {
        let rest = command_rest(line, "noninferiority").unwrap_or_default();
        statement.decision_rule = Some(parse_non_inferiority_rule(rest, diagnostics, span));
        return true;
    }
    if line == "equivalence" || line.starts_with("equivalence ") {
        let rest = command_rest(line, "equivalence").unwrap_or_default();
        statement.decision_rule = Some(parse_equivalence_rule(rest, diagnostics, span));
        return true;
    }
    if let Some(alpha) = command_rest(line, "alpha") {
        let alpha = alpha.trim();
        if alpha.is_empty() {
            diagnostics.push(
                Diagnostic::error("tableout.alpha.empty", "TableOut alpha 语句缺少数值。")
                    .with_span(span),
            );
        } else {
            statement.alpha = Some(alpha.to_string());
        }
        return true;
    }
    if let Some(sidedness) = command_rest(line, "sidedness") {
        match parse_sidedness(sidedness.trim()) {
            Some(value) => statement.sidedness = Some(value),
            None => diagnostics.push(
                Diagnostic::error(
                    "tableout.sidedness.unsupported",
                    "TableOut sidedness 支持 `one_sided` 或 `two_sided`。",
                )
                .with_span(span),
            ),
        }
        return true;
    }

    false
}

fn parse_superiority_rule(
    input: &str,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> TableDecisionRule {
    let words = parse_csv_words(input);
    let mut rule = TableDecisionRule {
        family: TableDecisionFamily::Superiority,
        direction: None,
        margin: None,
        margin_lower: None,
        margin_upper: None,
    };
    if words.is_empty() {
        return rule;
    }
    rule.direction = parse_decision_direction(&words[0]);
    if rule.direction.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.superiority.direction.unsupported",
                "TableOut superiority 支持空语句，或 `higher_better <margin>` / `lower_better <margin>`。",
            )
            .with_span(span),
        );
        return rule;
    }
    if let Some(margin) = words.get(1) {
        rule.margin = Some(normalize_margin_for_direction(margin, rule.direction));
    }
    rule
}

fn parse_non_inferiority_rule(
    input: &str,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> TableDecisionRule {
    let words = parse_csv_words(input);
    let direction = words
        .first()
        .and_then(|word| parse_decision_direction(word));
    let margin = words.get(1).cloned();
    if direction.is_none() || margin.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.non_inferiority.unsupported",
                "TableOut non_inferiority 需要 `higher_better <margin>` 或 `lower_better <margin>`。",
            )
            .with_span(span),
        );
    }
    TableDecisionRule {
        family: TableDecisionFamily::NonInferiority,
        direction,
        margin: margin.map(|value| normalize_margin_for_direction(&value, direction)),
        margin_lower: None,
        margin_upper: None,
    }
}

fn parse_equivalence_rule(
    input: &str,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> TableDecisionRule {
    let words = parse_csv_words(input);
    if words.len() == 1 {
        let margin = normalize_abs_margin(&words[0]);
        return TableDecisionRule {
            family: TableDecisionFamily::Equivalence,
            direction: None,
            margin: None,
            margin_lower: Some(format!("-{margin}")),
            margin_upper: Some(margin),
        };
    }
    if words.len() == 4 && words[0] == "lower" && words[2] == "upper" {
        return TableDecisionRule {
            family: TableDecisionFamily::Equivalence,
            direction: None,
            margin: None,
            margin_lower: Some(format!("-{}", normalize_abs_margin(&words[1]))),
            margin_upper: Some(normalize_abs_margin(&words[3])),
        };
    }
    diagnostics.push(
        Diagnostic::error(
            "tableout.equivalence.unsupported",
            "TableOut equivalence 支持 `equivalence <margin>` 或 `equivalence lower <margin> upper <margin>`。",
        )
        .with_span(span),
    );
    TableDecisionRule {
        family: TableDecisionFamily::Equivalence,
        direction: None,
        margin: None,
        margin_lower: None,
        margin_upper: None,
    }
}

fn parse_decision_direction(value: &str) -> Option<TableDecisionDirection> {
    match value.trim().to_ascii_lowercase().as_str() {
        "higher_better" | "higher" => Some(TableDecisionDirection::HigherBetter),
        "lower_better" | "lower" => Some(TableDecisionDirection::LowerBetter),
        _ => None,
    }
}

fn parse_sidedness(value: &str) -> Option<TableDecisionSidedness> {
    match value.trim().to_ascii_lowercase().as_str() {
        "one_sided" | "one-sided" | "1" => Some(TableDecisionSidedness::OneSided),
        "two_sided" | "two-sided" | "2" => Some(TableDecisionSidedness::TwoSided),
        _ => None,
    }
}

fn normalize_margin_for_direction(
    margin: &str,
    direction: Option<TableDecisionDirection>,
) -> String {
    let margin = normalize_abs_margin(margin);
    match direction {
        Some(TableDecisionDirection::HigherBetter) => format!("-{margin}"),
        Some(TableDecisionDirection::LowerBetter) => margin,
        None => margin,
    }
}

fn normalize_abs_margin(value: &str) -> String {
    value.trim().trim_start_matches(['+', '-']).to_string()
}

fn parse_where_filter(
    filter: &str,
    filters: &mut Vec<TableFilterExpression>,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) {
    match parse_filter_expression(filter) {
        Some(filter) => filters.push(filter),
        None => diagnostics.push(
            Diagnostic::error(
                "tableout.where.unsupported",
                "TableOut where 目前支持形如 `where VAR = \"VALUE\"` 或 `where VAR != \"VALUE\"` 的简单筛选。",
            )
            .with_span(span),
        ),
    }
}

fn parse_safety_overview_rule(
    input: &str,
    rules: &mut Vec<SafetyOverviewRule>,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) {
    let Some((item, predicate)) = input.trim().split_once(char::is_whitespace) else {
        diagnostics.push(
            Diagnostic::error(
                "tableout.overview.unsupported",
                "TableOut overview 目前支持形如 `overview teae TRTEMFL = \"Y\"` 的安全性总览行规则。",
            )
            .with_span(span),
        );
        return;
    };
    match parse_filter_expression(predicate.trim()) {
        Some(filter) => rules.push(SafetyOverviewRule {
            item: item.trim().to_string(),
            variable: filter.variable,
            operator: filter.operator,
            value: filter.value,
        }),
        None => diagnostics.push(
            Diagnostic::error(
                "tableout.overview.unsupported",
                "TableOut overview 目前支持形如 `overview teae TRTEMFL = \"Y\"` 或 `overview serious AESER != \"N\"` 的简单谓词。",
            )
            .with_span(span),
        ),
    }
}

fn parse_row_header_line(
    line: &str,
    row_header_layout: &mut Option<TableRowHeaderLayout>,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> bool {
    let parsed = command_rest(line, "row_header")
        .map(parse_row_header_layout)
        .or_else(|| command_rest(line, "row_headers").map(parse_row_header_layout))
        .or_else(|| command_rest(line, "row_cascade").map(parse_row_cascade_layout));
    let Some(parsed) = parsed else {
        return false;
    };

    match parsed {
        Some(layout) if row_header_layout.is_none() => {
            *row_header_layout = Some(layout);
        }
        Some(_) => diagnostics.push(
            Diagnostic::warning(
                "tableout.row_header.duplicate",
                "TableOut row_header 重复声明，已使用首次声明并跳过该行。",
            )
            .with_span(span),
        ),
        None => diagnostics.push(
            Diagnostic::error(
                "tableout.row_header.unsupported",
                "TableOut row_header 支持 `inline` 或 `cascade`；row_cascade 支持 `true` 或 `false`。",
            )
            .with_span(span),
        ),
    }
    true
}

fn parse_row_header_layout(value: &str) -> Option<TableRowHeaderLayout> {
    match value.trim().trim_matches('"').to_ascii_lowercase().as_str() {
        "inline" | "flat" => Some(TableRowHeaderLayout::Inline),
        "cascade" | "hierarchy" | "hierarchical" => Some(TableRowHeaderLayout::Cascade),
        _ => None,
    }
}

fn parse_row_cascade_layout(value: &str) -> Option<TableRowHeaderLayout> {
    match value
        .trim()
        .trim_start_matches('=')
        .trim()
        .trim_matches('"')
        .to_ascii_lowercase()
        .as_str()
    {
        "true" | "yes" | "on" => Some(TableRowHeaderLayout::Cascade),
        "false" | "no" | "off" => Some(TableRowHeaderLayout::Inline),
        _ => None,
    }
}

fn parse_listing_config_line(
    line: &str,
    listing: &mut ListingDslConfig,
    diagnostics: &mut Vec<Diagnostic>,
    span: SourceSpan,
) -> bool {
    for (key, slot) in [
        ("columns", &mut listing.columns),
        ("sort", &mut listing.sort),
        ("group", &mut listing.group),
        ("mask", &mut listing.mask),
    ] {
        if let Some(rest) = command_rest(line, key) {
            let values = parse_listing_words(rest);
            if values.is_empty() {
                diagnostics.push(
                    Diagnostic::error(
                        format!("tableout.listing.{key}.empty"),
                        format!("TableOut listing {key} 语句缺少字段。"),
                    )
                    .with_span(span),
                );
            } else if !slot.is_empty() {
                diagnostics.push(
                    Diagnostic::warning(
                        format!("tableout.listing.{key}.duplicate"),
                        format!("TableOut listing {key} 重复声明，已使用首次声明并跳过该行。"),
                    )
                    .with_span(span),
                );
            } else {
                *slot = values;
            }
            return true;
        }
    }

    if let Some(rest) = command_rest(line, "limit") {
        match rest.trim().parse::<usize>() {
            Ok(limit) if limit > 0 && listing.limit.is_none() => listing.limit = Some(limit),
            Ok(_) if listing.limit.is_some() => diagnostics.push(
                Diagnostic::warning(
                    "tableout.listing.limit.duplicate",
                    "TableOut listing limit 重复声明，已使用首次声明并跳过该行。",
                )
                .with_span(span),
            ),
            _ => diagnostics.push(
                Diagnostic::error(
                    "tableout.listing.limit.invalid",
                    "TableOut listing limit 需要正整数。",
                )
                .with_span(span),
            ),
        }
        return true;
    }

    false
}

fn parse_listing_words(value: &str) -> Vec<String> {
    value
        .split([',', '+'])
        .flat_map(str::split_whitespace)
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn parse_filter_expression(value: &str) -> Option<TableFilterExpression> {
    let value = value.trim();
    for (token, operator) in [
        ("!=", TableFilterOperator::Ne),
        ("==", TableFilterOperator::Eq),
        ("=", TableFilterOperator::Eq),
    ] {
        if let Some((variable, filter_value)) = value.split_once(token) {
            let variable = variable.trim();
            let filter_value = parse_command_value(filter_value);
            if !variable.is_empty() && !filter_value.is_empty() {
                return Some(TableFilterExpression {
                    variable: variable.to_string(),
                    operator,
                    value: filter_value,
                });
            }
        }
    }
    None
}

fn apply_header_line(
    pattern: &mut Option<String>,
    dataset: &mut Option<String>,
    population: &mut Option<String>,
    visit: &mut Option<String>,
    layout: &mut Option<String>,
    title: &mut Option<String>,
    diagnostics: &mut Vec<Diagnostic>,
    line: &str,
    span: SourceSpan,
) -> bool {
    for (key, slot) in [
        ("pattern", pattern),
        ("use", dataset),
        ("population", population),
        ("visit", visit),
        ("layout", layout),
        ("title", title),
    ] {
        if let Some(rest) = command_rest(line, key) {
            let value = rest.trim();
            if value.is_empty() {
                diagnostics.push(
                    Diagnostic::error(
                        format!("tableout.{key}.empty"),
                        format!("TableOut {key} 语句缺少值。"),
                    )
                    .with_span(span),
                );
            } else if slot.is_some() {
                diagnostics.push(
                    Diagnostic::warning(
                        format!("tableout.{key}.duplicate"),
                        format!("TableOut {key} 重复声明，已使用首次声明并跳过该行。"),
                    )
                    .with_span(span),
                );
            } else {
                *slot = Some(value.trim_matches('"').to_string());
            }
            return true;
        }
    }
    false
}

fn parse_statement_start(line: &str) -> Option<(TableStatementKind, &str)> {
    for (keyword, kind) in [
        ("summary", TableStatementKind::Summary),
        ("contrast", TableStatementKind::Contrast),
        ("listing", TableStatementKind::Listing),
        ("model", TableStatementKind::Model),
    ] {
        if let Some(rest) = command_rest(line, keyword) {
            return Some((kind, rest.trim()));
        }
    }
    None
}

fn command_rest<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn parse_statement_target(rest: &str) -> Option<String> {
    let before_by = rest.split(" by ").next().unwrap_or(rest).trim();
    if before_by.is_empty() {
        None
    } else {
        Some(before_by.to_string())
    }
}

fn parse_inline_by(rest: &str) -> Vec<String> {
    rest.split_once(" by ")
        .map(|(_, by)| parse_by_words(by))
        .unwrap_or_default()
}

fn parse_by_words(value: &str) -> Vec<String> {
    value
        .split(',')
        .flat_map(|part| part.split('/'))
        .flat_map(str::split_whitespace)
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn parse_csv_words(value: &str) -> Vec<String> {
    value
        .split(',')
        .flat_map(str::split_whitespace)
        .map(|item| item.trim().trim_matches('"').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn parse_compare(value: &str) -> (String, Option<String>, Vec<String>) {
    let value = value.trim();
    if value.is_empty() {
        return ("auto".to_string(), None, Vec::new());
    }
    if let Some(rest) = value.strip_prefix("reference ") {
        if let Some((reference, comparators)) = rest.split_once(" vs ") {
            return (
                "reference_vs_comparator".to_string(),
                Some(parse_command_value(reference)),
                parse_csv_values(comparators),
            );
        }
    }
    if let Some((family, reference)) = value.split_once(" reference ") {
        (
            parse_command_value(family),
            Some(parse_command_value(reference)),
            Vec::new(),
        )
    } else {
        (parse_command_value(value), None, Vec::new())
    }
}

fn parse_response_visits(value: &str) -> Option<TableResponseVisitSpec> {
    let value = value.trim();
    if value == "post_baseline" {
        return Some(TableResponseVisitSpec {
            mode: TableResponseVisitMode::PostBaseline,
            levels: Vec::new(),
        });
    }
    if let Some(rest) = value.strip_prefix("exclude ") {
        let levels = parse_csv_values(rest);
        return (!levels.is_empty()).then_some(TableResponseVisitSpec {
            mode: TableResponseVisitMode::Exclude,
            levels,
        });
    }
    if let Some(rest) = value.strip_prefix("include ") {
        let levels = parse_csv_values(rest);
        return (!levels.is_empty()).then_some(TableResponseVisitSpec {
            mode: TableResponseVisitMode::Include,
            levels,
        });
    }
    None
}

fn parse_pair_spec(value: &str) -> Option<TablePairSpec> {
    if let Some((within_variable, rest)) = value.split_once(" reference ") {
        let (reference, comparator) = rest.split_once(" vs ")?;
        let within_variable = parse_command_value(within_variable);
        let reference = parse_command_value(reference);
        let comparator = parse_command_value(comparator);
        if within_variable.is_empty() || reference.is_empty() || comparator.is_empty() {
            return None;
        }
        return Some(TablePairSpec {
            mode: TablePairMode::Long,
            before: None,
            after: None,
            within_variable: Some(within_variable),
            reference: Some(reference),
            comparator: Some(comparator),
            direction: TablePairDirection::AfterMinusBefore,
            missing_pair_strategy: TableMissingPairStrategy::CompletePairs,
        });
    }

    let (before, after) = value.split_once(" vs ")?;
    let before = parse_command_value(before);
    let after = parse_command_value(after);
    if before.is_empty() || after.is_empty() {
        return None;
    }
    Some(TablePairSpec {
        mode: TablePairMode::Wide,
        before: Some(before),
        after: Some(after),
        within_variable: None,
        reference: None,
        comparator: None,
        direction: TablePairDirection::AfterMinusBefore,
        missing_pair_strategy: TableMissingPairStrategy::CompletePairs,
    })
}

fn parse_success_spec(value: &str) -> Option<Vec<String>> {
    let value = value.trim();
    if let Some(rest) = command_rest(value, "level") {
        let level = parse_command_value(rest);
        return (!level.is_empty()).then_some(vec![level]);
    }
    if let Some(rest) = command_rest(value, "values") {
        let values = parse_csv_values(rest);
        return (!values.is_empty()).then_some(values);
    }
    None
}

fn parse_method_option(value: &str) -> Option<String> {
    command_rest(value.trim(), "method")
        .map(parse_command_value)
        .filter(|value| !value.is_empty())
}

fn parse_command_value(value: &str) -> String {
    value.trim().trim_matches('"').to_string()
}

fn parse_csv_values(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(parse_command_value)
        .filter(|item| !item.is_empty())
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct SourceLine<'a> {
    text: &'a str,
    start: usize,
    line: usize,
}

impl SourceLine<'_> {
    fn trimmed_span(&self) -> SourceSpan {
        let leading = self.text.len() - self.text.trim_start().len();
        let trimmed = self.text.trim();
        SourceSpan {
            start: self.start + leading,
            end: self.start + leading + trimmed.len(),
            line: self.line,
            column: leading + 1,
        }
    }
}

fn source_lines(source: &str) -> Vec<SourceLine<'_>> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (index, part) in source.split_inclusive('\n').enumerate() {
        let text = part.strip_suffix('\n').unwrap_or(part);
        lines.push(SourceLine {
            text,
            start,
            line: index + 1,
        });
        start += part.len();
    }
    if source.is_empty() {
        lines.push(SourceLine {
            text: "",
            start: 0,
            line: 1,
        });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tableout_header_and_contrast_statement() {
        let source = r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  title "Change from Baseline at Week 12"
  method ancova
  report estimate, ci95, p_value
end
"#;

        let document = TableDslDocument::from_source("tbl-primary", source);

        assert_eq!(
            document.pattern.as_deref(),
            Some("change_from_baseline_contrast")
        );
        assert_eq!(document.dataset.as_deref(), Some("ADEFF"));
        assert_eq!(document.population.as_deref(), Some("EFFFL"));
        assert_eq!(
            document.title.as_deref(),
            Some("Change from Baseline at Week 12")
        );
        assert_eq!(document.statements.len(), 1);
        assert_eq!(document.statements[0].kind, TableStatementKind::Contrast);
        assert_eq!(document.statements[0].target.as_deref(), Some("CHG"));
        assert_eq!(document.statements[0].by, vec!["TRT01A"]);
        assert_eq!(document.statements[0].method.as_deref(), Some("ancova"));
        assert_eq!(
            document.statements[0].report_items,
            vec!["estimate", "ci95", "p_value"]
        );
        assert!(document.statements[0].closed);
    }

    #[test]
    fn parses_model_subject_and_repeated_clauses() {
        let source = r#"model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern mixed_effect_visit_table
  use ADEFF
  subject USUBJID
  repeated AVISIT within USUBJID covariance=un
  response_visits exclude "Baseline"
end
"#;

        let document = TableDslDocument::from_source("tbl-mmrm", source);

        assert!(
            document.diagnostics.is_empty(),
            "{:?}",
            document.diagnostics
        );
        assert_eq!(document.statements.len(), 1);
        assert_eq!(document.statements[0].kind, TableStatementKind::Model);
        assert_eq!(document.statements[0].subject.as_deref(), Some("USUBJID"));
        assert_eq!(
            document.statements[0].repeated.as_deref(),
            Some("AVISIT within USUBJID covariance=un")
        );
        assert_eq!(
            document.statements[0].response_visits,
            Some(TableResponseVisitSpec {
                mode: TableResponseVisitMode::Exclude,
                levels: vec!["Baseline".to_string()]
            })
        );
    }

    #[test]
    fn parses_where_filters() {
        let source = r#"summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  use ADAE
  where TRTEMFL = "Y"
  where AESER != "N"
  method summary.count
end
"#;

        let document = TableDslDocument::from_source("tbl-sae", source);

        assert!(document.diagnostics.is_empty());
        assert_eq!(
            document.filters,
            vec![
                TableFilterExpression {
                    variable: "TRTEMFL".to_string(),
                    operator: TableFilterOperator::Eq,
                    value: "Y".to_string(),
                },
                TableFilterExpression {
                    variable: "AESER".to_string(),
                    operator: TableFilterOperator::Ne,
                    value: "N".to_string(),
                },
            ]
        );
    }

    #[test]
    fn parses_safety_overview_rules() {
        let source = r#"summary USUBJID by TRT01A
  pattern adverse_event_overview
  use ADAE
  overview teae TRTEMFL = "Y"
  overview serious AESER = "Y"
end
"#;

        let document = TableDslDocument::from_source("tbl-ae-overview", source);

        assert_eq!(document.safety_overview_rules.len(), 2);
        assert_eq!(document.safety_overview_rules[0].item, "teae");
        assert_eq!(document.safety_overview_rules[0].variable, "TRTEMFL");
        assert_eq!(document.safety_overview_rules[0].value, "Y");
        assert_eq!(document.safety_overview_rules[1].item, "serious");
        assert_eq!(document.safety_overview_rules[1].variable, "AESER");
    }

    #[test]
    fn parses_slash_hierarchy_in_by_dimensions() {
        let source = r#"summary USUBJID by TRT01A, EOSSTT / DCSREAS
  pattern disposition_summary
  use ADSL
end
"#;

        let document = TableDslDocument::from_source("tbl-disposition", source);

        assert!(document.diagnostics.is_empty());
        assert_eq!(
            document.statements[0].by,
            vec!["TRT01A", "EOSSTT", "DCSREAS"]
        );
    }

    #[test]
    fn parses_stats_line_as_known_statement_command() {
        let source = r#"summary AGE + SEX by TRT01A
  pattern baseline_characteristics
  use ADEFF
  stats continuous=mean_sd_median_range categorical=n_pct
end
"#;

        let document = TableDslDocument::from_source("tbl-baseline", source);

        assert!(document.diagnostics.is_empty());
        assert!(document.statements[0]
            .raw_lines
            .contains(&"stats continuous=mean_sd_median_range categorical=n_pct".to_string()));
    }

    #[test]
    fn parses_listing_configuration_lines() {
        let source = r#"listing USUBJID+TRT01A+AEBODSYS+AEDECOD
  pattern adverse_event_listing
  use ADAE
  columns USUBJID, TRT01A, AEBODSYS, AEDECOD
  sort USUBJID+AESTDTC+-AESEQ
  group TRT01A
  mask SUBJINIT
  limit 100
end
"#;

        let document = TableDslDocument::from_source("lst-ae", source);

        assert!(
            document.diagnostics.is_empty(),
            "{:?}",
            document.diagnostics
        );
        assert_eq!(document.statements[0].kind, TableStatementKind::Listing);
        assert_eq!(
            document.listing.columns,
            vec!["USUBJID", "TRT01A", "AEBODSYS", "AEDECOD"]
        );
        assert_eq!(document.listing.sort, vec!["USUBJID", "AESTDTC", "-AESEQ"]);
        assert_eq!(document.listing.group, vec!["TRT01A"]);
        assert_eq!(document.listing.mask, vec!["SUBJINIT"]);
        assert_eq!(document.listing.limit, Some(100));
    }

    #[test]
    fn parses_row_header_layout_override() {
        let inline = TableDslDocument::from_source(
            "tbl-visit",
            r#"summary AVAL by TRT01A
  visit AVISIT
  layout visit_rows_group_columns
  row_header inline
  method summary.mean_ci
end
"#,
        );

        assert_eq!(inline.row_header_layout, Some(TableRowHeaderLayout::Inline));

        let cascade = TableDslDocument::from_source(
            "tbl-visit",
            r#"summary AVAL by TRT01A
  visit AVISIT
  row_cascade = true
  method summary.mean_ci
end
"#,
        );

        assert_eq!(
            cascade.row_header_layout,
            Some(TableRowHeaderLayout::Cascade)
        );
    }

    #[test]
    fn parses_compare_columns_line_as_summary_compare_display_contract() {
        let source = r#"summary AGE + SEX by TRT01A
  pattern baseline_characteristics
  use ADEFF
  stats continuous=mean_sd_median_range categorical=n_pct
  compare_columns p_value, method
end
"#;

        let document = TableDslDocument::from_source("tbl-baseline", source);

        assert!(document.diagnostics.is_empty());
        assert_eq!(
            document.statements[0].compare_items,
            vec!["p_value", "method"]
        );
    }

    #[test]
    fn parses_bare_compare_as_auto_and_compare_none_as_off() {
        let auto = TableDslDocument::from_source(
            "tbl-auto",
            r#"summary AGE by TRT01A
  compare
end
"#,
        );
        assert_eq!(auto.statements[0].compare.as_deref(), Some("auto"));

        let none = TableDslDocument::from_source(
            "tbl-none",
            r#"summary AGE by TRT01A
  compare none
end
"#,
        );
        assert_eq!(none.statements[0].compare.as_deref(), Some("none"));
    }

    #[test]
    fn parses_reference_vs_comparator_compare() {
        let document = TableDslDocument::from_source(
            "tbl-ref-vs-comp",
            r#"contrast CHG by TRT01A
  compare reference "Placebo" vs "Drug A", "Drug B"
end
"#,
        );

        assert_eq!(
            document.statements[0].compare.as_deref(),
            Some("reference_vs_comparator")
        );
        assert_eq!(document.statements[0].reference.as_deref(), Some("Placebo"));
        assert_eq!(document.statements[0].comparators, vec!["Drug A", "Drug B"]);
    }

    #[test]
    fn parses_all_vs_control_compare_reference() {
        let source = r#"contrast CHG by TRT01A
  compare all_vs_control reference "Placebo"
  method ttest.independent
end
"#;

        let document = TableDslDocument::from_source("tbl-pairwise", source);

        assert!(document.diagnostics.is_empty());
        assert_eq!(
            document.statements[0].compare.as_deref(),
            Some("all_vs_control")
        );
        assert_eq!(document.statements[0].reference.as_deref(), Some("Placebo"));
    }

    #[test]
    fn parses_survival_auxiliary_commands_as_known_statement_lines() {
        let source = r#"contrast AVAL by TRT01A
  pattern time_to_event_contrast
  event CNSR
  strata SITEID
  weight fleming_harrington rho=0 gamma=1
  tau 365
  method survival.logrank
end
"#;

        let document = TableDslDocument::from_source("tbl-survival", source);

        assert!(
            document.diagnostics.is_empty(),
            "{:?}",
            document.diagnostics
        );
        assert!(document.statements[0]
            .raw_lines
            .iter()
            .any(|line| line == "strata SITEID"));
        assert!(document.statements[0]
            .raw_lines
            .iter()
            .any(|line| line == "weight fleming_harrington rho=0 gamma=1"));
        assert!(document.statements[0]
            .raw_lines
            .iter()
            .any(|line| line == "tau 365"));
    }

    #[test]
    fn recovers_from_unclosed_statement_and_reports_spans() {
        let source = r#"contrast CHG by TRT01A
  use ADEFF
  method 
contrast RESP by TRT01A
  report estimate
end
end
"#;

        let document = TableDslDocument::from_source("tbl-recovery", source);

        assert_eq!(document.statements.len(), 2);
        assert!(!document.statements[0].closed);
        assert!(document.statements[1].closed);
        assert!(document.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "tableout.statement.unclosed"
            && diagnostic.span.map(|span| span.line) == Some(1)));
        assert!(document
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.method.empty"
                && diagnostic.span.map(|span| span.line) == Some(3)));
        assert!(document
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.end.stray"
                && diagnostic.span.map(|span| span.line) == Some(7)));
    }
}
