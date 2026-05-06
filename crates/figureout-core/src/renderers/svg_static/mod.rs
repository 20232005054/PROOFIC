//! FigureArtifactV1 到交付级 SVG/static 的第一版 renderer。
//!
//! v1 覆盖 mean profile 的 line / point / ci whisker 和 boxplot。它是 deterministic
//! adapter，不读取 dataset、不计算统计，只消费 FigureArtifactV1。

mod layout;
mod primitives;
mod scale;

use std::collections::BTreeMap;

use report_shared::ResultAtomDimension;

use crate::bound_figure::{
    FigureArtifactV1, FigureAxisScaleV1, FigureBoxSummaryV1, FigureCoordinateValueV1,
    FigureFacetV1, FigureIntervalAxisV1, FigurePointV1, FigureSeriesV1,
};

pub use layout::SvgRenderOptions;

use layout::{
    effective_render_options, forest_left_table_width, forest_right_table_width, legend_items,
    panel_reserved_height, plot_area, should_render_legend, PlotArea,
};
use primitives::{
    circle, circle_with_attrs, escape_xml, fmt, line, line_with_attrs, path, rect_with_attrs, text,
};
use scale::{x_scale, y_scale, LinearScale, XAxisScale};

const SERIES_CLASSES: [&str; 6] = [
    "series-a", "series-b", "series-c", "series-d", "series-e", "series-f",
];
const CI_CAP_HALF_WIDTH: f64 = 3.0;
const FACET_MARK_SCALE: f64 = 0.72;

#[derive(Debug, Clone, Copy)]
struct AxisOptions {
    show_x_ticks: bool,
    show_y_ticks: bool,
    show_x_label: bool,
    show_y_label: bool,
    compact_ticks: bool,
}

impl AxisOptions {
    fn full() -> Self {
        Self {
            show_x_ticks: true,
            show_y_ticks: true,
            show_x_label: true,
            show_y_label: true,
            compact_ticks: false,
        }
    }
}

pub fn render_svg(artifact: &FigureArtifactV1, options: SvgRenderOptions) -> String {
    let options = effective_render_options(artifact, options);
    let area = plot_area(artifact, &options);
    let x = x_scale(artifact, area);
    let mut svg = String::new();

    svg.push_str(&format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" role="img" aria-labelledby="title desc">"#,
        options.width, options.height, options.width, options.height
    ));
    svg.push_str(&format!(
        "<title>{}</title><desc>{}</desc>",
        escape_xml(&artifact.title),
        escape_xml(&artifact.subtitle)
    ));
    svg.push_str(style_block());
    svg.push_str(&text(24.0, 28.0, "title", "start", &artifact.title));
    if !artifact.subtitle.is_empty() {
        svg.push_str(&text(24.0, 46.0, "subtitle", "start", &artifact.subtitle));
    }
    if should_render_legend(artifact) {
        svg.push_str(&legend(artifact, area));
    }

    if !artifact.layer_plan.forest_layer && !artifact.facets.is_empty() {
        svg.push_str(&faceted_plots(artifact, options));
        svg.push_str("</svg>");
        return svg;
    }

    svg.push_str(&plot_body(artifact, area));
    svg.push_str(&panels(artifact, area, &x));

    svg.push_str("</svg>");
    svg
}

fn plot_body(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let x = x_scale(artifact, area);
    let y = y_scale(artifact, area);
    let mut svg = String::new();
    if artifact.layer_plan.forest_layer {
        svg.push_str(&forest_left_data_table(artifact, area));
        svg.push_str(&forest_axes(artifact, area));
        svg.push_str(&forest_plot(artifact, area));
        svg.push_str(&forest_right_data_table(artifact, area));
    } else if artifact.layer_plan.swimmer_layer {
        svg.push_str(&swimmer_axes(artifact, area, &x));
        svg.push_str(&swimmer_plot(artifact, area, &x));
    } else if artifact.layer_plan.heatmap_layer {
        svg.push_str(&heatmap_axes(artifact, area, AxisOptions::full()));
        svg.push_str(&heatmap_plot(artifact, area));
    } else {
        svg.push_str(&axes(artifact, area, &x, &y));
        svg.push_str(&plot_layers(artifact, area, &x, &y, 1.0));
    }
    svg
}

fn swimmer_axes(artifact: &FigureArtifactV1, area: PlotArea, x: &XAxisScale) -> String {
    let mut output = String::new();
    output.push_str(&line(
        area.left,
        area.bottom(),
        area.right(),
        area.bottom(),
        "axis",
    ));
    output.push_str(&line(area.left, area.top, area.left, area.bottom(), "axis"));
    if let Some(ticks) = x.linear_ticks() {
        for tick in filtered_axis_ticks(ticks, x, false) {
            let coordinate = FigureCoordinateValueV1::number(tick);
            if let Some(x_pos) = x.position(&coordinate) {
                output.push_str(&line(x_pos, area.top, x_pos, area.bottom(), "grid"));
                output.push_str(&line(
                    x_pos,
                    area.bottom(),
                    x_pos,
                    area.bottom() + 5.0,
                    "axis",
                ));
                output.push_str(&text(
                    x_pos,
                    area.bottom() + 18.0,
                    "tick",
                    "middle",
                    &fmt(tick),
                ));
            }
        }
    }
    for subject in swimmer_subjects(artifact) {
        let Some(y_pos) = swimmer_y_position(artifact, area, &subject) else {
            continue;
        };
        output.push_str(&line(
            area.left,
            y_pos,
            area.right(),
            y_pos,
            "swimmer-row-grid",
        ));
        output.push_str(&text(area.left - 8.0, y_pos + 3.5, "tick", "end", &subject));
    }
    output.push_str(&text(
        area.left + area.width / 2.0,
        area.bottom() + 48.0,
        "axis-label",
        "middle",
        &artifact.x.label,
    ));
    output.push_str(&format!(
        r#"<g transform="translate(20,{}) rotate(-90)">{}</g>"#,
        fmt(area.top + area.height / 2.0),
        text(0.0, 0.0, "axis-label", "middle", &artifact.y.label)
    ));
    output
}

fn heatmap_axes(artifact: &FigureArtifactV1, area: PlotArea, options: AxisOptions) -> String {
    let x_values = heatmap_x_values(artifact);
    let y_values = heatmap_y_values(artifact);
    let mut output = String::new();
    output.push_str(&line(
        area.left,
        area.bottom(),
        area.right(),
        area.bottom(),
        "axis",
    ));
    output.push_str(&line(area.left, area.top, area.left, area.bottom(), "axis"));

    for value in &x_values {
        let x_pos = heatmap_x_position(area, &x_values, value);
        output.push_str(&line(x_pos, area.top, x_pos, area.bottom(), "grid"));
        if options.show_x_ticks {
            output.push_str(&text(
                x_pos,
                area.bottom() + 18.0,
                if options.compact_ticks {
                    "tick facet-tick"
                } else {
                    "tick"
                },
                "middle",
                value,
            ));
        }
    }
    for value in &y_values {
        let y_pos = heatmap_y_position(area, &y_values, value);
        output.push_str(&line(area.left, y_pos, area.right(), y_pos, "grid"));
        if options.show_y_ticks {
            output.push_str(&text(
                area.left - 8.0,
                y_pos + 3.5,
                if options.compact_ticks {
                    "tick facet-tick"
                } else {
                    "tick"
                },
                "end",
                value,
            ));
        }
    }
    if options.show_x_label {
        output.push_str(&text(
            area.left + area.width / 2.0,
            area.bottom() + 48.0,
            "axis-label",
            "middle",
            &artifact.x.label,
        ));
    }
    if options.show_y_label {
        output.push_str(&format!(
            r#"<g transform="translate(20,{}) rotate(-90)">{}</g>"#,
            fmt(area.top + area.height / 2.0),
            text(0.0, 0.0, "axis-label", "middle", &artifact.y.label)
        ));
    }
    output
}

fn heatmap_plot(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let x_values = heatmap_x_values(artifact);
    let y_values = heatmap_y_values(artifact);
    if x_values.is_empty() || y_values.is_empty() {
        return String::new();
    }
    let cell_width = area.width / x_values.len() as f64;
    let cell_height = area.height / y_values.len() as f64;
    let max_value = artifact
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| point.value)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let mut output = String::new();
    for series in &artifact.series {
        for point in &series.points {
            let Some(x_value) = point.x.as_category() else {
                continue;
            };
            let Some(y_value) = point.y.as_category() else {
                continue;
            };
            let Some(x_index) = x_values.iter().position(|value| value == x_value) else {
                continue;
            };
            let Some(y_index) = y_values.iter().position(|value| value == y_value) else {
                continue;
            };
            let value = point.value.unwrap_or(0.0);
            let left = area.left + x_index as f64 * cell_width + 1.0;
            let top = area.top + y_index as f64 * cell_height + 1.0;
            let mut attrs = point_attrs(series, point);
            attrs.push((
                "fill-opacity",
                fmt((0.12 + value / max_value * 0.68).min(0.82)),
            ));
            attrs.push(("data-value", fmt(value)));
            output.push_str(&rect_with_attrs(
                left,
                top,
                (cell_width - 2.0).max(1.0),
                (cell_height - 2.0).max(1.0),
                "heatmap-cell",
                &attrs,
            ));
            if artifact.layer_plan.text_layer {
                let label = heatmap_cell_label(point, value);
                output.push_str(&text(
                    left + cell_width / 2.0 - 1.0,
                    top + cell_height / 2.0 + 3.5,
                    "heatmap-cell-label",
                    "middle",
                    &label,
                ));
            }
        }
    }
    output
}

fn heatmap_cell_label(point: &FigurePointV1, value: f64) -> String {
    let count = point
        .result_ref
        .as_ref()
        .and_then(|reference| {
            reference
                .dimensions
                .iter()
                .find(|dimension| dimension.key == "n")
                .and_then(|dimension| dimension.value.parse::<f64>().ok())
        })
        .or_else(|| {
            point.result_ref.as_ref().and_then(|reference| {
                reference
                    .dimensions
                    .iter()
                    .find(|dimension| dimension.key == "n")
                    .and_then(|dimension| dimension.value.parse::<f64>().ok())
            })
        });
    if let Some(count) = count {
        format!("{:.0} ({:.0}%)", count, value)
    } else {
        format!("{value:.0}%")
    }
}

fn heatmap_x_values(artifact: &FigureArtifactV1) -> Vec<String> {
    if !artifact.x.order.is_empty() {
        return artifact.x.order.clone();
    }
    unique_heatmap_values(artifact, true)
}

fn heatmap_y_values(artifact: &FigureArtifactV1) -> Vec<String> {
    if !artifact.y.order.is_empty() {
        return artifact.y.order.clone();
    }
    unique_heatmap_values(artifact, false)
}

fn unique_heatmap_values(artifact: &FigureArtifactV1, x_axis: bool) -> Vec<String> {
    let mut values = artifact
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(|point| {
            if x_axis {
                point.x.as_category()
            } else {
                point.y.as_category()
            }
            .map(str::to_string)
        })
        .collect::<Vec<_>>();
    values.sort();
    values.dedup();
    values
}

fn heatmap_x_position(area: PlotArea, values: &[String], value: &str) -> f64 {
    let index = values
        .iter()
        .position(|candidate| candidate == value)
        .unwrap_or(0);
    area.left + area.width / values.len().max(1) as f64 * (index as f64 + 0.5)
}

fn heatmap_y_position(area: PlotArea, values: &[String], value: &str) -> f64 {
    let index = values
        .iter()
        .position(|candidate| candidate == value)
        .unwrap_or(0);
    area.top + area.height / values.len().max(1) as f64 * (index as f64 + 0.5)
}

fn swimmer_plot(artifact: &FigureArtifactV1, area: PlotArea, x: &XAxisScale) -> String {
    let mut segments = String::new();
    let mut markers = String::new();
    for series in &artifact.series {
        let class_name = series_class(series_style_index(artifact, series));
        for point in &series.points {
            let Some(y_pos) = point
                .y
                .as_category()
                .and_then(|subject| swimmer_y_position(artifact, area, subject))
            else {
                continue;
            };
            if let Some(interval) = point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::X)
            {
                let Some(start_x) = x.position(&FigureCoordinateValueV1::number(interval.low))
                else {
                    continue;
                };
                let Some(end_x) = x.position(&FigureCoordinateValueV1::number(interval.high))
                else {
                    continue;
                };
                let attrs = point_attrs(series, point);
                segments.push_str(&swimmer_segment(start_x, end_x, y_pos, class_name, &attrs));
                if swimmer_point_is_ongoing(point) {
                    markers.push_str(&swimmer_arrow(end_x, y_pos, class_name, &attrs));
                }
                continue;
            }
            let Some(x_pos) = x.position(&point.x) else {
                continue;
            };
            markers.push_str(&swimmer_event_marker(
                series, point, x_pos, y_pos, class_name,
            ));
        }
    }
    [segments, markers].join("")
}

fn swimmer_subjects(artifact: &FigureArtifactV1) -> Vec<String> {
    if !artifact.y.order.is_empty() {
        return artifact.y.order.clone();
    }
    let mut subjects = artifact
        .series
        .iter()
        .flat_map(|series| {
            series
                .points
                .iter()
                .filter_map(|point| point.y.as_category().map(str::to_string))
        })
        .collect::<Vec<_>>();
    subjects.sort();
    subjects.dedup();
    subjects
}

fn swimmer_y_position(artifact: &FigureArtifactV1, area: PlotArea, subject: &str) -> Option<f64> {
    let subjects = swimmer_subjects(artifact);
    let index = subjects.iter().position(|value| value == subject)?;
    let step = area.height / subjects.len().max(1) as f64;
    Some(area.top + step * (index as f64 + 0.5))
}

fn swimmer_point_is_ongoing(point: &FigurePointV1) -> bool {
    point.result_ref.as_ref().is_some_and(|reference| {
        reference
            .dimensions
            .iter()
            .any(|dimension| dimension.key == "ONGOING" && dimension.value == "Y")
    })
}

