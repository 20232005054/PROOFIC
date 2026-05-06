//! CanonicalFigure + ResultAtomBundle 到 FigureArtifactV1 的稳定绑定层。
//!
//! 这层只做图形 artifact 绑定，不重新读取 dataset 计算统计量。横轴顺序由 run pipeline
//! 传入的显式 order 或 dataset profile 固化，Clarion/ECharts/SVG 都只能消费输出 artifact。

use std::collections::{BTreeMap, BTreeSet};

use report_shared::{
    AtomValue, ResultAtom, ResultAtomBundle, ResultAtomDimension, ResultFamilyKind,
};
use serde::{Deserialize, Serialize};

use crate::{render_spec::FigureSortDirection, CanonicalFigure, FigureLayerSpec};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BindFigureRequest {
    pub canonical: CanonicalFigure,
    #[serde(default)]
    pub result_bundles: Vec<ResultAtomBundle>,
    #[serde(default)]
    pub dataset_profiles: Vec<DatasetProfile>,
    #[serde(default)]
    pub x_order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureArtifactV1 {
    pub contract_version: String,
    pub figure_id: String,
    pub title: String,
    pub subtitle: String,
    pub x: FigureAxisV1,
    pub y: FigureAxisV1,
    pub series: Vec<FigureSeriesV1>,
    pub layers: Vec<FigureLayerV1>,
    pub layer_plan: FigureLayerRenderPlan,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<FigureGuideV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_lines: Vec<FigureReferenceLineV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facets: Vec<FigureFacetV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panels: Vec<FigurePanelV1>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureAxisV1 {
    pub field: String,
    pub label: String,
    pub scale: FigureAxisScaleV1,
    pub order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureFacetV1 {
    pub key: String,
    pub label: String,
    pub dimensions: Vec<ResultAtomDimension>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureAxisScaleV1 {
    Categorical,
    Linear,
    Log,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureSeriesV1 {
    pub key: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style_label: Option<String>,
    pub points: Vec<FigurePointV1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigurePointV1 {
    pub x: FigureCoordinateValueV1,
    pub y: FigureCoordinateValueV1,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interval: Option<FigureIntervalV1>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atom_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_ref: Option<FigurePointResultRefV1>,
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    pub box_summary: Option<FigureBoxSummaryV1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureGuideV1 {
    pub aesthetic: String,
    pub title: String,
    pub entries: Vec<FigureGuideEntryV1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureGuideEntryV1 {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FigureCoordinateValueV1 {
    Category { value: String },
    Number { value: f64 },
}

impl FigureCoordinateValueV1 {
    pub fn category(value: impl Into<String>) -> Self {
        Self::Category {
            value: value.into(),
        }
    }

    pub fn number(value: f64) -> Self {
        Self::Number { value }
    }

    pub fn as_category(&self) -> Option<&str> {
        match self {
            Self::Category { value } => Some(value),
            Self::Number { .. } => None,
        }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Category { .. } => None,
            Self::Number { value } if value.is_finite() => Some(*value),
            Self::Number { .. } => None,
        }
    }

    pub fn display_value(&self) -> String {
        match self {
            Self::Category { value } => value.clone(),
            Self::Number { value } => value.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureIntervalV1 {
    pub axis: FigureIntervalAxisV1,
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FigureIntervalAxisV1 {
    X,
    Y,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePointResultRefV1 {
    pub semantic_unit_id: String,
    pub metric_key: String,
    pub dimensions: Vec<ResultAtomDimension>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureBoxSummaryV1 {
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whisker_low: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whisker_high: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outliers: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureLayerV1 {
    pub geom: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stat: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FigureReferenceLineV1 {
    pub axis: FigureIntervalAxisV1,
    pub value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigureLayerRenderPlan {
    pub mean_line: bool,
    pub mean_point: bool,
    pub ci_band: bool,
    pub ci_whisker: bool,
    #[serde(rename = "box")]
    pub box_layer: bool,
    #[serde(default)]
    pub bar_layer: bool,
    #[serde(default)]
    pub grouped_bar_layer: bool,
    #[serde(default)]
    pub stacked_bar_layer: bool,
    #[serde(default)]
    pub swimmer_layer: bool,
    #[serde(default)]
    pub forest_layer: bool,
    #[serde(default)]
    pub step_layer: bool,
    #[serde(default)]
    pub censor_layer: bool,
    #[serde(default)]
    pub heatmap_layer: bool,
    #[serde(default)]
    pub text_layer: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePanelV1 {
    pub panel_id: String,
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<String>,
    pub columns: Vec<FigurePanelColumnV1>,
    pub rows: Vec<FigurePanelRowV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePanelColumnV1 {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePanelRowV1 {
    pub key: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indent_level: Option<u8>,
    pub cells: Vec<FigurePanelCellV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FigurePanelCellV1 {
    pub column_key: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atom_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_ref: Option<FigurePointResultRefV1>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetProfile {
    pub dataset_name: String,
    pub variables: Vec<VariableProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableProfile {
    pub name: String,
    pub label: Option<String>,
    pub role: Option<String>,
    pub levels: Vec<LevelProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelProfile {
    pub value: String,
    pub label: String,
    pub order: usize,
}

pub fn bind_figure(request: BindFigureRequest) -> Option<FigureArtifactV1> {
    let spec = &request.canonical.render_spec;
    let (Some(x_field), Some(y_field)) = (spec.x.as_deref(), spec.y.as_deref()) else {
        return None;
    };

    let layers = figure_layers(&spec.layers);
    let pattern = request.canonical.semantic_pattern.as_deref();
    let stat = spec.stat.as_deref();
    let is_forest = is_forest_pattern(pattern) || stat == Some("inference_ci");
    let is_estimate_ci = is_estimate_ci_pattern(pattern);
    let is_km = pattern == Some("km_curve") || stat == Some("km_survival");
    let is_cox_ph_diagnostic = pattern == Some("cox_ph_diagnostic_plot");
    let is_waterfall = pattern == Some("waterfall_plot");
    let is_spider = pattern == Some("spider_plot");
    let is_swimmer = matches!(pattern, Some("swimmer_plot_time_ready" | "swimmer_plot"));
    let is_shift = pattern == Some("shift_plot") || stat == Some("shift_summary");
    let is_bland_altman = pattern == Some("bland_altman_plot") || stat == Some("bland_altman");
    let is_response_bar = matches!(
        pattern,
        Some("responder_bar" | "stacked_response_bar" | "categorical_response_over_time")
    );
    let is_spaghetti_mean =
        pattern == Some("spaghetti_mean_profile") || stat == Some("identity_mean_ci");
    let x_scale = if is_forest {
        FigureAxisScaleV1::Linear
    } else if is_cox_ph_diagnostic {
        FigureAxisScaleV1::Linear
    } else if is_waterfall {
        FigureAxisScaleV1::Categorical
    } else if is_swimmer {
        FigureAxisScaleV1::Linear
    } else if is_shift {
        FigureAxisScaleV1::Categorical
    } else if is_bland_altman {
        FigureAxisScaleV1::Linear
    } else {
        infer_x_axis_scale(&request, x_field)
    };
    let mut x_order = if x_scale == FigureAxisScaleV1::Categorical {
        x_axis_order(&request, x_field)
    } else {
        Vec::new()
    };
    let mut series = if is_km {
        bind_km_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
        )
    } else if is_swimmer {
        bind_swimmer_atoms_to_series(&request.result_bundles, x_field, y_field, spec)
    } else if is_shift {
        bind_shift_atoms_to_series(
            &request.result_bundles,
            x_field,
            y_field,
            spec.facet.as_slice(),
        )
    } else if is_bland_altman {
        bind_identity_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
            spec.color.as_deref(),
            &x_order,
            FigureAxisScaleV1::Linear,
        )
    } else if is_spaghetti_mean {
        bind_spaghetti_mean_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
            spec.color.as_deref().or(spec.series.as_deref()),
            &x_order,
            x_scale,
        )
    } else if pattern == Some("box_jitter_plot") {
        bind_box_jitter_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
            spec.color.as_deref(),
            &x_order,
            x_scale,
        )
    } else if pattern == Some("boxplot_by_group") || stat == Some("box_summary") {
        bind_box_summary_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
            &x_order,
        )
    } else if is_forest {
        bind_inference_atoms_to_series(
            &request.result_bundles,
            x_field,
            y_field,
            interval_metric_for_forest(&layers, y_field),
            &x_order,
        )
    } else if is_estimate_ci && stat == Some("model_ci") {
        bind_estimate_ci_model_atoms_to_series(
            &request.result_bundles,
            x_field,
            y_field,
            interval_metric_for_estimate_ci(&layers, y_field),
            &x_order,
            true,
        )
    } else if is_estimate_ci && matches!(stat, Some("adjusted_mean_ci" | "lsmean_ci")) {
        bind_estimate_ci_model_atoms_to_series(
            &request.result_bundles,
            x_field,
            y_field,
            interval_metric_for_estimate_ci(&layers, y_field),
            &x_order,
            false,
        )
    } else if is_cox_ph_diagnostic {
        bind_cox_ph_diagnostic_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.term.as_deref(),
        )
    } else if stat == Some("identity")
        || stat == Some("response_summary")
        || stat == Some("regression_fit")
        || pattern == Some("regression_fit_plot")
        || pattern == Some("smooth_fit_plot")
        || pattern == Some("dose_response_curve")
    {
        bind_identity_atoms_to_series(
            &request.result_bundles,
            x_field,
            response_bar_series_field(pattern, spec),
            response_bar_color_field(pattern, spec),
            &x_order,
            x_scale,
        )
    } else {
        bind_summary_atoms_to_series(
            &request.result_bundles,
            x_field,
            spec.series.as_deref().or(spec.color.as_deref()),
            &x_order,
            x_scale,
        )
    };
    if is_forest && spec.overall.as_deref() == Some("exclude") {
        series = exclude_overall_forest_rows(series);
    }
    if is_waterfall {
        x_order = waterfall_x_order(&series, spec.sort.as_ref(), &x_order);
        sort_series_points_by_x_order(&mut series, &x_order);
    }
    if is_waterfall || is_spider || is_response_bar {
        sort_waterfall_series_by_response(&mut series);
    }
    if is_shift {
        x_order = categorical_x_order_from_series(&series, &x_order);
    }
    let y_order = if is_swimmer {
        swimmer_subject_order(&series)
    } else if is_shift {
        categorical_y_order_from_series(&series)
    } else {
        Vec::new()
    };
    let mut diagnostics = Vec::new();
    if series.is_empty() {
        diagnostics.push(empty_series_diagnostic(pattern, stat));
    }
    let panels = build_panels(&request, &series, is_km, is_forest, y_field, &layers);
    let guides = build_guides(spec, &series);
    let mut reference_lines = reference_lines(&layers);
    if is_bland_altman {
        reference_lines.extend(bland_altman_reference_lines(&request.result_bundles));
    }

    Some(FigureArtifactV1 {
        contract_version: "figure_artifact.v1".to_string(),
        figure_id: request.canonical.figure_id.clone(),
        title: spec
            .title
            .clone()
            .unwrap_or_else(|| request.canonical.figure_id.clone()),
        subtitle: [
            request.canonical.dataset.clone(),
            request.canonical.population.clone(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" / "),
        x: FigureAxisV1 {
            field: if is_forest || is_swimmer {
                y_field
            } else {
                x_field
            }
            .to_string(),
            label: if is_forest {
                y_field
            } else if is_swimmer {
                "Study day"
            } else {
                x_field
            }
            .to_string(),
            scale: if is_forest {
                forest_x_axis_scale(y_field)
            } else if is_km {
                FigureAxisScaleV1::Linear
            } else {
                x_scale
            },
            order: if is_forest {
                Vec::new()
            } else {
                x_order.clone()
            },
        },
        y: FigureAxisV1 {
            field: if is_forest {
                x_field
            } else if is_swimmer {
                x_field
            } else if is_estimate_ci && stat == Some("model_ci") {
                y_field
            } else if is_response_bar {
                "percent"
            } else {
                y_field
            }
            .to_string(),
            label: if is_forest {
                x_field
            } else if is_swimmer {
                x_field
            } else if is_estimate_ci && stat == Some("model_ci") {
                y_field
            } else if is_response_bar {
                "Percent (%)"
            } else {
                y_field
            }
            .to_string(),
            scale: if is_forest {
                FigureAxisScaleV1::Categorical
            } else if is_swimmer {
                FigureAxisScaleV1::Categorical
            } else if is_shift {
                FigureAxisScaleV1::Categorical
            } else {
                FigureAxisScaleV1::Linear
            },
            order: if is_forest {
                x_order
            } else if is_swimmer || is_shift {
                y_order
            } else {
                Vec::new()
            },
        },
        layer_plan: build_layer_render_plan(&layers, &series, is_forest, is_km),
        guides,
        reference_lines,
        facets: build_facets(spec.facet.as_slice(), &series),
        panels,
        layers,
        series,
        diagnostics,
    })
}

fn bind_cox_ph_diagnostic_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    term_filter: Option<&str>,
) -> Vec<FigureSeriesV1> {
    let mut points = Vec::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::ListingValue
            || atom.metric_key != "value"
            || dimension_value(atom, "diagnostic").as_deref() != Some("schoenfeld_residual")
        {
            continue;
        }
        let Some(term) = dimension_value(atom, "model_term") else {
            continue;
        };
        if term_filter
            .is_some_and(|filter| term != filter && !term.starts_with(&format!("{filter}=")))
        {
            continue;
        }
        let Some(x) = dimension_value(atom, x_field) else {
            continue;
        };
        let Some(y) = atom_number(atom) else {
            continue;
        };
        points.push(FigurePointV1 {
            x: coordinate_for_axis(&x, FigureAxisScaleV1::Linear),
            y: FigureCoordinateValueV1::number(y),
            value: None,
            interval: None,
            atom_id: Some(atom.atom_id.clone()),
            result_ref: Some(result_ref(atom)),
            box_summary: None,
        });
    }
    points.sort_by(|left, right| {
        compare_points_by_x(&left.x, &right.x, &[], FigureAxisScaleV1::Linear)
    });
    if points.is_empty() {
        Vec::new()
    } else {
        let label = term_filter.unwrap_or("Schoenfeld residual").to_string();
        vec![FigureSeriesV1 {
            key: label.clone(),
            label,
            style_key: None,
            style_label: None,
            points,
        }]
    }
}

fn response_bar_series_field<'a>(
    pattern: Option<&str>,
    spec: &'a crate::render_spec::RenderSpec,
) -> Option<&'a str> {
    match pattern {
        Some("regression_fit_plot" | "smooth_fit_plot" | "dose_response_curve") => None,
        Some("responder_bar") => spec.series.as_deref().or(Some("ENDPOINT")),
        Some("stacked_response_bar" | "categorical_response_over_time") => spec
            .series
            .as_deref()
            .or(spec.color.as_deref())
            .or(spec.response.as_deref())
            .or(Some("BOR")),
        _ => spec.series.as_deref(),
    }
}

fn response_bar_color_field<'a>(
    pattern: Option<&str>,
    spec: &'a crate::render_spec::RenderSpec,
) -> Option<&'a str> {
    match pattern {
        Some("regression_fit_plot" | "smooth_fit_plot" | "dose_response_curve") => None,
        Some("responder_bar") => spec
            .color
            .as_deref()
            .or(spec.series.as_deref())
            .or(Some("ENDPOINT")),
        Some("stacked_response_bar" | "categorical_response_over_time") => spec
            .color
            .as_deref()
            .or(spec.response.as_deref())
            .or(Some("BOR")),
        _ => spec.color.as_deref(),
    }
}

fn build_guides(
    spec: &crate::render_spec::RenderSpec,
    series: &[FigureSeriesV1],
) -> Vec<FigureGuideV1> {
    let mut guides = Vec::new();
    if let Some(size_title) = mapped_field_title(spec.size.as_deref()) {
        if let Some(guide) = continuous_guide_from_points(
            "size",
            size_title,
            "FIGURE_SIZE",
            series,
            GuideValueKind::Size,
        ) {
            guides.push(guide);
        }
    }
    if let Some(alpha_title) = mapped_field_title(spec.alpha.as_deref()) {
        if spec.size.as_deref() != spec.alpha.as_deref() {
            if let Some(guide) = continuous_guide_from_points(
                "alpha",
                alpha_title,
                "FIGURE_ALPHA",
                series,
                GuideValueKind::Alpha,
            ) {
                guides.push(guide);
            }
        }
    }
    guides
}

#[derive(Debug, Clone, Copy)]
enum GuideValueKind {
    Size,
    Alpha,
}

fn mapped_field_title(mapping: Option<&str>) -> Option<&str> {
    let value = mapping?.trim();
    if value.is_empty() || value.parse::<f64>().is_ok() {
        None
    } else {
        Some(value)
    }
}

fn continuous_guide_from_points(
    aesthetic: &str,
    title: &str,
    dimension_key: &str,
    series: &[FigureSeriesV1],
    kind: GuideValueKind,
) -> Option<FigureGuideV1> {
    let mut values = series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| point_dimension_number(point, dimension_key))
        .filter(|value| value.is_finite())
        .collect::<Vec<_>>();
    values.sort_by(|left, right| left.partial_cmp(right).unwrap_or(std::cmp::Ordering::Equal));
    values.dedup_by(|left, right| (*left - *right).abs() < 1e-9);
    if values.is_empty() {
        return None;
    }
    let breaks = if values.len() == 1 {
        vec![values[0]]
    } else {
        let min = *values.first().expect("guide values has min");
        let max = *values.last().expect("guide values has max");
        vec![min, (min + max) / 2.0, max]
    };
    let min = *values.first().expect("guide values has min");
    let max = *values.last().expect("guide values has max");
    let mut entries = breaks
        .into_iter()
        .map(|value| {
            let size = match kind {
                GuideValueKind::Size => Some(scaled_guide_size(value, min, max)),
                GuideValueKind::Alpha => None,
            };
            let alpha = match kind {
                GuideValueKind::Size => None,
                GuideValueKind::Alpha => Some(scaled_guide_alpha(value, min, max)),
            };
            FigureGuideEntryV1 {
                label: format_guide_label(value),
                size,
                alpha,
            }
        })
        .collect::<Vec<_>>();
    entries.dedup_by(|left, right| left.label == right.label);
    Some(FigureGuideV1 {
        aesthetic: aesthetic.to_string(),
        title: title.to_string(),
        entries,
    })
}

fn point_dimension_number(point: &FigurePointV1, key: &str) -> Option<f64> {
    point
        .result_ref
        .as_ref()?
        .dimensions
        .iter()
        .find(|dimension| dimension.key == key)?
        .value
        .parse::<f64>()
        .ok()
}

fn scaled_guide_size(value: f64, min: f64, max: f64) -> f64 {
    if (max - min).abs() < 1e-9 {
        return value.clamp(2.4, 8.0);
    }
    2.8 + ((value - min) / (max - min)).clamp(0.0, 1.0) * 4.4
}

fn scaled_guide_alpha(value: f64, min: f64, max: f64) -> f64 {
    if (0.0..=1.0).contains(&value) {
        return value.clamp(0.05, 1.0);
    }
    if (max - min).abs() < 1e-9 {
        return 0.72;
    }
    0.35 + ((value - min) / (max - min)).clamp(0.0, 1.0) * 0.55
}

fn format_guide_label(value: f64) -> String {
    if value.abs() >= 100.0 || value.fract().abs() < 1e-9 {
        format!("{value:.0}")
    } else if value.abs() >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn bind_swimmer_atoms_to_series(
    bundles: &[ResultAtomBundle],
    subject_field: &str,
    _duration_field: &str,
    spec: &crate::render_spec::RenderSpec,
) -> Vec<FigureSeriesV1> {
    let event_field = spec.event.as_deref().unwrap_or("EVENT");
    let response_field = spec
        .response
        .as_deref()
        .or(spec.color.as_deref())
        .unwrap_or("BOR");
    let mut points: BTreeMap<String, RawSeriesBuilder> = BTreeMap::new();

    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::ListingValue || atom.metric_key != "value" {
            continue;
        }
        let Some(subject) = dimension_value(atom, subject_field) else {
            continue;
        };
        let Some(end) = atom_number(atom) else {
            continue;
        };
        let event = dimension_value(atom, event_field).unwrap_or_else(|| "Event".to_string());
        let response = dimension_value(atom, response_field);
        let start = component_number(atom, "start");
        let ongoing = component_bool(atom, "ongoing").unwrap_or(false);
        let is_segment = start.is_some() || is_swimmer_segment_event(&event);
        let series_key = if is_segment {
            response.clone().unwrap_or_else(|| "Treatment".to_string())
        } else {
            event.clone()
        };
        let mut point = FigurePointV1 {
            x: FigureCoordinateValueV1::number(end),
            y: FigureCoordinateValueV1::category(subject),
            value: None,
            interval: start.map(|low| FigureIntervalV1 {
                axis: FigureIntervalAxisV1::X,
                low,
                high: end,
            }),
            atom_id: Some(atom.atom_id.clone()),
            result_ref: Some(result_ref(atom)),
            box_summary: None,
        };
        if ongoing {
            point
                .result_ref
                .as_mut()
                .expect("swimmer point has result ref")
                .dimensions
                .push(ResultAtomDimension {
                    key: "ONGOING".to_string(),
                    value: "Y".to_string(),
                });
        }
        points
            .entry(series_key.clone())
            .or_insert_with(|| RawSeriesBuilder {
                key: series_key.clone(),
                label: series_key.clone(),
                style_key: Some(series_key.clone()),
                style_label: None,
                points: Vec::new(),
            })
            .points
            .push(point);
    }

    points
        .into_values()
        .filter_map(|mut series| {
            series.points.sort_by(|left, right| {
                left.y
                    .display_value()
                    .cmp(&right.y.display_value())
                    .then_with(|| compare_f64(left.x.as_number(), right.x.as_number()))
            });
            (!series.points.is_empty()).then(|| FigureSeriesV1 {
                key: series.key,
                label: series.label,
                style_key: series.style_key,
                style_label: series.style_label,
                points: series.points,
            })
        })
        .collect()
}

fn is_swimmer_segment_event(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "treatment" | "therapy" | "on treatment" | "follow-up" | "followup" | "segment"
    )
}

fn bind_shift_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    y_field: &str,
    facet_fields: &[String],
) -> Vec<FigureSeriesV1> {
    let mut points_by_series: BTreeMap<String, RawSeriesBuilder> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::ListingValue || atom.metric_key != "value" {
            continue;
        }
        let Some(x) = dimension_value(atom, x_field) else {
            continue;
        };
        let Some(y) = dimension_value(atom, y_field) else {
            continue;
        };
        let series_key = facet_fields
            .iter()
            .filter_map(|field| {
                dimension_value(atom, field).map(|value| format!("{field}={value}"))
            })
            .collect::<Vec<_>>()
            .join(" / ");
        let series_key = if series_key.is_empty() {
            "Overall".to_string()
        } else {
            series_key
        };
        let series_label = facet_fields
            .iter()
            .filter_map(|field| dimension_value(atom, field))
            .collect::<Vec<_>>()
            .join(" / ");
        let series_label = if series_label.is_empty() {
            "Overall".to_string()
        } else {
            series_label
        };
        let mut result_reference = result_ref(atom);
        if let Some(n) = component_number(atom, "n") {
            result_reference.dimensions.push(ResultAtomDimension {
                key: "n".to_string(),
                value: format_number(n),
            });
        }
        if let Some(denominator) = component_number(atom, "denominator") {
            result_reference.dimensions.push(ResultAtomDimension {
                key: "denominator".to_string(),
                value: format_number(denominator),
            });
        }
        points_by_series
            .entry(series_key.clone())
            .or_insert_with(|| RawSeriesBuilder {
                key: series_key.clone(),
                label: series_label.clone(),
                style_key: None,
                style_label: None,
                points: Vec::new(),
            })
            .points
            .push(FigurePointV1 {
                x: FigureCoordinateValueV1::category(x),
                y: FigureCoordinateValueV1::category(y),
                value: atom_number(atom),
                interval: None,
                atom_id: Some(atom.atom_id.clone()),
                result_ref: Some(result_reference),
                box_summary: None,
            });
    }

    points_by_series
        .into_values()
        .map(|mut series| {
            series.points.sort_by(|left, right| {
                left.y
                    .display_value()
                    .cmp(&right.y.display_value())
                    .then_with(|| left.x.display_value().cmp(&right.x.display_value()))
            });
            FigureSeriesV1 {
                key: series.key,
                label: series.label,
                style_key: series.style_key,
                style_label: series.style_label,
                points: series.points,
            }
        })
        .collect()
}

fn categorical_x_order_from_series(series: &[FigureSeriesV1], fallback: &[String]) -> Vec<String> {
    if !fallback.is_empty() {
        return fallback.to_vec();
    }
    let mut values = series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| point.x.as_category().map(str::to_string))
        .collect::<Vec<_>>();
    values.sort_by(|left, right| compare_shift_level(left, right));
    values.dedup();
    values
}

fn categorical_y_order_from_series(series: &[FigureSeriesV1]) -> Vec<String> {
    let mut values = series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| point.y.as_category().map(str::to_string))
        .collect::<Vec<_>>();
    values.sort_by(|left, right| compare_shift_level(left, right));
    values.dedup();
    values
}

fn compare_shift_level(left: &str, right: &str) -> std::cmp::Ordering {
    match (shift_level_number(left), shift_level_number(right)) {
        (Some(left), Some(right)) => left
            .partial_cmp(&right)
            .unwrap_or(std::cmp::Ordering::Equal),
        _ => left.cmp(right),
    }
}

fn shift_level_number(value: &str) -> Option<f64> {
    let digits = value
        .chars()
        .filter(|character| character.is_ascii_digit() || *character == '.' || *character == '-')
        .collect::<String>();
    if digits.is_empty() {
        None
    } else {
        digits.parse::<f64>().ok()
    }
}

fn swimmer_subject_order(series: &[FigureSeriesV1]) -> Vec<String> {
    let mut by_subject: BTreeMap<String, f64> = BTreeMap::new();
    for point in series.iter().flat_map(|series| series.points.iter()) {
        let Some(subject) = point.y.as_category() else {
            continue;
        };
        let end = point.x.as_number().unwrap_or(0.0);
        let duration = point
            .interval
            .as_ref()
            .filter(|interval| interval.axis == FigureIntervalAxisV1::X)
            .map(|interval| interval.high - interval.low)
            .unwrap_or(end);
        by_subject
            .entry(subject.to_string())
            .and_modify(|current| *current = current.max(duration))
            .or_insert(duration);
    }
    let mut values = by_subject.into_iter().collect::<Vec<_>>();
    values.sort_by(|left, right| {
        right
            .1
            .partial_cmp(&left.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    values.into_iter().map(|(subject, _)| subject).collect()
}

fn build_facets(facet_fields: &[String], series: &[FigureSeriesV1]) -> Vec<FigureFacetV1> {
    if facet_fields.is_empty() {
        return Vec::new();
    }
    let mut facets: BTreeMap<String, FigureFacetV1> = BTreeMap::new();
    for point in series.iter().flat_map(|series| series.points.iter()) {
        let Some(reference) = &point.result_ref else {
            continue;
        };
        let dimensions = facet_fields
            .iter()
            .filter_map(|field| {
                reference
                    .dimensions
                    .iter()
                    .find(|dimension| dimension.key == *field)
                    .cloned()
            })
            .collect::<Vec<_>>();
        if dimensions.len() != facet_fields.len() {
            continue;
        }
        let key = dimensions
            .iter()
            .map(|dimension| format!("{}={}", dimension.key, dimension.value))
            .collect::<Vec<_>>()
            .join("|");
        let label = if dimensions.len() == 1 {
            dimensions[0].value.clone()
        } else {
            dimensions
                .iter()
                .map(|dimension| format!("{}: {}", dimension.key, dimension.value))
                .collect::<Vec<_>>()
                .join(" / ")
        };
        facets.entry(key.clone()).or_insert(FigureFacetV1 {
            key,
            label,
            dimensions,
        });
    }
    facets.into_values().collect()
}

fn build_panels(
    request: &BindFigureRequest,
    series: &[FigureSeriesV1],
    is_km: bool,
    is_forest: bool,
    point_metric: &str,
    layers: &[FigureLayerV1],
) -> Vec<FigurePanelV1> {
    if is_km {
        return build_km_risk_table_panel(request, series);
    }
    if is_forest {
        return build_forest_data_table_panel(request, series, point_metric, layers);
    }
    Vec::new()
}

fn build_km_risk_table_panel(
    request: &BindFigureRequest,
    series: &[FigureSeriesV1],
) -> Vec<FigurePanelV1> {
    let has_risk_panel = request
        .canonical
        .render_spec
        .panels
        .iter()
        .any(|panel| panel.kind == "risk_table")
        || request
            .canonical
            .render_spec
            .layers
            .iter()
            .any(|layer| layer.geom == "risk_table");
    if !has_risk_panel {
        return Vec::new();
    }
    let mut columns = request
        .result_bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .filter(|atom| atom.metric_key == "risk_table_n")
        .filter_map(|atom| dimension_value(atom, "time"))
        .collect::<Vec<_>>();
    columns.sort_by(|left, right| compare_numeric_strings(left, right));
    columns.dedup();
    if columns.is_empty() {
        return Vec::new();
    }
    let series_field = request.canonical.render_spec.series.as_deref().or(request
        .canonical
        .render_spec
        .color
        .as_deref());
    let mut cells_by_row: BTreeMap<String, BTreeMap<String, FigurePanelCellV1>> = BTreeMap::new();
    for atom in request
        .result_bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .filter(|atom| atom.metric_key == "risk_table_n")
    {
        let Some(column_key) = dimension_value(atom, "time") else {
            continue;
        };
        let row_key = series_field
            .and_then(|field| dimension_value(atom, field))
            .unwrap_or_else(|| "Overall".to_string());
        let text = match atom.value {
            AtomValue::Number(value) if value.is_finite() => format!("{}", value as usize),
            _ => String::new(),
        };
        cells_by_row.entry(row_key).or_default().insert(
            column_key.clone(),
            FigurePanelCellV1 {
                column_key,
                text,
                atom_id: Some(atom.atom_id.clone()),
                result_ref: Some(result_ref(atom)),
            },
        );
    }
    let mut rows = series
        .iter()
        .filter_map(|series| {
            let cells_by_column = cells_by_row.get(&series.key)?;
            Some(FigurePanelRowV1 {
                key: series.key.clone(),
                label: series.label.clone(),
                row_kind: None,
                indent_level: None,
                cells: columns
                    .iter()
                    .map(|column| {
                        cells_by_column
                            .get(column)
                            .cloned()
                            .unwrap_or_else(|| FigurePanelCellV1 {
                                column_key: column.clone(),
                                text: String::new(),
                                atom_id: None,
                                result_ref: None,
                            })
                    })
                    .collect(),
            })
        })
        .collect::<Vec<_>>();
    if rows.len() > 1 {
        let overall_cells = columns
            .iter()
            .map(|column| {
                let total = rows
                    .iter()
                    .filter_map(|row| row.cells.iter().find(|cell| &cell.column_key == column))
                    .filter_map(|cell| cell.text.parse::<usize>().ok())
                    .sum::<usize>();
                FigurePanelCellV1 {
                    column_key: column.clone(),
                    text: total.to_string(),
                    atom_id: None,
                    result_ref: None,
                }
            })
            .collect();
        rows.push(FigurePanelRowV1 {
            key: "Overall".to_string(),
            label: "Overall".to_string(),
            row_kind: None,
            indent_level: None,
            cells: overall_cells,
        });
    }
    vec![FigurePanelV1 {
        panel_id: "risk_table".to_string(),
        kind: "risk_table".to_string(),
        title: "Number at risk".to_string(),
        region: Some("bottom_table".to_string()),
        placement: Some("bottom".to_string()),
        columns: columns
            .into_iter()
            .map(|value| FigurePanelColumnV1 {
                key: value.clone(),
                label: value,
            })
            .collect(),
        rows,
    }]
}

fn build_forest_data_table_panel(
    request: &BindFigureRequest,
    series: &[FigureSeriesV1],
    point_metric: &str,
    layers: &[FigureLayerV1],
) -> Vec<FigurePanelV1> {
    let rows = series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| point.y.as_category().map(str::to_string))
        .fold(Vec::<String>::new(), |mut rows, row| {
            if !rows.iter().any(|existing| existing == &row) {
                rows.push(row);
            }
            rows
        });
    if rows.is_empty() {
        return Vec::new();
    }

    let interval_metric = interval_metric_for_forest(layers, point_metric);
    let mut cells_by_row: BTreeMap<String, BTreeMap<String, FigurePanelCellV1>> = BTreeMap::new();
    let mut metadata_by_row: BTreeMap<String, ForestRowMetadata> = BTreeMap::new();
    for row in &rows {
        cells_by_row
            .entry(row.clone())
            .or_default()
            .insert("label".to_string(), panel_cell("label", row, None));
    }

    for atom in request
        .result_bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .filter(|atom| {
            matches!(
                atom.result_family,
                ResultFamilyKind::Inference | ResultFamilyKind::ModelEstimate
            )
        })
    {
        if atom.result_family == ResultFamilyKind::ModelEstimate
            && dimension_value(atom, "model_term").as_deref() == Some("Intercept")
        {
            continue;
        }
        let row_key = dimension_value(atom, "model_term")
            .or_else(|| dimension_value(atom, "comparison_id"))
            .or_else(|| {
                dimension_value(
                    atom,
                    request.canonical.render_spec.x.as_deref().unwrap_or(""),
                )
            })
            .unwrap_or_else(|| atom.semantic_unit_id.clone());
        if !rows.iter().any(|row| row == &row_key) {
            continue;
        }
        metadata_by_row
            .entry(row_key.clone())
            .or_insert_with(|| forest_row_metadata(atom, &row_key));
        match atom.metric_key.as_str() {
            metric if metric == point_metric => {
                if let AtomValue::Number(value) = atom.value {
                    if value.is_finite() {
                        cells_by_row.entry(row_key).or_default().insert(
                            "estimate".to_string(),
                            panel_cell("estimate", &format_number(value), Some(atom)),
                        );
                    }
                }
            }
            metric if metric == interval_metric => {
                if let (Some(low), Some(high)) = (
                    component_number(atom, "lower"),
                    component_number(atom, "upper"),
                ) {
                    cells_by_row.entry(row_key).or_default().insert(
                        "ci".to_string(),
                        panel_cell(
                            "ci",
                            &format!("({}, {})", format_number(low), format_number(high)),
                            Some(atom),
                        ),
                    );
                }
            }
            "p_value" => {
                if let AtomValue::Number(value) = atom.value {
                    cells_by_row.entry(row_key).or_default().insert(
                        "p_value".to_string(),
                        panel_cell("p_value", &format_p_value(value), Some(atom)),
                    );
                }
            }
            "n" | "n_reference" | "n_comparator" => {
                if let AtomValue::Number(value) = atom.value {
                    if value.is_finite() {
                        cells_by_row.entry(row_key).or_default().insert(
                            atom.metric_key.clone(),
                            panel_cell(&atom.metric_key, &format_integer(value), Some(atom)),
                        );
                    }
                }
            }
            "p_interaction" => {
                if let AtomValue::Number(value) = atom.value {
                    cells_by_row.entry(row_key).or_default().insert(
                        "p_interaction".to_string(),
                        panel_cell("p_interaction", &format_p_value(value), Some(atom)),
                    );
                }
            }
            _ => {}
        }
    }

    let estimate_label = if point_metric == "odds_ratio" {
        "OR"
    } else {
        "Estimate"
    };
    let ci_label = if point_metric == "odds_ratio" {
        "OR 95% CI"
    } else {
        "95% CI"
    };
    let has_p_value = cells_by_row.values().any(|cells| {
        cells
            .get("p_value")
            .is_some_and(|cell| !cell.text.is_empty())
    });
    let has_n = cells_by_row
        .values()
        .any(|cells| cells.get("n").is_some_and(|cell| !cell.text.is_empty()));
    let mut columns = vec![FigurePanelColumnV1 {
        key: "label".to_string(),
        label: if metadata_by_row
            .values()
            .any(|metadata| metadata.subgroup_var.is_some())
        {
            "Subgroup".to_string()
        } else {
            "Term".to_string()
        },
    }];
    if has_n {
        columns.push(FigurePanelColumnV1 {
            key: "n".to_string(),
            label: "N".to_string(),
        });
    }
    columns.extend([
        FigurePanelColumnV1 {
            key: "estimate".to_string(),
            label: estimate_label.to_string(),
        },
        FigurePanelColumnV1 {
            key: "ci".to_string(),
            label: ci_label.to_string(),
        },
    ]);
    if has_p_value {
        columns.push(FigurePanelColumnV1 {
            key: "p_value".to_string(),
            label: "P Value".to_string(),
        });
    }
    let has_p_interaction = cells_by_row.values().any(|cells| {
        cells
            .get("p_interaction")
            .is_some_and(|cell| !cell.text.is_empty())
    });
    let interaction_cells_by_row = cells_by_row
        .iter()
        .filter_map(|(row, cells)| {
            cells
                .get("p_interaction")
                .cloned()
                .map(|cell| (row.clone(), cell))
        })
        .collect::<BTreeMap<_, _>>();
    let panel_rows = build_forest_panel_rows(rows, &mut cells_by_row, &metadata_by_row, &columns);

    let mut panels = vec![FigurePanelV1 {
        panel_id: "forest_left_table".to_string(),
        kind: "data_table".to_string(),
        title: String::new(),
        region: Some("left_table".to_string()),
        placement: Some("left".to_string()),
        columns,
        rows: panel_rows,
    }];
    if has_p_interaction {
        let right_rows = panels[0]
            .rows
            .iter()
            .map(|row| {
                let interaction_key = if row.row_kind.as_deref() == Some("section") {
                    metadata_by_row
                        .values()
                        .find(|metadata| metadata.section_key.as_deref() == Some(row.key.as_str()))
                        .and_then(|metadata| {
                            interaction_cells_by_row.get(&metadata.row_key).cloned()
                        })
                } else {
                    interaction_cells_by_row.get(&row.key).cloned()
                };
                let cell = interaction_key.unwrap_or_else(|| panel_cell("p_interaction", "", None));
                FigurePanelRowV1 {
                    key: row.key.clone(),
                    label: row.label.clone(),
                    row_kind: row.row_kind.clone(),
                    indent_level: row.indent_level,
                    cells: vec![cell],
                }
            })
            .collect::<Vec<_>>();
        panels.push(FigurePanelV1 {
            panel_id: "forest_right_interaction_table".to_string(),
            kind: "data_table".to_string(),
            title: String::new(),
            region: Some("right_table".to_string()),
            placement: Some("right".to_string()),
            columns: vec![FigurePanelColumnV1 {
                key: "p_interaction".to_string(),
                label: "Interaction P".to_string(),
            }],
            rows: right_rows,
        });
    }
    panels
}

#[derive(Debug, Clone)]
struct ForestRowMetadata {
    row_key: String,
    section_key: Option<String>,
    subgroup_var: Option<String>,
    subgroup_level: Option<String>,
}

fn forest_row_metadata(atom: &ResultAtom, row_key: &str) -> ForestRowMetadata {
    let subgroup_var = dimension_value(atom, "subgroup_var");
    let subgroup_level = dimension_value(atom, "subgroup_level")
        .or_else(|| dimension_value(atom, "subgroup"))
        .filter(|value| !value.eq_ignore_ascii_case("overall"));
    let section_key = subgroup_var
        .as_ref()
        .map(|value| format!("section:{value}"));
    ForestRowMetadata {
        row_key: row_key.to_string(),
        section_key,
        subgroup_var,
        subgroup_level,
    }
}

fn build_forest_panel_rows(
    rows: Vec<String>,
    cells_by_row: &mut BTreeMap<String, BTreeMap<String, FigurePanelCellV1>>,
    metadata_by_row: &BTreeMap<String, ForestRowMetadata>,
    columns: &[FigurePanelColumnV1],
) -> Vec<FigurePanelRowV1> {
    let mut output = Vec::new();
    let mut emitted_sections = BTreeSet::new();
    for row in rows {
        let metadata = metadata_by_row.get(&row);
        if let Some(section_key) = metadata.and_then(|metadata| metadata.section_key.as_ref()) {
            if emitted_sections.insert(section_key.clone()) {
                let label = metadata
                    .and_then(|metadata| metadata.subgroup_var.clone())
                    .unwrap_or_else(|| section_key.trim_start_matches("section:").to_string());
                output.push(FigurePanelRowV1 {
                    key: section_key.clone(),
                    label: label.clone(),
                    row_kind: Some("section".to_string()),
                    indent_level: Some(0),
                    cells: columns
                        .iter()
                        .map(|column| {
                            if column.key == "label" {
                                panel_cell("label", &label, None)
                            } else {
                                panel_cell(&column.key, "", None)
                            }
                        })
                        .collect(),
                });
            }
        }
        let cells = cells_by_row.remove(&row).unwrap_or_default();
        output.push(FigurePanelRowV1 {
            key: row.clone(),
            label: row.clone(),
            row_kind: Some("data".to_string()),
            indent_level: metadata
                .and_then(|metadata| metadata.section_key.as_ref())
                .map(|_| 1),
            cells: columns
                .iter()
                .map(|column| {
                    if column.key == "label" {
                        let label = metadata
                            .and_then(|metadata| metadata.subgroup_level.as_deref())
                            .map(|level| forest_level_label(&row, level))
                            .unwrap_or_else(|| row.clone());
                        cells
                            .get("label")
                            .cloned()
                            .map(|mut cell| {
                                cell.text = label.clone();
                                cell
                            })
                            .unwrap_or_else(|| panel_cell("label", &label, None))
                    } else {
                        cells
                            .get(&column.key)
                            .cloned()
                            .unwrap_or_else(|| panel_cell(&column.key, "", None))
                    }
                })
                .collect(),
        });
    }
    output
}

fn forest_level_label(row_key: &str, subgroup_level: &str) -> String {
    row_key
        .strip_prefix(&format!("{subgroup_level}: "))
        .unwrap_or(row_key)
        .to_string()
}

fn panel_cell(column_key: &str, text: &str, atom: Option<&ResultAtom>) -> FigurePanelCellV1 {
    FigurePanelCellV1 {
        column_key: column_key.to_string(),
        text: text.to_string(),
        atom_id: atom.map(|atom| atom.atom_id.clone()),
        result_ref: atom.map(result_ref),
    }
}

fn exclude_overall_forest_rows(series: Vec<FigureSeriesV1>) -> Vec<FigureSeriesV1> {
    series
        .into_iter()
        .filter_map(|mut series| {
            series.points.retain(|point| {
                !point
                    .y
                    .as_category()
                    .is_some_and(|row| row.to_ascii_lowercase().starts_with("overall"))
            });
            (!series.points.is_empty()).then_some(series)
        })
        .collect()
}

fn format_integer(value: f64) -> String {
    format!("{}", value.round() as i64)
}

fn format_number(value: f64) -> String {
    if value.abs() >= 100.0 || value.abs() < 0.01 && value != 0.0 {
        format!("{value:.2e}")
    } else {
        format!("{value:.2}")
    }
}

fn format_p_value(value: f64) -> String {
    if value < 0.0001 {
        "<0.0001".to_string()
    } else {
        format!("{value:.4}")
    }
}

fn compare_numeric_strings(left: &str, right: &str) -> std::cmp::Ordering {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left), Ok(right)) => left
            .partial_cmp(&right)
            .unwrap_or(std::cmp::Ordering::Equal),
        _ => left.cmp(right),
    }
}

fn is_forest_pattern(pattern: Option<&str>) -> bool {
    matches!(
        pattern,
        Some("forest_plot_from_table")
            | Some("forest_plot_from_model")
            | Some("forest_plot_with_lm")
            | Some("forest_plot_with_logistic")
            | Some("forest_plot_with_cox")
    )
}

fn is_estimate_ci_pattern(pattern: Option<&str>) -> bool {
    pattern == Some("estimate_ci_plot")
}

fn forest_x_axis_scale(point_metric: &str) -> FigureAxisScaleV1 {
    match point_metric {
        "odds_ratio" | "hazard_ratio" | "risk_ratio" => FigureAxisScaleV1::Log,
        _ => FigureAxisScaleV1::Linear,
    }
}

fn figure_layers(layers: &[FigureLayerSpec]) -> Vec<FigureLayerV1> {
    layers
        .iter()
        .map(|layer| FigureLayerV1 {
            geom: layer.geom.clone(),
            stat: layer.stat.clone(),
            x: layer.x.clone(),
            y: layer.y.clone(),
        })
        .collect()
}

fn reference_lines(layers: &[FigureLayerV1]) -> Vec<FigureReferenceLineV1> {
    layers
        .iter()
        .filter_map(|layer| match layer.geom.as_str() {
            "hline" => layer
                .y
                .as_deref()
                .or(layer.stat.as_deref())
                .and_then(parse_finite_number)
                .map(|value| FigureReferenceLineV1 {
                    axis: FigureIntervalAxisV1::Y,
                    value,
                    label: None,
                }),
            "vline" => layer
                .x
                .as_deref()
                .or(layer.stat.as_deref())
                .and_then(parse_finite_number)
                .map(|value| FigureReferenceLineV1 {
                    axis: FigureIntervalAxisV1::X,
                    value,
                    label: None,
                }),
            _ => None,
        })
        .collect()
}

fn bland_altman_reference_lines(bundles: &[ResultAtomBundle]) -> Vec<FigureReferenceLineV1> {
    let mut lines = Vec::new();
    for metric in ["loa_upper", "bias", "loa_lower"] {
        let Some(value) = bundles
            .iter()
            .flat_map(|bundle| bundle.atoms.iter())
            .find(|atom| atom.metric_key == metric)
            .and_then(atom_number)
        else {
            continue;
        };
        let label = match metric {
            "bias" => "Mean diff",
            "loa_upper" => "Upper LoA",
            "loa_lower" => "Lower LoA",
            _ => metric,
        };
        lines.push(FigureReferenceLineV1 {
            axis: FigureIntervalAxisV1::Y,
            value,
            label: Some(label.to_string()),
        });
    }
    lines
}

fn parse_finite_number(value: &str) -> Option<f64> {
    value.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn bind_summary_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    series_field: Option<&str>,
    x_order: &[String],
    x_scale: FigureAxisScaleV1,
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, BTreeMap<String, FigurePointV1>> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::Descriptive {
            continue;
        }

        let Some(x) = dimension_value(atom, x_field) else {
            continue;
        };
        let series_key = series_field
            .and_then(|field| dimension_value(atom, field))
            .unwrap_or_else(|| "Overall".to_string());
        let point = points
            .entry(series_key)
            .or_default()
            .entry(x.clone())
            .or_insert_with(|| FigurePointV1 {
                x: coordinate_for_axis(&x, x_scale),
                y: FigureCoordinateValueV1::number(f64::NAN),
                value: None,
                interval: None,
                atom_id: None,
                result_ref: None,
                box_summary: None,
            });

        match atom.metric_key.as_str() {
            "mean" => {
                if let AtomValue::Number(value) = atom.value {
                    if value.is_finite() {
                        point.y = FigureCoordinateValueV1::number(value);
                        point.atom_id = Some(atom.atom_id.clone());
                        point.result_ref = Some(result_ref(atom));
                    }
                }
            }
            "ci95" => {
                let lower = component_number(atom, "lower");
                let upper = component_number(atom, "upper");
                if let (Some(low), Some(high)) = (lower, upper) {
                    point.interval = Some(FigureIntervalV1 {
                        axis: FigureIntervalAxisV1::Y,
                        low,
                        high,
                    });
                }
            }
            _ => {}
        }
    }

    points
        .into_iter()
        .filter_map(|(key, by_x)| {
            let mut series_points = by_x
                .into_values()
                .filter(|point| point.y.as_number().is_some())
                .collect::<Vec<_>>();
            series_points
                .sort_by(|left, right| compare_points_by_x(&left.x, &right.x, x_order, x_scale));
            (!series_points.is_empty()).then(|| FigureSeriesV1 {
                key: key.clone(),
                label: key,
                style_key: None,
                style_label: None,
                points: series_points,
            })
        })
        .collect()
}

fn bind_km_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    series_field: Option<&str>,
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, Vec<FigurePointV1>> = BTreeMap::new();
    let mut intervals: BTreeMap<String, Vec<(f64, FigureIntervalV1)>> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.metric_key != "survival"
            && atom.metric_key != "censor"
            && atom.metric_key != "survival_ci95"
        {
            continue;
        }
        let Some(time) = dimension_value(atom, "time").or_else(|| dimension_value(atom, x_field))
        else {
            continue;
        };
        let Some(time) = time.parse::<f64>().ok().filter(|value| value.is_finite()) else {
            continue;
        };
        let series_key = series_field
            .and_then(|field| dimension_value(atom, field))
            .unwrap_or_else(|| "Overall".to_string());

        if atom.metric_key == "survival_ci95" {
            let lower = component_number(atom, "lower");
            let upper = component_number(atom, "upper");
            if let (Some(low), Some(high)) = (lower, upper) {
                intervals.entry(series_key).or_default().push((
                    time,
                    FigureIntervalV1 {
                        axis: FigureIntervalAxisV1::Y,
                        low,
                        high,
                    },
                ));
            }
            continue;
        }

        let AtomValue::Number(value) = atom.value else {
            continue;
        };
        if !value.is_finite() {
            continue;
        }
        points.entry(series_key).or_default().push(FigurePointV1 {
            x: FigureCoordinateValueV1::number(time),
            y: FigureCoordinateValueV1::number(value),
            value: None,
            interval: None,
            atom_id: Some(atom.atom_id.clone()),
            result_ref: Some(result_ref(atom)),
            box_summary: None,
        });
    }

    points
        .into_iter()
        .filter_map(|(key, mut series_points)| {
            if let Some(series_intervals) = intervals.get(&key) {
                for point in &mut series_points {
                    if point
                        .result_ref
                        .as_ref()
                        .map(|reference| reference.metric_key.as_str())
                        == Some("survival")
                    {
                        if let Some(time) = point.x.as_number() {
                            point.interval = series_intervals
                                .iter()
                                .find(|(interval_time, _)| (*interval_time - time).abs() < 1e-9)
                                .map(|(_, interval)| interval.clone());
                        }
                    }
                }
            }
            series_points.sort_by(|left, right| {
                let left_metric = left
                    .result_ref
                    .as_ref()
                    .map(|reference| reference.metric_key.as_str())
                    .unwrap_or_default();
                let right_metric = right
                    .result_ref
                    .as_ref()
                    .map(|reference| reference.metric_key.as_str())
                    .unwrap_or_default();
                left.x
                    .as_number()
                    .partial_cmp(&right.x.as_number())
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| left_metric.cmp(right_metric))
            });
            (!series_points.is_empty()).then(|| FigureSeriesV1 {
                key: key.clone(),
                label: key,
                style_key: None,
                style_label: None,
                points: series_points,
            })
        })
        .collect()
}

fn bind_box_summary_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    series_field: Option<&str>,
    x_order: &[String],
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, BTreeMap<String, BoxPointBuilder>> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::Descriptive {
            continue;
        }
        let Some(x) = dimension_value(atom, x_field) else {
            continue;
        };
        let series_key = series_field
            .and_then(|field| dimension_value(atom, field))
            .unwrap_or_else(|| "Overall".to_string());
        let point = points
            .entry(series_key)
            .or_default()
            .entry(x.clone())
            .or_insert_with(|| BoxPointBuilder {
                x,
                median: None,
                q1: None,
                q3: None,
                whisker_low: None,
                whisker_high: None,
                outliers: Vec::new(),
                atom_id: None,
                result_ref: None,
            });
        match atom.metric_key.as_str() {
            "median" => {
                if let AtomValue::Number(value) = atom.value {
                    point.median = Some(value);
                    point.atom_id = Some(atom.atom_id.clone());
                    point.result_ref = Some(result_ref(atom));
                }
            }
            "q1" => {
                if let AtomValue::Number(value) = atom.value {
                    point.q1 = Some(value);
                }
            }
            "q3" => {
                if let AtomValue::Number(value) = atom.value {
                    point.q3 = Some(value);
                }
            }
            "whisker_low" => {
                if let AtomValue::Number(value) = atom.value {
                    point.whisker_low = Some(value);
                }
            }
            "whisker_high" => {
                if let AtomValue::Number(value) = atom.value {
                    point.whisker_high = Some(value);
                }
            }
            "outlier" => {
                if let AtomValue::Number(value) = atom.value {
                    point.outliers.push(value);
                }
            }
            _ => {}
        }
    }

    points
        .into_iter()
        .filter_map(|(key, by_x)| {
            let mut series_points = by_x
                .into_values()
                .filter_map(|point| {
                    let (Some(median), Some(q1), Some(q3)) = (point.median, point.q1, point.q3)
                    else {
                        return None;
                    };
                    Some(FigurePointV1 {
                        x: FigureCoordinateValueV1::category(point.x),
                        y: FigureCoordinateValueV1::number(median),
                        value: None,
                        interval: None,
                        atom_id: point.atom_id,
                        result_ref: point.result_ref,
                        box_summary: Some(FigureBoxSummaryV1 {
                            median,
                            q1,
                            q3,
                            whisker_low: point.whisker_low,
                            whisker_high: point.whisker_high,
                            outliers: point.outliers,
                        }),
                    })
                })
                .collect::<Vec<_>>();
            series_points.sort_by(|left, right| {
                compare_by_x_order(&left.x.display_value(), &right.x.display_value(), x_order)
            });
            (!series_points.is_empty()).then(|| FigureSeriesV1 {
                key: key.clone(),
                label: key,
                style_key: None,
                style_label: None,
                points: series_points,
            })
        })
        .collect()
}

