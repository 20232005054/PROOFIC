import type {
  CompiledBlock,
  CompileReportResponse,
  Diagnostic,
  ReportRunArtifactV1 as SharedReportRunArtifactV1,
} from "../../shared/contracts/report";
import type { DatasetRegistry } from "../data-workspace/datasetRegistry";
import type { PluginExecutionOutcome } from "../plugin-loader/executors/loadPluginExecutor";
import { buildReportArtifactList, type ReportArtifactList } from "./reportArtifactList";

export type ReportRunArtifactV1 = SharedReportRunArtifactV1<ReportArtifactList, PluginExecutionOutcome>;

export async function buildReportRunArtifact({
  source,
  compileResponse,
  executionOutcomes,
  datasetRegistry,
}: {
  source: string;
  compileResponse: CompileReportResponse;
  executionOutcomes: PluginExecutionOutcome[];
  datasetRegistry: DatasetRegistry;
}): Promise<ReportRunArtifactV1> {
  const artifacts = await buildReportArtifactList(
    source,
    compileResponse,
    executionOutcomes,
    datasetRegistry,
  );
  const blockById = new Map(compileResponse.blocks.map((block) => [block.block.block_id, block]));
  const diagnostics = uniqueDiagnostics([
    ...compileResponse.diagnostics,
    ...executionOutcomes.flatMap((outcome) => diagnosticsForExecutionOutcome(outcome, blockById)),
  ]);

  return {
    contract_version: "report_run.v1",
    report_id: "report",
    run_id: `run:${hashString(`${source}\n${JSON.stringify(executionOutcomes)}`)}`,
    source_snapshot: {
      source,
      source_hash: hashString(source),
    },
    compile: {
      contract_version: "report_compile.v1",
      compile_response: compileResponse,
      diagnostics: compileResponse.diagnostics,
    },
    execution: {
      status: executionStatus(executionOutcomes),
      outcomes: executionOutcomes,
    },
    dataset_snapshot: datasetRegistry.snapshot(),
    artifacts,
    diagnostics,
    anchors: null,
    provenance: null,
    review_state: null,
  };
}

function diagnosticsForExecutionOutcome(
  outcome: PluginExecutionOutcome,
  blockById: Map<string, CompiledBlock>,
): Diagnostic[] {
  const diagnostics = (outcome.bundle?.diagnostics ?? []).filter(
    (diagnostic) => !isRoutineSurvivalInfoDiagnostic(diagnostic),
  );
  const block = blockById.get(outcome.block_id);
  if (!block) {
    return diagnostics;
  }

  // 执行器返回的统计诊断通常只知道 method，不知道 Markdown 位置。
  // 在 run artifact 组装阶段补 block span，Clarion 才能把错误/警告/提示定位回章节。
  return diagnostics.map((diagnostic) =>
    diagnostic.span
      ? diagnostic
      : {
          ...diagnostic,
          span: block.block.span,
        },
  );
}

function isRoutineSurvivalInfoDiagnostic(diagnostic: Diagnostic) {
  const routineInfoCodes = new Set([
    "stats.survival.logrank_preflight",
    "stats.survival.logrank_group_counts",
    "stats.survival.logrank_strata_summary",
    "stats.survival.rmst_contrast_preflight",
    "stats.survival.rmst_contrast_group_counts",
    "stats.survival.rmst_tau_note",
    "stats.survival.cox_complete_case",
    "stats.survival.rmst_regression_complete_case",
    "stats.survival.rmst_regression_tau_note",
    "stats.survival.rmst_regression_pseudo_value",
  ]);
  return (
    routineInfoCodes.has(diagnostic.code) &&
    (diagnostic.severity === "info" ||
      diagnostic.code === "stats.survival.rmst_tau_note" ||
      diagnostic.code === "stats.survival.rmst_regression_tau_note")
  );
}

function executionStatus(outcomes: PluginExecutionOutcome[]): ReportRunArtifactV1["execution"]["status"] {
  if (outcomes.some((outcome) => outcome.status === "failed")) {
    return "failed";
  }
  if (outcomes.some((outcome) => outcome.status === "skipped")) {
    return "completed_with_warnings";
  }
  return "completed";
}

function uniqueDiagnostics(diagnostics: Diagnostic[]): Diagnostic[] {
  const seen = new Set<string>();
  return diagnostics.filter((diagnostic) => {
    const key = `${diagnostic.severity}:${diagnostic.code}:${diagnostic.message}:${diagnostic.span?.start ?? "none"}`;
    if (seen.has(key)) {
      return false;
    }
    seen.add(key);
    return true;
  });
}

function hashString(value: string) {
  let hash = 0x811c9dc5;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(16).padStart(8, "0");
}
