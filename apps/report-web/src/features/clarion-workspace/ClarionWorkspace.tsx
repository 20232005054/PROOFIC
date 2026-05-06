import { Fragment, type CSSProperties, type MouseEvent, useEffect, useMemo, useState } from "react";
import type {
  ArtifactAnchor,
  ArtifactDisplayNoteV1,
  Diagnostic,
  DiagnosticSeverity,
  FigureArtifactV1,
  SourceSpan,
} from "../../shared/contracts/report";
import type { PluginExecutionOutcome } from "../plugin-loader/executors/loadPluginExecutor";
import type { ListingPreviewLimit } from "../plugin-loader/executors/loadPluginExecutor";
import { anchorsForCompiledBlock } from "../report-run/artifactAnchors";
import {
  type BoundArtifact,
  type BoundExecutionNode,
} from "../report-run/pluginResultBinding";
import {
  type ReportArtifact,
  type ReportArtifactSection,
} from "../report-run/reportArtifactList";
import type { ReportRunArtifactV1 } from "../report-run/reportRunArtifact";
import { SvgStaticFigurePreview } from "./SvgStaticFigurePreview";
import type { TableArtifactV1 } from "./tableArtifactV1";

type ClarionWorkspaceProps = {
  error: string | null;
  isOutdated: boolean;
  listingPreviewLimit: ListingPreviewLimit;
  reportRun: ReportRunArtifactV1 | null;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
};

type ReadingMode = "full" | "h1" | "h2";

type FlatReportSection = {
  section: ReportArtifactSection;
  depth: number;
  ancestorIds: string[];
};

type ReaderPage = {
  id: string;
  title: string;
  label: string;
  startIndex: number;
  endIndex: number;
};

type DiagnosticListItem = {
  diagnostic: Diagnostic;
  section: ReportArtifactSection | null;
  artifact: ReportArtifact | null;
};

const DIAGNOSTIC_SEVERITIES: DiagnosticSeverity[] = ["error", "warning", "info"];

export function ClarionWorkspace({
  error,
  isOutdated,
  listingPreviewLimit,
  onListingPreviewLimitChange,
  reportRun,
}: ClarionWorkspaceProps) {
  const [readingMode, setReadingMode] = useState<ReadingMode>("h2");
  const [currentPageId, setCurrentPageId] = useState<string | null>(null);
  const artifactList = reportRun?.artifacts ?? null;
  const diagnostics = reportRun?.diagnostics ?? [];
  const flatSections = useMemo(
    () => flattenReportSections(artifactList?.sections ?? []),
    [artifactList],
  );
  const diagnosticItems = useMemo(
    () => locateDiagnostics(diagnostics, flatSections),
    [diagnostics, flatSections],
  );
  const readerPages = useMemo(
    () => buildReaderPages(flatSections, readingMode),
    [flatSections, readingMode],
  );
  const currentPage =
    readingMode === "full"
      ? null
      : readerPages.find((page) => page.id === currentPageId) ?? readerPages[0] ?? null;
  const visibleSections =
    readingMode === "full" || !currentPage
      ? flatSections
      : flatSections.slice(currentPage.startIndex, currentPage.endIndex);
  const hasListingArtifacts = useMemo(
    () => flatSections.some(({ section }) => sectionContainsListingArtifact(section)),
    [flatSections],
  );

  useEffect(() => {
    if (readingMode === "full") {
      return;
    }

    if (readerPages.length === 0) {
      setCurrentPageId(null);
      return;
    }

    if (!currentPageId || !readerPages.some((page) => page.id === currentPageId)) {
      setCurrentPageId(readerPages[0].id);
    }
  }, [currentPageId, readerPages, readingMode]);

  function showSection(sectionId: string) {
    if (readingMode !== "full") {
      const page = pageForSection(readerPages, flatSections, sectionId);
      if (page) {
        setCurrentPageId(page.id);
      }
    }

    window.setTimeout(() => {
      scrollToSection(sectionId);
    }, 0);
  }

  function showDiagnostic(item: DiagnosticListItem) {
    const sectionId = item.section?.section_id;
    const artifactId = item.artifact ? artifactDomId(item.artifact) : null;
    if (!sectionId && !artifactId) {
      return;
    }

    if (sectionId && readingMode !== "full") {
      const page = pageForSection(readerPages, flatSections, sectionId);
      if (page) {
        setCurrentPageId(page.id);
      }
    }

    window.setTimeout(() => {
      scrollToSection(artifactId ?? sectionId ?? "");
    }, 0);
  }

  function showPage(page: ReaderPage | null) {
    if (!page) {
      return;
    }

    setCurrentPageId(page.id);
    window.setTimeout(() => {
      scrollToSection(page.id);
    }, 0);
  }

  return (
    <section className="panel clarion-workspace">
      <h1>Clarion Workspace</h1>
      {error ? <div className="error-box">{error}</div> : null}
      {!reportRun ? <p className="muted">点击 Fabric 的 Compile 运行 report smoke flow。</p> : null}
      {reportRun ? (
        <div className="preview-stack">
          {isOutdated ? (
            <div className="warning-box">
              当前显示的是上一次 compile/run 的 artifact。左侧 source 已修改，重新 Compile 后会替换 Clarion 快照。
            </div>
          ) : null}
          <ReaderModeToolbar
            currentPage={currentPage}
            hasListingArtifacts={hasListingArtifacts}
            listingPreviewLimit={listingPreviewLimit}
            mode={readingMode}
            pages={readerPages}
            onListingPreviewLimitChange={onListingPreviewLimitChange}
            onModeChange={setReadingMode}
          />
          <div className="reader-layout">
            {artifactList ? (
              <SectionNavigation sections={artifactList.sections} onSectionSelect={showSection} />
            ) : null}
            <div className="reader-content">
              <DiagnosticPanel diagnostics={diagnosticItems} onDiagnosticSelect={showDiagnostic} />
              {visibleSections.map(({ section, depth }) => (
                <ReportSectionCard
                  depth={depth}
                  diagnostics={diagnostics}
                  key={section.section_id}
                  listingPreviewLimit={listingPreviewLimit}
                  section={section}
                  onListingPreviewLimitChange={onListingPreviewLimitChange}
                />
              ))}
              {readingMode !== "full" ? (
                <ReaderPager
                  currentPage={currentPage}
                  pages={readerPages}
                  onPageChange={showPage}
                />
              ) : null}
            </div>
          </div>
        </div>
      ) : null}
    </section>
  );
}

