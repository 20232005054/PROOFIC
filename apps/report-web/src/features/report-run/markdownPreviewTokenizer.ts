import type { SourceSpan } from "../../shared/contracts/report";

export type MarkdownPreviewIndex = {
  sections: MarkdownPreviewSection[];
  textArtifacts: MarkdownTextArtifact[];
  executableSpanByBlockId: Map<string, SourceSpan>;
};

export type MarkdownPreviewSection = {
  section_id: string;
  heading: string;
  level: number;
  ordinal: string | null;
  source_span: SourceSpan | null;
};

export type MarkdownTextArtifact = {
  artifact_id: string;
  kind: "text";
  source_span: SourceSpan;
  blocks: MarkdownTextBlock[];
};

export type MarkdownTextBlock =
  | {
      kind: "paragraph";
      text: string;
    };

export function indexMarkdownForPreview(source: string): MarkdownPreviewIndex {
  const sections: MarkdownPreviewSection[] = [
    {
      section_id: "section-preamble",
      heading: "Opening",
      level: 0,
      ordinal: null,
      source_span: null,
    },
  ];
  const textArtifacts: MarkdownTextArtifact[] = [];
  const executableSpanByBlockId = new Map<string, SourceSpan>();
  const lines = source.split("\n");
  let offset = 0;
  let activeFence: { block_id: string | null; start: number; line: number; column: number } | null =
    null;
  let activeParagraph: { lines: string[]; start: number; line: number; column: number } | null =
    null;
  const headingCounters = [0, 0, 0, 0, 0, 0];

  function flushParagraph(end: number) {
    if (!activeParagraph) {
      return;
    }

    const text = activeParagraph.lines.join(" ").trim();
    if (text) {
      textArtifacts.push({
        artifact_id: `text-${textArtifacts.length + 1}-${activeParagraph.start}`,
        kind: "text",
        source_span: {
          start: activeParagraph.start,
          end,
          line: activeParagraph.line,
          column: activeParagraph.column,
        },
        blocks: [{ kind: "paragraph", text }],
      });
    }
    activeParagraph = null;
  }

  for (const [lineIndex, line] of lines.entries()) {
    const lineBreakLength = lineIndex < lines.length - 1 ? 1 : 0;
    const nextOffset = offset + line.length + lineBreakLength;
    const trimmed = line.trimStart();

    if (trimmed.startsWith("```")) {
      flushParagraph(offset);
      if (activeFence) {
        if (activeFence.block_id) {
          executableSpanByBlockId.set(activeFence.block_id, {
            start: activeFence.start,
            end: nextOffset,
            line: activeFence.line,
            column: activeFence.column,
          });
        }
        activeFence = null;
      } else {
        const info = trimmed.replace(/^```/, "").trim();
        activeFence = {
          block_id: parseExecutableBlockId(info),
          start: offset,
          line: lineIndex + 1,
          column: line.length - trimmed.length + 1,
        };
      }
      offset = nextOffset;
      continue;
    }

    if (activeFence) {
      offset = nextOffset;
      continue;
    }

    const match = /^(#{1,6})\s+(.+?)\s*$/.exec(line);
    if (match) {
      flushParagraph(offset);
      const heading = match[2];
      sections.push({
        section_id: `section-${lineIndex + 1}-${slugify(heading)}`,
        heading,
        level: match[1].length,
        ordinal: nextHeadingOrdinal(headingCounters, match[1].length),
        source_span: {
          start: offset,
          end: offset + line.length,
          line: lineIndex + 1,
          column: 1,
        },
      });
      offset = nextOffset;
      continue;
    }

    if (line.trim() === "") {
      flushParagraph(offset);
      offset = nextOffset;
      continue;
    }

    activeParagraph ??= {
      lines: [],
      start: offset + (line.length - trimmed.length),
      line: lineIndex + 1,
      column: line.length - trimmed.length + 1,
    };
    activeParagraph.lines.push(line.trim());
    offset = nextOffset;
  }
  flushParagraph(source.length);

  return { sections, textArtifacts, executableSpanByBlockId };
}

function nextHeadingOrdinal(counters: number[], level: number) {
  counters[level - 1] += 1;
  for (let index = level; index < counters.length; index += 1) {
    counters[index] = 0;
  }

  for (let index = 0; index < level - 1; index += 1) {
    if (counters[index] === 0) {
      counters[index] = 1;
    }
  }

  return counters.slice(0, level).join(".");
}

function parseExecutableBlockId(info: string): string | null {
  const normalized = info.trim().replace(/^\{|\}$/g, "");
  const engine = normalized.split(/\s+/)[0];
  if (!["tableout", "tableout-table", "figureout", "figureout-figure"].includes(engine)) {
    return null;
  }

  return (
    info
      .split(/\s+/)
      .find((part) => part.startsWith("#"))
      ?.replace(/^#/, "")
      .replace(/\}$/, "") ?? null
  );
}

function slugify(value: string) {
  return (
    value
      .toLowerCase()
      .replace(/[^a-z0-9\u4e00-\u9fa5]+/g, "-")
      .replace(/^-+|-+$/g, "")
      .slice(0, 48) || "untitled"
  );
}
