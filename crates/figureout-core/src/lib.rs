//! FigureOut 新主线核心。
//!
//! 这里放 FigureOut DSL、CanonicalFigure 和 RenderSpec。
//! Plotly/SVG 等具体输出只通过 adapter 消费 RenderSpec。

pub mod bound_figure;
pub mod canonical;
pub mod compiler;
pub mod dsl;
pub mod registry;
pub mod render_spec;
pub mod renderers;

pub use bound_figure::{
    bind_figure, BindFigureRequest, DatasetProfile, FigureArtifactV1, FigureAxisScaleV1,
    FigureAxisV1, FigureCoordinateValueV1, FigureIntervalAxisV1, FigureIntervalV1,
    FigureLayerRenderPlan, FigureLayerV1, FigurePointV1, FigureSeriesV1, LevelProfile,
    VariableProfile,
};
pub use canonical::CanonicalFigure;
pub use compiler::{compile_figure_block, FigureCompileRequest, FigureCompileResponse};
pub use dsl::FigureDslDocument;
pub use render_spec::{FigureLayerSpec, FigurePanelSpec, RenderSpec};