function ReportSectionCard({
  section,
  depth,
  diagnostics,
  listingPreviewLimit,
  onListingPreviewLimitChange,
}: {
  section: ReportArtifactSection;
  depth: number;
  diagnostics: Diagnostic[];
  listingPreviewLimit: ListingPreviewLimit;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
}) {
  const sectionDiagnostics = diagnosticsForSection(section, diagnostics);

  return (
    <section
      className="report-section-card"
      id={section.section_id}
      style={{ "--section-depth": depth } as CSSProperties}
    >
      <header className="report-section-header">
        <span>{sectionLabel(section)}</span>
        <strong>{section.heading}</strong>
        <small>{sectionItemCount(section)} items</small>
      </header>
      <div className="section-artifact-list">
        <DiagnosticList
          className="section-diagnostic-list"
          diagnostics={sectionDiagnostics}
          emptyLabel="No diagnostics in this section."
        />
        {section.artifacts.map((artifact) => (
          <ReportArtifactCard
            artifact={artifact}
            key={artifact.artifact_id}
            listingPreviewLimit={listingPreviewLimit}
            onListingPreviewLimitChange={onListingPreviewLimitChange}
          />
        ))}
      </div>
    </section>
  );
}

function ReaderModeToolbar({
  mode,
  currentPage,
  hasListingArtifacts,
  listingPreviewLimit,
  pages,
  onListingPreviewLimitChange,
  onModeChange,
}: {
  mode: ReadingMode;
  currentPage: ReaderPage | null;
  hasListingArtifacts: boolean;
  listingPreviewLimit: ListingPreviewLimit;
  pages: ReaderPage[];
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
  onModeChange(mode: ReadingMode): void;
}) {
  return (
    <div className="reader-mode-toolbar" aria-label="Clarion reading mode">
      <div className="segmented-control">
        <button className={mode === "full" ? "active" : undefined} onClick={() => onModeChange("full")}>
          全文
        </button>
        <button className={mode === "h1" ? "active" : undefined} onClick={() => onModeChange("h1")}>
          H1 分页
        </button>
        <button className={mode === "h2" ? "active" : undefined} onClick={() => onModeChange("h2")}>
          H2 分页
        </button>
      </div>
      <span>
        {mode === "full"
          ? "显示全文"
          : `${currentPage ? pagePositionLabel(pages, currentPage) : "0 / 0"} · ${currentPage?.title ?? "无章节"}`}
      </span>
      {hasListingArtifacts ? (
        <ListingPreviewLimitControl
          listingPreviewLimit={listingPreviewLimit}
          onListingPreviewLimitChange={onListingPreviewLimitChange}
        />
      ) : null}
    </div>
  );
}

function ListingPreviewLimitControl({
  listingPreviewLimit,
  onListingPreviewLimitChange,
}: {
  listingPreviewLimit: ListingPreviewLimit;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
}) {
  return (
    <label className="listing-preview-limit-control">
      <span>Listing rows</span>
      <select
        value={String(listingPreviewLimit)}
        onChange={(event) => onListingPreviewLimitChange(parseListingPreviewLimit(event.target.value))}
      >
        <option value="25">25</option>
        <option value="50">50</option>
        <option value="100">100</option>
        <option value="all">All</option>
      </select>
    </label>
  );
}

function parseListingPreviewLimit(value: string): ListingPreviewLimit {
  if (value === "all") {
    return "all";
  }
  if (value === "50") {
    return 50;
  }
  if (value === "100") {
    return 100;
  }
  return 25;
}

