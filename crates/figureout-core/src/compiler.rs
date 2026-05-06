use serde::{Deserialize, Serialize};

use crate::{
    registry::{figure_pattern_by_key, FigurePatternSpec},
    CanonicalFigure, FigureDslDocument, FigureLayerSpec, RenderSpec,
};
use report_shared::{
    Diagnostic, ExecutionLocation, ExecutionNode, ExecutionPlan, ExecutionScope, LoadingHint,
    PluginRuntimeKind, SourceSpan,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureCompileRequest {
    pub block_id: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureCompileResponse {
    pub document: FigureDslDocument,
    pub canonical: CanonicalFigure,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn compile_figure_block(request: FigureCompileRequest) -> FigureCompileResponse {
    let document = FigureDslDocument::from_source(&request.block_id, &request.source);
    let pattern_spec = document.pattern.as_deref().and_then(figure_pattern_by_key);
    let render_spec = compile_render_spec(&document, pattern_spec.as_ref());

    let required_plugins = infer_required_plugins(&render_spec, &document);
    let execution_plan = execution_plan_for_methods(&required_plugins);

    let canonical = CanonicalFigure {
        figure_id: request.block_id,
        semantic_pattern: document.pattern.clone(),
        dataset: document.dataset.clone(),
        source_result_id: document.source_result_id.clone(),
        population: document.population.clone(),
        render_spec,
        required_plugins,
        execution_plan,
    };

    FigureCompileResponse {
        diagnostics: validate_document(&document),
        document,
        canonical,
    }
}

fn compile_render_spec(
    document: &FigureDslDocument,
    pattern_spec: Option<&FigurePatternSpec>,
) -> RenderSpec {
    let pattern_key = document.pattern.as_deref();
    let mut series = document.mapping.series.clone();
    if pattern_key == Some("concentration_time_profile") && series.is_none() {
        series = Some("USUBJID".to_string());
    }
    let stat = document
        .stat
        .clone()
        .or_else(|| infer_pattern_stat(document, series.as_deref()))
        .or_else(|| pattern_spec.and_then(|spec| spec.default_stat.clone()));
    let mut layers: Vec<FigureLayerSpec> = document
        .layers
        .iter()
        .map(|layer| FigureLayerSpec {
            geom: layer.geom.clone(),
            stat: layer.stat.clone(),
            x: layer.mapping.x.clone(),
            y: layer.mapping.y.clone(),
            color: layer.mapping.color.clone(),
            series: layer.mapping.series.clone(),
            linetype: layer.mapping.linetype.clone(),
            shape: layer.mapping.shape.clone(),
            size: layer.mapping.size.clone(),
            alpha: layer.mapping.alpha.clone(),
            jitter: layer.mapping.jitter.clone(),
        })
        .collect();

    if let Some(spec) = pattern_spec {
        for default_layer in default_layers_for_pattern(spec, stat.as_deref()) {
            if !layers.iter().any(|layer| layer.geom == *default_layer) {
                layers.push(FigureLayerSpec {
                    geom: default_layer.to_string(),
                    stat: default_layer_stat(default_layer, stat.as_deref()),
                    x: None,
                    y: None,
                    color: None,
                    series: None,
                    linetype: None,
                    shape: None,
                    size: None,
                    alpha: None,
                    jitter: None,
                });
            }
        }
    }

    RenderSpec {
        title: document.title.clone(),
        stat,
        method: document.method.clone(),
        model_formula: document.model_formula.clone(),
        term: document.term.clone(),
        x: document.mapping.x.clone(),
        y: document.mapping.y.clone(),
        series,
        color: document.mapping.color.clone(),
        response: document.mapping.response.clone(),
        reference: document.mapping.reference.clone(),
        comparator: document.mapping.comparator.clone(),
        start: document.mapping.start.clone(),
        linetype: document.mapping.linetype.clone(),
        shape: document.mapping.shape.clone(),
        size: document.mapping.size.clone(),
        alpha: document.mapping.alpha.clone(),
        jitter: document.mapping.jitter.clone(),
        event: document.mapping.event.clone(),
        overall: document.overall.clone(),
        sort: document.sort.clone(),
        facet: document.mapping.facet.clone(),
        filters: document.filters.clone(),
        panels: document.panels.clone(),
        layers,
    }
}

fn infer_pattern_stat(document: &FigureDslDocument, series: Option<&str>) -> Option<String> {
    if document.pattern.as_deref() == Some("spaghetti_mean_profile") {
        return Some("identity_mean_ci".to_string());
    }
    if document.pattern.as_deref() == Some("concentration_time_profile")
        && series.is_some_and(is_treatment_field)
    {
        return Some("mean_ci".to_string());
    }
    None
}

fn is_treatment_field(field: &str) -> bool {
    let normalized = field.to_ascii_uppercase();
    normalized.starts_with("TRT") || normalized.contains("ARM")
}

fn default_layers_for_pattern<'a>(spec: &'a FigurePatternSpec, stat: Option<&str>) -> Vec<&'a str> {
    if spec.key == "concentration_time_profile" && stat == Some("mean_ci") {
        return vec!["line", "point", "errorbar"];
    }
    if spec.key == "box_jitter_plot" {
        return vec!["box", "point"];
    }
    spec.default_layers.iter().map(String::as_str).collect()
}

fn default_layer_stat(layer: &str, figure_stat: Option<&str>) -> Option<String> {
    match (layer, figure_stat) {
        ("ribbon", Some("mean_ci")) => Some("ci95".to_string()),
        ("ribbon", Some("identity_mean_ci")) => Some("ci95".to_string()),
        ("errorbar", Some("mean_ci")) => Some("ci95".to_string()),
        ("errorbar", Some("identity_mean_ci")) => Some("ci95".to_string()),
        ("errorbar", Some("inference_ci" | "model_ci" | "adjusted_mean_ci" | "lsmean_ci")) => {
            Some("ci95".to_string())
        }
        ("ribbon", Some("km_survival")) => Some("survival_ci95".to_string()),
        ("band", Some("km_survival")) => Some("survival_ci95".to_string()),
        ("censor", Some("km_survival")) => Some("censor".to_string()),
        ("risk_table", Some("km_survival")) => Some("risk_table".to_string()),
        _ => None,
    }
}

fn execution_plan_for_methods(methods: &[String]) -> ExecutionPlan {
    ExecutionPlan {
        nodes: methods
            .iter()
            .map(|method| ExecutionNode {
                node_id: format!("figure:{method}"),
                method_key: method.clone(),
                scope: ExecutionScope::Figure,
                loading: loading_for_figure_method(method),
                input_roles: Vec::new(),
                output_fields: Vec::new(),
                result_contract: None,
            })
            .collect(),
    }
}

fn loading_for_figure_method(method: &str) -> LoadingHint {
    match method {
        "summary.mean_ci"
        | "summary.mean"
        | "summary.mean_se"
        | "summary.median_q1q3"
        | "summary.count" => LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some("stats-summary".to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
        "survival.km" | "cox_ph.fit" => LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some("stats-survival".to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
        "lm.fit" | "logistic.fit" | "spline.fit" => LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some("stats-linear-models".to_string()),
            export_name: Some("execute_method_json".to_string()),
        },
        "figure.identity" | "figure.inference_dataset" | "figure.regression_fit" => LoadingHint {
            runtime_kind: PluginRuntimeKind::Builtin,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: None,
            export_name: Some("execute_method_json".to_string()),
        },
        "figure.response_summary" | "figure.shift_summary" | "figure.bland_altman" => LoadingHint {
            runtime_kind: PluginRuntimeKind::Builtin,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: None,
            export_name: Some("execute_method_json".to_string()),
        },
        _ => LoadingHint {
            runtime_kind: PluginRuntimeKind::ManifestOnly,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: None,
            export_name: None,
        },
    }
}

fn validate_document(document: &FigureDslDocument) -> Vec<Diagnostic> {
    let mut diagnostics = document.diagnostics.clone();
    let anchor_span = document_anchor_span(document);
    let pattern_spec = document.pattern.as_deref().and_then(figure_pattern_by_key);

    if document.pattern.is_none() {
        diagnostics.push(
            Diagnostic::warning(
                "figureout.pattern.missing",
                "FigureOut block 缺少 pattern，后续只能按 generic figure 处理。",
            )
            .with_span(anchor_span),
        );
    }
    if document.dataset.is_none() && document.source_result_id.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "figureout.dataset.missing",
                "FigureOut block 缺少 use 数据集声明或 from 结果来源声明。",
            )
            .with_span(anchor_span),
        );
    }
    if document.mapping.x.is_none() || document.mapping.y.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "figureout.mapping.missing",
                "FigureOut block 缺少 figure Y by X 或 x/y 映射。",
            )
            .with_span(document.figure_span.unwrap_or(anchor_span)),
        );
    }
    if document.layers.is_empty() {
        if pattern_spec.is_some_and(|spec| !spec.default_layers.is_empty()) {
            diagnostics.push(
                Diagnostic::warning(
                    "figureout.pattern.layers.defaulted",
                    "FigureOut block 没有显式 layer；后续将由 pattern 默认 layer 补齐。",
                )
                .with_span(document.figure_span.unwrap_or(anchor_span)),
            );
        } else {
            diagnostics.push(
                Diagnostic::error(
                    "figureout.layer.missing",
                    "FigureOut block 至少需要一个 layer。",
                )
                .with_span(document.figure_span.unwrap_or(anchor_span)),
            );
        }
    }
    diagnostics.extend(validate_pattern(document, anchor_span));

    diagnostics
}

