use crate::bound_figure::{FigureArtifactV1, FigureCoordinateValueV1, FigureIntervalAxisV1};

use super::layout::PlotArea;

// 离散轴采用类似 ggplot2 的 additive expansion：首尾分类中心点不贴住绘图区边界。
const DISCRETE_EXPANSION_UNITS: f64 = 0.6;

#[derive(Debug, Clone, PartialEq)]
pub struct CategoryScale {
    values: Vec<String>,
    area: PlotArea,
}

#[derive(Debug, Clone, PartialEq)]
pub enum XAxisScale {
    Categorical(CategoryScale),
    Linear(LinearScale),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearScale {
    min: f64,
    max: f64,
    area: PlotArea,
}

impl XAxisScale {
    pub fn position(&self, value: &FigureCoordinateValueV1) -> Option<f64> {
        match self {
            Self::Categorical(scale) => scale.position(value.as_category()?),
            Self::Linear(scale) => value
                .as_number()
                .map(|value| scale.horizontal_position(value)),
        }
    }

    pub fn group_position(
        &self,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        series_count: usize,
    ) -> Option<f64> {
        match self {
            Self::Categorical(scale) => {
                scale.group_position(value.as_category()?, series_index, series_count)
            }
            Self::Linear(_) => self.position(value),
        }
    }

    pub fn compact_group_position(
        &self,
        value: &FigureCoordinateValueV1,
        series_index: usize,
        series_count: usize,
    ) -> Option<f64> {
        match self {
            Self::Categorical(scale) => {
                scale.compact_group_position(value.as_category()?, series_index, series_count)
            }
            Self::Linear(_) => self.position(value),
        }
    }

    pub fn mark_width(&self, series_count: usize) -> f64 {
        match self {
            Self::Categorical(scale) => scale.mark_width(series_count),
            Self::Linear(_) => {
                if series_count <= 1 {
                    18.0
                } else {
                    10.0
                }
            }
        }
    }

    pub fn category_values(&self) -> Option<&[String]> {
        match self {
            Self::Categorical(scale) => Some(scale.values()),
            Self::Linear(_) => None,
        }
    }

    pub fn linear_ticks(&self) -> Option<Vec<f64>> {
        match self {
            Self::Categorical(_) => None,
            Self::Linear(scale) => Some(scale.ticks()),
        }
    }
}

impl CategoryScale {
    pub fn new(values: Vec<String>, area: PlotArea) -> Self {
        Self { values, area }
    }

    pub fn values(&self) -> &[String] {
        &self.values
    }

    pub fn position(&self, value: &str) -> Option<f64> {
        let index = self
            .values
            .iter()
            .position(|candidate| candidate == value)?;
        if self.values.len() <= 1 {
            return Some(self.area.left + self.area.width / 2.0);
        }
        Some(self.area.left + self.step_width() * (DISCRETE_EXPANSION_UNITS + index as f64))
    }

    pub fn group_position(
        &self,
        value: &str,
        series_index: usize,
        series_count: usize,
    ) -> Option<f64> {
        let center = self.position(value)?;
        if series_count <= 1 {
            return Some(center);
        }
        let width = self.group_band_width(series_count);
        let step = width / series_count as f64;
        let start = center - width / 2.0 + step / 2.0;
        Some(start + step * series_index as f64)
    }

    pub fn compact_group_position(
        &self,
        value: &str,
        series_index: usize,
        series_count: usize,
    ) -> Option<f64> {
        let center = self.position(value)?;
        if series_count <= 1 {
            return Some(center);
        }
        let spacing = 8.0;
        let middle = (series_count as f64 - 1.0) / 2.0;
        Some(center + (series_index as f64 - middle) * spacing)
    }

    pub fn mark_width(&self, series_count: usize) -> f64 {
        if series_count <= 1 {
            return self.single_series_mark_width();
        }
        self.multi_series_mark_width()
    }

    fn group_band_width(&self, series_count: usize) -> f64 {
        let mark_width = self.multi_series_mark_width();
        let gap = self.multi_series_gap();
        mark_width * series_count as f64 + gap * series_count.saturating_sub(1) as f64
    }

    fn single_series_mark_width(&self) -> f64 {
        // bar/box 的单组宽度参考 ggplot/Plotly 的经验：占离散 slot 的大部分，
        // 只保留两侧留白；line/point 的轻量错位另走 compact_group_position。
        (self.slot_width() * 0.68).min(56.0).max(22.0)
    }

    fn multi_series_mark_width(&self) -> f64 {
        (self.slot_width() * 0.24).min(30.0).max(12.0)
    }

    fn multi_series_gap(&self) -> f64 {
        (self.slot_width() * 0.04).clamp(3.0, 6.0)
    }

    fn slot_width(&self) -> f64 {
        if self.values.len() <= 1 {
            return self.area.width.min(120.0).max(42.0);
        }
        self.step_width().min(120.0).max(42.0)
    }

