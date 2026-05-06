import { useMemo, useRef, useState, type CSSProperties } from "react";
import type { CompileReportResponse, SourceSpan } from "../../shared/contracts/report";
import { PatternAuthoringPanel } from "../authoring/PatternAuthoringPanel";
import { indexMarkdownForPreview } from "../report-run/markdownPreviewTokenizer";
import { CodeMirrorReportEditor, type CodeMirrorReportEditorHandle } from "./CodeMirrorReportEditor";
import { diagnosticsForReportSource, type EditorDiagnostic } from "./diagnosticMapping";
import { indexLiveReportBlocks, type LiveReportBlock } from "./liveBlockIndex";

type FabricWorkspaceProps = {
  source: string;
  result: CompileReportResponse | null;
  onSourceChange(source: string): void;
  onCompile(): void;
  status: string;
};

export function FabricWorkspace({
  source,
  result,
  onSourceChange,
  onCompile,
  status: _status,
}: FabricWorkspaceProps) {
  const [cursorOffset, setCursorOffset] = useState(0);
  const [outlineCollapsed, setOutlineCollapsed] = useState(false);
  const editorRef = useRef<CodeMirrorReportEditorHandle | null>(null);
  const liveBlocks = useMemo(() => indexLiveReportBlocks(source), [source]);
  const outlineItems = useMemo(() => buildFabricOutline(source, liveBlocks), [source, liveBlocks]);
  const diagnostics = diagnosticsForReportSource(source, result);
  const orderedDiagnostics = useMemo(() => orderDiagnosticsForList(diagnostics), [diagnostics]);
  const activeBlockId = useMemo(
    () => blockIdForOffset(liveBlocks, cursorOffset),
    [cursorOffset, liveBlocks],
  );
  const activeBlockSpan = useMemo(
    () => blockSpanForId(liveBlocks, activeBlockId),
    [activeBlockId, liveBlocks],
  );
  const diagnosticCounts = useMemo(() => countDiagnostics(diagnostics), [diagnostics]);

  return (
    <section className="panel fabric-workspace">
      <div className="panel-heading fabric-heading">
        <div className="heading-copy">
          <h1>Fabric Workspace</h1>
        </div>
        <button className="primary-button" onClick={onCompile}>
          Compile
        </button>
      </div>

      <div className="fabric-editor-layout">
        <div className="fabric-source-pane">
          <div className="pane-title">
            <strong>Report Source</strong>
            {activeBlockId ? <span>{activeBlockId}</span> : <span>No active block</span>}
          </div>
          <div className={`fabric-editor-shell ${outlineCollapsed ? "fabric-editor-shell-outline-collapsed" : ""}`}>
            <CodeMirrorReportEditor
              activeBlockSpan={activeBlockSpan}
              diagnostics={diagnostics}
              onCursorOffsetChange={setCursorOffset}
              onSourceChange={onSourceChange}
              ref={editorRef}
              source={source}
            />
            <FabricSourceOutline
              activeBlockId={activeBlockId}
              collapsed={outlineCollapsed}
              items={outlineItems}
              onSelectItem={(item) => editorRef.current?.scrollToSpan(item.span)}
              onToggleCollapsed={() => setOutlineCollapsed((current) => !current)}
            />
          </div>
        </div>
        <div className="fabric-authoring-pane">
          <FabricDiagnosticsSummary
            blockCount={liveBlocks.length}
            counts={diagnosticCounts}
            diagnostics={orderedDiagnostics}
            onSelectDiagnostic={(diagnostic) => editorRef.current?.scrollToDiagnostic(diagnostic)}
          />
          <div className="pane-title">
            <strong>Pattern Controls</strong>
            <span>contract driven</span>
          </div>
          <PatternAuthoringPanel
            activeBlockId={activeBlockId}
            liveBlocks={liveBlocks}
            source={source}
            onSourceChange={onSourceChange}
          />
        </div>
      </div>
    </section>
  );
}

