use std::collections::HashSet;

use crate::{BlockEngine, BlockIndex, ReportBlock};
use report_shared::{Diagnostic, SourceSpan};

pub fn extract_fenced_blocks(source: &str) -> Vec<ReportBlock> {
    index_report_blocks(source).blocks
}

pub fn index_report_blocks(source: &str) -> BlockIndex {
    let mut blocks = Vec::new();
    let mut diagnostics = Vec::new();
    let mut active: Option<OpenFence> = None;
    let mut byte_offset = 0usize;

    for (line_index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            let info = parse_fence_info(trimmed);
            if let Some(open) = active.take() {
                if info.is_empty() {
                    close_block(
                        &mut blocks,
                        open,
                        source,
                        byte_offset,
                        byte_offset + line.len(),
                    );
                } else if parse_engine(&info) != BlockEngine::Unknown {
                    diagnostics.push(unclosed_fence_diagnostic(&open));
                    close_block(&mut blocks, open, source, byte_offset, byte_offset);
                    active = open_fence(
                        info,
                        blocks.len(),
                        byte_offset,
                        byte_offset + line.len() + 1,
                        line_index,
                        line,
                        &mut diagnostics,
                    );
                } else {
                    active = Some(open);
                }
            } else if let Some(open) = open_fence(
                info,
                blocks.len(),
                byte_offset,
                byte_offset + line.len() + 1,
                line_index,
                line,
                &mut diagnostics,
            ) {
                active = Some(open);
            }
        } else if active.is_some() && parse_engine(trimmed) != BlockEngine::Unknown {
            if let Some(open) = active.take() {
                diagnostics.push(unclosed_fence_diagnostic(&open));
                close_block(&mut blocks, open, source, byte_offset, byte_offset);
            }
            diagnostics.push(missing_opening_fence_diagnostic(trimmed, line_index + 1));
            active = open_fence(
                trimmed.to_string(),
                blocks.len(),
                byte_offset,
                byte_offset + line.len() + 1,
                line_index,
                line,
                &mut diagnostics,
            );
        } else if let Some(engine) = inferred_engine_from_statement(trimmed) {
            if active.as_ref().is_some_and(|open| {
                open.engine != engine && !is_valid_statement_inside_engine(open.engine, trimmed)
            }) {
                if let Some(open) = active.take() {
                    diagnostics.push(unclosed_fence_diagnostic(&open));
                    close_block(&mut blocks, open, source, byte_offset, byte_offset);
                }
                diagnostics.push(inferred_opening_fence_diagnostic(engine, line_index + 1));
                active = open_fence(
                    engine.default_info().to_string(),
                    blocks.len(),
                    byte_offset,
                    byte_offset,
                    line_index,
                    line,
                    &mut diagnostics,
                );
            }
        }
        byte_offset += line.len() + 1;
    }

    if let Some(open) = active {
        diagnostics.push(unclosed_fence_diagnostic(&open));
    }

    let mut seen = HashSet::new();
    for block in &blocks {
        if !seen.insert(block.block_id.clone()) {
            diagnostics.push(Diagnostic::error(
                "report.block.duplicate_id",
                format!("block id `{}` 重复。", block.block_id),
            ));
        }
    }

    BlockIndex {
        blocks,
        diagnostics,
    }
}

fn close_block(
    blocks: &mut Vec<ReportBlock>,
    open: OpenFence,
    source: &str,
    content_end: usize,
    fence_end: usize,
) {
    let block_source = source[open.content_start..content_end].trim().to_string();
    blocks.push(ReportBlock {
        block_id: open.block_id,
        engine: open.engine,
        info: open.info,
        source: block_source,
        span: SourceSpan {
            start: open.fence_start,
            end: fence_end,
            line: open.line,
            column: open.column,
        },
        generated_id: open.generated_id,
    });
}