fn bind_box_jitter_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    series_field: Option<&str>,
    color_field: Option<&str>,
    x_order: &[String],
    x_scale: FigureAxisScaleV1,
) -> Vec<FigureSeriesV1> {
    let mut series = bind_box_summary_atoms_to_series(bundles, x_field, series_field, x_order);
    let raw_series = bind_identity_atoms_to_series(
        bundles,
        x_field,
        series_field,
        color_field,
        x_order,
        x_scale,
    );
    for raw in raw_series {
        if let Some(existing) = series.iter_mut().find(|candidate| candidate.key == raw.key) {
            existing.points.extend(raw.points);
            existing.style_key = existing.style_key.clone().or(raw.style_key);
            existing.style_label = existing.style_label.clone().or(raw.style_label);
        } else {
            series.push(raw);
        }
    }
    for item in &mut series {
        item.points.sort_by(|left, right| {
            let left_box = left.box_summary.is_some();
            let right_box = right.box_summary.is_some();
            compare_points_by_x(&left.x, &right.x, x_order, x_scale)
                .then_with(|| right_box.cmp(&left_box))
        });
    }
    series
}

fn bind_spaghetti_mean_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    mean_series_field: Option<&str>,
    color_field: Option<&str>,
    x_order: &[String],
    x_scale: FigureAxisScaleV1,
) -> Vec<FigureSeriesV1> {
    let mut raw_series = bind_identity_atoms_to_series(
        bundles,
        x_field,
        Some("USUBJID"),
        color_field.or(mean_series_field),
        x_order,
        x_scale,
    )
    .into_iter()
    .map(|mut series| {
        series.key = format!("__individual__:{}", series.key);
        series
    })
    .collect::<Vec<_>>();
    let mut mean_series = bind_summary_atoms_to_series(
        bundles,
        x_field,
        mean_series_field.or(color_field),
        x_order,
        x_scale,
    );
    raw_series.append(&mut mean_series);
    raw_series
}