function ReaderPager({
  currentPage,
  pages,
  onPageChange,
}: {
  currentPage: ReaderPage | null;
  pages: ReaderPage[];
  onPageChange(page: ReaderPage | null): void;
}) {
  const currentIndex = currentPage ? pages.findIndex((page) => page.id === currentPage.id) : -1;
  const previousPage = currentIndex > 0 ? pages[currentIndex - 1] : null;
  const nextPage = currentIndex >= 0 && currentIndex < pages.length - 1 ? pages[currentIndex + 1] : null;

  return (
    <nav className="reader-pager" aria-label="Reader page navigation">
      <button disabled={!previousPage} onClick={() => onPageChange(previousPage)}>
        <strong>← 上一页</strong>
        <span>{previousPage?.title ?? "已经是第一页"}</span>
      </button>
      <button disabled={!nextPage} onClick={() => onPageChange(nextPage)}>
        <strong>下一页 →</strong>
        <span>{nextPage?.title ?? "已经是最后一页"}</span>
      </button>
    </nav>
  );
}

function SectionNavigation({
  sections,
  onSectionSelect,
}: {
  sections: ReportArtifactSection[];
  onSectionSelect(sectionId: string): void;
}) {
  if (sections.length === 0) {
    return null;
  }

  return (
    <nav className="section-nav" aria-label="Report sections">
      <strong>Sections</strong>
      <SectionNavigationList depth={0} sections={sections} onSectionSelect={onSectionSelect} />
    </nav>
  );
}

function SectionNavigationList({
  sections,
  depth,
  onSectionSelect,
}: {
  sections: ReportArtifactSection[];
  depth: number;
  onSectionSelect(sectionId: string): void;
}) {
  function handleSectionClick(event: MouseEvent<HTMLAnchorElement>, sectionId: string) {
    event.preventDefault();
    onSectionSelect(sectionId);
  }

  return (
    <div className="section-nav-list">
      {sections.map((section) => (
        <div className="section-nav-item" key={section.section_id}>
          <a
            href={`#${section.section_id}`}
            onClick={(event) => handleSectionClick(event, section.section_id)}
            style={{ "--section-depth": depth } as CSSProperties}
          >
            <span>{sectionLabel(section)}</span>
            <strong>{section.heading}</strong>
            <small>{sectionItemCount(section)}</small>
          </a>
          {section.children.length > 0 ? (
            <SectionNavigationList
              depth={section.level === 0 ? depth : depth + 1}
              onSectionSelect={onSectionSelect}
              sections={section.children}
            />
          ) : null}
        </div>
      ))}
    </div>
  );
}

function sectionLabel(section: ReportArtifactSection) {
  return section.ordinal ?? (section.level === 0 ? "Opening" : `H${section.level}`);
}

function scrollToSection(sectionId: string) {
  const target = document.getElementById(sectionId);
  if (!target) {
    return;
  }

  window.history.replaceState(null, "", `#${sectionId}`);
  target.scrollIntoView({ behavior: "smooth", block: "start" });
}

function flattenReportSections(
  sections: ReportArtifactSection[],
  depth = 0,
  ancestorIds: string[] = [],
): FlatReportSection[] {
  return sections.flatMap((section) => [
    { section, depth, ancestorIds },
    ...flattenReportSections(section.children, depth + 1, [...ancestorIds, section.section_id]),
  ]);
}

function buildReaderPages(flatSections: FlatReportSection[], mode: ReadingMode): ReaderPage[] {
  if (mode === "full") {
    return [];
  }

  const pageLevel = mode === "h1" ? 1 : 2;
  const startIndexes = flatSections.flatMap((item, index) => {
    const { section } = item;
    const isPageLevel = section.level === pageLevel;
    const isOpening = section.level === 0;
    const isShallowContentPage = section.level > 0 && section.level < pageLevel && section.artifacts.length > 0;
    return isOpening || isPageLevel || isShallowContentPage ? [index] : [];
  });

  return startIndexes.map((startIndex, pageIndex) => {
    const section = flatSections[startIndex].section;
    const nextStartIndex = startIndexes[pageIndex + 1] ?? flatSections.length;
    return {
      id: section.section_id,
      title: section.heading,
      label: section.level === 0 ? "Opening" : `H${section.level}`,
      startIndex,
      endIndex: nextStartIndex,
    };
  });
}

function pageForSection(
  pages: ReaderPage[],
  flatSections: FlatReportSection[],
  sectionId: string,
): ReaderPage | null {
  const sectionIndex = flatSections.findIndex((item) => item.section.section_id === sectionId);
  if (sectionIndex < 0) {
    return null;
  }

  const containingPage = pages.find((page) => sectionIndex >= page.startIndex && sectionIndex < page.endIndex);
  if (containingPage) {
    return containingPage;
  }

  return pages.find((page) => {
    const pageSection = flatSections[page.startIndex];
    return pageSection?.ancestorIds.includes(sectionId);
  }) ?? null;
}

function pagePositionLabel(pages: ReaderPage[], currentPage: ReaderPage) {
  const currentIndex = pages.findIndex((page) => page.id === currentPage.id);
  if (currentIndex < 0) {
    return "0 / 0";
  }

  return `${currentIndex + 1} / ${pages.length}`;
}

function sectionItemCount(section: ReportArtifactSection): number {
  return (
    section.artifacts.length +
    section.children.reduce((total, child) => total + sectionItemCount(child), 0)
  );
}