fn open_fence(
    info: String,
    block_count: usize,
    byte_offset: usize,
    content_start: usize,
    line_index: usize,
    line: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<OpenFence> {
    let engine = parse_engine(&info);
    if engine == BlockEngine::Unknown {
        return None;
    }

    let parsed_id = parse_block_id(&info);
    let generated_id = parsed_id.is_none();
    let block_id = parsed_id.unwrap_or_else(|| format!("block-{}", block_count + 1));
    if generated_id {
        diagnostics.push(Diagnostic::warning(
            "report.block.missing_id",
            format!(
                "{} block 缺少显式 id，已临时生成 `{block_id}`。",
                engine.label()
            ),
        ));
    }

    Some(OpenFence {
        block_id,
        engine,
        info,
        fence_start: byte_offset,
        content_start,
        line: line_index + 1,
        column: line.len() - line.trim_start().len() + 1,
        generated_id,
    })
}

fn unclosed_fence_diagnostic(open: &OpenFence) -> Diagnostic {
    Diagnostic::error(
        "report.block.unclosed_fence",
        format!(
            "{} block `{}` 缺少 closing fence。",
            open.engine.label(),
            open.block_id
        ),
    )
}

fn missing_opening_fence_diagnostic(info: &str, line: usize) -> Diagnostic {
    Diagnostic::error(
        "report.block.opening_fence.missing",
        format!("第 {line} 行的 `{info}` 缺少 opening fence ```。"),
    )
}

fn inferred_opening_fence_diagnostic(engine: BlockEngine, line: usize) -> Diagnostic {
    Diagnostic::error(
        "report.block.opening_fence.inferred",
        format!(
            "第 {line} 行检测到 {} DSL 起始语句，但缺少 opening fence；已尝试恢复为临时 block。",
            engine.label()
        ),
    )
}

struct OpenFence {
    block_id: String,
    engine: BlockEngine,
    info: String,
    fence_start: usize,
    content_start: usize,
    line: usize,
    column: usize,
    generated_id: bool,
}

fn parse_engine(info: &str) -> BlockEngine {
    let normalized = info.trim_matches(|c| c == '{' || c == '}');
    let first = normalized.split_whitespace().next().unwrap_or_default();
    match first {
        "tableout" | "tableout-table" => BlockEngine::TableOut,
        "figureout" | "figureout-figure" => BlockEngine::FigureOut,
        _ => BlockEngine::Unknown,
    }
}

fn parse_fence_info(trimmed: &str) -> String {
    trimmed.trim_start_matches("```").trim().to_string()
}

fn inferred_engine_from_statement(trimmed: &str) -> Option<BlockEngine> {
    let first = trimmed.split_whitespace().next()?;
    match first {
        "summary" | "contrast" | "listing" | "model" => Some(BlockEngine::TableOut),
        "figure" => Some(BlockEngine::FigureOut),
        _ => None,
    }
}

fn is_valid_statement_inside_engine(engine: BlockEngine, trimmed: &str) -> bool {
    let Some(first) = trimmed.split_whitespace().next() else {
        return false;
    };
    match engine {
        // FigureOut 的原始数据建模图也有 `model Y ~ X` 子语句，不能被 block recovery
        // 误判为新的 TableOut block。
        BlockEngine::FigureOut => first == "model",
        _ => false,
    }
}

impl BlockEngine {
    fn label(self) -> &'static str {
        match self {
            BlockEngine::TableOut => "TableOut",
            BlockEngine::FigureOut => "FigureOut",
            BlockEngine::Unknown => "Unknown",
        }
    }

    fn default_info(self) -> &'static str {
        match self {
            BlockEngine::TableOut => "tableout",
            BlockEngine::FigureOut => "figureout",
            BlockEngine::Unknown => "unknown",
        }
    }
}