fn bind_identity_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    series_field: Option<&str>,
    color_field: Option<&str>,
    x_order: &[String],
    x_scale: FigureAxisScaleV1,
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, RawSeriesBuilder> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::ListingValue || atom.metric_key != "value" {
            continue;
        }

        let Some(x) = dimension_value(atom, x_field) else {
            continue;
        };
        let Some(y) = atom_number(atom) else {
            continue;
        };
        let series_value = series_field
            .and_then(|field| dimension_value(atom, field))
            .or_else(|| dimension_value(atom, "FIGURE_SERIES"));
        let style_key = color_field
            .and_then(|field| dimension_value(atom, field))
            .or_else(|| dimension_value(atom, "FIGURE_STYLE"));
        let series_key = series_value
            .clone()
            .or_else(|| style_key.clone())
            .unwrap_or_else(|| "Overall".to_string());
        let label = series_key.clone();
        let style_label = style_key
            .clone()
            .or_else(|| series_value.clone().filter(|value| value != &series_key));

        points
            .entry(series_key.clone())
            .or_insert_with(|| RawSeriesBuilder {
                key: series_key,
                label,
                style_key,
                style_label,
                points: Vec::new(),
            })
            .points
            .push(FigurePointV1 {
                x: coordinate_for_axis(&x, x_scale),
                y: FigureCoordinateValueV1::number(y),
                value: None,
                interval: interval_from_atom(atom),
                atom_id: Some(atom.atom_id.clone()),
                result_ref: Some(result_ref(atom)),
                box_summary: None,
            });
    }

    points
        .into_values()
        .filter_map(|mut series| {
            series
                .points
                .sort_by(|left, right| compare_points_by_x(&left.x, &right.x, x_order, x_scale));
            (!series.points.is_empty()).then(|| FigureSeriesV1 {
                key: series.key,
                label: series.label,
                style_key: series.style_key,
                style_label: series.style_label,
                points: series.points,
            })
        })
        .collect()
}