fn swimmer_arrow(x: f64, y: f64, class_name: &str, attrs: &[(&'static str, String)]) -> String {
    // x 是删失/持续随访时间。箭头符号的视觉重心对齐 x，而不是尖端对齐 x。
    let base = x - 7.0;
    let tip = x + 7.0;
    let top = y - 5.2;
    let bottom = y + 5.2;
    let d = format!(
        "M {} {} L {} {} L {} {} Z",
        fmt(base),
        fmt(top),
        fmt(tip),
        fmt(y),
        fmt(base),
        fmt(bottom)
    );
    path_with_attrs(&d, &format!("swimmer-arrow {class_name}"), attrs)
}

fn swimmer_event_marker(
    series: &FigureSeriesV1,
    point: &FigurePointV1,
    x: f64,
    y: f64,
    class_name: &str,
) -> String {
    let attrs = point_attrs(series, point);
    let event = series.key.to_ascii_lowercase();
    if event.contains("death") {
        let half = 5.0;
        return [
            line_with_attrs(
                x - half,
                y - half,
                x + half,
                y + half,
                &format!("swimmer-event swimmer-death {class_name}"),
                &attrs,
            ),
            line_with_attrs(
                x - half,
                y + half,
                x + half,
                y - half,
                &format!("swimmer-event swimmer-death {class_name}"),
                &attrs,
            ),
        ]
        .join("");
    }
    [
        circle_with_attrs(
            x,
            y,
            if event.contains("progress") { 5.8 } else { 5.2 },
            &format!("swimmer-event-outer {class_name}"),
            &attrs,
        ),
        circle_with_attrs(
            x,
            y,
            if event.contains("progress") { 2.8 } else { 2.4 },
            &format!("swimmer-event-inner {class_name}"),
            &attrs,
        ),
    ]
    .join("")
}

fn swimmer_segment(
    start_x: f64,
    end_x: f64,
    y: f64,
    class_name: &str,
    attrs: &[(&'static str, String)],
) -> String {
    let left = start_x.min(end_x);
    let width = (end_x - start_x).abs().max(1.0);
    let height = 9.5;
    format!(
        r#"<rect class="swimmer-segment {class_name}"{} x="{}" y="{}" width="{}" height="{}" rx="2.2" ry="2.2"/>"#,
        svg_attrs(attrs),
        fmt(left),
        fmt(y - height / 2.0),
        fmt(width),
        fmt(height)
    )
}

fn plot_layers(
    artifact: &FigureArtifactV1,
    area: PlotArea,
    x: &XAxisScale,
    y: &LinearScale,
    mark_scale: f64,
) -> String {
    plot_layers_with_style_domain(artifact, artifact, area, x, y, mark_scale)
}

fn plot_layers_with_style_domain(
    artifact: &FigureArtifactV1,
    style_domain: &FigureArtifactV1,
    area: PlotArea,
    x: &XAxisScale,
    y: &LinearScale,
    mark_scale: f64,
) -> String {
    let mut svg = String::new();
    let series_count = artifact.series.len();
    let dodge = DodgeContext::new(&artifact.series);
    let explicit_dodge = artifact.layers.iter().any(|layer| layer.geom == "dodge");
    let aesthetic_context = mark_aesthetic_context(artifact);

    if !artifact.layer_plan.forest_layer && artifact.layer_plan.step_layer {
        for (index, series) in artifact.series.iter().enumerate() {
            if artifact.layer_plan.ci_band {
                svg.push_str(&km_step_band(
                    series,
                    &x,
                    &y,
                    series_class(series_style_index(style_domain, series)),
                    index,
                    series_count,
                ));
            }
            svg.push_str(&step_curve(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.grouped_bar_layer {
        for (index, series) in artifact.series.iter().enumerate() {
            svg.push_str(&bars(
                series,
                x,
                y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
                true,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.stacked_bar_layer {
        svg.push_str(&stacked_bars(artifact, x, y, style_domain));
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.censor_layer {
        for (index, series) in artifact.series.iter().enumerate() {
            svg.push_str(&censor_marks(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer {
        svg.push_str(&reference_lines(artifact, area, x, y));
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.box_layer {
        for (index, series) in artifact.series.iter().enumerate() {
            svg.push_str(&boxplots(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer
        && artifact.layer_plan.ci_band
        && !artifact.layer_plan.step_layer
        && artifact
            .series
            .iter()
            .any(|series| !is_individual_overlay_series(series) && series_has_y_interval(series))
    {
        for (index, series) in artifact.series.iter().enumerate() {
            if is_individual_overlay_series(series) || !series_has_y_interval(series) {
                continue;
            }
            svg.push_str(&ci_band(
                series,
                x,
                y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
                explicit_dodge,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.bar_layer {
        for (index, series) in artifact.series.iter().enumerate() {
            svg.push_str(&bars(
                series,
                x,
                y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
                false,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.mean_line {
        for (index, series) in artifact.series.iter().enumerate() {
            if is_observed_series(series) {
                continue;
            }
            svg.push_str(&mean_line(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                mark_scale,
                &dodge,
                explicit_dodge,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.ci_whisker {
        for (index, series) in artifact.series.iter().enumerate() {
            if is_fit_series(series) || is_individual_overlay_series(series) {
                continue;
            }
            svg.push_str(&ci_whiskers(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
                explicit_dodge,
            ));
        }
    }
    if !artifact.layer_plan.forest_layer && artifact.layer_plan.mean_point {
        for (index, series) in artifact.series.iter().enumerate() {
            if is_fit_series(series) || is_individual_overlay_series(series) {
                continue;
            }
            svg.push_str(&mean_points(
                series,
                &x,
                &y,
                series_class(series_style_index(style_domain, series)),
                index,
                series_count,
                &dodge,
                explicit_dodge,
                mark_scale,
                &aesthetic_context,
            ));
        }
    }
    if !is_supported_by_svg_static_v1(artifact) {
        svg.push_str(&text(
            area.left,
            area.top + 20.0,
            "diagnostic",
            "start",
            "SVG/static v1 currently supports mean profile line/point/whisker.",
        ));
    }
    svg
}

struct DodgeContext {
    active_series_by_x: BTreeMap<String, Vec<usize>>,
}

impl DodgeContext {
    fn new(series: &[FigureSeriesV1]) -> Self {
        let mut active_series_by_x: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (series_index, series) in series.iter().enumerate() {
            let mut seen_x = Vec::new();
            for point in &series.points {
                let x_key = point.x.display_value();
                if seen_x.iter().any(|seen| seen == &x_key) {
                    continue;
                }
                seen_x.push(x_key.clone());
                active_series_by_x
                    .entry(x_key)
                    .or_default()
                    .push(series_index);
            }
        }
        Self { active_series_by_x }
    }

    fn group_position(
        &self,
        x: &XAxisScale,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        fallback_series_count: usize,
    ) -> Option<f64> {
        let (local_index, local_count) =
            self.local_series_position(value, series_index, fallback_series_count);
        x.group_position(value, local_index, local_count)
    }

    fn compact_group_position(
        &self,
        x: &XAxisScale,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        fallback_series_count: usize,
    ) -> Option<f64> {
        let (local_index, local_count) =
            self.local_series_position(value, series_index, fallback_series_count);
        x.compact_group_position(value, local_index, local_count)
    }

    fn mark_width(
        &self,
        x: &XAxisScale,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        fallback_series_count: usize,
    ) -> f64 {
        let (_, local_count) =
            self.local_series_position(value, series_index, fallback_series_count);
        x.mark_width(local_count)
    }

    fn local_series_position(
        &self,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        fallback_series_count: usize,
    ) -> (usize, usize) {
        let x_key = value.display_value();
        let Some(active_series) = self.active_series_by_x.get(&x_key) else {
            return (series_index, fallback_series_count);
        };
        let local_count = active_series.len().max(1);
        let local_index = active_series
            .iter()
            .position(|index| *index == series_index)
            .unwrap_or(0);
        (local_index, local_count)
    }
}

fn profile_x_position(
    x: &XAxisScale,
    point: &FigurePointV1,
    series: &FigureSeriesV1,
    series_index: usize,
    series_count: usize,
    dodge: &DodgeContext,
    explicit_dodge: bool,
) -> Option<f64> {
    if explicit_dodge && series_has_y_interval(series) {
        dodge.compact_group_position(x, &point.x, series_index, series_count)
    } else {
        x.position(&point.x)
    }
}

fn is_supported_by_svg_static_v1(artifact: &FigureArtifactV1) -> bool {
    artifact.layer_plan.mean_line
        || artifact.layer_plan.mean_point
        || artifact.layer_plan.ci_whisker
        || artifact.layer_plan.box_layer
        || artifact.layer_plan.bar_layer
        || artifact.layer_plan.grouped_bar_layer
        || artifact.layer_plan.stacked_bar_layer
        || artifact.layer_plan.forest_layer
        || artifact.layer_plan.step_layer
        || artifact.layer_plan.censor_layer
        || artifact.layer_plan.heatmap_layer
}

fn is_fit_series(series: &FigureSeriesV1) -> bool {
    series.key == "Fit" || series.key.ends_with(" Fit")
}

fn is_individual_overlay_series(series: &FigureSeriesV1) -> bool {
    series.key.starts_with("__individual__:")
}

fn series_has_y_interval(series: &FigureSeriesV1) -> bool {
    series.points.iter().any(|point| {
        point
            .interval
            .as_ref()
            .is_some_and(|interval| interval.axis == FigureIntervalAxisV1::Y)
    })
}

fn is_observed_series(series: &FigureSeriesV1) -> bool {
    series.key == "Observed" || series.key.ends_with(" Observed")
}

fn faceted_plots(artifact: &FigureArtifactV1, options: SvgRenderOptions) -> String {
    let two_dimensional = is_two_dimensional_facet(artifact);
    let row_values = if two_dimensional {
        facet_dimension_values(artifact, 0)
    } else {
        Vec::new()
    };
    let column_values = if two_dimensional {
        facet_dimension_values(artifact, 1)
    } else {
        Vec::new()
    };
    let count = artifact.facets.len().max(1);
    let columns = if two_dimensional {
        column_values.len().max(1)
    } else {
        facet_columns(count)
    };
    let rows = if two_dimensional {
        row_values.len().max(1)
    } else {
        count.div_ceil(columns)
    };
    let left = if two_dimensional { 88.0 } else { 62.0 };
    let top = if two_dimensional { 96.0 } else { 78.0 };
    let right = if should_render_legend(artifact) {
        150.0
    } else {
        28.0
    };
    let bottom = 52.0;
    let column_gap = 28.0;
    let row_gap = 34.0;
    let panel_width =
        (options.width as f64 - left - right - (columns.saturating_sub(1)) as f64 * column_gap)
            / columns as f64;
    let panel_height =
        (options.height as f64 - top - bottom - (rows.saturating_sub(1)) as f64 * row_gap)
            / rows as f64;
    let mut output = String::new();
    let column_last_rows = facet_column_last_rows(artifact, columns, two_dimensional);

    if two_dimensional {
        for (index, value) in column_values.iter().enumerate() {
            let x_pos = left + index as f64 * (panel_width + column_gap) + panel_width / 2.0;
            output.push_str(&text(x_pos, top - 26.0, "facet-strip", "middle", value));
        }
        for (index, value) in row_values.iter().enumerate() {
            let y_pos = top + index as f64 * (panel_height + row_gap) + panel_height / 2.0;
            output.push_str(&format!(
                r#"<g transform="translate({}, {}) rotate(-90)">{}</g>"#,
                fmt(40.0),
                fmt(y_pos),
                text(0.0, 0.0, "facet-strip", "middle", value)
            ));
        }
    }

    for (index, facet) in artifact.facets.iter().enumerate() {
        let (row, column) = if two_dimensional {
            (
                facet_dimension_index(&row_values, facet, 0),
                facet_dimension_index(&column_values, facet, 1),
            )
        } else {
            (index / columns, index % columns)
        };
        let area = PlotArea {
            left: left + column as f64 * (panel_width + column_gap),
            top: top + row as f64 * (panel_height + row_gap),
            width: panel_width.max(120.0),
            height: panel_height.max(90.0),
        };
        let faceted = faceted_artifact(artifact, facet);
        let x = x_scale(artifact, area);
        let y = y_scale(artifact, area);
        if !two_dimensional {
            output.push_str(&text(
                area.left,
                area.top - 7.0,
                "facet-title",
                "start",
                &facet.label,
            ));
        }
        let axis_options = AxisOptions {
            show_x_ticks: column_last_rows.get(column).copied() == Some(row),
            show_y_ticks: column == 0,
            show_x_label: column_last_rows.get(column).copied() == Some(row),
            show_y_label: column == 0,
            compact_ticks: true,
        };
        if artifact.layer_plan.heatmap_layer {
            output.push_str(&heatmap_axes(&faceted, area, axis_options));
            output.push_str(&heatmap_plot(&faceted, area));
        } else {
            output.push_str(&axes_with_options(&faceted, area, &x, &y, axis_options));
            output.push_str(&plot_layers_with_style_domain(
                &faceted,
                artifact,
                area,
                &x,
                &y,
                FACET_MARK_SCALE,
            ));
        }
    }
    output
}

fn facet_column_last_rows(
    artifact: &FigureArtifactV1,
    columns: usize,
    two_dimensional: bool,
) -> Vec<usize> {
    let mut last_rows = vec![0usize; columns.max(1)];
    let row_values = if two_dimensional {
        facet_dimension_values(artifact, 0)
    } else {
        Vec::new()
    };
    let column_values = if two_dimensional {
        facet_dimension_values(artifact, 1)
    } else {
        Vec::new()
    };
    for (index, facet) in artifact.facets.iter().enumerate() {
        let (row, column) = if two_dimensional {
            // 二维 facet 是完整矩阵语义；如果某个 cell 缺失，也应由该列已有的最后一行负责 x axis。
            (
                facet_dimension_index(&row_values, facet, 0),
                facet_dimension_index(&column_values, facet, 1),
            )
        } else {
            (index / columns.max(1), index % columns.max(1))
        };
        if let Some(last_row) = last_rows.get_mut(column) {
            *last_row = (*last_row).max(row);
        }
    }
    last_rows
}

fn is_two_dimensional_facet(artifact: &FigureArtifactV1) -> bool {
    artifact
        .facets
        .first()
        .map(|facet| facet.dimensions.len() == 2)
        .unwrap_or(false)
}

fn facet_dimension_values(artifact: &FigureArtifactV1, index: usize) -> Vec<String> {
    let mut values = artifact
        .facets
        .iter()
        .filter_map(|facet| {
            facet
                .dimensions
                .get(index)
                .map(|dimension| dimension.value.clone())
        })
        .collect::<Vec<_>>();
    values.sort_by(|left, right| compare_natural(left, right));
    values.dedup();
    values
}

fn facet_dimension_index(values: &[String], facet: &FigureFacetV1, index: usize) -> usize {
    facet
        .dimensions
        .get(index)
        .and_then(|dimension| {
            values
                .iter()
                .position(|candidate| candidate == &dimension.value)
        })
        .unwrap_or(0)
}

fn compare_natural(left: &str, right: &str) -> std::cmp::Ordering {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left), Ok(right)) => left
            .partial_cmp(&right)
            .unwrap_or(std::cmp::Ordering::Equal),
        _ => left.cmp(right),
    }
}

fn facet_columns(count: usize) -> usize {
    match count {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    }
}

fn faceted_artifact(artifact: &FigureArtifactV1, facet: &FigureFacetV1) -> FigureArtifactV1 {
    let mut filtered = artifact.clone();
    filtered.facets = Vec::new();
    filtered.panels = Vec::new();
    filtered.series = artifact
        .series
        .iter()
        .filter_map(|series| {
            let points = series
                .points
                .iter()
                .filter(|point| point_in_facet(point, facet))
                .cloned()
                .collect::<Vec<_>>();
            (!points.is_empty()).then(|| FigureSeriesV1 {
                key: series.key.clone(),
                label: series.label.clone(),
                style_key: series.style_key.clone(),
                style_label: series.style_label.clone(),
                points,
            })
        })
        .collect();
    filtered
}

fn point_in_facet(point: &FigurePointV1, facet: &FigureFacetV1) -> bool {
    let Some(reference) = &point.result_ref else {
        return false;
    };
    facet.dimensions.iter().all(|facet_dimension| {
        reference.dimensions.iter().any(|point_dimension| {
            point_dimension.key == facet_dimension.key
                && point_dimension.value == facet_dimension.value
        })
    })
}

fn axes(artifact: &FigureArtifactV1, area: PlotArea, x: &XAxisScale, y: &LinearScale) -> String {
    axes_with_options(artifact, area, x, y, AxisOptions::full())
}

fn axes_with_options(
    artifact: &FigureArtifactV1,
    area: PlotArea,
    x: &XAxisScale,
    y: &LinearScale,
    options: AxisOptions,
) -> String {
    let mut output = String::new();
    output.push_str(&line(
        area.left,
        area.bottom(),
        area.right(),
        area.bottom(),
        "axis",
    ));
    output.push_str(&line(area.left, area.top, area.left, area.bottom(), "axis"));
    for tick in y.ticks() {
        let y_pos = y.position(tick);
        output.push_str(&line(area.left, y_pos, area.right(), y_pos, "grid"));
        if options.show_y_ticks {
            output.push_str(&text(
                area.left - 8.0,
                y_pos + 3.5,
                if options.compact_ticks {
                    "tick facet-tick"
                } else {
                    "tick"
                },
                "end",
                &fmt(tick),
            ));
        }
    }
    if let Some(values) = x.category_values() {
        let show_category_labels =
            options.show_x_ticks && should_show_category_tick_labels(artifact, values);
        for value in values {
            let coordinate = FigureCoordinateValueV1::category(value.clone());
            if let Some(x_pos) = x.position(&coordinate) {
                if !artifact.layer_plan.bar_layer {
                    output.push_str(&line(
                        x_pos,
                        area.bottom(),
                        x_pos,
                        area.bottom() + 5.0,
                        "axis",
                    ));
                }
                if show_category_labels {
                    output.push_str(&text(
                        x_pos,
                        area.bottom() + 18.0,
                        if options.compact_ticks {
                            "tick facet-tick"
                        } else {
                            "tick"
                        },
                        "middle",
                        value,
                    ));
                }
            }
        }
    } else if let Some(ticks) = x.linear_ticks() {
        for tick in filtered_axis_ticks(ticks, x, options.compact_ticks) {
            let coordinate = FigureCoordinateValueV1::number(tick);
            if let Some(x_pos) = x.position(&coordinate) {
                output.push_str(&line(x_pos, area.top, x_pos, area.bottom(), "grid"));
                output.push_str(&line(
                    x_pos,
                    area.bottom(),
                    x_pos,
                    area.bottom() + 5.0,
                    "axis",
                ));
                if options.show_x_ticks {
                    output.push_str(&text(
                        x_pos,
                        area.bottom() + 18.0,
                        if options.compact_ticks {
                            "tick facet-tick"
                        } else {
                            "tick"
                        },
                        "middle",
                        &fmt(tick),
                    ));
                }
            }
        }
    }
    let x_label_y = if panel_reserved_height(artifact) > 0.0 {
        risk_table_bottom(artifact, area) + 24.0
    } else {
        area.bottom() + 48.0
    };
    if options.show_x_label {
        output.push_str(&text(
            area.left + area.width / 2.0,
            x_label_y,
            "axis-label",
            "middle",
            &artifact.x.label,
        ));
    }
    if options.show_y_label {
        output.push_str(&format!(
            r#"<g transform="translate(20,{}) rotate(-90)">{}</g>"#,
            fmt(area.top + area.height / 2.0),
            text(0.0, 0.0, "axis-label", "middle", &artifact.y.label)
        ));
    }
    output
}

fn should_show_category_tick_labels(artifact: &FigureArtifactV1, values: &[String]) -> bool {
    // 瀑布图按疗效值排序，x 轴位置表示受试者序列。正式论文/CSR 图通常不逐个打印
    // subject ID，避免标签拥挤和受试者标识暴露；mark provenance 仍保留在 data attrs。
    !artifact.layer_plan.bar_layer && values.len() <= 24
}

fn filtered_axis_ticks(ticks: Vec<f64>, x: &XAxisScale, compact: bool) -> Vec<f64> {
    if !compact {
        return ticks;
    }
    let mut output = Vec::new();
    let mut last_label_end: Option<f64> = None;
    for tick in ticks {
        let Some(position) = x.position(&FigureCoordinateValueV1::number(tick)) else {
            continue;
        };
        let label_half_width = estimated_tick_label_width(&fmt(tick)) / 2.0;
        let label_start = position - label_half_width;
        let label_end = position + label_half_width;
        if last_label_end
            .map(|last_end| label_start >= last_end + 6.0)
            .unwrap_or(true)
        {
            output.push(tick);
            last_label_end = Some(label_end);
        }
    }
    output
}

fn estimated_tick_label_width(label: &str) -> f64 {
    label.chars().count() as f64 * 5.2
}

fn panels(artifact: &FigureArtifactV1, area: PlotArea, x: &XAxisScale) -> String {
    artifact
        .panels
        .iter()
        .filter(|panel| panel.kind == "risk_table")
        .map(|panel| risk_table_panel(panel, area, x))
        .collect::<Vec<_>>()
        .join("")
}

fn risk_table_panel(
    panel: &crate::bound_figure::FigurePanelV1,
    area: PlotArea,
    x: &XAxisScale,
) -> String {
    let panel_top = area.bottom() + 44.0;
    let first_row_y = panel_top + 22.0;
    let mut output = String::new();
    output.push_str(&text(
        area.left,
        panel_top,
        "panel-title",
        "start",
        &panel.title,
    ));
    for (row_index, row) in panel.rows.iter().enumerate() {
        let y_pos = first_row_y + row_index as f64 * 18.0;
        output.push_str(&text(
            area.left - 8.0,
            y_pos,
            "risk-table-row",
            "end",
            &row.label,
        ));
        for cell in &row.cells {
            let x_pos = cell
                .column_key
                .parse::<f64>()
                .ok()
                .and_then(|value| x.position(&FigureCoordinateValueV1::number(value)))
                .unwrap_or(area.left);
            let attrs = [
                cell.atom_id
                    .as_ref()
                    .map(|atom_id| format!(r#" data-atom-id="{}""#, escape_xml(atom_id)))
                    .unwrap_or_default(),
                cell.result_ref
                    .as_ref()
                    .map(|reference| {
                        format!(
                            r#" data-semantic-unit-id="{}" data-metric-key="{}""#,
                            escape_xml(&reference.semantic_unit_id),
                            escape_xml(&reference.metric_key)
                        )
                    })
                    .unwrap_or_default(),
            ]
            .join("");
            output.push_str(&format!(
                r#"<text x="{}" y="{}" class="risk-table-cell" text-anchor="middle"{}>{}</text>"#,
                fmt(x_pos),
                fmt(y_pos),
                attrs,
                escape_xml(&cell.text)
            ));
        }
    }
    output
}

fn risk_table_bottom(artifact: &FigureArtifactV1, area: PlotArea) -> f64 {
    artifact
        .panels
        .iter()
        .filter(|panel| panel.kind == "risk_table")
        .map(|panel| area.bottom() + 44.0 + 22.0 + panel.rows.len() as f64 * 18.0)
        .fold(area.bottom(), f64::max)
}

fn mean_line(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    mark_scale: f64,
    dodge: &DodgeContext,
    explicit_dodge: bool,
) -> String {
    let commands = series
        .points
        .iter()
        .filter_map(|point| {
            Some((
                profile_x_position(
                    x,
                    point,
                    series,
                    series_index,
                    series_count,
                    dodge,
                    explicit_dodge,
                )?,
                y.position(point.y.as_number()?),
            ))
        })
        .enumerate()
        .map(|(index, (x_pos, y_pos))| {
            if index == 0 {
                format!("M {} {}", fmt(x_pos), fmt(y_pos))
            } else {
                format!("L {} {}", fmt(x_pos), fmt(y_pos))
            }
        })
        .collect::<Vec<_>>();
    if commands.len() < 2 {
        return String::new();
    }
    let facet_class = if mark_scale < 1.0 { " facet-mark" } else { "" };
    let overlay_class = if is_individual_overlay_series(series) {
        " individual-line"
    } else {
        ""
    };
    path(
        &commands.join(" "),
        &format!("mean-line {class_name}{facet_class}{overlay_class}"),
    )
}

fn ci_band(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    dodge: &DodgeContext,
    explicit_dodge: bool,
) -> String {
    let points = series
        .points
        .iter()
        .filter_map(|point| {
            let interval = point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::Y)?;
            Some((
                profile_x_position(
                    x,
                    point,
                    series,
                    series_index,
                    series_count,
                    dodge,
                    explicit_dodge,
                )?,
                y.position(interval.high),
                y.position(interval.low),
            ))
        })
        .collect::<Vec<_>>();
    if points.len() < 2 {
        return String::new();
    }

    let mut commands = Vec::new();
    for (index, (x_pos, upper_y, _)) in points.iter().copied().enumerate() {
        commands.push(format!(
            "{} {} {}",
            if index == 0 { "M" } else { "L" },
            fmt(x_pos),
            fmt(upper_y)
        ));
    }
    for (x_pos, _, lower_y) in points.iter().rev().copied() {
        commands.push(format!("L {} {}", fmt(x_pos), fmt(lower_y)));
    }
    commands.push("Z".to_string());
    path(&commands.join(" "), &format!("ci-band {class_name}"))
}

fn step_curve(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
) -> String {
    let points = series
        .points
        .iter()
        .filter(|point| point_metric(point) == Some("survival"))
        .filter_map(|point| {
            Some((
                x.compact_group_position(&point.x, series_index, series_count)?,
                y.position(point.y.as_number()?),
            ))
        })
        .collect::<Vec<_>>();
    if points.len() < 2 {
        return String::new();
    }

    let mut commands = Vec::new();
    for (index, (x_pos, y_pos)) in points.iter().copied().enumerate() {
        if index == 0 {
            commands.push(format!("M {} {}", fmt(x_pos), fmt(y_pos)));
            continue;
        }
        let (_, previous_y) = points[index - 1];
        commands.push(format!("L {} {}", fmt(x_pos), fmt(previous_y)));
        commands.push(format!("L {} {}", fmt(x_pos), fmt(y_pos)));
    }
    path(&commands.join(" "), &format!("km-step {class_name}"))
}

fn km_step_band(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
) -> String {
    let points = series
        .points
        .iter()
        .filter(|point| point_metric(point) == Some("survival"))
        .filter_map(|point| {
            let interval = point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::Y)?;
            Some((
                x.compact_group_position(&point.x, series_index, series_count)?,
                y.position(interval.high),
                y.position(interval.low),
            ))
        })
        .collect::<Vec<_>>();
    if points.len() < 2 {
        return String::new();
    }

    let mut commands = Vec::new();
    for (index, (x_pos, upper_y, _)) in points.iter().copied().enumerate() {
        if index == 0 {
            commands.push(format!("M {} {}", fmt(x_pos), fmt(upper_y)));
            continue;
        }
        let (_, previous_upper_y, _) = points[index - 1];
        commands.push(format!("L {} {}", fmt(x_pos), fmt(previous_upper_y)));
        commands.push(format!("L {} {}", fmt(x_pos), fmt(upper_y)));
    }
    for index in (0..points.len()).rev() {
        let (x_pos, _, lower_y) = points[index];
        if index == points.len() - 1 {
            commands.push(format!("L {} {}", fmt(x_pos), fmt(lower_y)));
            continue;
        }
        let (_, _, next_lower_y) = points[index + 1];
        commands.push(format!("L {} {}", fmt(x_pos), fmt(next_lower_y)));
        commands.push(format!("L {} {}", fmt(x_pos), fmt(lower_y)));
    }
    commands.push("Z".to_string());
    path(&commands.join(" "), &format!("km-ci-band {class_name}"))
}

fn censor_marks(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
) -> String {
    let half_height = 5.0;
    series
        .points
        .iter()
        .filter(|point| point_metric(point) == Some("censor"))
        .filter_map(|point| {
            let x_pos = x.compact_group_position(&point.x, series_index, series_count)?;
            let y_pos = y.position(point.y.as_number()?);
            Some(line_with_attrs(
                x_pos,
                y_pos - half_height,
                x_pos,
                y_pos + half_height,
                &format!("km-censor {class_name}"),
                &point_attrs(series, point),
            ))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn forest_axes(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let x = forest_x_scale(artifact, area);
    let rows = forest_rows(artifact);
    let mut output = String::new();

    output.push_str(&text(
        area.left + area.width / 2.0,
        area.top - 12.0,
        "forest-table-header",
        "middle",
        &forest_plot_header_label(artifact),
    ));
    output.push_str(&line(
        area.left,
        area.top - 4.0,
        area.right(),
        area.top - 4.0,
        "grid",
    ));
    output.push_str(&line(
        area.left,
        area.bottom(),
        area.right(),
        area.bottom(),
        "axis",
    ));
    for tick in forest_labeled_ticks(&x) {
        let x_pos = x.horizontal_position(tick);
        output.push_str(&line(x_pos, area.top, x_pos, area.bottom(), "grid"));
        output.push_str(&text(
            x_pos,
            area.bottom() + 22.0,
            "tick",
            "middle",
            &fmt(tick),
        ));
    }
    if let Some(reference) = forest_reference_value(artifact) {
        let x_pos = x.horizontal_position(reference);
        if x_pos >= area.left && x_pos <= area.right() {
            output.push_str(&line(
                x_pos,
                area.top,
                x_pos,
                area.bottom(),
                "forest-reference",
            ));
        }
    }
    for row in &rows {
        let y_pos = forest_row_position(row, &rows, area);
        if !has_left_data_table(artifact) {
            output.push_str(&text(area.left - 10.0, y_pos + 4.0, "tick", "end", row));
        }
    }
    output
}

fn forest_left_data_table(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let Some(panel) = artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "left_table")
    else {
        return String::new();
    };
    let table_width = forest_left_table_width(artifact).unwrap_or(240.0);
    let left = area.left - table_width - 16.0;
    let right = area.left - 16.0;
    forest_data_table(panel, artifact, area, left, right)
}

fn forest_right_data_table(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let Some(panel) = artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "right_table")
    else {
        return String::new();
    };
    let table_width = forest_right_table_width(artifact).unwrap_or(160.0);
    let left = area.right() + 16.0;
    let right = left + table_width;
    forest_data_table(panel, artifact, area, left, right)
}

fn forest_data_table(
    panel: &crate::bound_figure::FigurePanelV1,
    artifact: &FigureArtifactV1,
    area: PlotArea,
    left: f64,
    right: f64,
) -> String {
    let rows = forest_rows(artifact);
    let columns = forest_table_column_positions(panel, left, right);
    let mut output = String::new();

    for column in &panel.columns {
        if let Some((x_pos, anchor)) = columns.get(&column.key) {
            output.push_str(&text(
                *x_pos,
                area.top - 12.0,
                "forest-table-header",
                anchor,
                &column.label,
            ));
        }
    }
    output.push_str(&line(left, area.top - 4.0, right, area.top - 4.0, "grid"));

    for row in &panel.rows {
        let y_pos = forest_row_position(&row.key, &rows, area);
        let is_section = row.row_kind.as_deref() == Some("section");
        if is_section {
            output.push_str(&line(left, y_pos - 12.0, right, y_pos - 12.0, "grid"));
        }
        for cell in &row.cells {
            if let Some((x_pos, anchor)) = columns.get(&cell.column_key) {
                let indent = if cell.column_key == "label" {
                    f64::from(row.indent_level.unwrap_or(0)) * 12.0
                } else {
                    0.0
                };
                let class_name = if is_section {
                    "forest-table-cell forest-section-cell"
                } else {
                    "forest-table-cell"
                };
                let attrs = [
                    cell.atom_id
                        .as_ref()
                        .map(|atom_id| format!(r#" data-atom-id="{}""#, escape_xml(atom_id)))
                        .unwrap_or_default(),
                    cell.result_ref
                        .as_ref()
                        .map(|reference| {
                            format!(
                                r#" data-semantic-unit-id="{}" data-metric-key="{}""#,
                                escape_xml(&reference.semantic_unit_id),
                                escape_xml(&reference.metric_key)
                            )
                        })
                        .unwrap_or_default(),
                ]
                .join("");
                output.push_str(&format!(
                    r#"<text x="{}" y="{}" class="{}" text-anchor="{}"{}>{}</text>"#,
                    fmt(*x_pos + indent),
                    fmt(y_pos + 4.0),
                    class_name,
                    anchor,
                    attrs,
                    escape_xml(&cell.text)
                ));
            }
        }
    }
    output
}

fn forest_table_column_positions(
    panel: &crate::bound_figure::FigurePanelV1,
    left: f64,
    right: f64,
) -> BTreeMap<String, (f64, &'static str)> {
    let mut positions = BTreeMap::new();
    let table_width = right - left;
    let label_max = if table_width >= 380.0 { 230.0 } else { 170.0 };
    let label_width = (table_width * 0.46).clamp(110.0, label_max);
    let remaining = (right - left - label_width).max(90.0);
    let numeric_count = panel.columns.len().saturating_sub(1).max(1) as f64;
    let numeric_step = remaining / numeric_count;
    for (index, column) in panel.columns.iter().enumerate() {
        if index == 0 {
            positions.insert(column.key.clone(), (left, "start"));
        } else {
            let x_pos = left + label_width + numeric_step * (index as f64 - 0.5);
            positions.insert(column.key.clone(), (x_pos, "middle"));
        }
    }
    positions
}

fn has_left_data_table(artifact: &FigureArtifactV1) -> bool {
    artifact
        .panels
        .iter()
        .any(|panel| panel.kind == "data_table" && panel_region(panel) == "left_table")
}

fn forest_plot_header_label(artifact: &FigureArtifactV1) -> String {
    artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "left_table")
        .and_then(|panel| {
            panel
                .columns
                .iter()
                .find(|column| column.key == "ci")
                .map(|column| column.label.clone())
        })
        .unwrap_or_else(|| artifact.x.label.clone())
}

fn panel_region(panel: &crate::bound_figure::FigurePanelV1) -> &str {
    panel
        .region
        .as_deref()
        .unwrap_or_else(|| match panel.placement.as_deref() {
            Some("left") => "left_table",
            Some("right") => "right_table",
            Some("bottom") => "bottom_table",
            Some("top") => "top_table",
            _ => "left_table",
        })
}

fn forest_plot(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let x = forest_x_scale(artifact, area);
    let rows = forest_rows(artifact);
    let mut output = String::new();

    for (series_index, series) in artifact.series.iter().enumerate() {
        let class_name = series_class(series_index);
        for point in &series.points {
            let (Some(row), Some(estimate)) = (point.y.as_category(), point.x.as_number()) else {
                continue;
            };
            let y_pos = forest_row_position(row, &rows, area);
            let attrs = point_attrs(series, point);
            if let Some(interval) = point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::X)
            {
                let low_x = x.horizontal_position(interval.low);
                let high_x = x.horizontal_position(interval.high);
                output.push_str(&line_with_attrs(
                    low_x,
                    y_pos,
                    high_x,
                    y_pos,
                    &format!("forest-ci {class_name}"),
                    &attrs,
                ));
                output.push_str(&line_with_attrs(
                    low_x,
                    y_pos - CI_CAP_HALF_WIDTH,
                    low_x,
                    y_pos + CI_CAP_HALF_WIDTH,
                    &format!("forest-ci {class_name}"),
                    &attrs,
                ));
                output.push_str(&line_with_attrs(
                    high_x,
                    y_pos - CI_CAP_HALF_WIDTH,
                    high_x,
                    y_pos + CI_CAP_HALF_WIDTH,
                    &format!("forest-ci {class_name}"),
                    &attrs,
                ));
            }
            output.push_str(&circle_with_attrs(
                x.horizontal_position(estimate),
                y_pos,
                3.8,
                &format!("forest-point {class_name}"),
                &attrs,
            ));
        }
    }
    output
}

#[derive(Debug, Clone, Copy)]
enum ForestXScale {
    Linear(LinearScale),
    Log(LogScale),
}

impl ForestXScale {
    fn horizontal_position(&self, value: f64) -> f64 {
        match self {
            Self::Linear(scale) => scale.horizontal_position(value),
            Self::Log(scale) => scale.horizontal_position(value),
        }
    }

    fn ticks(&self) -> Vec<f64> {
        match self {
            Self::Linear(scale) => scale.ticks(),
            Self::Log(scale) => scale.ticks(),
        }
    }
}

fn forest_labeled_ticks(scale: &ForestXScale) -> Vec<f64> {
    let min_spacing = 44.0;
    let mut selected = Vec::new();
    let mut last_x = f64::NEG_INFINITY;
    for tick in scale.ticks() {
        let x_pos = scale.horizontal_position(tick);
        if x_pos - last_x >= min_spacing {
            selected.push(tick);
            last_x = x_pos;
        }
    }
    selected
}

#[derive(Debug, Clone, Copy)]
struct LogScale {
    min: f64,
    max: f64,
    area: PlotArea,
}

impl LogScale {
    fn new(min: f64, max: f64, area: PlotArea) -> Self {
        let min = min.max(f64::MIN_POSITIVE);
        let max = max.max(min * 10.0);
        let domain_min = 10_f64.powf(min.log10().floor());
        let domain_max = 10_f64.powf(max.log10().ceil());
        Self {
            min: domain_min,
            max: domain_max.max(domain_min * 10.0),
            area,
        }
    }

    fn horizontal_position(&self, value: f64) -> f64 {
        let value = value.max(f64::MIN_POSITIVE);
        let ratio = (value.log10() - self.min.log10()) / (self.max.log10() - self.min.log10());
        self.area.left + ratio * self.area.width
    }

    fn ticks(&self) -> Vec<f64> {
        let candidates = [0.001, 0.01, 0.1, 1.0, 10.0, 100.0, 1000.0, 10000.0];
        candidates
            .into_iter()
            .filter(|value| *value >= self.min && *value <= self.max)
            .collect()
    }
}

fn forest_x_scale(artifact: &FigureArtifactV1, area: PlotArea) -> ForestXScale {
    let values = artifact
        .series
        .iter()
        .flat_map(|series| {
            series.points.iter().flat_map(|point| {
                let interval_values = point
                    .interval
                    .as_ref()
                    .filter(|interval| interval.axis == FigureIntervalAxisV1::X)
                    .into_iter()
                    .flat_map(|interval| [interval.low, interval.high].into_iter().map(Some));
                [point.x.as_number()]
                    .into_iter()
                    .chain(interval_values)
                    .flatten()
                    .filter(|value| value.is_finite())
            })
        })
        .collect::<Vec<_>>();
    let mut min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let mut max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if let Some(reference) = forest_reference_value(artifact) {
        min = min.min(reference);
        max = max.max(reference);
    }
    if !min.is_finite() || !max.is_finite() {
        return ForestXScale::Linear(LinearScale::new(-1.0, 1.0, area));
    }
    if artifact.x.scale == FigureAxisScaleV1::Log {
        let positive_values = values
            .iter()
            .copied()
            .filter(|value| *value > 0.0 && value.is_finite())
            .collect::<Vec<_>>();
        if positive_values.is_empty() {
            return ForestXScale::Linear(LinearScale::new(min, max, area));
        }
        let min = positive_values
            .iter()
            .copied()
            .fold(f64::INFINITY, f64::min);
        let max = positive_values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        return ForestXScale::Log(LogScale::new(min.min(1.0), max.max(1.0), area));
    }
    ForestXScale::Linear(LinearScale::new(min, max, area))
}

fn forest_rows(artifact: &FigureArtifactV1) -> Vec<String> {
    if let Some(panel) = artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "left_table")
    {
        let rows = panel
            .rows
            .iter()
            .map(|row| row.key.clone())
            .collect::<Vec<_>>();
        if !rows.is_empty() {
            return rows;
        }
    }
    if !artifact.y.order.is_empty() {
        return artifact.y.order.clone();
    }
    let mut rows = artifact
        .series
        .iter()
        .flat_map(|series| {
            series
                .points
                .iter()
                .filter_map(|point| point.y.as_category().map(str::to_string))
        })
        .collect::<Vec<_>>();
    rows.sort();
    rows.dedup();
    rows
}

fn forest_row_position(row: &str, rows: &[String], area: PlotArea) -> f64 {
    let count = rows.len().max(1);
    let index = rows
        .iter()
        .position(|candidate| candidate == row)
        .unwrap_or(0);
    area.top + area.height * (index as f64 + 0.5) / count as f64
}

fn forest_reference_value(artifact: &FigureArtifactV1) -> Option<f64> {
    let values = artifact
        .series
        .iter()
        .flat_map(|series| {
            series.points.iter().flat_map(|point| {
                let interval_values = point
                    .interval
                    .as_ref()
                    .filter(|interval| interval.axis == FigureIntervalAxisV1::X)
                    .into_iter()
                    .flat_map(|interval| [interval.low, interval.high].into_iter().map(Some));
                [point.x.as_number()]
                    .into_iter()
                    .chain(interval_values)
                    .flatten()
                    .filter(|value| value.is_finite())
            })
        })
        .collect::<Vec<_>>();
    if values.is_empty() {
        return None;
    }
    if values.iter().all(|value| *value > 0.0) {
        Some(1.0)
    } else {
        Some(0.0)
    }
}

fn ci_whiskers(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    dodge: &DodgeContext,
    explicit_dodge: bool,
) -> String {
    let mut output = String::new();
    for point in &series.points {
        let (Some(x_pos), Some(low), Some(high)) = (
            profile_x_position(
                x,
                point,
                series,
                series_index,
                series_count,
                dodge,
                explicit_dodge,
            ),
            point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::Y)
                .map(|interval| interval.low),
            point
                .interval
                .as_ref()
                .filter(|interval| interval.axis == FigureIntervalAxisV1::Y)
                .map(|interval| interval.high),
        ) else {
            continue;
        };
        let low_y = y.position(low);
        let high_y = y.position(high);
        let attrs = point_attrs(series, point);
        output.push_str(&line_with_attrs(
            x_pos,
            high_y,
            x_pos,
            low_y,
            &format!("ci-whisker {class_name}"),
            &attrs,
        ));
        output.push_str(&line_with_attrs(
            x_pos - CI_CAP_HALF_WIDTH,
            high_y,
            x_pos + CI_CAP_HALF_WIDTH,
            high_y,
            &format!("ci-whisker {class_name}"),
            &attrs,
        ));
        output.push_str(&line_with_attrs(
            x_pos - CI_CAP_HALF_WIDTH,
            low_y,
            x_pos + CI_CAP_HALF_WIDTH,
            low_y,
            &format!("ci-whisker {class_name}"),
            &attrs,
        ));
    }
    output
}

fn mean_points(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    dodge: &DodgeContext,
    explicit_dodge: bool,
    mark_scale: f64,
    aesthetic_context: &MarkAestheticContext,
) -> String {
    let facet_class = if mark_scale < 1.0 { " facet-mark" } else { "" };
    let has_box_overlay = series
        .points
        .iter()
        .any(|point| point.box_summary.is_some());
    series
        .points
        .iter()
        .enumerate()
        .filter_map(|(point_index, point)| {
            if point.box_summary.is_some() {
                return None;
            }
            let jitter = point_jitter_pixels(point);
            let radius = point_radius(point, aesthetic_context) * mark_scale;
            let base_x = if has_box_overlay {
                let box_width = dodge.mark_width(x, &point.x, series_index, series_count);
                let box_center = dodge.group_position(x, &point.x, series_index, series_count)?;
                box_overlay_point_center(box_center, box_width, radius, mark_scale)
            } else {
                profile_x_position(
                    x,
                    point,
                    series,
                    series_index,
                    series_count,
                    dodge,
                    explicit_dodge,
                )?
            };
            let base_y = y.position(point.y.as_number()?);
            let point_jitter = if jitter > 0.0 {
                jitter
            } else if has_box_overlay {
                5.0 * mark_scale
            } else {
                0.0
            };
            let (jitter_x, jitter_y) = if has_box_overlay && jitter <= 0.0 {
                (tidy_box_point_offset(series, point_index, y, radius), 0.0)
            } else {
                deterministic_jitter_offsets(series, point, point_jitter)
            };
            let attrs = point_attrs_for_mark(series, point, aesthetic_context);
            Some(point_marker(
                base_x + jitter_x,
                base_y + jitter_y,
                radius,
                &format!("mean-point {class_name}{facet_class}"),
                point_shape_value(point),
                &attrs,
            ))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn tidy_box_point_offset(
    series: &FigureSeriesV1,
    point_index: usize,
    y: &LinearScale,
    radius: f64,
) -> f64 {
    let Some(target) = series.points.get(point_index) else {
        return 0.0;
    };
    let Some(target_value) = target.y.as_number() else {
        return 0.0;
    };
    let target_x = target.x.display_value();
    let target_y = y.position(target_value);
    let mut neighbors = series
        .points
        .iter()
        .enumerate()
        .filter(|(_, point)| point.box_summary.is_none() && point.x.display_value() == target_x)
        .filter_map(|(index, point)| Some((index, y.position(point.y.as_number()?))))
        .filter(|(_, y_pos)| (*y_pos - target_y).abs() <= 0.5)
        .collect::<Vec<_>>();
    if neighbors.len() <= 1 {
        return 0.0;
    }
    neighbors.sort_by(|left, right| {
        left.1
            .partial_cmp(&right.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| left.0.cmp(&right.0))
    });
    let rank = neighbors
        .iter()
        .position(|(index, _)| *index == point_index)
        .unwrap_or(0);
    centered_stack_lane(rank, neighbors.len()) * (radius * 1.65).clamp(5.5, 7.8)
}

fn centered_stack_lane(rank: usize, count: usize) -> f64 {
    rank as f64 - (count.saturating_sub(1) as f64 / 2.0)
}

fn box_overlay_point_center(box_center: f64, box_width: f64, radius: f64, mark_scale: f64) -> f64 {
    let gap = (radius * 1.7).max(6.0 * mark_scale);
    box_center + box_width / 2.0 + gap + radius
}

#[derive(Debug, Clone, Copy, Default)]
struct MarkAestheticContext {
    size_min: Option<f64>,
    size_max: Option<f64>,
    alpha_min: Option<f64>,
    alpha_max: Option<f64>,
}

fn mark_aesthetic_context(artifact: &FigureArtifactV1) -> MarkAestheticContext {
    let size_values = artifact
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(point_size_value)
        .collect::<Vec<_>>();
    let alpha_values = artifact
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .filter_map(point_alpha_raw_value)
        .collect::<Vec<_>>();
    MarkAestheticContext {
        size_min: finite_min(&size_values),
        size_max: finite_max(&size_values),
        alpha_min: finite_min(&alpha_values),
        alpha_max: finite_max(&alpha_values),
    }
}

fn point_radius(point: &FigurePointV1, context: &MarkAestheticContext) -> f64 {
    let Some(value) = point_size_value(point) else {
        return 3.8;
    };
    let min = context.size_min.unwrap_or(value);
    let max = context.size_max.unwrap_or(value);
    if (max - min).abs() < 1e-9 {
        return value.clamp(2.4, 8.0);
    }
    2.8 + ((value - min) / (max - min)).clamp(0.0, 1.0) * 4.4
}

fn point_jitter_pixels(point: &FigurePointV1) -> f64 {
    let Some(value) = dimension_value_from_point(point, "FIGURE_JITTER") else {
        return 0.0;
    };
    let parsed = value.parse::<f64>().unwrap_or(0.0).abs();
    if parsed <= 1.0 {
        parsed * 12.0
    } else {
        parsed.min(18.0)
    }
}

fn deterministic_jitter_offsets(
    series: &FigureSeriesV1,
    point: &FigurePointV1,
    jitter: f64,
) -> (f64, f64) {
    if jitter <= 0.0 {
        return (0.0, 0.0);
    }
    let seed = format!(
        "{}:{}:{}:{}",
        series.key,
        point.atom_id.as_deref().unwrap_or_default(),
        point.x.display_value(),
        point.y.display_value()
    );
    let hash = stable_hash(&seed);
    let unit_x = ((hash & 0xffff) as f64 / 65535.0) * 2.0 - 1.0;
    let unit_y = (((hash >> 16) & 0xffff) as f64 / 65535.0) * 2.0 - 1.0;
    (unit_x * jitter, unit_y * jitter * 0.55)
}

fn stable_hash(value: &str) -> u64 {
    value.bytes().fold(1469598103934665603u64, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(1099511628211)
    })
}

fn point_size_value(point: &FigurePointV1) -> Option<f64> {
    dimension_value_from_point(point, "FIGURE_SIZE")?
        .parse()
        .ok()
}

fn point_alpha_raw_value(point: &FigurePointV1) -> Option<f64> {
    dimension_value_from_point(point, "FIGURE_ALPHA")?
        .parse()
        .ok()
}

fn point_alpha_value(point: &FigurePointV1, context: &MarkAestheticContext) -> Option<f64> {
    let value = point_alpha_raw_value(point)?;
    if (0.0..=1.0).contains(&value) {
        return Some(value.clamp(0.05, 1.0));
    }
    let min = context.alpha_min.unwrap_or(value);
    let max = context.alpha_max.unwrap_or(value);
    if (max - min).abs() < 1e-9 {
        return Some(0.72);
    }
    Some(0.35 + ((value - min) / (max - min)).clamp(0.0, 1.0) * 0.55)
}

fn finite_min(values: &[f64]) -> Option<f64> {
    values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .reduce(f64::min)
}

fn finite_max(values: &[f64]) -> Option<f64> {
    values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .reduce(f64::max)
}

fn point_marker(
    x: f64,
    y: f64,
    radius: f64,
    class_name: &str,
    shape_value: Option<&str>,
    attrs: &[(&str, String)],
) -> String {
    match marker_shape(shape_value) {
        MarkerShape::Circle => circle_with_attrs(x, y, radius, class_name, attrs),
        MarkerShape::Square => rect_with_attrs(
            x - radius,
            y - radius,
            radius * 2.0,
            radius * 2.0,
            class_name,
            attrs,
        ),
        MarkerShape::Triangle => path_with_attrs(
            &format!(
                "M {} {} L {} {} L {} {} Z",
                fmt(x),
                fmt(y - radius * 1.2),
                fmt(x + radius * 1.15),
                fmt(y + radius),
                fmt(x - radius * 1.15),
                fmt(y + radius)
            ),
            class_name,
            attrs,
        ),
        MarkerShape::Diamond => path_with_attrs(
            &format!(
                "M {} {} L {} {} L {} {} L {} {} Z",
                fmt(x),
                fmt(y - radius * 1.2),
                fmt(x + radius * 1.2),
                fmt(y),
                fmt(x),
                fmt(y + radius * 1.2),
                fmt(x - radius * 1.2),
                fmt(y)
            ),
            class_name,
            attrs,
        ),
        MarkerShape::Cross => [
            line_with_attrs(
                x - radius,
                y - radius,
                x + radius,
                y + radius,
                class_name,
                attrs,
            ),
            line_with_attrs(
                x - radius,
                y + radius,
                x + radius,
                y - radius,
                class_name,
                attrs,
            ),
        ]
        .join(""),
    }
}

#[derive(Debug, Clone, Copy)]
enum MarkerShape {
    Circle,
    Square,
    Triangle,
    Diamond,
    Cross,
}

fn marker_shape(shape_value: Option<&str>) -> MarkerShape {
    let Some(value) = shape_value else {
        return MarkerShape::Circle;
    };
    match stable_shape_index(value) {
        0 => MarkerShape::Circle,
        1 => MarkerShape::Square,
        2 => MarkerShape::Triangle,
        3 => MarkerShape::Diamond,
        _ => MarkerShape::Cross,
    }
}

fn stable_shape_index(value: &str) -> usize {
    let normalized = value.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "female" | "f" | "low" | "biomarker low" | "placebo" => 0,
        "male" | "m" | "high" | "biomarker high" => 1,
        "drug a" | "low dose" | "medium" | "moderate" => 2,
        "drug b" | "high dose" => 3,
        _ => {
            normalized.bytes().fold(0usize, |acc, byte| {
                acc.wrapping_mul(31).wrapping_add(byte as usize)
            }) % 5
        }
    }
}

fn boxplots(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    dodge: &DodgeContext,
) -> String {
    series
        .points
        .iter()
        .filter_map(|point| {
            let summary = point.box_summary.as_ref()?;
            let box_width = dodge.mark_width(x, &point.x, series_index, series_count);
            let x_pos = dodge.group_position(x, &point.x, series_index, series_count)?;
            Some(boxplot_mark(
                series, point, summary, x_pos, box_width, y, class_name,
            ))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn bars(
    series: &FigureSeriesV1,
    x: &XAxisScale,
    y: &LinearScale,
    class_name: &str,
    series_index: usize,
    series_count: usize,
    dodge_context: &DodgeContext,
    dodge: bool,
) -> String {
    let baseline = y.position(0.0);
    series
        .points
        .iter()
        .filter_map(|point| {
            let x_pos = if dodge {
                dodge_context.group_position(x, &point.x, series_index, series_count)?
            } else {
                x.position(&point.x)?
            };
            let bar_width = if dodge {
                dodge_context.mark_width(x, &point.x, series_index, series_count)
            } else {
                x.mark_width(1)
            } * 0.82;
            let value = point.y.as_number()?;
            let value_y = y.position(value);
            let top = value_y.min(baseline);
            let height = (value_y - baseline).abs().max(1.0);
            Some(rect_with_attrs(
                x_pos - bar_width / 2.0,
                top,
                bar_width,
                height,
                &format!("bar-body {class_name}"),
                &point_attrs(series, point),
            ))
        })
        .collect::<Vec<_>>()
        .join("")
}

fn stacked_bars(
    artifact: &FigureArtifactV1,
    x: &XAxisScale,
    y: &LinearScale,
    style_domain: &FigureArtifactV1,
) -> String {
    let bar_width = x.mark_width(1) * 0.82;
    let mut totals: BTreeMap<String, f64> = BTreeMap::new();
    let mut output = String::new();
    for series in &artifact.series {
        let class_name = series_class(series_style_index(style_domain, series));
        for point in &series.points {
            let Some(category) = point.x.as_category() else {
                continue;
            };
            let Some(value) = point.y.as_number() else {
                continue;
            };
            let start = *totals.get(category).unwrap_or(&0.0);
            let end = start + value.max(0.0);
            totals.insert(category.to_string(), end);
            let Some(x_pos) = x.position(&point.x) else {
                continue;
            };
            let top = y.position(end);
            let bottom = y.position(start);
            output.push_str(&rect_with_attrs(
                x_pos - bar_width / 2.0,
                top,
                bar_width,
                (bottom - top).abs().max(1.0),
                &format!("bar-body {class_name}"),
                &point_attrs(series, point),
            ));
        }
    }
    output
}

fn reference_lines(
    artifact: &FigureArtifactV1,
    area: PlotArea,
    x: &XAxisScale,
    y: &LinearScale,
) -> String {
    artifact
        .reference_lines
        .iter()
        .filter_map(|reference| match reference.axis {
            FigureIntervalAxisV1::Y => {
                let y_pos = y.position(reference.value);
                let mut output = line(area.left, y_pos, area.right(), y_pos, "reference-line");
                if let Some(label) = &reference.label {
                    output.push_str(&text(
                        area.right() - 4.0,
                        y_pos - 4.0,
                        "reference-line-label",
                        "end",
                        label,
                    ));
                }
                Some(output)
            }
            FigureIntervalAxisV1::X => {
                let x_pos = x.position(&FigureCoordinateValueV1::number(reference.value))?;
                let mut output = line(x_pos, area.top, x_pos, area.bottom(), "reference-line");
                if let Some(label) = &reference.label {
                    output.push_str(&text(
                        x_pos + 4.0,
                        area.top + 12.0,
                        "reference-line-label",
                        "start",
                        label,
                    ));
                }
                Some(output)
            }
        })
        .collect::<Vec<_>>()
        .join("")
}

fn boxplot_mark(
    series: &FigureSeriesV1,
    point: &FigurePointV1,
    summary: &FigureBoxSummaryV1,
    x_pos: f64,
    box_width: f64,
    y: &LinearScale,
    class_name: &str,
) -> String {
    let attrs = point_attrs(series, point);
    let q1_y = y.position(summary.q1);
    let q3_y = y.position(summary.q3);
    let median_y = y.position(summary.median);
    let low = summary.whisker_low.unwrap_or(summary.q1);
    let high = summary.whisker_high.unwrap_or(summary.q3);
    let low_y = y.position(low);
    let high_y = y.position(high);
    let left = x_pos - box_width / 2.0;
    let right = x_pos + box_width / 2.0;
    let box_top = q1_y.min(q3_y);
    let box_height = (q1_y - q3_y).abs().max(1.0);
    let cap_width = box_width * 0.72;
    let cap_left = x_pos - cap_width / 2.0;
    let cap_right = x_pos + cap_width / 2.0;
    let mut output = String::new();

    output.push_str(&line_with_attrs(
        x_pos,
        high_y,
        x_pos,
        low_y,
        &format!("box-whisker {class_name}"),
        &attrs,
    ));
    output.push_str(&line_with_attrs(
        cap_left,
        high_y,
        cap_right,
        high_y,
        &format!("box-whisker {class_name}"),
        &attrs,
    ));
    output.push_str(&line_with_attrs(
        cap_left,
        low_y,
        cap_right,
        low_y,
        &format!("box-whisker {class_name}"),
        &attrs,
    ));
    output.push_str(&rect_with_attrs(
        left,
        box_top,
        box_width,
        box_height,
        &format!("box-body {class_name}"),
        &attrs,
    ));
    output.push_str(&line_with_attrs(
        left,
        median_y,
        right,
        median_y,
        &format!("box-median {class_name}"),
        &attrs,
    ));
    for outlier in &summary.outliers {
        output.push_str(&circle_with_attrs(
            x_pos,
            y.position(*outlier),
            2.7,
            &format!("box-outlier {class_name}"),
            &attrs,
        ));
    }
    output
}

fn legend(artifact: &FigureArtifactV1, area: PlotArea) -> String {
    let mut output = String::new();
    let mut y = area.top;
    let x = area.right() + 16.0;
    for (index, (_, label)) in legend_items(artifact).iter().enumerate() {
        let class_name = series_class(index);
        if artifact.layer_plan.swimmer_layer {
            output.push_str(&swimmer_legend_symbol(x, y - 4.0, label, class_name));
        } else if artifact.layer_plan.bar_layer
            || artifact.layer_plan.grouped_bar_layer
            || artifact.layer_plan.stacked_bar_layer
        {
            output.push_str(&rect_with_attrs(
                x,
                y - 10.0,
                16.0,
                10.0,
                &format!("bar-body {class_name}"),
                &[],
            ));
        } else {
            output.push_str(&line(
                x,
                y - 4.0,
                x + 18.0,
                y - 4.0,
                &format!("mean-line {class_name}"),
            ));
            output.push_str(&point_marker(
                x + 9.0,
                y - 4.0,
                3.4,
                &format!("mean-point {class_name}"),
                legend_shape_value(artifact, index),
                &[],
            ));
        }
        output.push_str(&text(x + 24.0, y, "legend", "start", label));
        y += 18.0;
    }
    if artifact.layer_plan.swimmer_layer && swimmer_has_ongoing(artifact) {
        output.push_str(&swimmer_legend_symbol(x, y - 4.0, "Ongoing", "series-a"));
        output.push_str(&text(x + 24.0, y, "legend", "start", "Ongoing"));
        y += 18.0;
    }
    if !artifact.guides.is_empty() {
        if y > area.top {
            y += 8.0;
        }
        for guide in &artifact.guides {
            output.push_str(&text(x, y, "legend-title", "start", &guide.title));
            y += 18.0;
            for entry in &guide.entries {
                let class_name = "series-a";
                let radius = entry.size.unwrap_or(4.2);
                let opacity = entry.alpha.unwrap_or(0.72);
                let attrs = vec![("opacity", fmt(opacity))];
                output.push_str(&point_marker(
                    x + 9.0,
                    y - 4.0,
                    radius,
                    &format!("mean-point legend-guide-point {class_name}"),
                    None,
                    &attrs,
                ));
                output.push_str(&text(x + 24.0, y, "legend", "start", &entry.label));
                y += 18.0;
            }
            y += 6.0;
        }
    }
    output
}

fn swimmer_legend_symbol(x: f64, y: f64, label: &str, class_name: &str) -> String {
    let normalized = label.to_ascii_lowercase();
    if normalized.contains("death") {
        return [
            line(
                x + 3.0,
                y - 5.0,
                x + 13.0,
                y + 5.0,
                &format!("swimmer-event swimmer-death {class_name}"),
            ),
            line(
                x + 3.0,
                y + 5.0,
                x + 13.0,
                y - 5.0,
                &format!("swimmer-event swimmer-death {class_name}"),
            ),
        ]
        .join("");
    }
    if normalized.contains("response") || normalized.contains("progress") {
        return [
            circle(
                x + 8.0,
                y,
                5.2,
                &format!("swimmer-event-outer {class_name}"),
            ),
            circle(
                x + 8.0,
                y,
                2.4,
                &format!("swimmer-event-inner {class_name}"),
            ),
        ]
        .join("");
    }
    if normalized.contains("ongoing") {
        return path(
            &format!(
                "M {} {} L {} {} L {} {} Z",
                fmt(x + 3.0),
                fmt(y - 6.0),
                fmt(x + 17.0),
                fmt(y),
                fmt(x + 3.0),
                fmt(y + 6.0)
            ),
            &format!("swimmer-arrow {class_name}"),
        );
    }
    format!(
        r#"<rect class="swimmer-segment {class_name}" x="{}" y="{}" width="18" height="9" rx="2" ry="2"/>"#,
        fmt(x),
        fmt(y - 4.5)
    )
}

fn swimmer_has_ongoing(artifact: &FigureArtifactV1) -> bool {
    artifact
        .series
        .iter()
        .flat_map(|series| series.points.iter())
        .any(swimmer_point_is_ongoing)
}

fn series_style_index(artifact: &FigureArtifactV1, series: &FigureSeriesV1) -> usize {
    let key = series.style_key.as_ref().unwrap_or(&series.key);
    legend_items(artifact)
        .iter()
        .position(|(candidate, _)| candidate == key)
        .unwrap_or(0)
}

fn point_attrs(series: &FigureSeriesV1, point: &FigurePointV1) -> Vec<(&'static str, String)> {
    let mut attrs = vec![
        ("data-mark-kind", "figure-point".to_string()),
        ("data-series-key", series.key.clone()),
        ("data-x", point.x.display_value()),
    ];
    if let Some(atom_id) = &point.atom_id {
        attrs.push(("data-atom-id", atom_id.clone()));
    }
    if let Some(result_ref) = &point.result_ref {
        attrs.push(("data-semantic-unit-id", result_ref.semantic_unit_id.clone()));
        attrs.push(("data-metric-key", result_ref.metric_key.clone()));
        if let Some(shape) = shape_value_from_dimensions(&result_ref.dimensions) {
            attrs.push(("data-shape", shape.to_string()));
        }
    }
    attrs
}

fn point_attrs_for_mark(
    series: &FigureSeriesV1,
    point: &FigurePointV1,
    context: &MarkAestheticContext,
) -> Vec<(&'static str, String)> {
    let mut attrs = point_attrs(series, point);
    if let Some(alpha) = point_alpha_value(point, context) {
        attrs.push(("opacity", fmt(alpha)));
    }
    if let Some(size) = dimension_value_from_point(point, "FIGURE_SIZE") {
        attrs.push(("data-size", size.to_string()));
    }
    if let Some(jitter) = dimension_value_from_point(point, "FIGURE_JITTER") {
        attrs.push(("data-jitter", jitter.to_string()));
    }
    attrs
}

fn legend_shape_value(artifact: &FigureArtifactV1, legend_index: usize) -> Option<&str> {
    let items = legend_items(artifact);
    let (style_key, _) = items.get(legend_index)?;
    artifact
        .series
        .iter()
        .find(|series| series.style_key.as_ref().unwrap_or(&series.key) == style_key)
        .and_then(|series| series.points.iter().find_map(point_shape_value))
}

fn point_shape_value(point: &FigurePointV1) -> Option<&str> {
    point
        .result_ref
        .as_ref()
        .and_then(|reference| shape_value_from_dimensions(&reference.dimensions))
}

fn shape_value_from_dimensions(dimensions: &[ResultAtomDimension]) -> Option<&str> {
    dimensions
        .iter()
        .find(|dimension| dimension.key == "FIGURE_SHAPE")
        .map(|dimension| dimension.value.as_str())
}

fn dimension_value_from_point<'a>(point: &'a FigurePointV1, key: &str) -> Option<&'a str> {
    point
        .result_ref
        .as_ref()?
        .dimensions
        .iter()
        .find(|dimension| dimension.key == key)
        .map(|dimension| dimension.value.as_str())
}

fn point_metric(point: &FigurePointV1) -> Option<&str> {
    point
        .result_ref
        .as_ref()
        .map(|reference| reference.metric_key.as_str())
}

fn path_with_attrs(d: &str, class_name: &str, attrs: &[(&str, String)]) -> String {
    format!(
        r#"<path class="{class_name}"{} d="{}"/>"#,
        svg_attrs(attrs),
        escape_xml(d)
    )
}

fn svg_attrs(attrs: &[(&str, String)]) -> String {
    if attrs.is_empty() {
        return String::new();
    }
    attrs
        .iter()
        .map(|(key, value)| format!(r#" {key}="{}""#, escape_xml(value)))
        .collect::<Vec<_>>()
        .join("")
}

fn series_class(index: usize) -> &'static str {
    SERIES_CLASSES[index % SERIES_CLASSES.len()]
}

fn style_block() -> &'static str {
    r#"<style>
svg { background: #fffdf7; font-family: Inter, Arial, sans-serif; }
.title { font-size: 17px; font-weight: 700; fill: #243126; }
.subtitle { font-size: 12px; fill: #647066; }
.facet-title { font-size: 9.5px; font-weight: 700; fill: #263829; }
.facet-strip { font-size: 10px; font-weight: 700; fill: #263829; }
.axis { stroke: #627065; stroke-width: 1.2; fill: none; }
.grid { stroke: #eadfce; stroke-width: 1; fill: none; }
.swimmer-row-grid { stroke: #efe6d8; stroke-width: 0.8; fill: none; }
.tick { font-size: 10px; fill: #627065; }
.facet-tick { font-size: 8.5px; }
.axis-label { font-size: 11px; font-weight: 700; fill: #425345; }
.legend { font-size: 11px; font-weight: 700; fill: #425345; }
.legend-title { font-size: 10.5px; font-weight: 800; fill: #334036; }
.panel-title, .risk-table-row { font-size: 10px; font-weight: 700; fill: #425345; }
.risk-table-header, .risk-table-cell { font-size: 10px; fill: #425345; }
.forest-table-header { font-size: 11px; font-weight: 700; fill: #425345; }
.forest-table-cell { font-size: 10.5px; fill: #334036; }
.forest-section-cell { font-weight: 800; fill: #243126; }
.diagnostic { font-size: 12px; fill: #9b4b2d; }
.series-a { color: #174c38; }
.series-b { color: #b05d2a; }
.series-c { color: #315f8f; }
.series-d { color: #7b6742; }
.series-e { color: #6f4c8b; }
.series-f { color: #3b7770; }
.mean-line { fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linejoin: round; stroke-linecap: round; }
.mean-line.facet-mark { stroke-width: 1.7; }
.mean-line.individual-line { stroke-width: 1.1; stroke-opacity: 0.22; }
.mean-line.individual-line.facet-mark { stroke-width: 0.9; stroke-opacity: 0.18; }
.km-ci-band { fill: currentColor; fill-opacity: 0.12; stroke: none; }
.ci-band { fill: currentColor; fill-opacity: 0.14; stroke: none; }
.km-step { fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linejoin: miter; stroke-linecap: butt; }
.km-censor { fill: none; stroke: currentColor; stroke-width: 1.6; }
.mean-point { fill: currentColor; stroke: #fffdf7; stroke-width: 1.4; }
.mean-point.facet-mark { stroke-width: 1; }
.ci-whisker { fill: none; stroke: currentColor; stroke-width: 1.2; }
.box-body { fill: currentColor; fill-opacity: 0.16; stroke: currentColor; stroke-width: 1.4; }
.box-median, .box-whisker { fill: none; stroke: currentColor; stroke-width: 1.4; }
.box-outlier { fill: #fffdf7; stroke: currentColor; stroke-width: 1.3; }
.bar-body { fill: currentColor; fill-opacity: 0.82; stroke: #fffdf7; stroke-width: 0.8; }
.heatmap-cell { fill: #174c38; stroke: #fffdf7; stroke-width: 1.1; }
.heatmap-cell-label { font-size: 9.5px; font-weight: 700; fill: #243126; }
.swimmer-segment { fill: currentColor; fill-opacity: 0.72; stroke: none; }
.swimmer-arrow { fill: currentColor; fill-opacity: 0.92; stroke: none; }
.swimmer-event-outer { fill: #fffdf7; stroke: currentColor; stroke-width: 2.4; }
.swimmer-event-inner { fill: currentColor; stroke: #fffdf7; stroke-width: 0.8; }
.swimmer-death { fill: none; stroke: currentColor; stroke-width: 2.6; stroke-linecap: round; }
.reference-line { stroke: #7f7568; stroke-width: 1.1; stroke-dasharray: 5 4; fill: none; }
.reference-line-label { font-size: 9.5px; font-weight: 700; fill: #6f6659; }
.forest-ci { fill: none; stroke: currentColor; stroke-width: 1.4; }
.forest-point { fill: currentColor; stroke: #fffdf7; stroke-width: 1.4; }
.forest-reference { stroke: #8a8172; stroke-width: 1.1; stroke-dasharray: 4 4; fill: none; }
.mean-point, .ci-whisker, .box-body, .box-median, .box-whisker, .box-outlier, .bar-body, .heatmap-cell, .forest-ci, .forest-point, .km-ci-band, .ci-band, .km-step, .km-censor, .swimmer-segment, .swimmer-arrow, .swimmer-event-outer, .swimmer-event-inner, .swimmer-death { cursor: pointer; }
</style>"#
}

#[cfg(test)]
mod tests {
    use report_shared::ResultAtomDimension;

    use super::*;
    use crate::bound_figure::{
        FigureAxisScaleV1, FigureAxisV1, FigureCoordinateValueV1, FigureFacetV1,
        FigureIntervalAxisV1, FigureIntervalV1, FigureLayerRenderPlan, FigureLayerV1,
        FigurePointV1, FigureSeriesV1,
    };
    use crate::bound_figure::{
        FigurePanelCellV1, FigurePanelColumnV1, FigurePanelRowV1, FigurePanelV1,
        FigurePointResultRefV1, FigureReferenceLineV1,
    };

    #[test]
    fn renders_mean_profile_svg_as_line_with_capped_whiskers() {
        let svg = render_svg(&artifact_fixture(), SvgRenderOptions::default());

        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("Mean Change"));
        assert!(svg.contains("ci-band series-a"));
        assert!(!svg.contains("<polygon"));
        assert!(svg.contains("ci-whisker series-a"));
        assert!(svg.contains("mean-line series-a"));
        assert!(svg.contains("mean-point series-a"));
        assert!(svg.contains("Week 12"));
        assert!(!svg.contains(r#"<text class="legend""#));
        assert!(svg.contains(r#"data-atom-id="atom-baseline""#));
        assert!(svg.contains(r#"data-metric-key="mean""#));
        assert_series_class_only_provides_color(&svg);
    }

    #[test]
    fn renders_point_shape_mapping_from_figure_shape_dimension() {
        let mut artifact = artifact_fixture();
        artifact.guides = vec![
            crate::bound_figure::FigureGuideV1 {
                aesthetic: "size".to_string(),
                title: "BASE".to_string(),
                entries: vec![
                    crate::bound_figure::FigureGuideEntryV1 {
                        label: "8".to_string(),
                        size: Some(3.0),
                        alpha: None,
                    },
                    crate::bound_figure::FigureGuideEntryV1 {
                        label: "12".to_string(),
                        size: Some(6.0),
                        alpha: None,
                    },
                ],
            },
            crate::bound_figure::FigureGuideV1 {
                aesthetic: "alpha".to_string(),
                title: "AVAL".to_string(),
                entries: vec![crate::bound_figure::FigureGuideEntryV1 {
                    label: "10".to_string(),
                    size: None,
                    alpha: Some(0.55),
                }],
            },
        ];
        artifact.series[0].points[0].result_ref = Some(FigurePointResultRefV1 {
            semantic_unit_id: "statement:0:target:CHG".to_string(),
            metric_key: "value".to_string(),
            dimensions: vec![
                ResultAtomDimension {
                    key: "FIGURE_SHAPE".to_string(),
                    value: "Male".to_string(),
                },
                ResultAtomDimension {
                    key: "FIGURE_SIZE".to_string(),
                    value: "8".to_string(),
                },
                ResultAtomDimension {
                    key: "FIGURE_ALPHA".to_string(),
                    value: "0.55".to_string(),
                },
                ResultAtomDimension {
                    key: "FIGURE_JITTER".to_string(),
                    value: "0.25".to_string(),
                },
            ],
        });

        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert!(svg.contains(r#"data-shape="Male""#));
        assert!(svg.contains(r#"data-size="8""#));
        assert!(svg.contains(r#"data-jitter="0.25""#));
        assert!(svg.contains(r#"opacity="0.55""#));
        assert!(svg.contains(r#"<rect class="mean-point series-a""#));
        assert!(svg.contains("BASE"));
        assert!(svg.contains("AVAL"));
        assert!(svg.contains("legend-guide-point"));
    }

    #[test]
    fn renders_legend_only_for_multiple_series() {
        let mut artifact = artifact_fixture();
        artifact.series.push(FigureSeriesV1 {
            key: "Drug B".to_string(),
            label: "Drug B".to_string(),
            style_key: None,
            style_label: None,
            points: artifact.series[0].points.clone(),
        });

        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert!(svg.contains(r#"<text class="legend""#));
        assert!(svg.contains("Drug A"));
        assert!(svg.contains("Drug B"));
    }

    #[test]
    fn renders_boxplot_with_tukey_whiskers_and_outliers() {
        let svg = render_svg(&boxplot_fixture(), SvgRenderOptions::default());

        assert!(svg.contains("box-body series-a"));
        assert!(svg.contains("box-median series-a"));
        assert!(svg.contains("box-whisker series-a"));
        assert!(svg.contains("box-outlier series-a"));
        assert!(!svg.contains("mean-point series-a"));
        assert!(svg.contains(r#"data-atom-id="box-a-median""#));
        assert!(!svg.contains("renderer support is not implemented"));
    }

    #[test]
    fn dodge_uses_active_series_per_x_category() {
        let mut artifact = boxplot_fixture();
        artifact.x.order = vec![
            "Placebo".to_string(),
            "Drug A".to_string(),
            "Drug B".to_string(),
        ];
        artifact.series = ["Placebo", "Drug A", "Drug B"]
            .iter()
            .map(|label| FigureSeriesV1 {
                key: (*label).to_string(),
                label: (*label).to_string(),
                style_key: None,
                style_label: None,
                points: vec![FigurePointV1 {
                    x: category(label),
                    y: number(-1.0),
                    value: None,
                    interval: None,
                    atom_id: None,
                    result_ref: None,
                    box_summary: Some(FigureBoxSummaryV1 {
                        median: -1.0,
                        q1: -1.2,
                        q3: -0.8,
                        whisker_low: Some(-1.5),
                        whisker_high: Some(-0.5),
                        outliers: Vec::new(),
                    }),
                }],
            })
            .collect();
        let area = PlotArea {
            left: 80.0,
            top: 40.0,
            width: 360.0,
            height: 240.0,
        };
        let scale = x_scale(&artifact, area);
        let dodge = DodgeContext::new(&artifact.series);

        for (series_index, series) in artifact.series.iter().enumerate() {
            let point = &series.points[0];
            let centered = scale.position(&point.x).unwrap();
            let dodged = dodge
                .group_position(&scale, &point.x, series_index, artifact.series.len())
                .unwrap();
            assert!((centered - dodged).abs() < 1e-9);
        }
    }

    #[test]
    fn stacked_dot_offsets_only_overlapping_points() {
        assert_eq!(centered_stack_lane(0, 1), 0.0);
        assert_eq!(centered_stack_lane(0, 2), -0.5);
        assert_eq!(centered_stack_lane(1, 2), 0.5);
        assert_eq!(centered_stack_lane(0, 3), -1.0);
        assert_eq!(centered_stack_lane(1, 3), 0.0);
        assert_eq!(centered_stack_lane(2, 3), 1.0);
    }

    #[test]
    fn profile_x_position_dodges_only_explicit_ci_series() {
        let mut artifact = artifact_fixture();
        let mut second = artifact.series[0].clone();
        second.key = "Drug B".to_string();
        second.label = "Drug B".to_string();
        artifact.series.push(second);
        let area = PlotArea {
            left: 80.0,
            top: 40.0,
            width: 360.0,
            height: 240.0,
        };
        let scale = x_scale(&artifact, area);
        let dodge = DodgeContext::new(&artifact.series);
        let point = &artifact.series[0].points[0];
        let centered = scale.position(&point.x).unwrap();

        let default_position = profile_x_position(
            &scale,
            point,
            &artifact.series[0],
            0,
            artifact.series.len(),
            &dodge,
            false,
        )
        .unwrap();
        assert!((centered - default_position).abs() < 1e-9);

        let explicit_ci_position = profile_x_position(
            &scale,
            point,
            &artifact.series[0],
            0,
            artifact.series.len(),
            &dodge,
            true,
        )
        .unwrap();
        assert!((centered - explicit_ci_position).abs() > 1e-6);

        let mut no_ci_series = artifact.series[0].clone();
        for point in &mut no_ci_series.points {
            point.interval = None;
        }
        let no_ci_position = profile_x_position(
            &scale,
            &no_ci_series.points[0],
            &no_ci_series,
            0,
            2,
            &dodge,
            true,
        )
        .unwrap();
        assert!((centered - no_ci_position).abs() < 1e-9);
    }

    #[test]
    fn renders_waterfall_plot_as_bars_with_response_thresholds() {
        let svg = render_svg(&waterfall_fixture(), SvgRenderOptions::default());

        assert!(svg.contains("bar-body series-a"));
        assert!(svg.contains("bar-body series-b"));
        assert!(svg.contains("reference-line"));
        assert!(svg.contains(">PCHG<"));
        assert!(svg.contains(">USUBJID<"));
        assert!(!svg.contains(">S01<"));
        assert!(svg.contains("bar-body series-a"));
        assert!(svg.contains(r#"data-atom-id="waterfall-s01""#));
        assert!(!svg.contains(r#"<path class="mean-line series-a""#));
        assert!(!svg.contains(r#"<circle class="mean-point series-a""#));
    }

    #[test]
    fn renders_forest_plot_as_horizontal_ci() {
        let svg = render_svg(&forest_fixture(), SvgRenderOptions::default());

        assert!(svg.contains(r#"width="681""#));
        assert!(svg.contains(r#"height="190""#));
        assert!(svg.contains(r#"viewBox="0 0 681 190""#));
        assert!(svg.contains("forest-ci series-a"));
        assert!(svg.contains("forest-point series-a"));
        assert!(svg.contains("forest-reference"));
        assert!(svg.contains("Drug A vs Placebo"));
        assert!(svg.contains(">95% CI<"));
        assert!(svg.contains("forest-table-header"));
        assert!(svg.contains("forest-table-cell"));
        assert!(svg.contains(">P Value<"));
        assert!(svg.contains(">0.0312<"));
        assert!(svg.contains(r#"data-atom-id="forest-a-estimate""#));
        assert!(!svg.contains("mean-line series-a"));
        assert!(!svg.contains("ci-whisker series-a"));
    }

    #[test]
    fn forest_size_preset_expands_plot_without_fixed_frame_blank() {
        let svg = render_svg(
            &forest_fixture(),
            SvgRenderOptions {
                width: 900,
                height: 520,
                size_preset: Some("wide".to_string()),
            },
        );

        assert!(svg.contains(r#"width="761""#));
        assert!(svg.contains(r#"viewBox="0 0 761 190""#));
    }

    #[test]
    fn renders_generic_numeric_x_line_without_forest_branch() {
        let mut artifact = numeric_x_fixture();
        artifact.reference_lines = vec![FigureReferenceLineV1 {
            axis: FigureIntervalAxisV1::Y,
            value: -30.0,
            label: None,
        }];
        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert!(svg.contains("mean-line series-a"));
        assert!(svg.contains("mean-point series-a"));
        assert!(svg.contains("reference-line"));
        assert!(!svg.contains("forest-point series-a"));
        assert!(svg.contains(">TIME<"));
    }

    #[test]
    fn renders_faceted_numeric_profile_grid() {
        let mut artifact = numeric_x_fixture();
        artifact.facets = vec![FigureFacetV1 {
            key: "USUBJID=A01".to_string(),
            label: "A01".to_string(),
            dimensions: vec![ResultAtomDimension {
                key: "USUBJID".to_string(),
                value: "A01".to_string(),
            }],
        }];
        for point in &mut artifact.series[0].points {
            point.result_ref = Some(crate::bound_figure::FigurePointResultRefV1 {
                semantic_unit_id: "identity".to_string(),
                metric_key: "value".to_string(),
                dimensions: vec![ResultAtomDimension {
                    key: "USUBJID".to_string(),
                    value: "A01".to_string(),
                }],
            });
        }

        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert!(svg.contains("facet-title"));
        assert!(svg.contains(">A01<"));
        assert!(svg.contains("mean-line series-a"));
    }

    #[test]
    fn facet_wrap_shows_x_axis_on_last_panel_per_column() {
        let mut artifact = numeric_x_fixture();
        artifact.facets = (1..=8)
            .map(|index| FigureFacetV1 {
                key: format!("USUBJID=BE{index:02}"),
                label: format!("BE{index:02}"),
                dimensions: vec![ResultAtomDimension {
                    key: "USUBJID".to_string(),
                    value: format!("BE{index:02}"),
                }],
            })
            .collect();
        let template_points = artifact.series[0].points.clone();
        artifact.series[0].points = artifact
            .facets
            .iter()
            .flat_map(|facet| {
                template_points.iter().cloned().map(|mut point| {
                    point.result_ref = Some(crate::bound_figure::FigurePointResultRefV1 {
                        semantic_unit_id: "identity".to_string(),
                        metric_key: "value".to_string(),
                        dimensions: facet.dimensions.clone(),
                    });
                    point
                })
            })
            .collect();

        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert_eq!(svg.matches(">TIME<").count(), 3);
    }

    #[test]
    fn facet_uses_global_style_domain_after_panel_filtering() {
        let mut artifact = numeric_x_fixture();
        artifact.series = vec![styled_series("S1", "TR"), styled_series("S2", "RT")];
        artifact.facets = vec![
            FigureFacetV1 {
                key: "FORMULATION=Reference|PERIOD=1".to_string(),
                label: "Reference / 1".to_string(),
                dimensions: vec![
                    ResultAtomDimension {
                        key: "FORMULATION".to_string(),
                        value: "Reference".to_string(),
                    },
                    ResultAtomDimension {
                        key: "PERIOD".to_string(),
                        value: "1".to_string(),
                    },
                ],
            },
            FigureFacetV1 {
                key: "FORMULATION=Test|PERIOD=1".to_string(),
                label: "Test / 1".to_string(),
                dimensions: vec![
                    ResultAtomDimension {
                        key: "FORMULATION".to_string(),
                        value: "Test".to_string(),
                    },
                    ResultAtomDimension {
                        key: "PERIOD".to_string(),
                        value: "1".to_string(),
                    },
                ],
            },
        ];
        set_point_facet_dimensions(&mut artifact.series[0], &artifact.facets[1].dimensions);
        set_point_facet_dimensions(&mut artifact.series[1], &artifact.facets[0].dimensions);

        let svg = render_svg(&artifact, SvgRenderOptions::default());

        assert!(svg.contains("mean-line series-a facet-mark"));
        assert!(svg.contains("mean-line series-b facet-mark"));
    }

    #[test]
    fn renders_km_curve_as_step_with_censor_marks() {
        let svg = render_svg(&km_fixture(), SvgRenderOptions::default());

        assert!(svg.contains("km-step series-a"));
        assert!(svg.contains("km-ci-band series-a"));
        assert!(svg.contains("km-censor series-a"));
        assert!(svg.contains(">survival<"));
        assert!(svg.contains(r#"data-metric-key="censor""#));
        assert!(svg.contains(">Number at risk<"));
        assert!(svg.contains("risk-table-cell"));
        assert!(svg.contains(r#"data-metric-key="risk_table_n""#));
        assert!(svg.contains(
            r#"<text class="panel-title" x="72.00" y="334.00" text-anchor="start">Number at risk</text>"#
        ));
        assert!(svg.contains(
            r#"<text class="axis-label" x="402.00" y="398.00" text-anchor="middle">AVAL</text>"#
        ));
        assert!(!svg.contains(r#"class="risk-table-header""#));
        assert!(!svg.contains("mean-line series-a"));
    }

    fn assert_series_class_only_provides_color(svg: &str) {
        assert!(svg.contains(".series-a { color: #174c38; }"));
        assert!(svg.contains(".mean-line { fill: none; stroke: currentColor;"));
        assert!(svg.contains(".mean-point { fill: currentColor;"));
        assert!(svg.contains(".ci-whisker { fill: none; stroke: currentColor;"));
        assert!(!svg.contains(".series-a { stroke: #174c38; fill: #174c38; }"));
    }

    fn category(value: &str) -> FigureCoordinateValueV1 {
        FigureCoordinateValueV1::category(value)
    }

    fn number(value: f64) -> FigureCoordinateValueV1 {
        FigureCoordinateValueV1::number(value)
    }

    fn interval(axis: FigureIntervalAxisV1, low: f64, high: f64) -> FigureIntervalV1 {
        FigureIntervalV1 { axis, low, high }
    }

    fn artifact_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-profile".to_string(),
            title: "Mean Change".to_string(),
            subtitle: "ADEFF / EFFFL".to_string(),
            x: FigureAxisV1 {
                field: "AVISIT".to_string(),
                label: "AVISIT".to_string(),
                scale: FigureAxisScaleV1::Categorical,
                order: vec!["Baseline".to_string(), "Week 12".to_string()],
            },
            y: FigureAxisV1 {
                field: "CHG".to_string(),
                label: "CHG".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![FigureSeriesV1 {
                key: "Drug A".to_string(),
                label: "Drug A".to_string(),
                style_key: None,
                style_label: None,
                points: vec![
                    FigurePointV1 {
                        x: category("Baseline"),
                        y: number(0.0),
                        value: None,
                        interval: Some(interval(FigureIntervalAxisV1::Y, -0.2, 0.2)),
                        atom_id: Some("atom-baseline".to_string()),
                        result_ref: Some(crate::bound_figure::FigurePointResultRefV1 {
                            semantic_unit_id: "statement:0:target:CHG".to_string(),
                            metric_key: "mean".to_string(),
                            dimensions: Vec::new(),
                        }),
                        box_summary: None,
                    },
                    FigurePointV1 {
                        x: category("Week 12"),
                        y: number(-5.2),
                        value: None,
                        interval: Some(interval(FigureIntervalAxisV1::Y, -5.8, -4.6)),
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                ],
            }],
            layers: vec![
                FigureLayerV1 {
                    geom: "ribbon".to_string(),
                    stat: Some("ci95".to_string()),
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "line".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "point".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
                mean_line: true,
                mean_point: true,
                ci_band: true,
                ci_whisker: true,
                box_layer: false,
                bar_layer: false,
                grouped_bar_layer: false,
                stacked_bar_layer: false,
                swimmer_layer: false,
                forest_layer: false,
                step_layer: false,
                censor_layer: false,
                heatmap_layer: false,
                text_layer: false,
            },
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn boxplot_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-box".to_string(),
            title: "Distribution".to_string(),
            subtitle: "ADEFF / EFFFL".to_string(),
            x: FigureAxisV1 {
                field: "TRT01A".to_string(),
                label: "TRT01A".to_string(),
                scale: FigureAxisScaleV1::Categorical,
                order: vec!["Drug A".to_string()],
            },
            y: FigureAxisV1 {
                field: "CHG".to_string(),
                label: "CHG".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![FigureSeriesV1 {
                key: "Overall".to_string(),
                label: "Overall".to_string(),
                style_key: None,
                style_label: None,
                points: vec![FigurePointV1 {
                    x: category("Drug A"),
                    y: number(-3.0),
                    value: None,
                    interval: None,
                    atom_id: Some("box-a-median".to_string()),
                    result_ref: None,
                    box_summary: Some(FigureBoxSummaryV1 {
                        median: -3.0,
                        q1: -4.0,
                        q3: -2.0,
                        whisker_low: Some(-5.0),
                        whisker_high: Some(-1.0),
                        outliers: vec![-7.0],
                    }),
                }],
            }],
            layers: vec![
                FigureLayerV1 {
                    geom: "box".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "point".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
                mean_line: false,
                mean_point: true,
                ci_band: false,
                ci_whisker: false,
                box_layer: true,
                bar_layer: false,
                grouped_bar_layer: false,
                stacked_bar_layer: false,
                swimmer_layer: false,
                forest_layer: false,
                step_layer: false,
                censor_layer: false,
                heatmap_layer: false,
                text_layer: false,
            },
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn waterfall_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-waterfall".to_string(),
            title: "Best Percent Change".to_string(),
            subtitle: "ADTUMOR / EFFFL".to_string(),
            x: FigureAxisV1 {
                field: "USUBJID".to_string(),
                label: "USUBJID".to_string(),
                scale: FigureAxisScaleV1::Categorical,
                order: vec!["S01".to_string(), "S02".to_string(), "S03".to_string()],
            },
            y: FigureAxisV1 {
                field: "PCHG".to_string(),
                label: "PCHG".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![
                FigureSeriesV1 {
                    key: "PR".to_string(),
                    label: "PR".to_string(),
                    style_key: Some("PR".to_string()),
                    style_label: Some("PR".to_string()),
                    points: vec![FigurePointV1 {
                        x: category("S01"),
                        y: number(-55.0),
                        value: None,
                        interval: None,
                        atom_id: Some("waterfall-s01".to_string()),
                        result_ref: None,
                        box_summary: None,
                    }],
                },
                FigureSeriesV1 {
                    key: "PD".to_string(),
                    label: "PD".to_string(),
                    style_key: Some("PD".to_string()),
                    style_label: Some("PD".to_string()),
                    points: vec![FigurePointV1 {
                        x: category("S03"),
                        y: number(24.0),
                        value: None,
                        interval: None,
                        atom_id: Some("waterfall-s03".to_string()),
                        result_ref: None,
                        box_summary: None,
                    }],
                },
            ],
            layers: vec![
                FigureLayerV1 {
                    geom: "bar".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "hline".to_string(),
                    stat: None,
                    x: None,
                    y: Some("-30".to_string()),
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
                mean_line: false,
                mean_point: false,
                ci_band: false,
                ci_whisker: false,
                box_layer: false,
                bar_layer: true,
                grouped_bar_layer: false,
                stacked_bar_layer: false,
                swimmer_layer: false,
                forest_layer: false,
                step_layer: false,
                censor_layer: false,
                heatmap_layer: false,
                text_layer: false,
            },
            reference_lines: vec![FigureReferenceLineV1 {
                axis: FigureIntervalAxisV1::Y,
                value: -30.0,
                label: None,
            }],
            facets: Vec::new(),
            panels: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn forest_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-forest".to_string(),
            title: "Treatment Effect".to_string(),
            subtitle: "Inference".to_string(),
            x: FigureAxisV1 {
                field: "estimate".to_string(),
                label: "estimate".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            y: FigureAxisV1 {
                field: "comparison_id".to_string(),
                label: "comparison_id".to_string(),
                scale: FigureAxisScaleV1::Categorical,
                order: vec![
                    "Drug A vs Placebo".to_string(),
                    "Drug B vs Placebo".to_string(),
                ],
            },
            series: vec![FigureSeriesV1 {
                key: "Inference".to_string(),
                label: "Inference".to_string(),
                style_key: None,
                style_label: None,
                points: vec![
                    FigurePointV1 {
                        x: number(-2.0),
                        y: category("Drug A vs Placebo"),
                        value: None,
                        interval: Some(interval(FigureIntervalAxisV1::X, -3.2, -0.8)),
                        atom_id: Some("forest-a-estimate".to_string()),
                        result_ref: None,
                        box_summary: None,
                    },
                    FigurePointV1 {
                        x: number(-1.1),
                        y: category("Drug B vs Placebo"),
                        value: None,
                        interval: Some(interval(FigureIntervalAxisV1::X, -2.4, 0.2)),
                        atom_id: Some("forest-b-estimate".to_string()),
                        result_ref: None,
                        box_summary: None,
                    },
                ],
            }],
            layers: vec![
                FigureLayerV1 {
                    geom: "point".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "errorbar".to_string(),
                    stat: Some("ci95".to_string()),
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "vline".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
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
            },
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: vec![FigurePanelV1 {
                panel_id: "forest_left_table".to_string(),
                kind: "data_table".to_string(),
                title: String::new(),
                region: Some("left_table".to_string()),
                placement: Some("left".to_string()),
                columns: vec![
                    FigurePanelColumnV1 {
                        key: "label".to_string(),
                        label: "Term".to_string(),
                    },
                    FigurePanelColumnV1 {
                        key: "estimate".to_string(),
                        label: "Estimate".to_string(),
                    },
                    FigurePanelColumnV1 {
                        key: "ci".to_string(),
                        label: "95% CI".to_string(),
                    },
                    FigurePanelColumnV1 {
                        key: "p_value".to_string(),
                        label: "P Value".to_string(),
                    },
                ],
                rows: vec![
                    forest_table_row("Drug A vs Placebo", "-2.00", "(-3.20, -0.80)", "0.0312"),
                    forest_table_row("Drug B vs Placebo", "-1.10", "(-2.40, 0.20)", "0.1870"),
                ],
            }],
            diagnostics: Vec::new(),
        }
    }

    fn numeric_x_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-numeric-x".to_string(),
            title: "Numeric X Profile".to_string(),
            subtitle: "PK".to_string(),
            x: FigureAxisV1 {
                field: "TIME".to_string(),
                label: "TIME".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            y: FigureAxisV1 {
                field: "AVAL".to_string(),
                label: "AVAL".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![FigureSeriesV1 {
                key: "Drug A".to_string(),
                label: "Drug A".to_string(),
                style_key: None,
                style_label: None,
                points: vec![
                    FigurePointV1 {
                        x: number(0.0),
                        y: number(1.0),
                        value: None,
                        interval: None,
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                    FigurePointV1 {
                        x: number(4.0),
                        y: number(5.0),
                        value: None,
                        interval: None,
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                    FigurePointV1 {
                        x: number(8.0),
                        y: number(3.0),
                        value: None,
                        interval: None,
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                ],
            }],
            layers: vec![
                FigureLayerV1 {
                    geom: "line".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "point".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
                mean_line: true,
                mean_point: true,
                ci_band: false,
                ci_whisker: false,
                box_layer: false,
                bar_layer: false,
                grouped_bar_layer: false,
                stacked_bar_layer: false,
                swimmer_layer: false,
                forest_layer: false,
                step_layer: false,
                censor_layer: false,
                heatmap_layer: false,
                text_layer: false,
            },
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn km_fixture() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-km".to_string(),
            title: "Kaplan-Meier Curve".to_string(),
            subtitle: "ADTTE / SAFFL".to_string(),
            x: FigureAxisV1 {
                field: "AVAL".to_string(),
                label: "AVAL".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            y: FigureAxisV1 {
                field: "survival".to_string(),
                label: "survival".to_string(),
                scale: FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![FigureSeriesV1 {
                key: "Drug A".to_string(),
                label: "Drug A".to_string(),
                style_key: None,
                style_label: None,
                points: vec![
                    km_point(0.0, 1.0, "survival"),
                    km_point(6.0, 0.875, "survival"),
                    km_point(9.0, 0.875, "censor"),
                    km_point(12.0, 0.7, "survival"),
                ],
            }],
            layers: vec![
                FigureLayerV1 {
                    geom: "ribbon".to_string(),
                    stat: Some("ci95".to_string()),
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "step".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
                FigureLayerV1 {
                    geom: "censor".to_string(),
                    stat: None,
                    x: None,
                    y: None,
                },
            ],
            guides: Vec::new(),
            layer_plan: FigureLayerRenderPlan {
                mean_line: false,
                mean_point: false,
                ci_band: true,
                ci_whisker: false,
                box_layer: false,
                bar_layer: false,
                grouped_bar_layer: false,
                stacked_bar_layer: false,
                swimmer_layer: false,
                forest_layer: false,
                step_layer: true,
                censor_layer: true,
                heatmap_layer: false,
                text_layer: false,
            },
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: vec![FigurePanelV1 {
                panel_id: "risk_table".to_string(),
                kind: "risk_table".to_string(),
                title: "Number at risk".to_string(),
                region: Some("bottom_table".to_string()),
                placement: Some("bottom".to_string()),
                columns: vec![
                    FigurePanelColumnV1 {
                        key: "0".to_string(),
                        label: "0".to_string(),
                    },
                    FigurePanelColumnV1 {
                        key: "6".to_string(),
                        label: "6".to_string(),
                    },
                    FigurePanelColumnV1 {
                        key: "12".to_string(),
                        label: "12".to_string(),
                    },
                ],
                rows: vec![FigurePanelRowV1 {
                    key: "Drug A".to_string(),
                    label: "Drug A".to_string(),
                    row_kind: None,
                    indent_level: None,
                    cells: vec![
                        km_risk_cell("0", "8"),
                        km_risk_cell("6", "7"),
                        km_risk_cell("12", "5"),
                    ],
                }],
            }],
            diagnostics: Vec::new(),
        }
    }

    fn km_point(time: f64, survival: f64, metric: &str) -> FigurePointV1 {
        let interval = (metric == "survival").then(|| {
            interval(
                FigureIntervalAxisV1::Y,
                (survival - 0.12).max(0.0),
                (survival + 0.04).min(1.0),
            )
        });
        FigurePointV1 {
            x: number(time),
            y: number(survival),
            value: None,
            interval,
            atom_id: Some(format!("km:{metric}:{time}")),
            result_ref: Some(crate::bound_figure::FigurePointResultRefV1 {
                semantic_unit_id: "km".to_string(),
                metric_key: metric.to_string(),
                dimensions: Vec::new(),
            }),
            box_summary: None,
        }
    }

    fn forest_table_row(label: &str, estimate: &str, ci: &str, p_value: &str) -> FigurePanelRowV1 {
        FigurePanelRowV1 {
            key: label.to_string(),
            label: label.to_string(),
            row_kind: None,
            indent_level: None,
            cells: vec![
                FigurePanelCellV1 {
                    column_key: "label".to_string(),
                    text: label.to_string(),
                    atom_id: None,
                    result_ref: None,
                },
                FigurePanelCellV1 {
                    column_key: "estimate".to_string(),
                    text: estimate.to_string(),
                    atom_id: Some(format!("{label}:estimate")),
                    result_ref: None,
                },
                FigurePanelCellV1 {
                    column_key: "ci".to_string(),
                    text: ci.to_string(),
                    atom_id: Some(format!("{label}:ci")),
                    result_ref: None,
                },
                FigurePanelCellV1 {
                    column_key: "p_value".to_string(),
                    text: p_value.to_string(),
                    atom_id: Some(format!("{label}:p_value")),
                    result_ref: None,
                },
            ],
        }
    }

    fn styled_series(key: &str, style_key: &str) -> FigureSeriesV1 {
        let mut series = numeric_x_fixture().series.remove(0);
        series.key = key.to_string();
        series.label = key.to_string();
        series.style_key = Some(style_key.to_string());
        series.style_label = Some(style_key.to_string());
        series
    }

    fn set_point_facet_dimensions(series: &mut FigureSeriesV1, dimensions: &[ResultAtomDimension]) {
        for point in &mut series.points {
            point.result_ref = Some(crate::bound_figure::FigurePointResultRefV1 {
                semantic_unit_id: "identity".to_string(),
                metric_key: "value".to_string(),
                dimensions: dimensions.to_vec(),
            });
        }
    }

    fn km_risk_cell(time: &str, text_value: &str) -> FigurePanelCellV1 {
        FigurePanelCellV1 {
            column_key: time.to_string(),
            text: text_value.to_string(),
            atom_id: Some(format!("km:risk_table_n:{time}")),
            result_ref: Some(FigurePointResultRefV1 {
                semantic_unit_id: "km".to_string(),
                metric_key: "risk_table_n".to_string(),
                dimensions: Vec::new(),
            }),
        }
    }
}
