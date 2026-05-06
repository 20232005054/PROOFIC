//! Markdown-first report composition core。
//!
//! 这里只处理 Markdown report、fenced block index、路由和 report-level artifact。
//! 不在这里实现 TableOut / FigureOut 的 DSL parser。

pub mod block_index;
pub mod compiler;
pub mod markdown;

pub use block_index::{BlockEngine, BlockIndex, ReportBlock};
pub use compiler::{compile_report, CompileReportRequest, CompileReportResponse, CompiledBlock};
pub use markdown::{extract_fenced_blocks, index_report_blocks};