fn validate_pattern(document: &FigureDslDocument, anchor_span: SourceSpan) -> Vec<Diagnostic> {
    let Some(pattern) = document.pattern.as_deref() else {
        return Vec::new();
    };
    let Some(spec) = figure_pattern_by_key(pattern) else {
        return vec![Diagnostic::warning(
            "figureout.pattern.unknown",
            format!("FigureOut pattern `{pattern}` 尚未注册，将按 generic figure 处理。"),
        )
        .with_span(anchor_span)];
    };

    let mut diagnostics = Vec::new();
    let has_effective_series = document.mapping.series.is_some()
        || (spec.key == "concentration_time_profile" && document.mapping.series.is_none());
    if spec.validation_rules.requires_series && !has_effective_series {
        diagnostics.push(
            Diagnostic::warning(
                "figureout.pattern.series.missing",
                format!("FigureOut pattern `{}` 建议声明 series 分组。", spec.key),
            )
            .with_span(document.figure_span.unwrap_or(anchor_span)),
        );
    }

    for layer in &document.layers {
        if layer.geom == "dodge" {
            continue;
        }
        if !spec
            .allowed_layers
            .iter()
            .any(|allowed_layer| allowed_layer == &layer.geom)
        {
            diagnostics.push(
                Diagnostic::error(
                    "figureout.pattern.layer.unsupported",
                    format!(
                        "FigureOut pattern `{}` 不支持 layer `{}`。",
                        spec.key, layer.geom
                    ),
                )
                .with_span(layer.span),
            );
        }
    }

    for default_layer in &spec.default_layers {
        if !document
            .layers
            .iter()
            .any(|layer| layer.geom == *default_layer)
        {
            diagnostics.push(
                Diagnostic::warning(
                    "figureout.pattern.layer.missing",
                    format!(
                        "FigureOut pattern `{}` 通常包含 layer `{default_layer}`。",
                        spec.key
                    ),
                )
                .with_span(document.figure_span.unwrap_or(anchor_span)),
            );
        }
    }

    diagnostics
}