function sectionContainsListingArtifact(section: ReportArtifactSection): boolean {
  return (
    section.artifacts.some(
      (artifact) =>
        artifact.kind === "table" &&
        (artifact.table?.display?.table_kind === "listing" ||
          (artifact.bound.compiled.kind === "table" && Boolean(artifact.bound.compiled.result.canonical.listing))),
    ) ||
    section.children.some((child) => sectionContainsListingArtifact(child))
  );
}

function ReportArtifactCard({
  artifact,
  listingPreviewLimit,
  onListingPreviewLimitChange,
}: {
  artifact: ReportArtifact;
  listingPreviewLimit: ListingPreviewLimit;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
}) {
  if (artifact.kind === "text") {
    return <TextArtifactCard artifact={artifact} />;
  }

  const compiled = artifact.bound.compiled;
  const anchors = anchorsForCompiledBlock(compiled);
  const diagnostics = artifactDiagnostics(artifact);

  return (
    <article className="artifact-card" id={artifactDomId(artifact)}>
      <header>
        <span className="pill">{artifact.kind}</span>
        <strong>{artifact.artifact_id}</strong>
        <ArtifactStatusBadge artifact={artifact} />
      </header>
      <DiagnosticList
        className="artifact-diagnostic-list"
        diagnostics={diagnostics}
        emptyLabel="No block diagnostics."
      />
      <AnchorStrip anchors={anchors} />
      <BoundExecutionNodeList nodes={artifact.bound.execution_nodes} />
      {artifact.kind === "table" ? (
        <TableArtifactPreview
          artifact={artifact}
          listingPreviewLimit={listingPreviewLimit}
          onListingPreviewLimitChange={onListingPreviewLimitChange}
        />
      ) : null}
      {artifact.kind === "figure" ? <FigureArtifactPreview artifact={artifact} /> : null}
      {artifact.kind === "unsupported" ? <p>Unsupported block.</p> : null}
      {artifact.kind !== "table" ? <ArtifactDisplayNotes notes={artifact.notes} /> : null}
      <ArtifactDebugPanels artifact={artifact} />
    </article>
  );
}

function ArtifactDisplayNotes({ notes }: { notes: ArtifactDisplayNoteV1[] }) {
  if (notes.length === 0) {
    return null;
  }

  return (
    <div className="artifact-display-notes" aria-label="Artifact notes">
      {notes.map((note) => (
        <p className={`artifact-display-note artifact-display-note-${note.severity}`} key={note.note_id}>
          <strong>{note.severity === "error" ? "Error" : note.severity === "warning" ? "Warning" : "Note"}</strong>
          <span>{note.text}</span>
        </p>
      ))}
    </div>
  );
}

function ArtifactStatusBadge({ artifact }: { artifact: Exclude<ReportArtifact, { kind: "text" }> }) {
  const status = artifactStatus(artifact);
  return <span className={`artifact-status artifact-status-${status}`}>{status}</span>;
}

function artifactStatus(artifact: Exclude<ReportArtifact, { kind: "text" }>) {
  const diagnostics = artifactDiagnostics(artifact);
  if (diagnostics.length > 0) {
    return "diagnostics";
  }

  if (artifact.bound.execution_nodes.some((node) => node.status === "executed")) {
    return "executed";
  }

  if (
    artifact.bound.execution_nodes.length > 0 ||
    (artifact.kind === "table" && !artifact.table) ||
    (artifact.kind === "figure" && !artifact.figure)
  ) {
    return "waiting";
  }

  return "compiled";
}

function artifactDiagnostics(artifact: Exclude<ReportArtifact, { kind: "text" }>) {
  const compiledDiagnostics =
    artifact.bound.compiled.kind === "unsupported" ? [] : artifact.bound.compiled.result.diagnostics;
  const executionDiagnostics = artifact.bound.execution_nodes.flatMap(
    (node) => node.bundle?.diagnostics ?? [],
  );
  return [...compiledDiagnostics, ...executionDiagnostics].filter(
    (diagnostic) => !isRoutineSurvivalInfoDiagnostic(diagnostic),
  );
}

function isRoutineSurvivalInfoDiagnostic(diagnostic: Diagnostic) {
  if (
    diagnostic.code === "stats.survival.rmst_tau_exceeds_followup" ||
    diagnostic.code === "stats.survival.rmst_regression_tau_exceeds_followup"
  ) {
    return true;
  }

  return (
    diagnostic.severity === "info" &&
    (diagnostic.code === "stats.survival.logrank_preflight" ||
      diagnostic.code === "stats.survival.logrank_group_counts" ||
      diagnostic.code === "stats.survival.logrank_strata_summary" ||
      diagnostic.code === "stats.survival.rmst_contrast_preflight" ||
      diagnostic.code === "stats.survival.rmst_contrast_group_counts" ||
      diagnostic.code === "stats.survival.rmst_tau_note" ||
      diagnostic.code === "stats.survival.cox_complete_case" ||
      diagnostic.code === "stats.survival.rmst_regression_complete_case" ||
      diagnostic.code === "stats.survival.rmst_regression_tau_note" ||
      diagnostic.code === "stats.survival.rmst_regression_pseudo_value")
  );
}

function TextArtifactCard({ artifact }: { artifact: Extract<ReportArtifact, { kind: "text" }> }) {
  return (
    <article className="markdown-artifact-card">
      {artifact.blocks.map((block, index) => (
        <p key={`${artifact.artifact_id}-${index}`}>{block.text}</p>
      ))}
    </article>
  );
}