type FabricOutlineItem = {
  key: string;
  kind: "heading" | "block";
  label: string;
  meta: string;
  depth: number;
  span: SourceSpan;
  blockId?: string;
};

function FabricSourceOutline({
  activeBlockId,
  collapsed,
  items,
  onSelectItem,
  onToggleCollapsed,
}: {
  activeBlockId: string | null;
  collapsed: boolean;
  items: FabricOutlineItem[];
  onSelectItem(item: FabricOutlineItem): void;
  onToggleCollapsed(): void;
}) {
  const [hoveredItem, setHoveredItem] = useState<{
    item: FabricOutlineItem;
    x: number;
    y: number;
  } | null>(null);

  if (collapsed) {
    return (
      <aside className="fabric-outline fabric-outline-collapsed" aria-label="Report source outline">
        <button
          className="fabric-outline-toggle"
          onClick={onToggleCollapsed}
          title="Show outline"
          type="button"
        >
          Outline
        </button>
      </aside>
    );
  }

  return (
    <aside className="fabric-outline" aria-label="Report source outline">
      <div className="fabric-outline-title">
        <strong>Outline</strong>
        <button
          className="fabric-outline-toggle"
          onClick={onToggleCollapsed}
          title="Hide outline"
          type="button"
        >
          Hide
        </button>
      </div>
      {items.length === 0 ? (
        <p className="fabric-outline-empty muted">No headings or executable blocks.</p>
      ) : (
        <div className="fabric-outline-list">
          {items.map((item) => (
            <button
              className={[
                "fabric-outline-item",
                `fabric-outline-${item.kind}`,
                item.blockId && item.blockId === activeBlockId ? "fabric-outline-item-active" : "",
              ]
                .filter(Boolean)
              .join(" ")}
              key={item.key}
              onClick={() => onSelectItem(item)}
              data-tooltip={outlineTooltip(item)}
              onBlur={() => setHoveredItem(null)}
              onFocus={() => setHoveredItem({ item, x: 0, y: 0 })}
              onMouseEnter={(event) => setHoveredItem({ item, x: event.clientX, y: event.clientY })}
              onMouseLeave={() => setHoveredItem(null)}
              onMouseMove={(event) => setHoveredItem({ item, x: event.clientX, y: event.clientY })}
              style={{ "--outline-indent": `${item.depth * 14}px` } as CSSProperties}
              type="button"
            >
              <span>{item.meta}</span>
              <strong>{item.label}</strong>
            </button>
          ))}
        </div>
      )}
      {hoveredItem ? (
        <div
          className="fabric-outline-hover-tooltip"
          style={{
            left: hoveredItem.x > 0 ? hoveredItem.x + 12 : undefined,
            top: hoveredItem.y > 0 ? hoveredItem.y + 12 : undefined,
          }}
        >
          {outlineTooltip(hoveredItem.item)}
        </div>
      ) : null}
    </aside>
  );
}

function outlineTooltip(item: FabricOutlineItem) {
  return `${item.meta} ${item.label}`;
}

function FabricDiagnosticsSummary({
  blockCount,
  counts,
  diagnostics,
  onSelectDiagnostic,
}: {
  blockCount: number;
  counts: { error: number; warning: number; info: number };
  diagnostics: EditorDiagnostic[];
  onSelectDiagnostic(diagnostic: EditorDiagnostic): void;
}) {
  return (
    <div className="fabric-diagnostic-panel" aria-label="Fabric diagnostics">
      <div className="pane-title">
        <strong>Diagnostics</strong>
      </div>
      <div className="fabric-diagnostic-content">
        <div className="fabric-diagnostic-counts">
          <span>{blockCount} blocks</span>
          <span>{counts.error} errors</span>
          <span>{counts.warning} warnings</span>
          <span>{counts.info} info</span>
        </div>
        {diagnostics.length > 0 ? <div className="fabric-diagnostic-list">
          {diagnostics.map((diagnostic, index) => (
            <button
              className={`fabric-diagnostic-item fabric-diagnostic-item-${diagnostic.severity}`}
              key={`${diagnostic.code}-${diagnostic.reportSpan.start}-${diagnostic.reportSpan.end}-${index}`}
              onClick={() => onSelectDiagnostic(diagnostic)}
              type="button"
            >
              <strong>
                {diagnostic.code}
                <small>{formatSpan(diagnostic.reportSpan)}</small>
              </strong>
              <span>{diagnostic.message}</span>
            </button>
          ))}
        </div> : null}
      </div>
    </div>
  );
}

