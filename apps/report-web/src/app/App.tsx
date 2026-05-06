import { type CSSProperties, type PointerEvent, useRef, useState } from "react";
import { ClarionWorkspace } from "../features/clarion-workspace/ClarionWorkspace";
import { DatasetsPage } from "../features/data-workspace/DatasetsPage";
import { GenerationPage } from "../features/agent-generation/GenerationPage";
import { PatternsPage } from "../features/pattern-registry/PatternsPage";
import { TaskHistoryPage } from "../features/task-history/TaskHistoryPage";
import { FabricWorkspace } from "../features/fabric-workspace/FabricWorkspace";
import { sampleReportSource } from "../features/report-preview/sampleReport";
import {
  executePlannedPlugins,
  type ListingPreviewLimit,
} from "../features/plugin-loader/executors/loadPluginExecutor";
import {
  buildReportRunArtifact,
  type ReportRunArtifactV1,
} from "../features/report-run/reportRunArtifact";
import { useDatasetStore } from "../features/data-workspace/datasetStore";
import { loadReportEngine } from "../features/wasm-loader/engines/reportEngine";
import type { CompileReportRequest, CompileReportResponse } from "../shared/contracts/report";

export function App() {
  if (window.location.pathname === "/datasets") {
    return <DatasetsPage />;
  }

  if (window.location.pathname === "/generate") {
    return <GenerationPage />;
  }

  if (window.location.pathname === "/patterns") {
    return <PatternsPage />;
  }

  if (window.location.pathname === "/tasks") {
    return <TaskHistoryPage />;
  }

  return <ReportWorkbenchApp />;
}

function ReportWorkbenchApp() {
  const workspaceGridRef = useRef<HTMLElement | null>(null);
  const { registry: datasetRegistry } = useDatasetStore();
  const [source, setSource] = useState(sampleReportSource);
  const [result, setResult] = useState<CompileReportResponse | null>(null);
  const [reportRun, setReportRun] = useState<ReportRunArtifactV1 | null>(null);
  const [status, setStatus] = useState("Idle");
  const [error, setError] = useState<string | null>(null);
  const [workspaceSplit, setWorkspaceSplit] = useState(52);
  const [listingPreviewLimit, setListingPreviewLimit] = useState<ListingPreviewLimit>(25);

  const workspaceGridStyle = {
    "--fabric-share": `${workspaceSplit}fr`,
    "--clarion-share": `${100 - workspaceSplit}fr`,
  } as CSSProperties;

  function updateSource(nextSource: string) {
    setSource(nextSource);
    setResult(null);
    setStatus("Edited. Clarion is showing the last report run.");
  }

  async function compileReport() {
    setStatus("Compiling via report-wasm...");
    setError(null);

    try {
      const engine = await loadReportEngine();
      const request: CompileReportRequest = {
        source,
        dataset_profiles: datasetRegistry.profiles(),
      };
      const responseJson = engine.compile_report_json(JSON.stringify(request));
      const response = JSON.parse(responseJson) as CompileReportResponse;
      setResult(response);
      setStatus(`Compiled ${response.blocks.length} blocks with ${response.diagnostics.length} diagnostics.`);

      await runCompiledReport(response, listingPreviewLimit);
    } catch (compileError) {
      const message = compileError instanceof Error ? compileError.message : String(compileError);
      setError(message);
      setStatus("Compile failed.");
    }
  }

  async function runCompiledReport(response: CompileReportResponse, previewLimit: ListingPreviewLimit) {
    try {
      const outcomes = await executePlannedPlugins(response, datasetRegistry, {
        listingPreviewLimit: previewLimit,
      });
      const nextReportRun = await buildReportRunArtifact({
        source,
        compileResponse: response,
        executionOutcomes: outcomes,
        datasetRegistry,
      });
      setReportRun(nextReportRun);
      setStatus(`Ran ${response.blocks.length} blocks with ${nextReportRun.diagnostics.length} diagnostics.`);
    } catch (pluginError) {
      const message = pluginError instanceof Error ? pluginError.message : String(pluginError);
      setError(`Report run failed: ${message}`);
    }
  }

  function updateListingPreviewLimit(nextLimit: ListingPreviewLimit) {
    setListingPreviewLimit(nextLimit);
    if (!result) {
      return;
    }
    setStatus(`Re-running listing preview with ${nextLimit === "all" ? "all rows" : `${nextLimit} rows`}...`);
    void runCompiledReport(result, nextLimit);
  }

  function clampWorkspaceSplit(nextSplit: number) {
    return Math.min(74, Math.max(26, nextSplit));
  }

  function resizeWorkspace(clientX: number) {
    const grid = workspaceGridRef.current;
    if (!grid) {
      return;
    }

    const rect = grid.getBoundingClientRect();
    const nextSplit = ((clientX - rect.left) / rect.width) * 100;
    setWorkspaceSplit(clampWorkspaceSplit(nextSplit));
  }

  function handleWorkspaceResizeStart(event: PointerEvent<HTMLButtonElement>) {
    event.preventDefault();
    resizeWorkspace(event.clientX);

    const abortController = new AbortController();
    const { signal } = abortController;

    window.addEventListener(
      "pointermove",
      (moveEvent) => {
        resizeWorkspace(moveEvent.clientX);
      },
      { signal },
    );
    window.addEventListener(
      "pointerup",
      () => {
        abortController.abort();
      },
      { once: true, signal },
    );
  }

  function adjustWorkspaceSplit(delta: number) {
    setWorkspaceSplit((currentSplit) => clampWorkspaceSplit(currentSplit + delta));
  }

  return (
    <main className="shell">
      <header className="topbar topbar-with-actions">
        <strong>Proofic Report</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <a className="secondary-button topbar-link" href="/generate" target="_blank" rel="noreferrer">
            Agent生成
          </a>
          <a className="secondary-button topbar-link" href="/patterns" target="_blank" rel="noreferrer">
            Patterns
          </a>
          <a className="secondary-button topbar-link" href="/tasks" target="_blank" rel="noreferrer">
            任务历史
          </a>
          <a className="secondary-button topbar-link" href="/datasets" target="_blank" rel="noreferrer">
            Datasets
          </a>
        </nav>
      </header>
      <section ref={workspaceGridRef} className="workspace-grid" style={workspaceGridStyle}>
        <FabricWorkspace
          result={result}
          source={source}
          status={status}
          onSourceChange={updateSource}
          onCompile={compileReport}
        />
        <button
          className="workspace-resizer"
          type="button"
          aria-label="调整 Fabric 和 Clarion workspace 宽度"
          aria-valuemin={26}
          aria-valuemax={74}
          aria-valuenow={workspaceSplit}
          role="separator"
          onDoubleClick={() => setWorkspaceSplit(52)}
          onKeyDown={(event) => {
            if (event.key === "ArrowLeft") {
              event.preventDefault();
              adjustWorkspaceSplit(-4);
            }
            if (event.key === "ArrowRight") {
              event.preventDefault();
              adjustWorkspaceSplit(4);
            }
            if (event.key === "Home") {
              event.preventDefault();
              setWorkspaceSplit(26);
            }
            if (event.key === "End") {
              event.preventDefault();
              setWorkspaceSplit(74);
            }
          }}
          onPointerDown={handleWorkspaceResizeStart}
        >
          <span />
        </button>
        <ClarionWorkspace
          error={error}
          isOutdated={Boolean(reportRun && reportRun.source_snapshot.source !== source)}
          listingPreviewLimit={listingPreviewLimit}
          reportRun={reportRun}
          onListingPreviewLimitChange={updateListingPreviewLimit}
        />
      </section>
    </main>
  );
}