function FigureArtifactPreview({ artifact }: { artifact: Extract<ReportArtifact, { kind: "figure" }> }) {
  return (
    <>
      {artifact.figure ? (
        <RenderedFigureArtifact artifact={artifact.figure} />
      ) : (
        <p className="muted">Figure artifact waits for dataset binding.</p>
      )}
    </>
  );
}

function RenderedFigureArtifact({ artifact }: { artifact: FigureArtifactV1 }) {
  return (
    <div className="rendered-figure-artifact">
      <div className="rendered-table-title">
        <strong>{artifact.title}</strong>
        <span>{artifact.subtitle}</span>
      </div>
      {artifact.diagnostics.map((diagnostic) => (
        <p className="error-text" key={diagnostic}>
          {diagnostic}
        </p>
      ))}
      <SvgStaticFigurePreview artifact={artifact} />
    </div>
  );
}

function TableArtifactPreview({
  artifact,
  listingPreviewLimit,
  onListingPreviewLimitChange,
}: {
  artifact: Extract<ReportArtifact, { kind: "table" }>;
  listingPreviewLimit: ListingPreviewLimit;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
}) {
  return (
    <>
      {artifact.table ? (
        <RenderedTableArtifact
          artifact={artifact.table}
          displayNotes={artifact.notes}
          listingPreviewLimit={listingPreviewLimit}
          onListingPreviewLimitChange={onListingPreviewLimitChange}
        />
      ) : (
        <p className="muted">Table artifact waits for executed result atoms.</p>
      )}
    </>
  );
}

function ArtifactDebugPanels({ artifact }: { artifact: Exclude<ReportArtifact, { kind: "text" }> }) {
  return (
    <div className="artifact-debug-panels">
      <details>
        <summary>Canonical JSON</summary>
        <ArtifactJson value={canonicalDebugValue(artifact)} />
      </details>
      <details>
        <summary>Artifact JSON</summary>
        <ArtifactJson value={artifactDebugValue(artifact)} />
      </details>
      <details>
        <summary>Execution Result</summary>
        <ArtifactJson value={artifact.bound.execution_nodes} />
      </details>
    </div>
  );
}

function canonicalDebugValue(artifact: Exclude<ReportArtifact, { kind: "text" }>) {
  if (artifact.bound.compiled.kind === "unsupported") {
    return artifact.bound.compiled.block;
  }

  return artifact.bound.compiled.result.canonical;
}

function artifactDebugValue(artifact: Exclude<ReportArtifact, { kind: "text" }>) {
  if (artifact.kind === "table") {
    return artifact.table;
  }
  if (artifact.kind === "figure") {
    return artifact.figure;
  }

  return artifact.bound.compiled.block;
}

function RenderedTableArtifact({
  artifact,
  displayNotes,
  listingPreviewLimit,
  onListingPreviewLimitChange,
}: {
  artifact: TableArtifactV1;
  displayNotes: ArtifactDisplayNoteV1[];
  listingPreviewLimit: ListingPreviewLimit;
  onListingPreviewLimitChange(limit: ListingPreviewLimit): void;
}) {
  const rowHeaderLayout = artifact.display?.row_header_layout ?? "inline";
  const tableKind = artifact.display?.table_kind ?? "summary";
  const isListing = tableKind === "listing";
  const hasListingSections = isListing && artifact.body_rows.some((row) => row.row_headers.length > 0);
  return (
    <div
      className={`rendered-table-artifact rendered-table-kind-${tableKind} rendered-table-row-header-${rowHeaderLayout}${
        hasListingSections ? " rendered-table-listing-sectioned" : ""
      }`}
    >
      <div className="rendered-table-title">
        <div className="rendered-table-title-copy">
          <strong>{artifact.title}</strong>
          <span>{artifact.subtitle}</span>
          {isListing ? (
            <span className="rendered-table-meta">
              {artifact.body_rows.length} records · {artifact.column_header_layers.at(-1)?.length ?? 0} columns
            </span>
          ) : null}
        </div>
        {isListing ? (
          <ListingPreviewLimitControl
            listingPreviewLimit={listingPreviewLimit}
            onListingPreviewLimitChange={onListingPreviewLimitChange}
          />
        ) : null}
      </div>
      <div className="rendered-table-scroll">
        <table>
          <thead>
            {artifact.column_header_layers.map((layer, layerIndex) => (
              <tr key={`header-layer-${layerIndex}`}>
                {layerIndex === 0 ? (
                  <th className="row-header-cell" rowSpan={artifact.column_header_layers.length}>
                    {hasListingSections ? "" : artifact.row_header_label}
                  </th>
                ) : null}
                {headerGroupsForLayer(layer, layerIndex).map((group, groupIndex) => (
                  <th
                    className={layerIndex === 0 ? "column-group-header" : undefined}
                    colSpan={group.colSpan}
                    key={`${group.label}-${groupIndex}`}
                    title={group.label}
                  >
                    {group.label}
                  </th>
                ))}
              </tr>
            ))}
          </thead>
          <tbody>
            {artifact.body_rows.map((row, rowIndex) => {
              const sectionLabel = hasListingSections ? listingSectionLabel(row) : "";
              const previousSectionLabel =
                hasListingSections && rowIndex > 0 ? listingSectionLabel(artifact.body_rows[rowIndex - 1]) : "";
              const showSection = sectionLabel.length > 0 && sectionLabel !== previousSectionLabel;

              return (
                <Fragment key={row.row_id}>
                  {showSection ? (
                    <tr className="listing-section-row">
                      <th colSpan={row.values.length + 1} scope="rowgroup" title={sectionLabel}>
                        {sectionLabel}
                      </th>
                    </tr>
                  ) : null}
                  <tr>
                    <th className="row-header-cell" scope="row" title={row.row_headers.join(" / ")}>
                      {hasListingSections ? null : (
                        <RowHeaderLabels
                          labels={row.row_headers}
                          layout={rowHeaderLayout}
                          rowDepth={row.row_depth ?? 0}
                        />
                      )}
                    </th>
                    {row.values.map((cell) => (
                      <td className={tableCellClassName(cell)} key={cell.slot_id} title={cell.text}>
                        {cell.text}
                      </td>
                    ))}
                  </tr>
                </Fragment>
              );
            })}
          </tbody>
        </table>
      </div>
      <RenderedTableFootnotes
        displayNotes={displayNotes}
        tableId={artifact.table_id}
        tableNotes={artifact.notes ?? []}
      />
    </div>
  );
}