    fn step_width(&self) -> f64 {
        let denominator =
            (self.values.len().saturating_sub(1) as f64) + 2.0 * DISCRETE_EXPANSION_UNITS;
        self.area.width / denominator.max(1.0)
    }
}

impl LinearScale {
    pub fn new(min: f64, max: f64, area: PlotArea) -> Self {
        let span = max - min;
        if !span.is_finite() || span.abs() < f64::EPSILON {
            let center = if min.is_finite() { min } else { 0.0 };
            return Self {
                min: center - 1.0,
                max: center + 1.0,
                area,
            };
        }

        let step = nice_step(span / 5.0);
        let domain_min = (min / step).floor() * step;
        let domain_max = (max / step).ceil() * step;
        Self {
            min: domain_min,
            max: if domain_max <= domain_min {
                domain_min + step
            } else {
                domain_max
            },
            area,
        }
    }

    pub fn ticks(&self) -> Vec<f64> {
        let step = nice_step((self.max - self.min) / 5.0);
        let mut ticks = Vec::new();
        let mut value = (self.min / step).ceil() * step;
        while value <= self.max + step * 0.5 && ticks.len() < 12 {
            ticks.push(if value.abs() < 1e-9 { 0.0 } else { value });
            value += step;
        }
        ticks
    }

    pub fn position(&self, value: f64) -> f64 {
        let ratio = (value - self.min) / (self.max - self.min);
        self.area.bottom() - ratio * self.area.height
    }

