import type { SourceSpan } from "../../shared/contracts/report";

export type LiveBlockEngine = "tableout" | "figureout";

export type LiveReportBlock = {
  block_id: string;
  engine: LiveBlockEngine;
  info: string;
  source: string;
  span: SourceSpan;
  content_start: number;
  content_end: number;
};

export function indexLiveReportBlocks(source: string): LiveReportBlock[] {
  const blocks: LiveReportBlock[] = [];
  const lines = source.split("\n");
  let offset = 0;
  let active: {
    block_id: string;
    engine: LiveBlockEngine;
    info: string;
    fence_start: number;
    content_start: number;
    line: number;
    column: number;
  } | null = null;

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    const trimmed = line.trimStart();
    const lineLengthWithBreak = line.length + (index < lines.length - 1 ? 1 : 0);

    if (trimmed.startsWith("```")) {
      const info = trimmed.replace(/^```/, "").trim();
      if (active && info === "") {
        blocks.push({
          block_id: active.block_id,
          engine: active.engine,
          info: active.info,
          source: source.slice(active.content_start, offset).trim(),
          span: {
            start: active.fence_start,
            end: offset + line.length,
            line: active.line,
            column: active.column,
          },
          content_start: active.content_start,
          content_end: offset,
        });
        active = null;
      } else if (!active) {
        const engine = parseEngine(info);
        if (engine) {
          active = {
            block_id: parseBlockId(info) ?? `${engine}-${blocks.length + 1}`,
            engine,
            info,
            fence_start: offset,
            content_start: offset + lineLengthWithBreak,
            line: index + 1,
            column: line.length - trimmed.length + 1,
          };
        }
      }
    }

    offset += lineLengthWithBreak;
  }

  if (active) {
    blocks.push({
      block_id: active.block_id,
      engine: active.engine,
      info: active.info,
      source: source.slice(active.content_start).trim(),
      span: {
        start: active.fence_start,
        end: source.length,
        line: active.line,
        column: active.column,
      },
      content_start: active.content_start,
      content_end: source.length,
    });
  }

  return blocks;
}

function parseEngine(info: string): LiveBlockEngine | null {
  const normalized = info.trim().replace(/^\{|\}$/g, "");
  const first = normalized.split(/\s+/)[0];
  if (first === "tableout" || first === "tableout-table") {
    return "tableout";
  }
  if (first === "figureout" || first === "figureout-figure") {
    return "figureout";
  }
  return null;
}

function parseBlockId(info: string) {
  return info
    .split(/\s+/)
    .find((part) => part.startsWith("#"))
    ?.replace(/^#/, "")
    .replace(/\}$/, "");
}