function RenderedTableFootnotes({
  displayNotes,
  tableId,
  tableNotes,
}: {
  displayNotes: ArtifactDisplayNoteV1[];
  tableId: string;
  tableNotes: string[];
}) {
  const groups = mergedTableFootnoteGroups(tableNotes, displayNotes);
  if (groups.length === 0) {
    return null;
  }

  return (
    <div className="rendered-table-footnotes" aria-label="Table notes">
      {groups.map((group) => (
        <p className={`rendered-table-footnote rendered-table-footnote-${group.severity}`} key={`${tableId}-${group.severity}`}>
          <strong>{tableFootnoteLabel(group.severity)}</strong>
          <span>{group.texts.join(" ")}</span>
        </p>
      ))}
    </div>
  );
}

function mergedTableFootnoteGroups(
  tableNotes: string[],
  displayNotes: ArtifactDisplayNoteV1[],
): Array<{ severity: DiagnosticSeverity; texts: string[] }> {
  const groups = new Map<DiagnosticSeverity, string[]>();
  for (const note of tableNotes) {
    appendFootnoteText(groups, "info", note);
  }
  for (const note of displayNotes) {
    appendFootnoteText(groups, note.severity, note.text);
  }

  return DIAGNOSTIC_SEVERITIES
    .filter((severity) => groups.has(severity))
    .map((severity) => ({ severity, texts: groups.get(severity) ?? [] }));
}

function appendFootnoteText(
  groups: Map<DiagnosticSeverity, string[]>,
  severity: DiagnosticSeverity,
  text: string,
) {
  const trimmed = text.trim();
  if (!trimmed) {
    return;
  }
  const texts = groups.get(severity) ?? [];
  if (!texts.includes(trimmed)) {
    texts.push(trimmed);
  }
  groups.set(severity, texts);
}

function tableFootnoteLabel(severity: DiagnosticSeverity) {
  if (severity === "error") {
    return "Error:";
  }
  if (severity === "warning") {
    return "Warning:";
  }
  return "Note:";
}

function listingSectionLabel(row: TableArtifactV1["body_rows"][number]) {
  return row.row_headers.join(" / ");
}

function tableCellClassName(cell: TableArtifactV1["body_rows"][number]["values"][number]) {
  return [
    cell.status === "missing" ? "missing-cell" : null,
    cell.masked ? "masked-cell" : null,
  ]
    .filter(Boolean)
    .join(" ") || undefined;
}

function RowHeaderLabels({ labels, layout, rowDepth }: { labels: string[]; layout: "inline" | "cascade"; rowDepth: number }) {
  if (layout !== "cascade") {
    return <>{labels.join(" / ")}</>;
  }

  const label = labels.at(-1) ?? "";
  return (
    <span className={`row-header-cascade row-header-depth-${Math.min(rowDepth, 4)}`}>
      {label}
    </span>
  );
}

function headerGroupsForLayer(layer: string[], layerIndex: number) {
  if (layerIndex > 0) {
    return layer.map((label) => ({ label, colSpan: 1 }));
  }

  return headerGroups(layer);
}

function headerGroups(layer: string[]) {
  const groups: Array<{ label: string; colSpan: number }> = [];

  for (const label of layer) {
    const previous = groups[groups.length - 1];
    if (previous?.label === label) {
      previous.colSpan += 1;
    } else {
      groups.push({ label, colSpan: 1 });
    }
  }

  return groups;
}

function ArtifactJson({ value }: { value: unknown }) {
  return <pre>{JSON.stringify(value, null, 2)}</pre>;
}

