use report_shared::{Diagnostic, ExecutionFilter, ExecutionFilterOperator, SourceSpan};
use serde::{Deserialize, Serialize};

use crate::render_spec::{FigurePanelSpec, FigureSortDirection, FigureSortSpec};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureDslDocument {
    pub block_id: String,
    pub source: String,
    pub pattern: Option<String>,
    pub dataset: Option<String>,
    pub source_result_id: Option<String>,
    pub population: Option<String>,
    pub title: Option<String>,
    pub stat: Option<String>,
    pub method: Option<String>,
    pub model_formula: Option<String>,
    pub term: Option<String>,
    pub overall: Option<String>,
    pub sort: Option<FigureSortSpec>,
    pub filters: Vec<ExecutionFilter>,
    pub panels: Vec<FigurePanelSpec>,
    pub mapping: FigureMapping,
    pub layers: Vec<FigureLayer>,
    pub has_figure: bool,
    pub closed: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub figure_span: Option<SourceSpan>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureMapping {
    pub x: Option<String>,
    pub y: Option<String>,
    pub series: Option<String>,
    pub color: Option<String>,
    pub response: Option<String>,
    pub reference: Option<String>,
    pub comparator: Option<String>,
    pub start: Option<String>,
    pub linetype: Option<String>,
    pub shape: Option<String>,
    pub size: Option<String>,
    pub alpha: Option<String>,
    pub jitter: Option<String>,
    pub event: Option<String>,
    pub facet: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureLayer {
    pub geom: String,
    pub stat: Option<String>,
    pub mapping: FigureMapping,
    pub raw: String,
    pub span: SourceSpan,
}

impl FigureDslDocument {
    pub fn from_source(block_id: impl Into<String>, source: impl Into<String>) -> Self {
        let source = source.into();
        let parsed = parse_document(&source);
        Self {
            block_id: block_id.into(),
            pattern: parsed.pattern,
            dataset: parsed.dataset,
            source_result_id: parsed.source_result_id,
            population: parsed.population,
            title: parsed.title,
            stat: parsed.stat,
            method: parsed.method,
            model_formula: parsed.model_formula,
            term: parsed.term,
            overall: parsed.overall,
            sort: parsed.sort,
            filters: parsed.filters,
            panels: parsed.panels,
            mapping: parsed.mapping,
            layers: parsed.layers,
            has_figure: parsed.has_figure,
            closed: parsed.closed,
            diagnostics: parsed.diagnostics,
            figure_span: parsed.figure_span,
            source,
        }
    }
}

#[derive(Debug, Default)]
struct ParsedFigureDocument {
    pattern: Option<String>,
    dataset: Option<String>,
    source_result_id: Option<String>,
    population: Option<String>,
    title: Option<String>,
    stat: Option<String>,
    method: Option<String>,
    model_formula: Option<String>,
    term: Option<String>,
    overall: Option<String>,
    sort: Option<FigureSortSpec>,
    filters: Vec<ExecutionFilter>,
    panels: Vec<FigurePanelSpec>,
    mapping: FigureMapping,
    layers: Vec<FigureLayer>,
    has_figure: bool,
    closed: bool,
    diagnostics: Vec<Diagnostic>,
    figure_span: Option<SourceSpan>,
}

fn parse_document(source: &str) -> ParsedFigureDocument {
    let mut parsed = ParsedFigureDocument::default();
    let mut in_figure = false;

    for line in source_lines(source) {
        let trimmed = line.text.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let span = line.trimmed_span();

        if trimmed == "end" {
            if in_figure {
                parsed.closed = true;
                in_figure = false;
            } else {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.end.stray",
                        "FigureOut parser 遇到没有对应 figure 的 end，已跳过该行。",
                    )
                    .with_span(span),
                );
            }
            continue;
        }

        if let Some(rest) = command_rest(trimmed, "figure") {
            if in_figure {
                parsed.diagnostics.push(
                    Diagnostic::error(
                        "figureout.statement.unclosed",
                        "FigureOut figure 在新的 figure 开始前没有 end；parser 已恢复并继续解析新 figure。",
                    )
                    .with_span(parsed.figure_span.unwrap_or(span)),
                );
            }
            parsed.has_figure = true;
            parsed.closed = false;
            parsed.figure_span = Some(span);
            in_figure = true;
            if let Some((y, x)) = rest.split_once(" by ") {
                if y.trim().is_empty() || x.trim().is_empty() {
                    parsed.diagnostics.push(
                        Diagnostic::error(
                            "figureout.figure.mapping.empty",
                            "FigureOut figure Y by X 语句缺少 y 或 x 映射。",
                        )
                        .with_span(span),
                    );
                } else {
                    parsed.mapping.y = Some(y.trim().to_string());
                    parsed.mapping.x = Some(x.trim().to_string());
                }
            } else if !rest.trim().is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error(
                        "figureout.figure.mapping.invalid",
                        "FigureOut figure 语句需要使用 `figure Y by X` 格式。",
                    )
                    .with_span(span),
                );
            }
            continue;
        }

        if let Some(layer) = parse_layer_line(trimmed, span, &mut parsed.diagnostics) {
            parsed.layers.push(layer);
            continue;
        }

        if trimmed == "dodge" {
            parsed.layers.push(FigureLayer {
                geom: "dodge".to_string(),
                stat: None,
                mapping: FigureMapping::default(),
                raw: trimmed.to_string(),
                span,
            });
            continue;
        }

        if let Some(formula) = command_rest(trimmed, "model") {
            let value = formula.trim();
            if value.is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error("figureout.model.empty", "FigureOut model 语句缺少公式。")
                        .with_span(span),
                );
            } else if parsed.model_formula.is_some() {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.model.duplicate",
                        "FigureOut model 重复声明，已使用首次声明并跳过该行。",
                    )
                    .with_span(span),
                );
            } else {
                parsed.model_formula = Some(value.to_string());
            }
            continue;
        }

        if let Some(filter) = parse_where_line(trimmed, span, &mut parsed.diagnostics) {
            parsed.filters.push(filter);
            continue;
        }

        if let Some(panel) = parse_panel_line(trimmed, span, &mut parsed.diagnostics) {
            parsed.panels.push(panel);
            continue;
        }

        if let Some(stat) = command_rest(trimmed, "stat") {
            if stat.trim().is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error("figureout.stat.empty", "FigureOut stat 语句缺少值。")
                        .with_span(span),
                );
            } else if parsed.stat.is_some() {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.stat.duplicate",
                        "FigureOut stat 重复声明，已使用首次声明并跳过该行。",
                    )
                    .with_span(span),
                );
            } else {
                parsed.stat = Some(stat.trim().to_string());
            }
            continue;
        }

        if let Some(term) = command_rest(trimmed, "term") {
            if term.trim().is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error("figureout.term.empty", "FigureOut term 语句缺少模型项。")
                        .with_span(span),
                );
            } else if parsed.term.is_some() {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.term.duplicate",
                        "FigureOut term 重复声明，已使用首次声明并跳过该行。",
                    )
                    .with_span(span),
                );
            } else {
                parsed.term = Some(term.trim().trim_matches('"').to_string());
            }
            continue;
        }

        if let Some(method) = command_rest(trimmed, "method") {
            if method.trim().is_empty() {
                parsed.diagnostics.push(
                    Diagnostic::error("figureout.method.empty", "FigureOut method 语句缺少值。")
                        .with_span(span),
                );
            } else if parsed.method.is_some() {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.method.duplicate",
                        "FigureOut method 重复声明，已使用首次声明并跳过该行。",
                    )
                    .with_span(span),
                );
            } else {
                parsed.method = Some(method.trim().to_string());
            }
            continue;
        }

        if let Some(overall) = command_rest(trimmed, "overall") {
            let value = overall.trim();
            if matches!(value, "include" | "exclude") {
                parsed.overall = Some(value.to_string());
            } else {
                parsed.diagnostics.push(
                    Diagnostic::error(
                        "figureout.overall.invalid",
                        "FigureOut overall 当前只支持 `overall include` 或 `overall exclude`。",
                    )
                    .with_span(span),
                );
            }
            continue;
        }

        if let Some(sort) = parse_sort_line(trimmed, span, &mut parsed.diagnostics) {
            if parsed.sort.is_some() {
                parsed.diagnostics.push(
                    Diagnostic::warning(
                        "figureout.sort.duplicate",
                        "FigureOut sort 重复声明，已使用首次声明并跳过该行。",
                    )
                    .with_span(span),
                );
            } else {
                parsed.sort = Some(sort);
            }
            continue;
        }

        if apply_header_line(
            &mut parsed.pattern,
            &mut parsed.dataset,
            &mut parsed.source_result_id,
            &mut parsed.population,
            &mut parsed.title,
            &mut parsed.diagnostics,
            trimmed,
            span,
        ) {
            continue;
        }

        if assign_mapping_line(&mut parsed.mapping, trimmed, span, &mut parsed.diagnostics) {
            continue;
        }

        parsed.diagnostics.push(
            Diagnostic::warning(
                "figureout.line.unknown",
                "FigureOut parser 遇到无法识别的行，已跳过该行并继续解析。",
            )
            .with_span(span),
        );
    }

    if in_figure {
        parsed.diagnostics.push(
            Diagnostic::error("figureout.statement.unclosed", "FigureOut 主语句缺少 end。")
                .with_span(parsed.figure_span.unwrap_or_default()),
        );
    }

    parsed
}

