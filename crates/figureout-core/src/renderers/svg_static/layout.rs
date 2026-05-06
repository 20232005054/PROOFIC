use serde::{Deserialize, Serialize};

use crate::bound_figure::FigureArtifactV1;

pub const FOREST_ROW_HEIGHT: f64 = 24.0;
const FOREST_TOP: f64 = 76.0;
const FOREST_BOTTOM_STACK: f64 = 44.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvgRenderOptions {
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub size_preset: Option<String>,
}

impl Default for SvgRenderOptions {
    fn default() -> Self {
        Self {
            width: 760,
            height: 420,
            size_preset: None,
        }
    }
}

pub fn effective_render_options(
    artifact: &FigureArtifactV1,
    options: SvgRenderOptions,
) -> SvgRenderOptions {
    if !artifact.layer_plan.forest_layer && !artifact.facets.is_empty() {
        let rows = facet_row_count(artifact).max(1) as u32;
        let min_panel_height = match options.size_preset.as_deref() {
            Some("tall") => 170,
            _ => 148,
        };
        let min_height = 82 + rows * min_panel_height + rows.saturating_sub(1) * 36 + 64;
        return SvgRenderOptions {
            width: options.width,
            height: options.height.max(min_height),
            size_preset: options.size_preset.clone(),
        };
    }
    if !artifact.layer_plan.forest_layer {
        return options;
    }
    let row_count = forest_row_count(artifact).max(1) as f64;
    let compact_height = (FOREST_TOP
        + row_count * forest_row_height(options.size_preset.as_deref())
        + FOREST_BOTTOM_STACK)
        .round()
        .max(190.0) as u32;
    let legend_width = if should_render_legend(artifact) {
        legend_width(artifact)
    } else {
        0.0
    };
    let compact_width = forest_content_width(
        artifact,
        options.width as f64,
        legend_width,
        options.size_preset.as_deref(),
    )
    .round()
    .max(320.0) as u32;
    SvgRenderOptions {
        width: compact_width.min(options.width),
        height: compact_height.min(options.height).max(190),
        size_preset: options.size_preset.clone(),
    }
}

fn facet_row_count(artifact: &FigureArtifactV1) -> usize {
    let count = artifact.facets.len().max(1);
    if is_two_dimensional_facet(artifact) {
        return unique_facet_dimension_values(artifact, 0).len().max(1);
    }
    count.div_ceil(facet_column_count(count))
}

fn facet_column_count(count: usize) -> usize {
    match count {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 3,
    }
}

fn is_two_dimensional_facet(artifact: &FigureArtifactV1) -> bool {
    artifact
        .facets
        .first()
        .map(|facet| facet.dimensions.len() == 2)
        .unwrap_or(false)
}