function BoundExecutionNodeList({ nodes }: { nodes: BoundExecutionNode[] }) {
  if (nodes.length === 0) {
    return null;
  }

  const statusCounts = countExecutionNodeStatuses(nodes);
  return (
    <details className="bound-node-details">
      <summary>
        Execution nodes
        <span>{formatExecutionNodeStatusCounts(statusCounts)}</span>
      </summary>
      <div className="bound-node-list">
        {nodes.map((bound) => (
          <div className={`bound-node bound-node-${bound.status}`} key={bound.node.node_id}>
            <div>
              <strong>{bound.node.method_key}</strong>
              <span>{bound.status}</span>
            </div>
            {bound.message ? <small>{bound.message}</small> : null}
            {bound.bundle ? <ResultAtomStrip bundle={bound.bundle} /> : null}
          </div>
        ))}
      </div>
    </details>
  );
}

function countExecutionNodeStatuses(nodes: BoundExecutionNode[]) {
  return nodes.reduce(
    (counts, node) => ({
      ...counts,
      [node.status]: counts[node.status] + 1,
    }),
    {
      pending: 0,
      executed: 0,
      skipped: 0,
      failed: 0,
    } as Record<BoundExecutionNode["status"], number>,
  );
}

function formatExecutionNodeStatusCounts(counts: Record<BoundExecutionNode["status"], number>) {
  return (["executed", "failed", "skipped", "pending"] as const)
    .filter((status) => counts[status] > 0)
    .map((status) => `${counts[status]} ${status}`)
    .join(" / ");
}

function ResultAtomStrip({ bundle }: { bundle: PluginExecutionOutcome["bundle"] }) {
  if (!bundle || bundle.atoms.length === 0) {
    return <small>No result atoms.</small>;
  }

  return (
    <div className="result-atom-strip">
      {bundle.atoms.map((atom) => (
        <span key={atom.atom_id}>
          <strong>{atom.metric_key}</strong>
          {atom.dimensions.length > 0 ? <small>{formatAtomDimensions(atom.dimensions)}</small> : null}
          {atom.components.length > 0
            ? atom.components.map((component) => formatAtomValue(component.value)).join(", ")
            : formatAtomValue(atom.value)}
        </span>
      ))}
    </div>
  );
}

function formatAtomDimensions(dimensions: Array<{ key: string; value: string }>) {
  return dimensions.map((dimension) => `${dimension.key}: ${dimension.value}`).join(", ");
}

function formatAtomValue(value: number | string | boolean | null) {
  if (typeof value === "number") {
    return Number.isInteger(value) ? String(value) : value.toPrecision(4);
  }

  if (value === null) {
    return "NA";
  }

  return String(value);
}

function DiagnosticPanel({
  diagnostics,
  onDiagnosticSelect,
}: {
  diagnostics: DiagnosticListItem[];
  onDiagnosticSelect(item: DiagnosticListItem): void;
}) {
  const [isOpen, setIsOpen] = useState(false);
  const [activeSeverity, setActiveSeverity] = useState<DiagnosticSeverity>("error");
  const counts = countDiagnosticsBySeverity(diagnostics.map((item) => item.diagnostic));
  const total = diagnostics.length;
  const visibleDiagnostics = diagnostics.filter((item) => item.diagnostic.severity === activeSeverity);

  return (
    <section className="diagnostic-panel" aria-label="Diagnostics">
      <div className="diagnostic-panel-summary">
        <strong>Diagnostics</strong>
        <span className="diagnostic-summary-total">{total === 0 ? "No diagnostics" : `${total} total`}</span>
        <div className="diagnostic-severity-switch" role="tablist" aria-label="Diagnostic severity">
          {DIAGNOSTIC_SEVERITIES.map((severity) => (
            <button
              aria-selected={activeSeverity === severity}
              className={`diagnostic-count diagnostic-count-${severity}${
                activeSeverity === severity && isOpen ? " active" : ""
              }`}
              key={severity}
              onClick={() => {
                setActiveSeverity(severity);
                setIsOpen(true);
              }}
              role="tab"
              type="button"
            >
              {`${counts[severity]} ${severityLabel(severity).toLowerCase()}`}
            </button>
          ))}
        </div>
        <button className="diagnostic-panel-toggle" onClick={() => setIsOpen((open) => !open)} type="button">
          {isOpen ? "收起" : "展开"}
        </button>
      </div>
      {isOpen ? (
        <div className="diagnostic-panel-body">
          <DiagnosticList
            diagnostics={visibleDiagnostics}
            emptyLabel={`No ${severityLabel(activeSeverity).toLowerCase()} diagnostics.`}
            onDiagnosticSelect={onDiagnosticSelect}
          />
        </div>
      ) : null}
    </section>
  );
}