fn document_anchor_span(document: &FigureDslDocument) -> SourceSpan {
    if let Some(span) = document.figure_span {
        return span;
    }
    if let Some(layer) = document.layers.first() {
        return layer.span;
    }

    let first_non_empty = document
        .source
        .lines()
        .enumerate()
        .find(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| (index + 1, line.trim().len()));

    match first_non_empty {
        Some((line, len)) => SourceSpan {
            start: 0,
            end: len,
            line,
            column: 1,
        },
        None => SourceSpan::default(),
    }
}

fn infer_required_plugins(render_spec: &RenderSpec, document: &FigureDslDocument) -> Vec<String> {
    let mut plugins = Vec::new();
    let pattern = document.pattern.as_deref().unwrap_or_default();
    if pattern.contains("km") || pattern.contains("survival") {
        plugins.push("survival.km".to_string());
    }
    if render_spec.stat.as_deref() == Some("km_survival") {
        plugins.push("survival.km".to_string());
    }
    if render_spec.stat.as_deref() == Some("mean_ci") {
        plugins.push("summary.mean_ci".to_string());
    }
    if render_spec.stat.as_deref() == Some("identity")
        && !(pattern == "cox_ph_diagnostic_plot" && document.source_result_id.is_some())
    {
        plugins.push("figure.identity".to_string());
    }
    if pattern == "box_jitter_plot" {
        plugins.push("figure.identity".to_string());
        plugins.push("summary.median_q1q3".to_string());
    }
    if pattern == "spaghetti_mean_profile"
        || render_spec.stat.as_deref() == Some("identity_mean_ci")
    {
        plugins.push("figure.identity".to_string());
        plugins.push("summary.mean_ci".to_string());
    }
    if matches!(
        pattern,
        "regression_fit_plot" | "smooth_fit_plot" | "dose_response_curve"
    ) || render_spec.stat.as_deref() == Some("regression_fit")
    {
        plugins.push("figure.identity".to_string());
        if matches!(pattern, "smooth_fit_plot" | "dose_response_curve")
            || render_spec.method.as_deref() == Some("spline")
        {
            plugins.push("spline.fit".to_string());
        } else {
            plugins.push("figure.regression_fit".to_string());
        }
    }
    if render_spec.stat.as_deref() == Some("response_summary")
        || matches!(
            pattern,
            "responder_bar" | "stacked_response_bar" | "categorical_response_over_time"
        )
    {
        plugins.push("figure.response_summary".to_string());
    }
    if render_spec.stat.as_deref() == Some("shift_summary") || pattern == "shift_plot" {
        plugins.push("figure.shift_summary".to_string());
    }
    if render_spec.stat.as_deref() == Some("bland_altman") || pattern == "bland_altman_plot" {
        plugins.push("figure.bland_altman".to_string());
    }
    if render_spec.stat.as_deref() == Some("mean") {
        plugins.push("summary.mean".to_string());
    }
    if render_spec.stat.as_deref() == Some("mean_se") {
        plugins.push("summary.mean_se".to_string());
    }
    if render_spec.stat.as_deref() == Some("median_q1q3") {
        plugins.push("summary.median_q1q3".to_string());
    }
    if render_spec.stat.as_deref() == Some("box_summary") {
        plugins.push("summary.median_q1q3".to_string());
    }
    if render_spec.stat.as_deref() != Some("inference_ci")
        && pattern != "forest_plot_from_table"
        && pattern != "forest_plot_from_model"
        && pattern != "forest_plot_with_lm"
        && pattern != "forest_plot_with_logistic"
        && pattern != "forest_plot_with_cox"
        && pattern != "regression_fit_plot"
        && pattern != "smooth_fit_plot"
        && pattern != "dose_response_curve"
        && render_spec.stat.as_deref() != Some("km_survival")
        && render_spec.stat.as_deref() != Some("model_ci")
        && render_spec.stat.as_deref() != Some("adjusted_mean_ci")
        && render_spec.stat.as_deref() != Some("lsmean_ci")
        && render_spec.stat.as_deref() != Some("identity_mean_ci")
        && render_spec
            .layers
            .iter()
            .any(|layer| layer.stat.as_deref() == Some("ci95"))
    {
        plugins.push("summary.mean_ci".to_string());
    }
    if pattern == "forest_plot_from_table" && document.source_result_id.is_none() {
        plugins.push("figure.inference_dataset".to_string());
    }
    if pattern == "estimate_ci_plot"
        && matches!(
            render_spec.stat.as_deref(),
            Some("model_ci" | "adjusted_mean_ci" | "lsmean_ci")
        )
    {
        plugins.push("lm.fit".to_string());
    }
    if pattern == "forest_plot_with_lm" {
        plugins.push("lm.fit".to_string());
    }
    if pattern == "forest_plot_with_logistic" {
        plugins.push("logistic.fit".to_string());
    }
    if pattern == "forest_plot_with_cox" {
        plugins.push("cox_ph.fit".to_string());
    }
    if pattern == "cox_ph_diagnostic_plot" && document.source_result_id.is_none() {
        plugins.push("cox_ph.fit".to_string());
    }
    plugins.sort();
    plugins.dedup();
    plugins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_figure_to_render_spec() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-profile".to_string(),
            source: r#"figure CHG by AVISIT
  pattern longitudinal_profile
  use ADEFF
  population EFFFL
  title "Mean Change Over Time"
  series TRT01A
  color TRT01A
  stat mean_ci
  layer line
  layer point
  layer ribbon ci95
end
"#
            .to_string(),
        });

        assert!(response.diagnostics.is_empty());
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("longitudinal_profile")
        );
        assert_eq!(response.canonical.render_spec.y.as_deref(), Some("CHG"));
        assert_eq!(response.canonical.render_spec.x.as_deref(), Some("AVISIT"));
        assert_eq!(
            response.canonical.render_spec.series.as_deref(),
            Some("TRT01A")
        );
        assert_eq!(response.canonical.render_spec.layers.len(), 3);
        assert_eq!(response.canonical.required_plugins, vec!["summary.mean_ci"]);
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "summary.mean_ci"
        );
    }

    #[test]
    fn compiles_spaghetti_mean_profile_with_identity_and_summary() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-spaghetti-mean".to_string(),
            source: r#"figure CHG by AVISIT
  pattern spaghetti_mean_profile
  use ADEFF
  population EFFFL
  series TRT01A
  color TRT01A
  layer ribbon ci95
  layer line
  layer point
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| { diagnostic.severity != report_shared::DiagnosticSeverity::Error }));
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("spaghetti_mean_profile")
        );
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("identity_mean_ci")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.identity", "summary.mean_ci"]
        );
    }

    #[test]
    fn canonical_render_spec_injects_pattern_defaults() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-defaulted-profile".to_string(),
            source: r#"figure CHG by AVISIT
  pattern mean_profile_plot
  use ADEFF
  series TRT01A