function countDiagnostics(diagnostics: ReturnType<typeof diagnosticsForReportSource>) {
  return diagnostics.reduce(
    (counts, diagnostic) => ({
      ...counts,
      [diagnostic.severity]: counts[diagnostic.severity] + 1,
    }),
    {
      error: 0,
      warning: 0,
      info: 0,
    },
  );
}

function orderDiagnosticsForList(diagnostics: EditorDiagnostic[]) {
  return [...diagnostics].sort((left, right) => {
    const byStart = left.reportSpan.start - right.reportSpan.start;
    if (byStart !== 0) {
      return byStart;
    }

    return severityRank(left.severity) - severityRank(right.severity);
  });
}

function severityRank(severity: EditorDiagnostic["severity"]) {
  if (severity === "error") {
    return 0;
  }
  if (severity === "warning") {
    return 1;
  }
  return 2;
}

function formatSpan(span: SourceSpan) {
  return `L${span.line}:C${span.column}`;
}

function buildFabricOutline(source: string, liveBlocks: LiveReportBlock[]): FabricOutlineItem[] {
  const headingItems = indexMarkdownForPreview(source)
    .sections
    .filter((section): section is typeof section & { source_span: SourceSpan } => Boolean(section.source_span))
    .map((section): FabricOutlineItem => ({
      key: section.section_id,
      kind: "heading",
      label: section.heading,
      meta: section.ordinal ?? `H${section.level}`,
      depth: Math.max(0, section.level - 1),
      span: section.source_span,
    }));
  const sortedHeadings = [...headingItems].sort((left, right) => left.span.start - right.span.start);
  const blockItems = liveBlocks.map((block): FabricOutlineItem => {
    const heading = nearestHeadingBefore(sortedHeadings, block.span.start);
    return {
      key: `block-${block.block_id}-${block.span.start}`,
      kind: "block",
      label: block.block_id,
      meta: block.engine === "figureout" ? "FIG" : "TBL",
      depth: Math.min((heading?.depth ?? 0) + 1, 6),
      span: block.span,
      blockId: block.block_id,
    };
  });

  return [...headingItems, ...blockItems].sort((left, right) => {
    const byStart = left.span.start - right.span.start;
    if (byStart !== 0) {
      return byStart;
    }
    return left.kind === "heading" ? -1 : 1;
  });
}

function nearestHeadingBefore(headings: FabricOutlineItem[], offset: number): FabricOutlineItem | null {
  let nearest: FabricOutlineItem | null = null;
  for (const heading of headings) {
    if (heading.span.start > offset) {
      break;
    }
    nearest = heading;
  }
  return nearest;
}

function blockSpanForId(
  liveBlocks: ReturnType<typeof indexLiveReportBlocks>,
  blockId: string | null,
) {
  if (!blockId) {
    return null;
  }

  const block = liveBlocks.find((item) => item.block_id === blockId);
  return block?.span ?? null;
}

function blockIdForOffset(
  liveBlocks: ReturnType<typeof indexLiveReportBlocks>,
  offset: number,
) {
  const block = liveBlocks.find((item) => offset >= item.span.start && offset <= item.span.end);

  return block?.block_id ?? null;
}