function DiagnosticList({
  diagnostics,
  emptyLabel,
  className,
  onDiagnosticSelect,
}: {
  diagnostics: Diagnostic[] | DiagnosticListItem[];
  emptyLabel: string;
  className?: string;
  onDiagnosticSelect?(item: DiagnosticListItem): void;
}) {
  if (diagnostics.length === 0) {
    return <p className={`success-line ${className ?? ""}`}>{emptyLabel}</p>;
  }

  const items = diagnostics.map((item) => ("diagnostic" in item ? item : { diagnostic: item, section: null, artifact: null }));

  return (
    <div className={`diagnostic-list ${className ?? ""}`}>
      {items.map((item, index) => {
        const { diagnostic } = item;
        const location = diagnosticLocationLabel(item);
        const content = (
          <>
            <strong>
              {diagnostic.code}
              <small>{location}</small>
            </strong>
            <span>{diagnostic.message}</span>
          </>
        );

        return onDiagnosticSelect && (item.section || item.artifact) ? (
          <button
            className={`diagnostic diagnostic-${diagnostic.severity} diagnostic-clickable`}
            key={`${diagnostic.code}-${index}`}
            onClick={() => onDiagnosticSelect(item)}
            type="button"
          >
            {content}
          </button>
        ) : (
          <div className={`diagnostic diagnostic-${diagnostic.severity}`} key={`${diagnostic.code}-${index}`}>
            {content}
          </div>
        );
      })}
    </div>
  );
}

function locateDiagnostics(
  diagnostics: Diagnostic[],
  flatSections: FlatReportSection[],
): DiagnosticListItem[] {
  return diagnostics.map((diagnostic) => {
    const section = diagnostic.span ? sectionForSpan(flatSections, diagnostic.span) : null;
    return {
      diagnostic,
      section,
      artifact: section && diagnostic.span ? artifactForSpan(section, diagnostic.span) : null,
    };
  });
}

function sectionForSpan(flatSections: FlatReportSection[], span: SourceSpan): ReportArtifactSection | null {
  let nearest: ReportArtifactSection | null = null;
  for (const { section } of flatSections) {
    const range = sectionRange(section);
    if (!range) {
      continue;
    }
    if (span.start >= range.start && span.start < range.end) {
      nearest = section;
    }
  }
  return nearest;
}

function artifactForSpan(section: ReportArtifactSection, span: SourceSpan): ReportArtifact | null {
  return section.artifacts.find((artifact) => {
    const artifactSpan = artifact.source_span;
    return span.start >= artifactSpan.start && span.start <= artifactSpan.end;
  }) ?? null;
}

function diagnosticLocationLabel(item: DiagnosticListItem): string {
  const parts = [
    item.section ? `章节：${sectionLabel(item.section)} ${item.section.heading}` : null,
    item.artifact ? `产物：${item.artifact.artifact_id}` : null,
    item.diagnostic.span ? formatSpan(item.diagnostic.span) : null,
  ].filter((part): part is string => Boolean(part));

  return parts.length > 0 ? parts.join(" · ") : "未定位到章节";
}

function diagnosticsForSection(section: ReportArtifactSection, diagnostics: Diagnostic[]) {
  const range = sectionRange(section);
  if (!range) {
    return diagnostics.filter((diagnostic) => diagnostic.span && !belongsToAnySection(section.children, diagnostic.span));
  }

  return diagnostics.filter((diagnostic) => {
    if (!diagnostic.span || diagnostic.span.start < range.start || diagnostic.span.start >= range.end) {
      return false;
    }

    return !belongsToAnySection(section.children, diagnostic.span);
  });
}

function artifactDomId(artifact: ReportArtifact) {
  return `artifact-${artifact.artifact_id}`;
}

function belongsToAnySection(sections: ReportArtifactSection[], span: SourceSpan): boolean {
  return sections.some((section) => {
    const range = sectionRange(section);
    return range ? span.start >= range.start && span.start < range.end : false;
  });
}

function sectionRange(section: ReportArtifactSection): { start: number; end: number } | null {
  const starts = [
    section.source_span?.start,
    ...section.artifacts.map((artifact) => artifact.source_span.start),
    ...section.children.map((child) => child.source_span?.start),
  ].filter((value): value is number => typeof value === "number");
  const ends = [
    section.source_span?.end,
    ...section.artifacts.map((artifact) => artifact.source_span.end),
    ...section.children.map((child) => sectionRange(child)?.end),
  ].filter((value): value is number => typeof value === "number");

  if (starts.length === 0 || ends.length === 0) {
    return null;
  }

  return { start: Math.min(...starts), end: Math.max(...ends) };
}

function countDiagnosticsBySeverity(diagnostics: Diagnostic[]) {
  return diagnostics.reduce(
    (counts, diagnostic) => {
      counts[diagnostic.severity] += 1;
      return counts;
    },
    { error: 0, warning: 0, info: 0 },
  );
}

function severityLabel(severity: DiagnosticSeverity) {
  if (severity === "error") {
    return "Errors";
  }
  if (severity === "warning") {
    return "Warnings";
  }
  return "Info";
}

function AnchorStrip({ anchors }: { anchors: ArtifactAnchor[] }) {
  const visibleAnchors = anchors.slice(0, 8);
  const hiddenCount = Math.max(anchors.length - visibleAnchors.length, 0);

  return (
    <div className="anchor-strip">
      {visibleAnchors.map((anchor) => (
        <span className={`anchor-token anchor-token-${anchor.kind}`} key={anchor.anchor_id}>
          <span>{anchor.kind}</span>
          <strong>{anchor.label}</strong>
        </span>
      ))}
      {hiddenCount > 0 ? <span className="anchor-more">+{hiddenCount}</span> : null}
    </div>
  );
}

function formatSpan(span: SourceSpan): string {
  return `L${span.line}:C${span.column}`;
}