end
"#
            .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("mean_ci")
        );
        assert_eq!(
            response
                .canonical
                .render_spec
                .layers
                .iter()
                .map(|layer| (layer.geom.as_str(), layer.stat.as_deref()))
                .collect::<Vec<_>>(),
            vec![("ribbon", Some("ci95")), ("line", None), ("point", None)]
        );
        assert_eq!(response.canonical.required_plugins, vec!["summary.mean_ci"]);
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.pattern.layers.defaulted"));
    }

    #[test]
    fn reports_missing_dataset_mapping_and_layer() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-bad".to_string(),
            source: "pattern scatter".to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.dataset.missing"));
        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.span.is_some()));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.mapping.missing"));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.layer.missing"));
    }

    #[test]
    fn reports_unclosed_figure_statement() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-unclosed".to_string(),
            source: r#"figure CHG by AVISIT
  use ADEFF
  layer line
"#
            .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.statement.unclosed"));
    }

    #[test]
    fn validates_figure_pattern_layers() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-pattern-bad".to_string(),
            source: r#"figure CHG by AVISIT
  pattern km_curve
  use ADTTE
  layer bar
end
"#
            .to_string(),
        });

        assert!(response.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "figureout.pattern.series.missing"
                && diagnostic.span.map(|span| span.line) == Some(1)
        }));
        assert!(response.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "figureout.pattern.layer.unsupported"
                && diagnostic.span.map(|span| span.line) == Some(4)
        }));
    }

    #[test]
    fn warns_for_unknown_figure_pattern() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-pattern-unknown".to_string(),
            source: r#"figure AVAL by AVISIT
  pattern custom_profile
  use ADEFF
  layer line