fn parse_sort_line(
    line: &str,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<FigureSortSpec> {
    let rest = command_rest(line, "sort")?.trim();
    let mut parts = rest.split_whitespace();
    let Some(field) = parts.next() else {
        diagnostics.push(
            Diagnostic::error("figureout.sort.field.missing", "FigureOut sort 缺少字段。")
                .with_span(span),
        );
        return None;
    };
    let direction = match parts.next().unwrap_or("ascending") {
        "asc" | "ascending" => FigureSortDirection::Ascending,
        "desc" | "descending" => FigureSortDirection::Descending,
        other => {
            diagnostics.push(
                Diagnostic::error(
                    "figureout.sort.direction.invalid",
                    format!(
                        "FigureOut sort 方向 `{other}` 无法识别，当前支持 ascending/descending。"
                    ),
                )
                .with_span(span),
            );
            return None;
        }
    };
    Some(FigureSortSpec {
        field: field.to_string(),
        direction,
    })
}

fn parse_layer_line(
    line: &str,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<FigureLayer> {
    let rest = command_rest(line, "layer")?.trim();
    let mut parts = rest.split_whitespace();
    let Some(geom) = parts.next() else {
        diagnostics.push(
            Diagnostic::error(
                "figureout.layer.geom.missing",
                "FigureOut layer 缺少 geom。",
            )
            .with_span(span),
        );
        return None;
    };
    let mut stat = None;
    let mut mapping = FigureMapping::default();

    let tokens: Vec<&str> = parts.collect();
    let mut index = 0usize;
    while index < tokens.len() {
        let token = tokens[index];
        if token == "stat" {
            if let Some(value) = tokens.get(index + 1) {
                stat = Some((*value).to_string());
                index += 2;
                continue;
            }
            diagnostics.push(
                Diagnostic::error(
                    "figureout.layer.stat.missing",
                    "FigureOut layer stat 缺少值。",
                )
                .with_span(span),
            );
            index += 1;
            continue;
        }
        if !token.contains('=') && stat.is_none() {
            stat = Some(token.to_string());
            index += 1;
            continue;
        }
        if !assign_mapping_token(&mut mapping, token) {
            diagnostics.push(
                Diagnostic::warning(
                    "figureout.layer.token.unknown",
                    format!("FigureOut layer token `{token}` 无法识别，已跳过。"),
                )
                .with_span(span),
            );
        }
        index += 1;
    }

    Some(FigureLayer {
        geom: geom.to_string(),
        stat,
        mapping,
        raw: line.to_string(),
        span,
    })
}

fn apply_header_line(
    pattern: &mut Option<String>,
    dataset: &mut Option<String>,
    source_result_id: &mut Option<String>,
    population: &mut Option<String>,
    title: &mut Option<String>,
    diagnostics: &mut Vec<Diagnostic>,
    line: &str,
    span: SourceSpan,
) -> bool {
    if let Some(rest) = command_rest(line, "from") {
        let value = rest.trim();
        if value.is_empty() {
            diagnostics.push(
                Diagnostic::error("figureout.from.empty", "FigureOut from 语句缺少 block id。")
                    .with_span(span),
            );
        } else if source_result_id.is_some() {
            diagnostics.push(
                Diagnostic::warning(
                    "figureout.from.duplicate",
                    "FigureOut from 重复声明，已使用首次声明并跳过该行。",
                )
                .with_span(span),
            );
        } else {
            *source_result_id = Some(normalize_source_result_id(value));
        }
        return true;
    }

    for (key, slot) in [
        ("pattern", pattern),
        ("use", dataset),
        ("population", population),
        ("title", title),
    ] {
        if let Some(rest) = command_rest(line, key) {
            let value = rest.trim();
            if value.is_empty() {
                diagnostics.push(
                    Diagnostic::error(
                        format!("figureout.{key}.empty"),
                        format!("FigureOut {key} 语句缺少值。"),
                    )
                    .with_span(span),
                );
            } else if slot.is_some() {
                diagnostics.push(
                    Diagnostic::warning(
                        format!("figureout.{key}.duplicate"),
                        format!("FigureOut {key} 重复声明，已使用首次声明并跳过该行。"),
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

fn parse_where_line(
    line: &str,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExecutionFilter> {
    let rest = command_rest(line, "where")?.trim();
    let (variable, operator, value) = if let Some((left, right)) = rest.split_once("!=") {
        (left.trim(), ExecutionFilterOperator::Ne, right.trim())
    } else if let Some((left, right)) = rest.split_once("==") {
        (left.trim(), ExecutionFilterOperator::Eq, right.trim())
    } else if let Some((left, right)) = rest.split_once('=') {
        (left.trim(), ExecutionFilterOperator::Eq, right.trim())
    } else {
        diagnostics.push(
            Diagnostic::error(
                "figureout.where.invalid",
                "FigureOut where 当前只支持 =、==、!= 简单条件。",
            )
            .with_span(span),
        );
        return None;
    };

    if variable.is_empty() || value.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                "figureout.where.empty",
                "FigureOut where 条件缺少变量或值。",
            )
            .with_span(span),
        );
        return None;
    }

    Some(ExecutionFilter {
        variable: variable.to_string(),
        operator,
        value: value.trim_matches('"').to_string(),
    })
}

fn parse_panel_line(
    line: &str,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<FigurePanelSpec> {
    let rest = command_rest(line, "panel")?.trim();
    let mut parts = rest.split_whitespace();
    let Some(kind) = parts.next() else {
        diagnostics.push(
            Diagnostic::error("figureout.panel.kind.missing", "FigureOut panel 缺少类型。")
                .with_span(span),
        );
        return None;
    };
    let mut panel = FigurePanelSpec {
        kind: kind.to_string(),
        times: Vec::new(),
        columns: Vec::new(),
    };
    for token in parts {
        if let Some(value) = token.strip_prefix("times=") {
            panel.times = split_panel_values(value);
            continue;
        }
        if let Some(value) = token.strip_prefix("columns=") {
            panel.columns = split_panel_values(value);
            continue;
        }
        diagnostics.push(
            Diagnostic::warning(
                "figureout.panel.token.unknown",
                format!("FigureOut panel token `{token}` 无法识别，已跳过。"),
            )
            .with_span(span),
        );
    }
    Some(panel)
}

fn split_panel_values(value: &str) -> Vec<String> {
    value
        .trim_matches('"')
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn normalize_source_result_id(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .trim_start_matches('#')
        .to_string()
}

fn assign_mapping_line(
    mapping: &mut FigureMapping,
    line: &str,
    span: SourceSpan,
    diagnostics: &mut Vec<Diagnostic>,
) -> bool {
    for key in [
        "x",
        "y",
        "series",
        "color",
        "response",
        "reference",
        "comparator",
        "start",
        "linetype",
        "shape",
        "size",
        "alpha",
        "jitter",
        "event",
        "facet",
    ] {
        if let Some(rest) = command_rest(line, key) {
            let value = rest.trim();
            if !value.is_empty() {
                assign_mapping_value(mapping, key, value);
            } else {
                diagnostics.push(
                    Diagnostic::error(
                        format!("figureout.mapping.{key}.empty"),
                        format!("FigureOut {key} 映射缺少值。"),
                    )
                    .with_span(span),
                );
            }
            return true;
        }
    }
    false
}

fn command_rest<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

fn assign_mapping_token(mapping: &mut FigureMapping, token: &str) -> bool {
    if let Some((key, value)) = token.split_once('=') {
        assign_mapping_value(mapping, key, value);
        return true;
    }
    false
}

fn assign_mapping_value(mapping: &mut FigureMapping, key: &str, value: &str) {
    let value = value.trim().trim_matches('"').to_string();
    match key {
        "x" => mapping.x = Some(value),
        "y" => mapping.y = Some(value),
        "series" => mapping.series = Some(value),
        "color" => mapping.color = Some(value),
        "response" => mapping.response = Some(value),
        "reference" => mapping.reference = Some(value),
        "comparator" => mapping.comparator = Some(value),
        "start" => mapping.start = Some(value),
        "linetype" => mapping.linetype = Some(value),
        "shape" => mapping.shape = Some(value),
        "size" => mapping.size = Some(value),
        "alpha" => mapping.alpha = Some(value),
        "jitter" => mapping.jitter = Some(value),
        "event" => mapping.event = Some(value),
        "facet" => {
            if let Some((row, column)) = value.split_once(" by ") {
                for field in [row.trim(), column.trim()] {
                    if !field.is_empty() {
                        mapping.facet.push(field.to_string());
                    }
                }
            } else {
                mapping.facet.push(value);
            }
        }
        _ => {}
    }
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
    fn parses_figure_mapping_and_layers() {
        let source = r#"figure CHG by AVISIT
  pattern longitudinal_profile
  use ADEFF
  population EFFFL
  title "Mean Change Over Time"
  series TRT01A
  color TRT01A
  response BOR
  start ASTDY
  linetype REGION
  size BASE
  alpha 0.55
  jitter 0.25
  facet FORMULATION by PERIOD
  stat mean_ci
  overall exclude
  layer line
  layer point shape=SEX
  layer ribbon ci95 color=TRT01A
  dodge
end
"#;

        let document = FigureDslDocument::from_source("fig-profile", source);

        assert_eq!(document.pattern.as_deref(), Some("longitudinal_profile"));
        assert_eq!(document.dataset.as_deref(), Some("ADEFF"));
        assert_eq!(document.population.as_deref(), Some("EFFFL"));
        assert_eq!(document.title.as_deref(), Some("Mean Change Over Time"));
        assert_eq!(document.mapping.y.as_deref(), Some("CHG"));
        assert_eq!(document.mapping.x.as_deref(), Some("AVISIT"));
        assert_eq!(document.mapping.series.as_deref(), Some("TRT01A"));
        assert_eq!(document.mapping.color.as_deref(), Some("TRT01A"));
        assert_eq!(document.mapping.response.as_deref(), Some("BOR"));
        assert_eq!(document.mapping.start.as_deref(), Some("ASTDY"));
        assert_eq!(document.mapping.linetype.as_deref(), Some("REGION"));
        assert_eq!(document.mapping.size.as_deref(), Some("BASE"));
        assert_eq!(document.mapping.alpha.as_deref(), Some("0.55"));
        assert_eq!(document.mapping.jitter.as_deref(), Some("0.25"));
        assert_eq!(
            document.mapping.facet,
            vec!["FORMULATION".to_string(), "PERIOD".to_string()]
        );
        assert_eq!(document.stat.as_deref(), Some("mean_ci"));
        assert_eq!(document.overall.as_deref(), Some("exclude"));
        assert_eq!(document.layers.len(), 4);
        assert_eq!(document.layers[2].geom, "ribbon");
        assert_eq!(document.layers[2].stat.as_deref(), Some("ci95"));
        assert_eq!(document.layers[2].mapping.color.as_deref(), Some("TRT01A"));
        assert_eq!(document.layers[3].geom, "dodge");
        assert!(document.has_figure);
        assert!(document.closed);
    }

    #[test]
    fn recovers_from_bad_layer_tokens_and_reports_spans() {
        let source = r#"figure CHG by AVISIT
  use ADEFF
  layer line stat
  layer point stat mean bogus-token shape=SEX
end
end
"#;

        let document = FigureDslDocument::from_source("fig-recovery", source);

        assert!(document.closed);
        assert_eq!(document.layers.len(), 2);
        assert_eq!(document.layers[1].mapping.shape.as_deref(), Some("SEX"));
        assert!(document.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "figureout.layer.stat.missing"
            && diagnostic.span.map(|span| span.line) == Some(3)));
        assert!(document.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "figureout.layer.token.unknown"
            && diagnostic.span.map(|span| span.line) == Some(4)));
        assert!(document
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.end.stray"
                && diagnostic.span.map(|span| span.line) == Some(6)));
    }

    #[test]
    fn parses_waterfall_sort_and_hline_layer_mapping() {
        let source = r#"figure PCHG by USUBJID
  pattern waterfall_plot
  use ADTUMOR
  color BOR
  sort y descending
  layer bar
  layer hline y=-30
end
"#;

        let document = FigureDslDocument::from_source("fig-waterfall", source);

        assert_eq!(
            document.sort.as_ref().map(|sort| sort.field.as_str()),
            Some("y")
        );
        assert_eq!(
            document.sort.as_ref().map(|sort| sort.direction),
            Some(FigureSortDirection::Descending)
        );
        assert_eq!(document.layers[1].geom, "hline");
        assert_eq!(document.layers[1].mapping.y.as_deref(), Some("-30"));
    }
}
