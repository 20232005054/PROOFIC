//! Figure renderer adapter 落点。
//!
//! `CanonicalFigure -> RenderSpec` 是内部合同；Plotly、SVG/static renderer 都只能作为 adapter。

pub mod plotly;
pub mod svg_static;