end
"#
            .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.pattern.unknown"));
    }

    #[test]
    fn compiles_response_bar_with_explicit_response_variable() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-response-bar".to_string(),
            source: r#"figure USUBJID by TRT01A
  pattern stacked_response_bar
  use ADTUMOR
  population EFFFL
  where PARAMCD = "BPC"
  response BOR
  layer stacked_bar
end"#
                .to_string(),
        });

        assert!(response.diagnostics.iter().all(|diagnostic| {
            diagnostic.code != "figureout.pattern.stat.missing"
                && diagnostic.severity != report_shared::DiagnosticSeverity::Error
        }));
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("response_summary")
        );
        assert_eq!(
            response.canonical.render_spec.response.as_deref(),
            Some("BOR")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.response_summary"]
        );
    }

    #[test]
    fn compiles_categorical_response_over_time_with_facets() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-response-over-time".to_string(),
            source: r#"figure USUBJID by AVISIT
  pattern categorical_response_over_time
  use ADTUMOR
  population EFFFL
  where PARAMCD = "TLPCHG"
  response RESPCAT
  color RESPCAT
  facet TRT01A
  layer stacked_bar
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("categorical_response_over_time")
        );
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("response_summary")
        );
        assert_eq!(
            response.canonical.render_spec.response.as_deref(),
            Some("RESPCAT")
        );
        assert_eq!(response.canonical.render_spec.facet, vec!["TRT01A"]);
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.response_summary"]
        );
    }

    #[test]
    fn compiles_shift_plot_with_shift_summary() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-shift-plot".to_string(),
            source: r#"figure BASEGR by WORSTGR
  pattern shift_plot
  use ADLB
  population SAFFL
  where PARAMCD = "ALT"
  response LBTOXGR
  facet TRT01A
  layer tile
  layer text
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("shift_plot")
        );
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("shift_summary")
        );
        assert_eq!(
            response.canonical.render_spec.response.as_deref(),
            Some("LBTOXGR")
        );
        assert_eq!(response.canonical.render_spec.facet, vec!["TRT01A"]);
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.shift_summary"]
        );
    }

    #[test]
    fn compiles_bland_altman_plot_with_method_mapping() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-ba".to_string(),
            source: r#"figure DIFF by MEAN
  pattern bland_altman_plot
  use ADMETHOD
  population EFFFL
  reference METHOD_A
  comparator METHOD_B
  method difference
  layer point
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("bland_altman_plot")
        );
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("bland_altman")
        );
        assert_eq!(
            response.canonical.render_spec.reference.as_deref(),
            Some("METHOD_A")
        );
        assert_eq!(
            response.canonical.render_spec.comparator.as_deref(),
            Some("METHOD_B")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.bland_altman"]
        );
    }

    #[test]
    fn compiles_swimmer_plot_time_ready_timeline_mapping() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-swimmer".to_string(),
            source: r#"figure AENDY by USUBJID
  pattern swimmer_plot_time_ready
  use ADSWIM
  population EFFFL
  start ASTDY
  event EVENT
  response BOR
  color BOR
  layer segment
  layer point
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("swimmer_plot_time_ready")
        );
        assert_eq!(
            response.canonical.render_spec.start.as_deref(),
            Some("ASTDY")
        );
        assert_eq!(
            response.canonical.render_spec.event.as_deref(),
            Some("EVENT")
        );
        assert_eq!(response.canonical.required_plugins, vec!["figure.identity"]);
    }

    #[test]
    fn compiles_correlation_scatter_with_color_and_shape_mapping() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-scatter-shape".to_string(),
            source: r#"figure CHG by BASE
  pattern correlation_scatter
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  series SEX
  color TRT01A
  shape SEX
  size BASE
  alpha 0.55
  jitter 0.25
  stat identity
  layer point
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.render_spec.color.as_deref(),
            Some("TRT01A")
        );
        assert_eq!(response.canonical.render_spec.shape.as_deref(), Some("SEX"));
        assert_eq!(response.canonical.render_spec.size.as_deref(), Some("BASE"));
        assert_eq!(
            response.canonical.render_spec.alpha.as_deref(),
            Some("0.55")
        );
        assert_eq!(
            response.canonical.render_spec.jitter.as_deref(),
            Some("0.25")
        );
        assert_eq!(response.canonical.required_plugins, vec!["figure.identity"]);
    }

    #[test]
    fn compiles_regression_fit_plot_with_prediction_plugin() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-regression-fit".to_string(),
            source: r#"figure CHG by BASE
  pattern regression_fit_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method loess
  layer point
  layer ribbon ci95
  layer line
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.render_spec.stat.as_deref(),
            Some("regression_fit")
        );
        assert_eq!(
            response.canonical.render_spec.method.as_deref(),
            Some("loess")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.identity", "figure.regression_fit"]
        );
    }

    #[test]
    fn compiles_smooth_fit_plot_with_spline_plugin() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-smooth-fit".to_string(),
            source: r#"figure CHG by BASE
  pattern smooth_fit_plot
  use ADEFF
  population EFFFL
  method spline
  series TRT01A
  color TRT01A
  layer point
  layer ribbon ci95
  layer line
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.render_spec.method.as_deref(),
            Some("spline")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.identity", "spline.fit"]
        );
    }

    #[test]
    fn compiles_dose_response_curve_with_spline_plugin() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-dose-response".to_string(),
            source: r#"figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  method spline
  layer point
  layer ribbon ci95
  layer line
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.identity", "spline.fit"]
        );
    }

    #[test]
    fn compiles_grouped_dose_response_curve_with_spline_plugin() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-dose-response-grouped".to_string(),
            source: r#"figure CHG by EXPOSURE
  pattern dose_response_curve
  use ADEXRESP
  population EFFFL
  method spline
  series BMRKGRP
  color BMRKGRP
  layer point
  layer ribbon ci95
  layer line
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.render_spec.series.as_deref(),
            Some("BMRKGRP")
        );
        assert_eq!(
            response.canonical.render_spec.color.as_deref(),
            Some("BMRKGRP")
        );
        assert_eq!(
            response.canonical.required_plugins,
            vec!["figure.identity", "spline.fit"]
        );
    }

    #[test]
    fn compiles_boxplot_and_forest_patterns() {
        let boxplot = compile_figure_block(FigureCompileRequest {
            block_id: "fig-boxplot".to_string(),
            source: r#"figure CHG by TRT01A
  pattern boxplot_by_group
  use ADEFF
  stat box_summary
  layer box
end"#
                .to_string(),
        });
        assert_eq!(
            boxplot.canonical.semantic_pattern.as_deref(),
            Some("boxplot_by_group")
        );
        assert_eq!(
            boxplot.canonical.required_plugins,
            vec!["summary.median_q1q3"]
        );

        let box_jitter = compile_figure_block(FigureCompileRequest {
            block_id: "fig-box-jitter".to_string(),
            source: r#"figure CHG by TRT01A
  pattern box_jitter_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  color TRT01A
  layer box
  layer point
end"#
                .to_string(),
        });
        assert_eq!(
            box_jitter.canonical.semantic_pattern.as_deref(),
            Some("box_jitter_plot")
        );
        assert_eq!(
            box_jitter.canonical.required_plugins,
            vec!["figure.identity", "summary.median_q1q3"]
        );

        let estimate_ci = compile_figure_block(FigureCompileRequest {
            block_id: "fig-estimate-ci".to_string(),
            source: r#"figure CHG by TRT01A
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  stat mean_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });
        assert_eq!(
            estimate_ci.canonical.semantic_pattern.as_deref(),
            Some("estimate_ci_plot")
        );
        assert_eq!(
            estimate_ci.canonical.required_plugins,
            vec!["summary.mean_ci"]
        );

        let model_estimate_ci = compile_figure_block(FigureCompileRequest {
            block_id: "fig-model-estimate-ci".to_string(),
            source: r#"figure estimate by model_term
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });
        assert_eq!(
            model_estimate_ci.canonical.semantic_pattern.as_deref(),
            Some("estimate_ci_plot")
        );
        assert_eq!(model_estimate_ci.canonical.required_plugins, vec!["lm.fit"]);

        let adjusted_mean_ci = compile_figure_block(FigureCompileRequest {
            block_id: "fig-adjusted-mean-ci".to_string(),
            source: r#"figure estimate by TRT01A
  pattern estimate_ci_plot
  use ADEFF
  population EFFFL
  model CHG ~ BASE + TRT01A
  stat adjusted_mean_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });
        assert_eq!(
            adjusted_mean_ci.canonical.semantic_pattern.as_deref(),
            Some("estimate_ci_plot")
        );
        assert_eq!(adjusted_mean_ci.canonical.required_plugins, vec!["lm.fit"]);

        let forest = compile_figure_block(FigureCompileRequest {
            block_id: "fig-forest".to_string(),
            source: r#"figure estimate by comparison_id
  pattern forest_plot_from_table
  use ADEFF
  stat inference_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });
        assert_eq!(
            forest.canonical.semantic_pattern.as_deref(),
            Some("forest_plot_from_table")
        );
        assert_eq!(
            forest.canonical.required_plugins,
            vec!["figure.inference_dataset"]
        );

        let km = compile_figure_block(FigureCompileRequest {
            block_id: "fig-km".to_string(),
            source: r#"figure survival by AVAL
  pattern km_curve
  use ADTTE
  population SAFFL
  event CNSR
  series TRT01A
  stat km_survival
  layer step
  layer censor
  panel risk_table times=0,5,10
end"#
                .to_string(),
        });
        assert!(km.diagnostics.is_empty(), "{:?}", km.diagnostics);
        assert_eq!(km.canonical.required_plugins, vec!["survival.km"]);
        assert_eq!(km.canonical.render_spec.event.as_deref(), Some("CNSR"));
        assert_eq!(km.canonical.render_spec.panels.len(), 1);
        assert_eq!(km.canonical.render_spec.panels[0].kind, "risk_table");
        assert_eq!(
            km.canonical.render_spec.panels[0].times,
            vec!["0", "5", "10"]
        );

        let pk = compile_figure_block(FigureCompileRequest {
            block_id: "fig-pk".to_string(),
            source: r#"figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  color TRT01A
  layer line
  layer point
end"#
                .to_string(),
        });
        assert_eq!(
            pk.canonical.semantic_pattern.as_deref(),
            Some("concentration_time_profile")
        );
        assert_eq!(pk.canonical.render_spec.stat.as_deref(), Some("identity"));
        assert_eq!(pk.canonical.render_spec.series.as_deref(), Some("USUBJID"));
        assert_eq!(pk.canonical.required_plugins, vec!["figure.identity"]);
        assert!(pk.diagnostics.is_empty());

        let pk_mean = compile_figure_block(FigureCompileRequest {
            block_id: "fig-pk-mean".to_string(),
            source: r#"figure AVAL by TIME
  pattern concentration_time_profile
  use ADPK
  population PKFL
  series TRT01A
  layer line
  layer point
end"#
                .to_string(),
        });
        assert_eq!(
            pk_mean.canonical.render_spec.stat.as_deref(),
            Some("mean_ci")
        );
        assert_eq!(pk_mean.canonical.required_plugins, vec!["summary.mean_ci"]);
        assert!(pk_mean
            .canonical
            .render_spec
            .layers
            .iter()
            .any(|layer| layer.geom == "errorbar" && layer.stat.as_deref() == Some("ci95")));
    }

    #[test]
    fn compiles_forest_plot_from_result_source_without_dataset() {
        let response = compile_figure_block(FigureCompileRequest {
            block_id: "fig-lm-forest".to_string(),
            source: r#"figure estimate by model_term
  pattern forest_plot_from_model
  from #tbl-lm-base
  title "Linear Model Coefficient Forest Plot"
  stat model_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response.canonical.source_result_id.as_deref(),
            Some("tbl-lm-base")
        );
        assert_eq!(response.canonical.dataset, None);
        assert!(response.canonical.execution_plan.nodes.is_empty());
    }

    #[test]
    fn compiles_forest_plot_with_model_execution() {
        let lm = compile_figure_block(FigureCompileRequest {
            block_id: "fig-lm-direct".to_string(),
            source: r#"figure estimate by model_term
  pattern forest_plot_with_lm
  use ADEFF
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
end"#
                .to_string(),
        });
        assert!(lm.diagnostics.is_empty(), "{:?}", lm.diagnostics);
        assert_eq!(lm.canonical.required_plugins, vec!["lm.fit"]);
        assert_eq!(
            lm.canonical.render_spec.model_formula.as_deref(),
            Some("CHG ~ BASE + TRT01A")
        );

        let logistic = compile_figure_block(FigureCompileRequest {
            block_id: "fig-logistic-direct".to_string(),
            source: r#"figure odds_ratio by model_term
  pattern forest_plot_with_logistic
  use ADEFF
  where AVISIT = "Week 12"
  model RESP ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar odds_ratio_ci95
end"#
                .to_string(),
        });
        assert!(
            logistic.diagnostics.is_empty(),
            "{:?}",
            logistic.diagnostics
        );
        assert_eq!(logistic.canonical.required_plugins, vec!["logistic.fit"]);
        assert_eq!(logistic.canonical.render_spec.filters.len(), 1);

        let cox = compile_figure_block(FigureCompileRequest {
            block_id: "fig-cox-direct".to_string(),
            source: r#"figure hazard_ratio by model_term
  pattern forest_plot_with_cox
  use ADTTE
  population SAFFL
  event CNSR
  model AVAL ~ TRT01A
  stat model_ci
  layer point
  layer errorbar hazard_ratio_ci95
end"#
                .to_string(),
        });
        assert!(cox.diagnostics.is_empty(), "{:?}", cox.diagnostics);
        assert_eq!(cox.canonical.required_plugins, vec!["cox_ph.fit"]);
        assert_eq!(cox.canonical.render_spec.event.as_deref(), Some("CNSR"));

        let cox_diagnostic = compile_figure_block(FigureCompileRequest {
            block_id: "fig-cox-ph-diagnostic".to_string(),
            source: r##"figure schoenfeld_residual by log_time
  pattern cox_ph_diagnostic_plot
  from #tbl-cox-ph
  term TRT01A
  layer point
  layer smooth
end"##
                .to_string(),
        });
        assert!(
            cox_diagnostic.diagnostics.is_empty(),
            "{:?}",
            cox_diagnostic.diagnostics
        );
        assert_eq!(
            cox_diagnostic.canonical.semantic_pattern.as_deref(),
            Some("cox_ph_diagnostic_plot")
        );
        assert_eq!(
            cox_diagnostic.canonical.source_result_id.as_deref(),
            Some("tbl-cox-ph")
        );
        assert_eq!(
            cox_diagnostic.canonical.render_spec.term.as_deref(),
            Some("TRT01A")
        );
        assert!(cox_diagnostic.canonical.required_plugins.is_empty());
    }
}
