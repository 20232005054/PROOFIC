use crate::{index_report_blocks, BlockEngine, ReportBlock};
use figureout_core::{compile_figure_block, FigureCompileRequest, FigureCompileResponse};
use report_shared::Diagnostic;
use serde::{Deserialize, Serialize};
use tableout_core::{
    compile_table_block, DatasetProfile, TableCompileRequest, TableCompileResponse,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileReportRequest {
    pub source: String,
    #[serde(default)]
    pub dataset_profiles: Vec<DatasetProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileReportResponse {
    pub blocks: Vec<CompiledBlock>,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CompiledBlock {
    Table {
        block: ReportBlock,
        result: TableCompileResponse,
    },
    Figure {
        block: ReportBlock,
        result: FigureCompileResponse,
    },
    Unsupported {
        block: ReportBlock,
    },
}

pub fn compile_report(request: CompileReportRequest) -> CompileReportResponse {
    let mut diagnostics = Vec::new();
    let block_index = index_report_blocks(&request.source);
    diagnostics.extend(block_index.diagnostics);

    let blocks = block_index
        .blocks
        .into_iter()
        .map(|block| {
            let compiled = compile_block(block, &request.dataset_profiles);
            diagnostics.extend(compiled.diagnostics());
            compiled
        })
        .collect();

    CompileReportResponse {
        blocks,
        diagnostics,
    }
}

fn compile_block(block: ReportBlock, dataset_profiles: &[DatasetProfile]) -> CompiledBlock {
    match block.engine {
        BlockEngine::TableOut => {
            let result = compile_table_block(TableCompileRequest {
                block_id: block.block_id.clone(),
                source: block.source.clone(),
                dataset_profiles: dataset_profiles.to_vec(),
            });
            CompiledBlock::Table { block, result }
        }
        BlockEngine::FigureOut => {
            let result = compile_figure_block(FigureCompileRequest {
                block_id: block.block_id.clone(),
                source: block.source.clone(),
            });
            CompiledBlock::Figure { block, result }
        }
        BlockEngine::Unknown => CompiledBlock::Unsupported { block },
    }
}

impl CompiledBlock {
    fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            CompiledBlock::Table { result, .. } => result.diagnostics.clone(),
            CompiledBlock::Figure { result, .. } => result.diagnostics.clone(),
            CompiledBlock::Unsupported { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_report_aggregates_child_diagnostics() {
        let response = compile_report(CompileReportRequest {
            source: r#"```{tableout #tbl-bad}
pattern baseline_summary
```
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert_eq!(response.blocks.len(), 1);
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.dataset.missing"));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.statement.missing"));
    }

    #[test]
    fn compile_report_aggregates_figure_diagnostics() {
        let response = compile_report(CompileReportRequest {
            source: r#"```{figureout #fig-bad}
pattern scatter
```
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert_eq!(response.blocks.len(), 1);
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.dataset.missing"));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "figureout.mapping.missing"));
    }
}