fn waterfall_x_order(
    series: &[FigureSeriesV1],
    sort: Option<&crate::render_spec::FigureSortSpec>,
    fallback_order: &[String],
) -> Vec<String> {
    let mut values = series
        .iter()
        .flat_map(|series| {
            series.points.iter().filter_map(|point| {
                Some((point.x.as_category()?.to_string(), point.y.as_number()?))
            })
        })
        .collect::<Vec<_>>();
    if values.is_empty() {
        return fallback_order.to_vec();
    }
    values.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    let direction = sort
        .filter(|sort| matches!(sort.field.as_str(), "y" | "Y"))
        .map(|sort| sort.direction)
        .unwrap_or(FigureSortDirection::Ascending);
    if direction == FigureSortDirection::Descending {
        values.reverse();
    }
    let mut seen = BTreeSet::new();
    values
        .into_iter()
        .filter_map(|(x, _)| seen.insert(x.clone()).then_some(x))
        .collect()
}

fn sort_series_points_by_x_order(series: &mut [FigureSeriesV1], x_order: &[String]) {
    for item in series {
        item.points.sort_by(|left, right| {
            compare_by_x_order(&left.x.display_value(), &right.x.display_value(), x_order)
        });
    }
}

fn sort_waterfall_series_by_response(series: &mut [FigureSeriesV1]) {
    series.sort_by(|left, right| {
        response_rank(left.style_key.as_deref().unwrap_or(&left.key))
            .cmp(&response_rank(
                right.style_key.as_deref().unwrap_or(&right.key),
            ))
            .then_with(|| left.label.cmp(&right.label))
    });
}