    pub fn horizontal_position(&self, value: f64) -> f64 {
        let ratio = (value - self.min) / (self.max - self.min);
        self.area.left + ratio * self.area.width
    }
}

fn nice_step(raw_step: f64) -> f64 {
    if !raw_step.is_finite() || raw_step <= 0.0 {
        return 1.0;
    }
    let magnitude = 10_f64.powf(raw_step.log10().floor());
    let residual = raw_step / magnitude;
    let nice = if residual <= 1.0 {
        1.0
    } else if residual <= 2.0 {
        2.0
    } else if residual <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * magnitude
}

pub fn x_scale(artifact: &FigureArtifactV1, area: PlotArea) -> XAxisScale {
    if artifact.x.scale == crate::bound_figure::FigureAxisScaleV1::Linear {
        let mut values = artifact
            .series
            .iter()
            .flat_map(|series| {
                series.points.iter().flat_map(|point| {
                    let interval_values = point
                        .interval
                        .as_ref()
                        .into_iter()
                        .filter_map(|interval| {
                            (interval.axis == FigureIntervalAxisV1::X)
                                .then_some([interval.low, interval.high])
                        })
                        .flatten()
                        .map(Some);
                    [point.x.as_number()]
                        .into_iter()
                        .chain(interval_values)
                        .flatten()
                })
            })
            .collect::<Vec<_>>();
        if values.is_empty() {
            values.push(0.0);
        }
        let min = values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        return XAxisScale::Linear(LinearScale::new(min, max, area));
    }

    let values = if artifact.x.order.is_empty() {
        let mut observed = artifact
            .series
            .iter()
            .flat_map(|series| {
                series
                    .points
                    .iter()
                    .filter_map(|point| point.x.as_category().map(str::to_string))
            })
            .collect::<Vec<_>>();
        observed.sort();
        observed.dedup();
        observed
    } else {
        artifact.x.order.clone()
    };
    XAxisScale::Categorical(CategoryScale::new(values, area))
}

pub fn y_scale(artifact: &FigureArtifactV1, area: PlotArea) -> LinearScale {
    if artifact.layer_plan.step_layer && artifact.y.field == "survival" {
        return LinearScale::new_fixed(0.0, 1.0, area);
    }
    let mut values = artifact
        .series
        .iter()
        .flat_map(|series| {
            series.points.iter().flat_map(|point| {
                let box_values = point.box_summary.as_ref().into_iter().flat_map(|summary| {
                    [
                        Some(summary.median),
                        Some(summary.q1),
                        Some(summary.q3),
                        summary.whisker_low,
                        summary.whisker_high,
                    ]
                    .into_iter()
                    .chain(summary.outliers.iter().copied().map(Some))
                });
                let interval_values = point
                    .interval
                    .as_ref()
                    .into_iter()
                    .filter_map(|interval| {
                        (interval.axis == FigureIntervalAxisV1::Y)
                            .then_some([interval.low, interval.high])
                    })
                    .flatten()
                    .map(Some);
                [point.y.as_number()]
                    .into_iter()
                    .chain(interval_values)
                    .chain(box_values)
                    .flatten()
                    .filter(|value| value.is_finite())
            })
        })
        .collect::<Vec<_>>();
    if artifact.layer_plan.bar_layer
        || artifact.layer_plan.grouped_bar_layer
        || artifact.layer_plan.stacked_bar_layer
    {
        values.push(0.0);
    }
    if artifact.layer_plan.grouped_bar_layer || artifact.layer_plan.stacked_bar_layer {
        values.push(100.0);
    }
    values.extend(
        artifact
            .reference_lines
            .iter()
            .filter(|reference| reference.axis == FigureIntervalAxisV1::Y)
            .map(|reference| reference.value),
    );
    if values.is_empty() {
        values.push(0.0);
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    LinearScale::new(min, max, area)
}

impl LinearScale {
    pub fn new_fixed(min: f64, max: f64, area: PlotArea) -> Self {
        Self { min, max, area }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_area() -> PlotArea {
        PlotArea {
            left: 10.0,
            top: 20.0,
            width: 320.0,
            height: 240.0,
        }
    }

    #[test]
    fn categorical_positions_use_discrete_expansion() {
        let scale = CategoryScale::new(
            vec!["Placebo".into(), "Drug A".into(), "Drug B".into()],
            test_area(),
        );

        let first = scale.position("Placebo").unwrap();
        let middle = scale.position("Drug A").unwrap();
        let last = scale.position("Drug B").unwrap();

        assert!(first > test_area().left);
        assert!(last < test_area().left + test_area().width);
        assert!((middle - (test_area().left + test_area().width / 2.0)).abs() < 1e-9);
    }

    #[test]
    fn categorical_dodge_stays_within_slot() {
        let scale = CategoryScale::new(
            vec!["Placebo".into(), "Drug A".into(), "Drug B".into()],
            test_area(),
        );
        let center = scale.position("Drug A").unwrap();
        let left = scale.group_position("Drug A", 0, 3).unwrap();
        let right = scale.group_position("Drug A", 2, 3).unwrap();
        let mark_half_width = scale.mark_width(3) / 2.0;

        assert!(left < center);
        assert!(right > center);
        assert!(left - mark_half_width > scale.position("Placebo").unwrap());
        assert!(right + mark_half_width < scale.position("Drug B").unwrap());
        assert!(scale.mark_width(3) >= 20.0);
        assert!(scale.mark_width(1) > scale.mark_width(3));
    }

    #[test]
    fn compact_dodge_keeps_mean_profile_close_to_tick() {
        let scale = CategoryScale::new(
            vec!["Baseline".into(), "Week 4".into(), "Week 8".into()],
            test_area(),
        );
        let center = scale.position("Week 4").unwrap();
        let left = scale.compact_group_position("Week 4", 0, 3).unwrap();
        let middle = scale.compact_group_position("Week 4", 1, 3).unwrap();
        let right = scale.compact_group_position("Week 4", 2, 3).unwrap();

        assert_eq!(middle, center);
        assert!((center - left - 8.0).abs() < 1e-9);
        assert!((right - center - 8.0).abs() < 1e-9);
    }

    #[test]
    fn linear_scale_does_not_force_zero_for_non_bar_domains() {
        let scale = LinearScale::new(8.8, 15.0, test_area());

        assert_eq!(scale.ticks(), vec![8.0, 10.0, 12.0, 14.0, 16.0]);
        assert!(scale.horizontal_position(8.8) > test_area().left);
    }

    #[test]
    fn y_scale_keeps_zero_for_bar_domains() {
        let artifact = bar_artifact_with_positive_values();
        let scale = y_scale(&artifact, test_area());

        assert!(scale.ticks().contains(&0.0));
        assert_eq!(scale.position(0.0), test_area().bottom());
    }

    #[test]
    fn linear_scale_uses_nice_domain_when_zero_is_observed() {
        let scale = LinearScale::new(0.0, 24.0, test_area());

        assert_eq!(scale.ticks(), vec![0.0, 5.0, 10.0, 15.0, 20.0, 25.0]);
        assert_eq!(scale.horizontal_position(0.0), test_area().left);
        assert!(scale.horizontal_position(24.0) < test_area().left + test_area().width);
    }

    fn bar_artifact_with_positive_values() -> FigureArtifactV1 {
        FigureArtifactV1 {
            contract_version: "figure_artifact.v1".to_string(),
            figure_id: "fig-bar".to_string(),
            title: "Bar".to_string(),
            subtitle: String::new(),
            x: crate::bound_figure::FigureAxisV1 {
                field: "ARM".to_string(),
                label: "ARM".to_string(),
                scale: crate::bound_figure::FigureAxisScaleV1::Categorical,
                order: vec!["A".to_string(), "B".to_string()],
            },
            y: crate::bound_figure::FigureAxisV1 {
                field: "AVAL".to_string(),
                label: "AVAL".to_string(),
                scale: crate::bound_figure::FigureAxisScaleV1::Linear,
                order: Vec::new(),
            },
            series: vec![crate::bound_figure::FigureSeriesV1 {
                key: "Overall".to_string(),
                label: "Overall".to_string(),
                style_key: None,
                style_label: None,
                points: vec![
                    crate::bound_figure::FigurePointV1 {
                        x: FigureCoordinateValueV1::category("A"),
                        y: FigureCoordinateValueV1::number(12.0),
                        value: None,
                        interval: None,
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                    crate::bound_figure::FigurePointV1 {
                        x: FigureCoordinateValueV1::category("B"),
                        y: FigureCoordinateValueV1::number(24.0),
                        value: None,
                        interval: None,
                        atom_id: None,
                        result_ref: None,
                        box_summary: None,
                    },
                ],
            }],
            layers: Vec::new(),
            layer_plan: crate::bound_figure::FigureLayerRenderPlan {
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
            guides: Vec::new(),
            reference_lines: Vec::new(),
            facets: Vec::new(),
            panels: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
}