fn parse_block_id(info: &str) -> Option<String> {
    info.split_whitespace().find_map(|part| {
        part.strip_prefix('#')
            .map(|id| id.trim_end_matches('}').to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tableout_and_figureout_blocks() {
        let source = r#"# Report

```{tableout #tbl-primary}
contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
end
```

```{figureout #fig-km}
figure AVAL by ADY
  pattern km_curve
  use ADTTE
  layer line
end
```
"#;

        let blocks = extract_fenced_blocks(source);

        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].block_id, "tbl-primary");
        assert_eq!(blocks[0].engine, BlockEngine::TableOut);
        assert!(blocks[0].source.contains("change_from_baseline_contrast"));
        assert_eq!(blocks[1].block_id, "fig-km");
        assert_eq!(blocks[1].engine, BlockEngine::FigureOut);
        assert!(blocks[1].source.contains("km_curve"));
    }

    #[test]
    fn reports_missing_and_duplicate_block_ids() {
        let source = r#"```{tableout}
pattern baseline_summary
```

```{figureout #dup}
pattern scatter
```

```{tableout #dup}
pattern listing
```
"#;

        let index = index_report_blocks(source);

        assert_eq!(index.blocks.len(), 3);
        assert!(index.blocks[0].generated_id);
        assert!(index
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "report.block.missing_id"));
        assert!(index
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "report.block.duplicate_id"));
    }

    #[test]
    fn reports_unclosed_fence() {
        let source = r#"```{tableout #tbl-open}
pattern baseline_summary
"#;

        let index = index_report_blocks(source);

        assert!(index.blocks.is_empty());
        assert!(index
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "report.block.unclosed_fence"));
    }

    #[test]
    fn recovers_when_new_executable_fence_starts_inside_unclosed_block() {
        let source = r#"```{tableout #tbl-week12}
contrast CHG by TRT01A
  use ADEFF
end

```{figureout #fig-profile}
figure CHG by AVISIT
  use ADEFF
  layer line
end
```
"#;

        let index = index_report_blocks(source);

        assert_eq!(index.blocks.len(), 2);
        assert_eq!(index.blocks[0].block_id, "tbl-week12");
        assert_eq!(index.blocks[0].engine, BlockEngine::TableOut);
        assert!(index.blocks[0].source.contains("contrast CHG by TRT01A"));
        assert_eq!(index.blocks[1].block_id, "fig-profile");
        assert_eq!(index.blocks[1].engine, BlockEngine::FigureOut);
        assert!(index.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "report.block.unclosed_fence"
            && diagnostic.message.contains("tbl-week12")));
    }

    #[test]
    fn recovers_when_bare_executable_header_starts_inside_unclosed_block() {
        let source = r#"```{tableout #tbl-week12}
contrast CHG by TRT01A
  use ADEFF
end

{figureout #fig-profile}
figure CHG by AVISIT
  use ADEFF
  layer line
end
```
"#;

        let index = index_report_blocks(source);

        assert_eq!(index.blocks.len(), 2);
        assert_eq!(index.blocks[0].block_id, "tbl-week12");
        assert_eq!(index.blocks[0].engine, BlockEngine::TableOut);
        assert!(index.blocks[0].source.contains("contrast CHG by TRT01A"));
        assert_eq!(index.blocks[1].block_id, "fig-profile");
        assert_eq!(index.blocks[1].engine, BlockEngine::FigureOut);
        assert!(index.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "report.block.unclosed_fence"
            && diagnostic.message.contains("tbl-week12")));
        assert!(index.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "report.block.opening_fence.missing"
            && diagnostic.message.contains("fig-profile")));
    }

    #[test]
    fn recovers_when_cross_engine_statement_starts_inside_unclosed_block() {
        let source = r#"```{tableout #tbl-week12}
contrast CHG by TRT01A
  use ADEFF
end

figure CHG by AVISIT
  use ADEFF
  layer line
end
```
"#;

        let index = index_report_blocks(source);

        assert_eq!(index.blocks.len(), 2);
        assert_eq!(index.blocks[0].block_id, "tbl-week12");
        assert_eq!(index.blocks[0].engine, BlockEngine::TableOut);
        assert!(index.blocks[0].source.contains("contrast CHG by TRT01A"));
        assert_eq!(index.blocks[1].engine, BlockEngine::FigureOut);
        assert_eq!(index.blocks[1].block_id, "block-2");
        assert!(index.blocks[1].generated_id);
        assert!(index.blocks[1].source.starts_with("figure CHG by AVISIT"));
        assert!(index.diagnostics.iter().any(|diagnostic| diagnostic.code
            == "report.block.unclosed_fence"
            && diagnostic.message.contains("tbl-week12")));
        assert!(index
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "report.block.opening_fence.inferred"));
        assert!(index
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "report.block.missing_id"));
    }

    #[test]
    fn keeps_figure_model_statement_inside_figureout_block() {
        let source = r#"```{figureout #fig-lm-direct}
figure estimate by model_term
  pattern forest_plot_with_lm
  use ADEFF
  model CHG ~ BASE + TRT01A
  stat model_ci
  layer point
  layer errorbar ci95
end
```
"#;

        let index = index_report_blocks(source);

        assert_eq!(index.blocks.len(), 1);
        assert_eq!(index.blocks[0].engine, BlockEngine::FigureOut);
        assert!(index.blocks[0].source.contains("model CHG ~ BASE + TRT01A"));
        assert!(index.blocks[0].source.contains("stat model_ci"));
        assert!(index.blocks[0].source.contains("layer errorbar ci95"));
        assert!(index.diagnostics.is_empty(), "{:?}", index.diagnostics);
    }
}