fn unique_facet_dimension_values(artifact: &FigureArtifactV1, index: usize) -> Vec<String> {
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
    values.sort();
    values.dedup();
    values
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotArea {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl PlotArea {
    pub fn right(self) -> f64 {
        self.left + self.width
    }

    pub fn bottom(self) -> f64 {
        self.top + self.height
    }
}

pub fn plot_area(artifact: &FigureArtifactV1, options: &SvgRenderOptions) -> PlotArea {
    let legend_width = if should_render_legend(artifact) {
        legend_width(artifact)
    } else {
        0.0
    };
    if artifact.layer_plan.forest_layer {
        return forest_plot_area(artifact, options, legend_width);
    }
    let left_margin = 72.0;
    let right_margin = 28.0;
    let bottom_stack = if panel_reserved_height(artifact) > 0.0 {
        panel_reserved_height(artifact)
    } else {
        76.0
    };
    PlotArea {
        left: left_margin,
        top: 58.0,
        width: (options.width as f64 - left_margin - legend_width - right_margin).max(120.0),
        height: (options.height as f64 - 58.0 - bottom_stack).max(120.0),
    }
}

fn forest_plot_area(
    artifact: &FigureArtifactV1,
    options: &SvgRenderOptions,
    legend_width: f64,
) -> PlotArea {
    let left_margin = forest_left_margin(artifact);
    let right_margin = forest_right_margin(artifact);
    let width = forest_plot_width(
        artifact,
        options.width as f64,
        left_margin,
        right_margin,
        legend_width,
        options.size_preset.as_deref(),
    );
    PlotArea {
        left: left_margin,
        top: FOREST_TOP,
        width,
        height: forest_row_count(artifact).max(1) as f64
            * forest_row_height(options.size_preset.as_deref()),
    }
}

fn forest_content_width(
    artifact: &FigureArtifactV1,
    requested_width: f64,
    legend_width: f64,
    size_preset: Option<&str>,
) -> f64 {
    let left_margin = forest_left_margin(artifact);
    let right_margin = forest_right_margin(artifact);
    left_margin
        + forest_plot_width(
            artifact,
            requested_width,
            left_margin,
            right_margin,
            legend_width,
            size_preset,
        )
        + right_margin
        + legend_width
}

fn forest_plot_width(
    artifact: &FigureArtifactV1,
    requested_width: f64,
    left_margin: f64,
    right_margin: f64,
    legend_width: f64,
    size_preset: Option<&str>,
) -> f64 {
    let available_width = requested_width - left_margin - right_margin - legend_width;
    let max_width = if forest_left_table_width(artifact).is_some() {
        if size_preset == Some("wide") {
            300.0
        } else {
            220.0
        }
    } else {
        if size_preset == Some("wide") {
            460.0
        } else {
            340.0
        }
    };
    available_width.min(max_width).max(150.0)
}

fn forest_row_height(size_preset: Option<&str>) -> f64 {
    match size_preset {
        Some("tall") => 30.0,
        _ => FOREST_ROW_HEIGHT,
    }
}

fn forest_right_margin(artifact: &FigureArtifactV1) -> f64 {
    match forest_right_table_width(artifact) {
        Some(width) => width + 44.0,
        None => 28.0,
    }
}

pub fn panel_reserved_height(artifact: &FigureArtifactV1) -> f64 {
    artifact
        .panels
        .iter()
        .filter(|panel| panel.kind == "risk_table")
        .map(|panel| 112.0 + panel.rows.len() as f64 * 18.0)
        .fold(0.0, f64::max)
}

pub fn should_render_legend(artifact: &FigureArtifactV1) -> bool {
    legend_items(artifact).len() > 1 || !artifact.guides.is_empty()
}

fn legend_width(artifact: &FigureArtifactV1) -> f64 {
    let max_series_label_chars = legend_items(artifact)
        .iter()
        .map(|(_, label)| label.chars().count())
        .max()
        .unwrap_or(0) as f64;
    let max_guide_label_chars = artifact
        .guides
        .iter()
        .flat_map(|guide| {
            std::iter::once(guide.title.chars().count()).chain(
                guide
                    .entries
                    .iter()
                    .map(|entry| entry.label.chars().count()),
            )
        })
        .max()
        .unwrap_or(0) as f64;
    let max_label_chars = max_series_label_chars.max(max_guide_label_chars);

    // 估算：symbol 18 + gap 6 + 11px legend 字体约 6.2px/字符 + breathing room。
    // 这不是精确 text measurement，但在 headless Rust renderer 中能稳定控制空白上下限。
    (24.0 + 6.0 + max_label_chars * 6.2 + 24.0).clamp(96.0, 210.0)
}

pub fn legend_items(artifact: &FigureArtifactV1) -> Vec<(String, String)> {
    let mut items = Vec::new();
    for series in &artifact.series {
        let key = series.style_key.as_ref().unwrap_or(&series.key).clone();
        let label = series.style_label.as_ref().unwrap_or(&series.label).clone();
        if !items.iter().any(|(existing_key, _)| existing_key == &key) {
            items.push((key, label));
        }
    }
    items
}

fn forest_left_margin(artifact: &FigureArtifactV1) -> f64 {
    if let Some(width) = forest_left_table_width(artifact) {
        return width + 28.0;
    }
    let max_label_chars = if !artifact.y.order.is_empty() {
        artifact
            .y
            .order
            .iter()
            .map(|value| value.chars().count())
            .max()
            .unwrap_or(0)
    } else {
        artifact
            .series
            .iter()
            .flat_map(|series| {
                series
                    .points
                    .iter()
                    .map(|point| point.y.display_value().chars().count())
            })
            .max()
            .unwrap_or(0)
    } as f64;

    // forest row label 通常远长于普通 tick。这里按 10px tick 字体粗估，避免左侧行名被裁切。
    (max_label_chars * 5.8 + 18.0).clamp(92.0, 230.0)
}

pub fn forest_left_table_width(artifact: &FigureArtifactV1) -> Option<f64> {
    let panel = artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "left_table")?;
    let columns = panel.columns.len().max(1) as f64;
    let max_chars = panel
        .rows
        .iter()
        .flat_map(|row| row.cells.iter().map(|cell| cell.text.chars().count()))
        .chain(
            panel
                .columns
                .iter()
                .map(|column| column.label.chars().count()),
        )
        .max()
        .unwrap_or(0) as f64;
    let base_width = (columns * 60.0 + max_chars.min(32.0) * 5.0).clamp(300.0, 420.0);
    let extra_width = if forest_right_table_width(artifact).is_none() {
        80.0
    } else {
        0.0
    };
    Some((base_width + extra_width).clamp(300.0, 500.0))
}

pub fn forest_right_table_width(artifact: &FigureArtifactV1) -> Option<f64> {
    let panel = artifact
        .panels
        .iter()
        .find(|panel| panel.kind == "data_table" && panel_region(panel) == "right_table")?;
    let columns = panel.columns.len().max(1) as f64;
    let max_chars = panel
        .rows
        .iter()
        .flat_map(|row| row.cells.iter().map(|cell| cell.text.chars().count()))
        .chain(
            panel
                .columns
                .iter()
                .map(|column| column.label.chars().count()),
        )
        .max()
        .unwrap_or(0) as f64;
    Some((columns * 52.0 + max_chars.min(18.0) * 4.8).clamp(120.0, 220.0))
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

fn forest_row_count(artifact: &FigureArtifactV1) -> usize {
    if !artifact.y.order.is_empty() {
        return artifact.y.order.len();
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
    rows.len()
}