fn response_rank(value: &str) -> usize {
    match value.to_ascii_uppercase().as_str() {
        "CR" => 0,
        "PR" => 1,
        "SD" => 2,
        "NON-CR/NON-PD" | "NON CR/NON PD" => 3,
        "PD" => 4,
        "NE" | "NOT EVALUABLE" => 5,
        "ORR" => 10,
        "DCR" => 11,
        _ => 99,
    }
}

fn bind_inference_atoms_to_series(
    bundles: &[ResultAtomBundle],
    row_field: &str,
    point_metric: &str,
    interval_metric: String,
    x_order: &[String],
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, FigurePointV1> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if !matches!(
            atom.result_family,
            ResultFamilyKind::Inference | ResultFamilyKind::ModelEstimate
        ) {
            continue;
        }
        if atom.result_family == ResultFamilyKind::ModelEstimate
            && dimension_value(atom, "model_term").as_deref() == Some("Intercept")
        {
            continue;
        }
        let x = dimension_value(atom, row_field)
            .or_else(|| dimension_value(atom, "comparison_id"))
            .or_else(|| dimension_value(atom, "model_term"))
            .unwrap_or_else(|| atom.semantic_unit_id.clone());
        let point = points.entry(x.clone()).or_insert_with(|| FigurePointV1 {
            x: FigureCoordinateValueV1::number(f64::NAN),
            y: FigureCoordinateValueV1::category(x),
            value: None,
            interval: None,
            atom_id: None,
            result_ref: None,
            box_summary: None,
        });
        if atom.metric_key == point_metric {
            if let AtomValue::Number(value) = atom.value {
                point.x = FigureCoordinateValueV1::number(value);
                point.atom_id = Some(atom.atom_id.clone());
                point.result_ref = Some(result_ref(atom));
            }
        } else if atom.metric_key == interval_metric {
            if let (Some(low), Some(high)) = (
                component_number(atom, "lower"),
                component_number(atom, "upper"),
            ) {
                point.interval = Some(FigureIntervalV1 {
                    axis: FigureIntervalAxisV1::X,
                    low,
                    high,
                });
            }
        } else {
            match atom.metric_key.as_str() {
                "estimate" if point_metric.is_empty() => {
                    if let AtomValue::Number(value) = atom.value {
                        point.x = FigureCoordinateValueV1::number(value);
                        point.atom_id = Some(atom.atom_id.clone());
                        point.result_ref = Some(result_ref(atom));
                    }
                }
                "ci95" if interval_metric.is_empty() => {
                    if let (Some(low), Some(high)) = (
                        component_number(atom, "lower"),
                        component_number(atom, "upper"),
                    ) {
                        point.interval = Some(FigureIntervalV1 {
                            axis: FigureIntervalAxisV1::X,
                            low,
                            high,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    let mut series_points = points
        .into_values()
        .filter(|point| point.x.as_number().is_some())
        .collect::<Vec<_>>();
    series_points.sort_by(|left, right| {
        compare_by_x_order(&left.y.display_value(), &right.y.display_value(), x_order)
    });
    (!series_points.is_empty())
        .then(|| FigureSeriesV1 {
            key: "Inference".to_string(),
            label: "Inference".to_string(),
            style_key: None,
            style_label: None,
            points: series_points,
        })
        .into_iter()
        .collect()
}

fn interval_metric_for_forest(layers: &[FigureLayerV1], point_metric: &str) -> String {
    layers
        .iter()
        .find(|layer| layer.geom == "errorbar")
        .and_then(|layer| layer.stat.clone())
        .unwrap_or_else(|| match point_metric {
            "odds_ratio" => "odds_ratio_ci95".to_string(),
            "hazard_ratio" => "hazard_ratio_ci95".to_string(),
            _ => "ci95".to_string(),
        })
}

fn bind_estimate_ci_model_atoms_to_series(
    bundles: &[ResultAtomBundle],
    x_field: &str,
    point_metric: &str,
    interval_metric: String,
    x_order: &[String],
    allow_model_term_fallback: bool,
) -> Vec<FigureSeriesV1> {
    let mut points: BTreeMap<String, FigurePointV1> = BTreeMap::new();
    for atom in bundles.iter().flat_map(|bundle| bundle.atoms.iter()) {
        if atom.result_family != ResultFamilyKind::ModelEstimate {
            continue;
        }
        let Some(x) = dimension_value(atom, x_field)
            .or_else(|| allow_model_term_fallback.then(|| dimension_value(atom, "model_term"))?)
        else {
            continue;
        };
        if x == "Intercept" {
            continue;
        }
        let point = points.entry(x.clone()).or_insert_with(|| FigurePointV1 {
            x: FigureCoordinateValueV1::category(x.clone()),
            y: FigureCoordinateValueV1::number(f64::NAN),
            value: None,
            interval: None,
            atom_id: None,
            result_ref: None,
            box_summary: None,
        });
        if atom.metric_key == point_metric {
            if let AtomValue::Number(value) = atom.value {
                point.y = FigureCoordinateValueV1::number(value);
                point.atom_id = Some(atom.atom_id.clone());
                point.result_ref = Some(result_ref(atom));
            }
        } else if atom.metric_key == interval_metric {
            if let (Some(low), Some(high)) = (
                component_number(atom, "lower"),
                component_number(atom, "upper"),
            ) {
                point.interval = Some(FigureIntervalV1 {
                    axis: FigureIntervalAxisV1::Y,
                    low,
                    high,
                });
            }
        }
    }
    let mut series_points = points
        .into_values()
        .filter(|point| point.y.as_number().is_some_and(|value| value.is_finite()))
        .collect::<Vec<_>>();
    series_points.sort_by(|left, right| {
        compare_by_x_order(&left.x.display_value(), &right.x.display_value(), x_order)
    });
    (!series_points.is_empty())
        .then(|| FigureSeriesV1 {
            key: "Estimate".to_string(),
            label: "Estimate".to_string(),
            style_key: None,
            style_label: None,
            points: series_points,
        })
        .into_iter()
        .collect()
}

fn interval_metric_for_estimate_ci(layers: &[FigureLayerV1], point_metric: &str) -> String {
    layers
        .iter()
        .find(|layer| layer.geom == "errorbar")
        .and_then(|layer| layer.stat.clone())
        .unwrap_or_else(|| match point_metric {
            "odds_ratio" => "odds_ratio_ci95".to_string(),
            "hazard_ratio" => "hazard_ratio_ci95".to_string(),
            _ => "ci95".to_string(),
        })
}

fn x_axis_order(request: &BindFigureRequest, x_field: &str) -> Vec<String> {
    if !request.x_order.is_empty() {
        return request.x_order.clone();
    }

    if let Some(order) = request
        .dataset_profiles
        .iter()
        .find(|profile| Some(profile.dataset_name.as_str()) == request.canonical.dataset.as_deref())
        .and_then(|profile| {
            profile
                .variables
                .iter()
                .find(|variable| variable.name == x_field)
        })
        .map(|variable| {
            let mut levels = variable.levels.clone();
            levels.sort_by_key(|level| level.order);
            levels
                .into_iter()
                .map(|level| level.value)
                .collect::<Vec<_>>()
        })
        .filter(|levels| !levels.is_empty())
    {
        return order;
    }

    let mut observed = BTreeSet::new();
    for atom in request
        .result_bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
    {
        if let Some(value) = dimension_value(atom, x_field) {
            observed.insert(value);
        }
    }
    observed.into_iter().collect()
}

fn infer_x_axis_scale(request: &BindFigureRequest, x_field: &str) -> FigureAxisScaleV1 {
    if let Some(variable) = variable_profile(request, x_field) {
        return if variable.levels.is_empty() {
            FigureAxisScaleV1::Linear
        } else {
            FigureAxisScaleV1::Categorical
        };
    }

    let observed = request
        .result_bundles
        .iter()
        .flat_map(|bundle| bundle.atoms.iter())
        .filter_map(|atom| dimension_value(atom, x_field))
        .collect::<Vec<_>>();
    if !observed.is_empty()
        && observed
            .iter()
            .all(|value| value.parse::<f64>().is_ok_and(f64::is_finite))
    {
        FigureAxisScaleV1::Linear
    } else {
        FigureAxisScaleV1::Categorical
    }
}

fn variable_profile<'a>(
    request: &'a BindFigureRequest,
    field: &str,
) -> Option<&'a VariableProfile> {
    request
        .dataset_profiles
        .iter()
        .find(|profile| Some(profile.dataset_name.as_str()) == request.canonical.dataset.as_deref())
        .and_then(|profile| {
            profile
                .variables
                .iter()
                .find(|variable| variable.name == field)
        })
}

fn coordinate_for_axis(value: &str, scale: FigureAxisScaleV1) -> FigureCoordinateValueV1 {
    match scale {
        FigureAxisScaleV1::Categorical => FigureCoordinateValueV1::category(value),
        FigureAxisScaleV1::Linear | FigureAxisScaleV1::Log => value
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .map(FigureCoordinateValueV1::number)
            .unwrap_or_else(|| FigureCoordinateValueV1::category(value)),
    }
}

fn compare_points_by_x(
    left: &FigureCoordinateValueV1,
    right: &FigureCoordinateValueV1,
    x_order: &[String],
    x_scale: FigureAxisScaleV1,
) -> std::cmp::Ordering {
    match x_scale {
        FigureAxisScaleV1::Categorical => {
            compare_by_x_order(&left.display_value(), &right.display_value(), x_order)
        }
        FigureAxisScaleV1::Linear | FigureAxisScaleV1::Log => left
            .as_number()
            .partial_cmp(&right.as_number())
            .unwrap_or(std::cmp::Ordering::Equal),
    }
}

fn compare_by_x_order(left: &str, right: &str, x_order: &[String]) -> std::cmp::Ordering {
    let left_index = x_order.iter().position(|value| value == left);
    let right_index = x_order.iter().position(|value| value == right);
    match (left_index, right_index) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => left.cmp(right),
    }
}

fn build_layer_render_plan(
    layers: &[FigureLayerV1],
    series: &[FigureSeriesV1],
    is_forest: bool,
    is_km: bool,
) -> FigureLayerRenderPlan {
    let layer_geoms = layers
        .iter()
        .map(|layer| layer.geom.as_str())
        .collect::<BTreeSet<_>>();
    let has_ci = series
        .iter()
        .any(|series| series.points.iter().any(|point| point.interval.is_some()));

    if is_forest {
        return FigureLayerRenderPlan {
            mean_line: false,
            mean_point: false,
            ci_band: false,
            ci_whisker: false,
            box_layer: false,
            bar_layer: false,
            grouped_bar_layer: false,
            stacked_bar_layer: false,
            swimmer_layer: false,
            forest_layer: true,
            step_layer: false,
            censor_layer: false,
            heatmap_layer: false,
            text_layer: false,
        };
    }
    if is_km {
        return FigureLayerRenderPlan {
            mean_line: false,
            mean_point: false,
            ci_band: has_ci && (layer_geoms.contains("ribbon") || layer_geoms.contains("band")),
            ci_whisker: false,
            box_layer: false,
            bar_layer: false,
            grouped_bar_layer: false,
            stacked_bar_layer: false,
            swimmer_layer: false,
            forest_layer: false,
            step_layer: layer_geoms.is_empty() || layer_geoms.contains("step"),
            censor_layer: layer_geoms.contains("censor"),
            heatmap_layer: false,
            text_layer: false,
        };
    }

    FigureLayerRenderPlan {
        mean_line: (layer_geoms.is_empty() || layer_geoms.contains("line"))
            && !layer_geoms.contains("tile"),
        mean_point: (layer_geoms.is_empty() || layer_geoms.contains("point"))
            && !layer_geoms.contains("tile"),
        ci_band: has_ci && layer_geoms.contains("ribbon"),
        ci_whisker: has_ci
            && (layer_geoms.contains("ribbon")
                || layer_geoms.contains("errorbar")
                || layer_geoms.contains("point")),
        box_layer: layer_geoms.contains("box"),
        bar_layer: layer_geoms.contains("bar"),
        grouped_bar_layer: layer_geoms.contains("grouped_bar"),
        stacked_bar_layer: layer_geoms.contains("stacked_bar"),
        swimmer_layer: layer_geoms.contains("segment"),
        forest_layer: false,
        step_layer: false,
        censor_layer: false,
        heatmap_layer: layer_geoms.contains("tile"),
        text_layer: layer_geoms.contains("text"),
    }
}

fn empty_series_diagnostic(pattern: Option<&str>, stat: Option<&str>) -> String {
    match (pattern, stat) {
        (Some("boxplot_by_group"), _) | (_, Some("box_summary")) => {
            "boxplot_by_group requires descriptive median/q1/q3 atoms from stats-summary; no complete box summaries were bound.".to_string()
        }
        (Some("forest_plot_from_table"), _)
        | (Some("forest_plot_from_model"), _)
        | (Some("forest_plot_with_lm"), _)
        | (Some("forest_plot_with_logistic"), _)
        | (_, Some("inference_ci")) => {
            "forest plot requires estimate/interval ResultAtomBundle atoms; no compatible result atoms were bound.".to_string()
        }
        (_, Some("identity")) => {
            "identity figure requires listing_value atoms from figure.identity; no raw observation points were bound.".to_string()
        }
        (Some("regression_fit_plot" | "smooth_fit_plot" | "dose_response_curve"), _)
        | (_, Some("regression_fit")) => {
            "fit plot requires listing_value atoms from figure.identity plus figure.regression_fit or spline.fit; no observed or fitted points were bound.".to_string()
        }
        (Some("km_curve"), _) | (_, Some("km_survival")) => {
            "km_curve requires survival.km ResultAtomBundle atoms; no KM survival points were bound.".to_string()
        }
        _ => "Figure artifact has no bound summary ResultAtomBundle points; run pipeline must execute stats before review.".to_string(),
    }
}

fn result_ref(atom: &ResultAtom) -> FigurePointResultRefV1 {
    FigurePointResultRefV1 {
        semantic_unit_id: atom.semantic_unit_id.clone(),
        metric_key: atom.metric_key.clone(),
        dimensions: atom.dimensions.clone(),
    }
}

struct BoxPointBuilder {
    x: String,
    median: Option<f64>,
    q1: Option<f64>,
    q3: Option<f64>,
    whisker_low: Option<f64>,
    whisker_high: Option<f64>,
    outliers: Vec<f64>,
    atom_id: Option<String>,
    result_ref: Option<FigurePointResultRefV1>,
}

fn dimension_value(atom: &ResultAtom, key: &str) -> Option<String> {
    atom.dimensions
        .iter()
        .find(|dimension| dimension.key == key)
        .map(|dimension| dimension.value.clone())
}

fn component_number(atom: &ResultAtom, key: &str) -> Option<f64> {
    atom.components
        .iter()
        .find(|component| component.key == key)
        .and_then(|component| match component.value {
            AtomValue::Number(value) if value.is_finite() => Some(value),
            _ => None,
        })
}

fn component_bool(atom: &ResultAtom, key: &str) -> Option<bool> {
    atom.components
        .iter()
        .find(|component| component.key == key)
        .and_then(|component| match &component.value {
            AtomValue::Bool(value) => Some(*value),
            AtomValue::Text(value) => Some(matches!(
                value.to_ascii_uppercase().as_str(),
                "Y" | "YES" | "TRUE" | "ONGOING"
            )),
            _ => None,
        })
}

fn interval_from_atom(atom: &ResultAtom) -> Option<FigureIntervalV1> {
    if atom.metric_key != "value" {
        return None;
    }
    let low = component_number(atom, "lower")?;
    let high = component_number(atom, "upper")?;
    Some(FigureIntervalV1 {
        axis: FigureIntervalAxisV1::Y,
        low,
        high,
    })
}

fn atom_number(atom: &ResultAtom) -> Option<f64> {
    match atom.value {
        AtomValue::Number(value) if value.is_finite() => Some(value),
        _ => None,
    }
}

fn compare_f64(left: Option<f64>, right: Option<f64>) -> std::cmp::Ordering {
    left.unwrap_or(0.0)
        .partial_cmp(&right.unwrap_or(0.0))
        .unwrap_or(std::cmp::Ordering::Equal)
}

struct RawSeriesBuilder {
    key: String,
    label: String,
    style_key: Option<String>,
    style_label: Option<String>,
    points: Vec<FigurePointV1>,
}

#[cfg(test)]
mod tests {
    use report_shared::{
        manifest_only_loading, AtomValue, ExecutionNode, ExecutionPlan, ExecutionScope,
        ResultAtomComponent, ResultAtomDimension,
    };

    use super::*;
    use crate::RenderSpec;

    #[test]
    fn binds_mean_profile_from_summary_atoms() {
        let artifact = bind_figure(BindFigureRequest {
            canonical: canonical_fixture(),
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "summary.mean_ci".to_string(),
                atoms: vec![
                    mean_atom("Drug A", "Week 12", -5.2),
                    ci_atom("Drug A", "Week 12", -5.8, -4.6),
                    mean_atom("Drug A", "Baseline", 0.0),
                    ci_atom("Drug A", "Baseline", -0.2, 0.2),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: vec![profile_fixture()],
            x_order: Vec::new(),
        })
        .expect("figure artifact");

        assert_eq!(artifact.contract_version, "figure_artifact.v1");
        assert_eq!(artifact.x.order, vec!["Baseline", "Week 4", "Week 12"]);
        assert_eq!(artifact.layer_plan.ci_band, true);
        assert_eq!(artifact.layer_plan.ci_whisker, true);
        assert_eq!(artifact.series[0].key, "Drug A");
        assert_eq!(
            artifact.series[0].points[0].x.as_category(),
            Some("Baseline")
        );
        assert_eq!(
            artifact.series[0].points[1].x.as_category(),
            Some("Week 12")
        );
        assert_eq!(
            artifact.series[0].points[1]
                .interval
                .as_ref()
                .map(|interval| (interval.axis, interval.low, interval.high)),
            Some((FigureIntervalAxisV1::Y, -5.8, -4.6))
        );
        assert_eq!(
            artifact.series[0].points[1].atom_id.as_deref(),
            Some("summary:Week 12:Drug A:mean")
        );
        assert_eq!(
            artifact.series[0].points[1]
                .result_ref
                .as_ref()
                .map(|result_ref| result_ref.metric_key.as_str()),
            Some("mean")
        );
    }

    #[test]
    fn binds_numeric_x_summary_profile_without_forest_branch() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-pk".to_string();
        canonical.semantic_pattern = Some("concentration_time_profile".to_string());
        canonical.dataset = Some("ADPK".to_string());
        canonical.population = Some("PKFL".to_string());
        canonical.render_spec.title = Some("Mean Concentration-Time Profile".to_string());
        canonical.render_spec.x = Some("TIME".to_string());
        canonical.render_spec.y = Some("AVAL".to_string());

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "summary.mean_ci".to_string(),
                atoms: vec![
                    mean_atom_for_x("TRT01A", "Drug A", "TIME", "4", 118.0),
                    ci_atom_for_x("TRT01A", "Drug A", "TIME", "4", 102.0, 134.0),
                    mean_atom_for_x("TRT01A", "Drug A", "TIME", "0.5", 28.0),
                    ci_atom_for_x("TRT01A", "Drug A", "TIME", "0.5", 20.0, 36.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADPK".to_string(),
                variables: vec![VariableProfile {
                    name: "TIME".to_string(),
                    label: Some("Nominal Time".to_string()),
                    role: Some("analysis".to_string()),
                    levels: Vec::new(),
                }],
            }],
            x_order: Vec::new(),
        })
        .expect("pk figure artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(artifact.y.scale, FigureAxisScaleV1::Linear);
        assert!(!artifact.layer_plan.forest_layer);
        assert_eq!(artifact.x.order, Vec::<String>::new());
        assert_eq!(artifact.series[0].points[0].x.as_number(), Some(0.5));
        assert_eq!(artifact.series[0].points[1].x.as_number(), Some(4.0));
        assert_eq!(
            artifact.series[0].points[1]
                .interval
                .as_ref()
                .map(|interval| interval.axis),
            Some(FigureIntervalAxisV1::Y)
        );
    }

    #[test]
    fn binds_identity_subject_profile_with_treatment_style() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-pk-raw".to_string();
        canonical.semantic_pattern = Some("concentration_time_profile".to_string());
        canonical.dataset = Some("ADPK".to_string());
        canonical.population = Some("PKFL".to_string());
        canonical.render_spec.stat = Some("identity".to_string());
        canonical.render_spec.x = Some("TIME".to_string());
        canonical.render_spec.y = Some("AVAL".to_string());
        canonical.render_spec.series = Some("USUBJID".to_string());
        canonical.render_spec.color = Some("TRT01A".to_string());
        canonical.render_spec.facet = vec!["USUBJID".to_string()];
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "line".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "point".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "figure.identity".to_string(),
                atoms: vec![
                    identity_atom("A01", "Drug A", "0", 0.0),
                    identity_atom("A01", "Drug A", "4", 120.0),
                    identity_atom("A02", "Drug A", "0", 0.0),
                    identity_atom("A02", "Drug A", "4", 116.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADPK".to_string(),
                variables: vec![VariableProfile {
                    name: "TIME".to_string(),
                    label: Some("Nominal Time".to_string()),
                    role: Some("analysis".to_string()),
                    levels: Vec::new(),
                }],
            }],
            x_order: Vec::new(),
        })
        .expect("raw pk figure artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(artifact.series.len(), 2);
        assert_eq!(artifact.series[0].key, "A01");
        assert_eq!(artifact.series[0].style_key.as_deref(), Some("Drug A"));
        assert_eq!(artifact.series[0].points[1].x.as_number(), Some(4.0));
        assert_eq!(artifact.series[0].points[1].y.as_number(), Some(120.0));
        assert!(artifact.series[0].points[1].interval.is_none());
        assert!(artifact.layer_plan.mean_line);
        assert!(!artifact.layer_plan.ci_whisker);
        assert_eq!(artifact.facets.len(), 2);
        assert_eq!(artifact.facets[0].label, "A01");
        assert_eq!(artifact.facets[1].dimensions[0].key, "USUBJID");
    }

    #[test]
    fn binds_spaghetti_mean_profile_from_identity_and_summary_atoms() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-pk-spaghetti-mean".to_string();
        canonical.semantic_pattern = Some("spaghetti_mean_profile".to_string());
        canonical.dataset = Some("ADPK".to_string());
        canonical.population = Some("PKFL".to_string());
        canonical.render_spec.stat = Some("identity_mean_ci".to_string());
        canonical.render_spec.x = Some("TIME".to_string());
        canonical.render_spec.y = Some("AVAL".to_string());
        canonical.render_spec.series = Some("TRT01A".to_string());
        canonical.render_spec.color = Some("TRT01A".to_string());

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![
                ResultAtomBundle {
                    plugin_key: "figure.identity".to_string(),
                    atoms: vec![
                        identity_atom("A01", "Drug A", "0", 0.0),
                        identity_atom("A01", "Drug A", "4", 120.0),
                        identity_atom("A02", "Drug A", "0", 0.0),
                        identity_atom("A02", "Drug A", "4", 116.0),
                    ],
                    diagnostics: Vec::new(),
                },
                ResultAtomBundle {
                    plugin_key: "summary.mean_ci".to_string(),
                    atoms: vec![
                        mean_atom_for_x("TRT01A", "Drug A", "TIME", "0", 0.0),
                        ci_atom_for_x("TRT01A", "Drug A", "TIME", "0", -0.1, 0.1),
                        mean_atom_for_x("TRT01A", "Drug A", "TIME", "4", 118.0),
                        ci_atom_for_x("TRT01A", "Drug A", "TIME", "4", 110.0, 126.0),
                    ],
                    diagnostics: Vec::new(),
                },
            ],
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADPK".to_string(),
                variables: vec![VariableProfile {
                    name: "TIME".to_string(),
                    label: Some("Nominal Time".to_string()),
                    role: Some("analysis".to_string()),
                    levels: Vec::new(),
                }],
            }],
            x_order: Vec::new(),
        })
        .expect("spaghetti mean artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(artifact.series.len(), 3);
        assert_eq!(artifact.series[0].key, "__individual__:A01");
        assert_eq!(artifact.series[0].style_key.as_deref(), Some("Drug A"));
        assert_eq!(artifact.series[2].key, "Drug A");
        assert_eq!(
            artifact.series[2].points[1]
                .interval
                .as_ref()
                .map(|interval| (interval.axis, interval.low, interval.high)),
            Some((FigureIntervalAxisV1::Y, 110.0, 126.0))
        );
        assert!(artifact.layer_plan.mean_line);
        assert!(artifact.layer_plan.mean_point);
        assert!(artifact.layer_plan.ci_band);
    }

    #[test]
    fn binds_regression_fit_plot_from_observed_and_fit_atoms() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-regression-fit".to_string();
        canonical.semantic_pattern = Some("regression_fit_plot".to_string());
        canonical.render_spec.stat = Some("regression_fit".to_string());
        canonical.render_spec.x = Some("BASE".to_string());
        canonical.render_spec.y = Some("CHG".to_string());
        canonical.render_spec.series = None;
        canonical.render_spec.color = None;

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "figure.regression_fit".to_string(),
                atoms: vec![
                    regression_atom("Observed", 10.0, -2.2, None),
                    regression_atom("Observed", 12.0, -2.8, None),
                    regression_atom("Fit", 10.0, -2.4, Some((-3.1, -1.7))),
                    regression_atom("Fit", 12.0, -2.7, Some((-3.2, -2.1))),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "BASE".to_string(),
                    label: Some("Baseline".to_string()),
                    role: Some("analysis".to_string()),
                    levels: Vec::new(),
                }],
            }],
            x_order: Vec::new(),
        })
        .expect("regression fit artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(
            artifact
                .series
                .iter()
                .map(|series| series.key.as_str())
                .collect::<Vec<_>>(),
            vec!["Fit", "Observed"]
        );
        assert!(artifact.layer_plan.mean_line);
        assert!(artifact.layer_plan.mean_point);
        assert!(artifact.layer_plan.ci_band);
        assert_eq!(artifact.series[0].points[0].x.as_number(), Some(10.0));
        assert_eq!(
            artifact.series[0].points[0]
                .interval
                .as_ref()
                .map(|interval| (interval.axis, interval.low, interval.high)),
            Some((FigureIntervalAxisV1::Y, -3.1, -1.7))
        );
        assert!(artifact.series[1].points[0].interval.is_none());
        assert!(artifact.diagnostics.is_empty());
    }

    #[test]
    fn binds_boxplot_contract_from_quantile_atoms() {
        let mut canonical = canonical_fixture();
        canonical.semantic_pattern = Some("boxplot_by_group".to_string());
        canonical.render_spec.stat = Some("box_summary".to_string());
        canonical.render_spec.x = Some("TRT01A".to_string());
        canonical.render_spec.y = Some("CHG".to_string());
        canonical.render_spec.series = None;
        canonical.render_spec.color = None;
        canonical.render_spec.layers = vec![FigureLayerSpec {
            geom: "box".to_string(),
            stat: None,
            x: None,
            y: None,
            color: None,
            series: None,
            linetype: None,
            shape: None,
            size: None,
            alpha: None,
            jitter: None,
        }];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "summary.median_q1q3".to_string(),
                atoms: vec![
                    quantile_atom("Drug A", "median", -3.0),
                    quantile_atom("Drug A", "q1", -4.0),
                    quantile_atom("Drug A", "q3", -2.0),
                    quantile_atom("Drug A", "whisker_low", -5.0),
                    quantile_atom("Drug A", "whisker_high", -1.0),
                    quantile_atom("Drug A", "outlier", -8.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: Vec::new(),
            x_order: vec!["Placebo".to_string(), "Drug A".to_string()],
        })
        .expect("boxplot artifact");

        assert!(artifact.layer_plan.box_layer);
        assert_eq!(artifact.series[0].points[0].x.as_category(), Some("Drug A"));
        assert_eq!(
            artifact.series[0].points[0]
                .box_summary
                .as_ref()
                .map(|summary| (
                    summary.median,
                    summary.q1,
                    summary.q3,
                    summary.whisker_low,
                    summary.whisker_high,
                    summary.outliers.clone(),
                )),
            Some((-3.0, -4.0, -2.0, Some(-5.0), Some(-1.0), vec![-8.0]))
        );
        assert!(artifact.diagnostics.is_empty());
    }

    #[test]
    fn binds_waterfall_identity_atoms_with_sorted_bars_and_reference_lines() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-waterfall".to_string();
        canonical.semantic_pattern = Some("waterfall_plot".to_string());
        canonical.dataset = Some("ADTUMOR".to_string());
        canonical.render_spec.stat = Some("identity".to_string());
        canonical.render_spec.x = Some("USUBJID".to_string());
        canonical.render_spec.y = Some("PCHG".to_string());
        canonical.render_spec.series = None;
        canonical.render_spec.color = Some("BOR".to_string());
        canonical.render_spec.sort = Some(crate::render_spec::FigureSortSpec {
            field: "y".to_string(),
            direction: FigureSortDirection::Ascending,
        });
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "bar".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "hline".to_string(),
                stat: None,
                x: None,
                y: Some("-30".to_string()),
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "hline".to_string(),
                stat: None,
                x: None,
                y: Some("20".to_string()),
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "figure.identity".to_string(),
                atoms: vec![
                    waterfall_atom("S01", "PR", -55.0),
                    waterfall_atom("S02", "SD", -12.0),
                    waterfall_atom("S03", "PD", 24.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: Vec::new(),
            x_order: Vec::new(),
        })
        .expect("waterfall artifact");

        assert!(artifact.layer_plan.bar_layer);
        assert!(!artifact.layer_plan.mean_line);
        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Categorical);
        assert_eq!(artifact.x.order, vec!["S01", "S02", "S03"]);
        assert_eq!(
            artifact
                .reference_lines
                .iter()
                .map(|line| (line.axis, line.value))
                .collect::<Vec<_>>(),
            vec![
                (FigureIntervalAxisV1::Y, -30.0),
                (FigureIntervalAxisV1::Y, 20.0)
            ]
        );
        assert_eq!(
            artifact
                .series
                .iter()
                .map(|series| series.style_key.as_deref().unwrap_or(&series.key))
                .collect::<Vec<_>>(),
            vec!["PR", "SD", "PD"]
        );
    }

    #[test]
    fn binds_spider_plot_as_subject_lines_with_response_thresholds() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-spider".to_string();
        canonical.semantic_pattern = Some("spider_plot".to_string());
        canonical.dataset = Some("ADTUMOR".to_string());
        canonical.render_spec.stat = Some("identity".to_string());
        canonical.render_spec.x = Some("ADY".to_string());
        canonical.render_spec.y = Some("PCHG".to_string());
        canonical.render_spec.series = Some("USUBJID".to_string());
        canonical.render_spec.color = Some("BOR".to_string());
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "line".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "point".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "hline".to_string(),
                stat: None,
                x: None,
                y: Some("-30".to_string()),
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "figure.identity".to_string(),
                atoms: vec![
                    tumor_profile_atom("S01", "PR", "0", 0.0),
                    tumor_profile_atom("S01", "PR", "42", -18.0),
                    tumor_profile_atom("S01", "PR", "84", -42.0),
                    tumor_profile_atom("S02", "PD", "0", 0.0),
                    tumor_profile_atom("S02", "PD", "42", 12.0),
                    tumor_profile_atom("S02", "PD", "84", 28.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADTUMOR".to_string(),
                variables: vec![VariableProfile {
                    name: "ADY".to_string(),
                    label: Some("Analysis Day".to_string()),
                    role: Some("analysis".to_string()),
                    levels: Vec::new(),
                }],
            }],
            x_order: Vec::new(),
        })
        .expect("spider artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert!(artifact.layer_plan.mean_line);
        assert!(artifact.layer_plan.mean_point);
        assert_eq!(artifact.reference_lines[0].value, -30.0);
        assert_eq!(artifact.series[0].key, "S01");
        assert_eq!(artifact.series[0].style_key.as_deref(), Some("PR"));
        assert_eq!(artifact.series[0].points[2].x.as_number(), Some(84.0));
    }

    #[test]
    fn binds_forest_plot_from_inference_atoms() {
        let mut canonical = canonical_fixture();
        canonical.semantic_pattern = Some("forest_plot_from_table".to_string());
        canonical.render_spec.stat = Some("inference_ci".to_string());
        canonical.render_spec.x = Some("comparison_id".to_string());
        canonical.render_spec.y = Some("estimate".to_string());
        canonical.render_spec.series = None;
        canonical.render_spec.color = None;
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "point".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "errorbar".to_string(),
                stat: Some("ci95".to_string()),
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "ttest.independent".to_string(),
                atoms: vec![
                    inference_atom("Drug A vs Placebo", "estimate", -2.0, None),
                    inference_atom("Drug A vs Placebo", "ci95", 0.0, Some((-3.2, -0.8))),
                    inference_atom("Drug A vs Placebo", "p_value", 0.0312, None),
                    inference_atom("Drug A vs Placebo", "p_interaction", 0.4821, None),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: Vec::new(),
            x_order: Vec::new(),
        })
        .expect("forest artifact");

        assert_eq!(artifact.series[0].key, "Inference");
        assert_eq!(artifact.x.field, "estimate");
        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(artifact.y.field, "comparison_id");
        assert_eq!(artifact.y.scale, FigureAxisScaleV1::Categorical);
        assert!(artifact.layer_plan.forest_layer);
        assert!(!artifact.layer_plan.mean_point);
        assert_eq!(artifact.series[0].points[0].x.as_number(), Some(-2.0));
        assert_eq!(
            artifact.series[0].points[0].y.as_category(),
            Some("Drug A vs Placebo")
        );
        assert_eq!(
            artifact.series[0].points[0]
                .interval
                .as_ref()
                .map(|interval| (interval.axis, interval.low, interval.high)),
            Some((FigureIntervalAxisV1::X, -3.2, -0.8))
        );
        assert_eq!(artifact.panels.len(), 2);
        assert_eq!(artifact.panels[0].kind, "data_table");
        assert_eq!(artifact.panels[0].placement.as_deref(), Some("left"));
        assert_eq!(artifact.panels[1].placement.as_deref(), Some("right"));
        assert_eq!(artifact.panels[1].columns[0].label, "Interaction P");
        assert_eq!(artifact.panels[0].columns[0].label, "Term");
        assert_eq!(artifact.panels[0].columns[1].label, "Estimate");
        assert_eq!(
            artifact.panels[0].rows[0].cells[0].text,
            "Drug A vs Placebo"
        );
        assert_eq!(artifact.panels[0].rows[0].cells[1].text, "-2.00");
        assert_eq!(artifact.panels[0].rows[0].cells[2].text, "(-3.20, -0.80)");
        assert_eq!(artifact.panels[0].rows[0].cells[3].text, "0.0312");
        assert_eq!(artifact.panels[1].rows[0].cells[0].text, "0.4821");
        assert!(artifact.diagnostics.is_empty());
    }

    #[test]
    fn binds_forest_panel_with_subgroup_sections_and_n_column() {
        let mut canonical = canonical_fixture();
        canonical.semantic_pattern = Some("forest_plot_from_table".to_string());
        canonical.render_spec.stat = Some("inference_ci".to_string());
        canonical.render_spec.x = Some("comparison_id".to_string());
        canonical.render_spec.y = Some("odds_ratio".to_string());
        canonical.render_spec.overall = Some("exclude".to_string());
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "point".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "errorbar".to_string(),
                stat: Some("odds_ratio_ci95".to_string()),
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "figure.inference_dataset".to_string(),
                atoms: vec![
                    subgroup_inference_atom(
                        "Female: Drug A vs Placebo",
                        "Sex",
                        "Female",
                        "odds_ratio",
                        3.35,
                        None,
                    ),
                    subgroup_inference_atom(
                        "Female: Drug A vs Placebo",
                        "Sex",
                        "Female",
                        "odds_ratio_ci95",
                        0.0,
                        Some((1.28, 8.76)),
                    ),
                    subgroup_inference_atom(
                        "Female: Drug A vs Placebo",
                        "Sex",
                        "Female",
                        "n",
                        92.0,
                        None,
                    ),
                    subgroup_inference_atom(
                        "Female: Drug A vs Placebo",
                        "Sex",
                        "Female",
                        "p_interaction",
                        0.4821,
                        None,
                    ),
                    subgroup_inference_atom(
                        "Male: Drug A vs Placebo",
                        "Sex",
                        "Male",
                        "odds_ratio",
                        2.31,
                        None,
                    ),
                    subgroup_inference_atom(
                        "Male: Drug A vs Placebo",
                        "Sex",
                        "Male",
                        "odds_ratio_ci95",
                        0.0,
                        Some((0.92, 5.81)),
                    ),
                    subgroup_inference_atom(
                        "Male: Drug A vs Placebo",
                        "Sex",
                        "Male",
                        "n",
                        88.0,
                        None,
                    ),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: Vec::new(),
            x_order: vec![
                "Female: Drug A vs Placebo".to_string(),
                "Male: Drug A vs Placebo".to_string(),
            ],
        })
        .expect("forest v2 artifact");

        let left = &artifact.panels[0];
        assert_eq!(left.columns[0].label, "Subgroup");
        assert_eq!(left.columns[1].label, "N");
        assert_eq!(left.rows[0].row_kind.as_deref(), Some("section"));
        assert_eq!(left.rows[0].cells[0].text, "Sex");
        assert_eq!(left.rows[1].indent_level, Some(1));
        assert_eq!(left.rows[1].cells[0].text, "Drug A vs Placebo");
        assert_eq!(left.rows[1].cells[1].text, "92");
        assert_eq!(artifact.panels[1].rows[0].cells[0].text, "0.4821");
    }

    #[test]
    fn binds_km_curve_from_survival_atoms() {
        let mut canonical = canonical_fixture();
        canonical.figure_id = "fig-km".to_string();
        canonical.semantic_pattern = Some("km_curve".to_string());
        canonical.dataset = Some("ADTTE".to_string());
        canonical.population = Some("SAFFL".to_string());
        canonical.render_spec.title = Some("Kaplan-Meier Curve".to_string());
        canonical.render_spec.stat = Some("km_survival".to_string());
        canonical.render_spec.x = Some("AVAL".to_string());
        canonical.render_spec.y = Some("survival".to_string());
        canonical.render_spec.series = Some("TRT01A".to_string());
        canonical.render_spec.color = Some("TRT01A".to_string());
        canonical.render_spec.event = Some("CNSR".to_string());
        canonical.render_spec.layers = vec![
            FigureLayerSpec {
                geom: "ribbon".to_string(),
                stat: Some("ci95".to_string()),
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "step".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
            FigureLayerSpec {
                geom: "censor".to_string(),
                stat: None,
                x: None,
                y: None,
                color: None,
                series: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
            },
        ];
        canonical.render_spec.panels = vec![crate::FigurePanelSpec {
            kind: "risk_table".to_string(),
            times: vec!["0".to_string(), "5".to_string(), "10".to_string()],
            columns: Vec::new(),
        }];

        let artifact = bind_figure(BindFigureRequest {
            canonical,
            result_bundles: vec![ResultAtomBundle {
                plugin_key: "survival.km".to_string(),
                atoms: vec![
                    km_atom("Drug A", 0.0, "survival", 1.0),
                    km_ci_atom("Drug A", 0.0, 1.0, 1.0),
                    km_atom("Drug A", 6.0, "survival", 0.875),
                    km_ci_atom("Drug A", 6.0, 0.39, 0.98),
                    km_atom("Drug A", 9.0, "censor", 0.875),
                    km_atom("Drug A", 0.0, "risk_table_n", 8.0),
                    km_atom("Drug A", 5.0, "risk_table_n", 7.0),
                    km_atom("Drug A", 10.0, "risk_table_n", 5.0),
                    km_atom("Drug B", 0.0, "survival", 1.0),
                    km_atom("Drug B", 7.0, "survival", 0.75),
                    km_atom("Drug B", 0.0, "risk_table_n", 8.0),
                    km_atom("Drug B", 5.0, "risk_table_n", 6.0),
                    km_atom("Drug B", 10.0, "risk_table_n", 4.0),
                ],
                diagnostics: Vec::new(),
            }],
            dataset_profiles: Vec::new(),
            x_order: Vec::new(),
        })
        .expect("km artifact");

        assert_eq!(artifact.x.scale, FigureAxisScaleV1::Linear);
        assert_eq!(artifact.y.field, "survival");
        assert!(artifact.layer_plan.step_layer);
        assert!(artifact.layer_plan.censor_layer);
        assert!(artifact.layer_plan.ci_band);
        assert!(!artifact.layer_plan.mean_line);
        assert_eq!(artifact.series[0].key, "Drug A");
        assert_eq!(artifact.series[0].points[0].x.as_number(), Some(0.0));
        assert_eq!(
            artifact.series[0].points[1]
                .interval
                .as_ref()
                .map(|interval| (interval.axis, interval.low, interval.high)),
            Some((FigureIntervalAxisV1::Y, 0.39, 0.98))
        );
        assert_eq!(
            artifact.series[0].points[2]
                .result_ref
                .as_ref()
                .map(|reference| reference.metric_key.as_str()),
            Some("censor")
        );
        assert_eq!(artifact.panels.len(), 1);
        assert_eq!(artifact.panels[0].kind, "risk_table");
        assert_eq!(artifact.panels[0].columns[0].label, "0");
        assert_eq!(artifact.panels[0].rows[0].label, "Drug A");
        assert_eq!(artifact.panels[0].rows[0].cells[0].text, "8");
        assert_eq!(artifact.panels[0].rows[2].label, "Overall");
        assert_eq!(artifact.panels[0].rows[2].cells[0].text, "16");
        assert_eq!(
            artifact.panels[0].rows[0].cells[0]
                .result_ref
                .as_ref()
                .map(|reference| reference.metric_key.as_str()),
            Some("risk_table_n")
        );
        assert!(artifact.diagnostics.is_empty());
    }

    fn canonical_fixture() -> CanonicalFigure {
        CanonicalFigure {
            figure_id: "fig-profile".to_string(),
            semantic_pattern: Some("mean_profile_plot".to_string()),
            dataset: Some("ADEFF".to_string()),
            source_result_id: None,
            population: Some("EFFFL".to_string()),
            render_spec: RenderSpec {
                title: Some("Mean profile".to_string()),
                stat: Some("mean_ci".to_string()),
                method: None,
                model_formula: None,
                term: None,
                x: Some("AVISIT".to_string()),
                y: Some("CHG".to_string()),
                series: Some("TRT01A".to_string()),
                color: Some("TRT01A".to_string()),
                response: None,
                reference: None,
                comparator: None,
                start: None,
                linetype: None,
                shape: None,
                size: None,
                alpha: None,
                jitter: None,
                event: None,
                overall: None,
                sort: None,
                facet: Vec::new(),
                filters: Vec::new(),
                panels: Vec::new(),
                layers: vec![
                    FigureLayerSpec {
                        geom: "ribbon".to_string(),
                        stat: Some("ci95".to_string()),
                        x: None,
                        y: None,
                        color: None,
                        series: None,
                        linetype: None,
                        shape: None,
                        size: None,
                        alpha: None,
                        jitter: None,
                    },
                    FigureLayerSpec {
                        geom: "line".to_string(),
                        stat: None,
                        x: None,
                        y: None,
                        color: None,
                        series: None,
                        linetype: None,
                        shape: None,
                        size: None,
                        alpha: None,
                        jitter: None,
                    },
                    FigureLayerSpec {
                        geom: "point".to_string(),
                        stat: None,
                        x: None,
                        y: None,
                        color: None,
                        series: None,
                        linetype: None,
                        shape: None,
                        size: None,
                        alpha: None,
                        jitter: None,
                    },
                ],
            },
            required_plugins: vec!["summary.mean_ci".to_string()],
            execution_plan: ExecutionPlan {
                nodes: vec![ExecutionNode {
                    node_id: "figure:summary.mean_ci".to_string(),
                    method_key: "summary.mean_ci".to_string(),
                    scope: ExecutionScope::Figure,
                    loading: manifest_only_loading(),
                    input_roles: Vec::new(),
                    output_fields: Vec::new(),
                    result_contract: None,
                }],
            },
        }
    }

    fn profile_fixture() -> DatasetProfile {
        DatasetProfile {
            dataset_name: "ADEFF".to_string(),
            variables: vec![VariableProfile {
                name: "AVISIT".to_string(),
                label: Some("Visit".to_string()),
                role: Some("visit".to_string()),
                levels: vec![
                    LevelProfile {
                        value: "Week 12".to_string(),
                        label: "Week 12".to_string(),
                        order: 12,
                    },
                    LevelProfile {
                        value: "Baseline".to_string(),
                        label: "Baseline".to_string(),
                        order: 0,
                    },
                    LevelProfile {
                        value: "Week 4".to_string(),
                        label: "Week 4".to_string(),
                        order: 4,
                    },
                ],
            }],
        }
    }

    fn mean_atom(series: &str, visit: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("summary:{visit}:{series}:mean"),
            semantic_unit_id: "summary".to_string(),
            metric_key: "mean".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: dimensions(series, visit),
            provenance_refs: Vec::new(),
        }
    }

    fn ci_atom(series: &str, visit: &str, lower: f64, upper: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("summary:{visit}:{series}:ci95"),
            semantic_unit_id: "summary".to_string(),
            metric_key: "ci95".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Missing,
            components: vec![
                ResultAtomComponent {
                    key: "lower".to_string(),
                    value: AtomValue::Number(lower),
                    label: Some("Lower".to_string()),
                },
                ResultAtomComponent {
                    key: "upper".to_string(),
                    value: AtomValue::Number(upper),
                    label: Some("Upper".to_string()),
                },
            ],
            unit: None,
            dimensions: dimensions(series, visit),
            provenance_refs: Vec::new(),
        }
    }

    fn km_atom(series: &str, time: f64, metric: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("km:{series}:{metric}:{time}"),
            semantic_unit_id: "km".to_string(),
            metric_key: metric.to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "TRT01A".to_string(),
                    value: series.to_string(),
                },
                ResultAtomDimension {
                    key: "time".to_string(),
                    value: time.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn km_ci_atom(series: &str, time: f64, lower: f64, upper: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("km:{series}:survival_ci95:{time}"),
            semantic_unit_id: "km".to_string(),
            metric_key: "survival_ci95".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Missing,
            components: vec![
                ResultAtomComponent {
                    key: "lower".to_string(),
                    value: AtomValue::Number(lower),
                    label: Some("Lower".to_string()),
                },
                ResultAtomComponent {
                    key: "upper".to_string(),
                    value: AtomValue::Number(upper),
                    label: Some("Upper".to_string()),
                },
            ],
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "TRT01A".to_string(),
                    value: series.to_string(),
                },
                ResultAtomDimension {
                    key: "time".to_string(),
                    value: time.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn waterfall_atom(subject: &str, response: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("waterfall:{subject}:value"),
            semantic_unit_id: "waterfall".to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "USUBJID".to_string(),
                    value: subject.to_string(),
                },
                ResultAtomDimension {
                    key: "BOR".to_string(),
                    value: response.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn tumor_profile_atom(subject: &str, response: &str, day: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("spider:{subject}:ADY={day}:value"),
            semantic_unit_id: "spider".to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "USUBJID".to_string(),
                    value: subject.to_string(),
                },
                ResultAtomDimension {
                    key: "BOR".to_string(),
                    value: response.to_string(),
                },
                ResultAtomDimension {
                    key: "ADY".to_string(),
                    value: day.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn mean_atom_for_x(
        series_key: &str,
        series_value: &str,
        x_key: &str,
        x_value: &str,
        value: f64,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: format!("summary:{x_key}={x_value}:{series_value}:mean"),
            semantic_unit_id: "summary".to_string(),
            metric_key: "mean".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: x_key.to_string(),
                    value: x_value.to_string(),
                },
                ResultAtomDimension {
                    key: series_key.to_string(),
                    value: series_value.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn ci_atom_for_x(
        series_key: &str,
        series_value: &str,
        x_key: &str,
        x_value: &str,
        lower: f64,
        upper: f64,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: format!("summary:{x_key}={x_value}:{series_value}:ci95"),
            semantic_unit_id: "summary".to_string(),
            metric_key: "ci95".to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Missing,
            components: vec![
                ResultAtomComponent {
                    key: "lower".to_string(),
                    value: AtomValue::Number(lower),
                    label: Some("Lower".to_string()),
                },
                ResultAtomComponent {
                    key: "upper".to_string(),
                    value: AtomValue::Number(upper),
                    label: Some("Upper".to_string()),
                },
            ],
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: x_key.to_string(),
                    value: x_value.to_string(),
                },
                ResultAtomDimension {
                    key: series_key.to_string(),
                    value: series_value.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn quantile_atom(group: &str, metric_key: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("summary:TRT01A={group}:{metric_key}"),
            semantic_unit_id: "summary".to_string(),
            metric_key: metric_key.to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![ResultAtomDimension {
                key: "TRT01A".to_string(),
                value: group.to_string(),
            }],
            provenance_refs: Vec::new(),
        }
    }

    fn identity_atom(subject: &str, treatment: &str, time: &str, value: f64) -> ResultAtom {
        ResultAtom {
            atom_id: format!("identity:{subject}:TIME={time}:value"),
            semantic_unit_id: "identity".to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(value),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "TIME".to_string(),
                    value: time.to_string(),
                },
                ResultAtomDimension {
                    key: "USUBJID".to_string(),
                    value: subject.to_string(),
                },
                ResultAtomDimension {
                    key: "TRT01A".to_string(),
                    value: treatment.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn regression_atom(
        series: &str,
        base: f64,
        value: f64,
        interval: Option<(f64, f64)>,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: format!("regression:{series}:BASE={base}:value"),
            semantic_unit_id: "regression_fit".to_string(),
            metric_key: "value".to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Number(value),
            components: interval
                .map(|(lower, upper)| {
                    vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(lower),
                            label: Some("Lower".to_string()),
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(upper),
                            label: Some("Upper".to_string()),
                        },
                    ]
                })
                .unwrap_or_default(),
            unit: None,
            dimensions: vec![
                ResultAtomDimension {
                    key: "BASE".to_string(),
                    value: base.to_string(),
                },
                ResultAtomDimension {
                    key: "FIGURE_SERIES".to_string(),
                    value: series.to_string(),
                },
                ResultAtomDimension {
                    key: "FIGURE_STYLE".to_string(),
                    value: series.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    fn inference_atom(
        comparison_id: &str,
        metric_key: &str,
        value: f64,
        interval: Option<(f64, f64)>,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: format!("inference:{comparison_id}:{metric_key}"),
            semantic_unit_id: "contrast".to_string(),
            metric_key: metric_key.to_string(),
            result_family: ResultFamilyKind::Inference,
            value: if interval.is_some() {
                AtomValue::Missing
            } else {
                AtomValue::Number(value)
            },
            components: interval
                .map(|(lower, upper)| {
                    vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(lower),
                            label: Some("Lower".to_string()),
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(upper),
                            label: Some("Upper".to_string()),
                        },
                    ]
                })
                .unwrap_or_default(),
            unit: None,
            dimensions: vec![ResultAtomDimension {
                key: "comparison_id".to_string(),
                value: comparison_id.to_string(),
            }],
            provenance_refs: Vec::new(),
        }
    }

    fn subgroup_inference_atom(
        comparison_id: &str,
        subgroup_var: &str,
        subgroup_level: &str,
        metric_key: &str,
        value: f64,
        interval: Option<(f64, f64)>,
    ) -> ResultAtom {
        let mut atom = inference_atom(comparison_id, metric_key, value, interval);
        atom.dimensions.extend([
            ResultAtomDimension {
                key: "subgroup_var".to_string(),
                value: subgroup_var.to_string(),
            },
            ResultAtomDimension {
                key: "subgroup_level".to_string(),
                value: subgroup_level.to_string(),
            },
            ResultAtomDimension {
                key: "subgroup".to_string(),
                value: subgroup_level.to_string(),
            },
        ]);
        atom
    }

    fn dimensions(series: &str, visit: &str) -> Vec<ResultAtomDimension> {
        vec![
            ResultAtomDimension {
                key: "AVISIT".to_string(),
                value: visit.to_string(),
            },
            ResultAtomDimension {
                key: "TRT01A".to_string(),
                value: series.to_string(),
            },
        ]
    }
}
