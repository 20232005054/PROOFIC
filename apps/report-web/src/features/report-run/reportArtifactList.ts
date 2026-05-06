import type {
  ArtifactDisplayNoteV1,
  CompiledBlock,
  CompileReportResponse,
  Diagnostic,
  FigureArtifactV1,
  SourceSpan,
} from "../../shared/contracts/report";
import { buildTableArtifactV1, type TableArtifactV1 } from "../clarion-workspace/tableArtifactV1";
import type { DatasetRegistry } from "../data-workspace/datasetRegistry";
import type { PluginExecutionOutcome } from "../plugin-loader/executors/loadPluginExecutor";
import { loadFigureOutEngine } from "../wasm-loader/engines/figureoutEngine";
import {
  indexMarkdownForPreview,
  type MarkdownTextArtifact,
  type MarkdownTextBlock,
} from "./markdownPreviewTokenizer";
import {
  bindPluginResultsToArtifacts,
  type BoundArtifact,
  type BoundExecutionNode,
} from "./pluginResultBinding";

export type ReportArtifactList = {
  sections: ReportArtifactSection[];
};

export type ReportArtifactSection = {
  section_id: string;
  heading: string;
  level: number;
  ordinal: string | null;
  source_span: SourceSpan | null;
  artifacts: ReportArtifact[];
  children: ReportArtifactSection[];
};

export type ReportArtifact =
  | MarkdownTextArtifact
  | {
      artifact_id: string;
      kind: "table";
      source_span: SourceSpan;
      bound: BoundArtifact;
      notes: ArtifactDisplayNoteV1[];
      table: TableArtifactV1 | null;
    }
  | {
      artifact_id: string;
      kind: "figure";
      source_span: SourceSpan;
      bound: BoundArtifact;
      notes: ArtifactDisplayNoteV1[];
      figure: FigureArtifactV1 | null;
    }
  | {
      artifact_id: string;
      kind: "unsupported";
      source_span: SourceSpan;
      bound: BoundArtifact;
      notes: ArtifactDisplayNoteV1[];
    };

export type TextArtifactBlock = MarkdownTextBlock;

export async function buildReportArtifactList(
  source: string,
  response: CompileReportResponse,
  outcomes: PluginExecutionOutcome[],
  registry: DatasetRegistry,
): Promise<ReportArtifactList> {
  const markdownIndex = indexMarkdownForPreview(source);
  const sections = markdownIndex.sections;
  const boundArtifacts = bindPluginResultsToArtifacts(response.blocks, outcomes);
  const boundArtifactById = new Map(
    boundArtifacts.map((artifact) => [artifact.compiled.block.block_id, artifact]),
  );
  const allArtifacts = [
    ...markdownIndex.textArtifacts,
    ...(await Promise.all(
      boundArtifacts.map((bound) =>
        buildReportArtifact(
          bound,
          registry,
          boundArtifactById,
          markdownIndex.executableSpanByBlockId.get(bound.compiled.block.block_id),
        ),
      ),
    )),
  ].sort((left, right) => artifactStart(left) - artifactStart(right));
  const artifactSections = sections.map((section) => ({
    ...section,
    artifacts: [] as ReportArtifact[],
    children: [] as ReportArtifactSection[],
  }));

  for (const artifact of allArtifacts) {
    const section = nearestSectionForSpan(artifactSections, artifactSourceSpan(artifact));
    section.artifacts.push(artifact);
  }

  return { sections: buildSectionTree(artifactSections) };
}

async function buildReportArtifact(
  bound: BoundArtifact,
  registry: DatasetRegistry,
  boundArtifactById: Map<string, BoundArtifact>,
  sourceSpan: SourceSpan | undefined,
): Promise<ReportArtifact> {
  const compiled = bound.compiled;
  if (compiled.kind === "table") {
    return {
      artifact_id: compiled.result.canonical.table_id,
      kind: "table",
      source_span: sourceSpan ?? compiled.block.span,
      bound,
      notes: artifactDisplayNotes(bound),
      table: await buildTableArtifactV1(compiled, bound.execution_nodes),
    };
  }

  if (compiled.kind === "figure") {
    return {
      artifact_id: compiled.result.canonical.figure_id,
      kind: "figure",
      source_span: sourceSpan ?? compiled.block.span,
      bound,
      notes: artifactDisplayNotes(bound),
      figure: await buildFigureArtifactFromWasm(
        compiled,
        registry,
        bound.execution_nodes,
        boundArtifactById,
      ),
    };
  }

  return {
    artifact_id: compiled.block.block_id,
    kind: "unsupported",
    source_span: sourceSpan ?? compiled.block.span,
    bound,
    notes: artifactDisplayNotes(bound),
  };
}

function artifactDisplayNotes(bound: BoundArtifact): ArtifactDisplayNoteV1[] {
  const diagnostics =
    bound.compiled.kind === "unsupported"
      ? []
      : [
          ...bound.compiled.result.diagnostics,
          ...bound.execution_nodes.flatMap((node) => node.bundle?.diagnostics ?? []),
        ];
  const seen = new Set<string>();

  const diagnosticNotes = diagnostics
    .filter((diagnostic) => diagnostic.severity !== "info")
    .filter((diagnostic) => {
      const key = `${diagnostic.severity}:${diagnostic.code}:${diagnostic.message}`;
      if (seen.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    })
    .map((diagnostic, index) => diagnosticToArtifactNote(bound.compiled.block.block_id, diagnostic, index));
  const phNotes = coxPhDisplayNotes(bound, diagnosticNotes.length, seen);
  const modelNotes = modelAuditDisplayNotes(bound, diagnosticNotes.length + phNotes.length, seen);
  const survivalNotes = survivalMethodDisplayNotes(
    bound,
    diagnosticNotes.length + phNotes.length + modelNotes.length,
    seen,
  );
  const survivalPreflightNotes = survivalPreflightDisplayNotes(
    bound,
    diagnosticNotes.length + phNotes.length + modelNotes.length + survivalNotes.length,
    seen,
  );

  return [...diagnosticNotes, ...phNotes, ...modelNotes, ...survivalNotes, ...survivalPreflightNotes];
}

function coxPhDisplayNotes(
  bound: BoundArtifact,
  startIndex: number,
  seen: Set<string>,
): ArtifactDisplayNoteV1[] {
  if (bound.compiled.kind === "unsupported") {
    return [];
  }
  const notes: ArtifactDisplayNoteV1[] = [];
  for (const node of bound.execution_nodes) {
    if (node.node.method_key !== "cox_ph.fit") {
      continue;
    }
    const phAtom = node.bundle?.atoms.find((atom) => atom.metric_key === "ph_test");
    if (!phAtom || typeof phAtom.value !== "string") {
      continue;
    }
    const key = `info:stats.survival.cox_ph_assumption:${phAtom.value}`;
    if (seen.has(key)) {
      continue;
    }
    seen.add(key);
    notes.push({
      note_id: `${bound.compiled.block.block_id}:note:${startIndex + notes.length}:stats.survival.cox_ph_assumption`,
      severity: "info",
      code: "stats.survival.cox_ph_assumption",
      text: phAtom.value,
    });
  }
  return notes;
}

function modelAuditDisplayNotes(
  bound: BoundArtifact,
  startIndex: number,
  seen: Set<string>,
): ArtifactDisplayNoteV1[] {
  if (bound.compiled.kind === "unsupported") {
    return [];
  }
  const notes: ArtifactDisplayNoteV1[] = [];
  for (const node of bound.execution_nodes) {
    if (node.node.method_key !== "lm.fit" && node.bundle?.plugin_key !== "lm.fit") {
      continue;
    }
    const auditAtom = node.bundle?.atoms.find(
      (atom) => atom.metric_key === "model_audit_note" && typeof atom.value === "string",
    );
    if (typeof auditAtom?.value !== "string") {
      continue;
    }
    appendArtifactNote(notes, bound.compiled.block.block_id, startIndex, seen, {
      code: "stats.linear_model.audit_summary",
      text: auditAtom.value,
    });
  }
  return notes;
}

function survivalMethodDisplayNotes(
  bound: BoundArtifact,
  startIndex: number,
  seen: Set<string>,
): ArtifactDisplayNoteV1[] {
  if (bound.compiled.kind === "unsupported") {
    return [];
  }
  const notes: ArtifactDisplayNoteV1[] = [];
  for (const node of bound.execution_nodes) {
    if (node.node.method_key === "survival.logrank") {
      const methodAtom = node.bundle?.atoms.find((atom) => atom.metric_key === "method");
      if (methodAtom && typeof methodAtom.value === "string") {
        appendArtifactNote(notes, bound.compiled.block.block_id, startIndex, seen, {
          code: "stats.survival.logrank_method",
          text: methodAtom.value,
        });
      }
    }
    if (node.node.method_key === "survival.rmst_contrast" || node.node.method_key === "rmst.regression.fit") {
      const tauNote = node.bundle?.diagnostics.find(
        (diagnostic) =>
          diagnostic.code === "stats.survival.rmst_tau_note" ||
          diagnostic.code === "stats.survival.rmst_regression_tau_note",
      );
      if (tauNote) {
        appendArtifactNote(notes, bound.compiled.block.block_id, startIndex, seen, {
          code: tauNote.code,
          text: tauNote.message,
        });
        continue;
      }
      const tau =
        node.bundle?.atoms.find((atom) => atom.metric_key === "tau" && typeof atom.value === "number")?.value ??
        node.bundle?.atoms.flatMap((atom) => atom.components).find((component) => component.key === "tau")?.value;
      if (typeof tau === "number" && Number.isFinite(tau)) {
        appendArtifactNote(notes, bound.compiled.block.block_id, startIndex, seen, {
          code: "stats.survival.rmst_tau",
          text: `RMST estimates use tau=${tau}.`,
        });
      }
    }
  }
  return notes;
}

function survivalPreflightDisplayNotes(
  bound: BoundArtifact,
  startIndex: number,
  seen: Set<string>,
): ArtifactDisplayNoteV1[] {
  if (bound.compiled.kind === "unsupported") {
    return [];
  }
  const notes: ArtifactDisplayNoteV1[] = [];
  for (const node of bound.execution_nodes) {
    const diagnostics = (node.bundle?.diagnostics ?? []).filter((diagnostic) => diagnostic.severity === "info");
    const summary = routineSurvivalPreflightSummary(node.node.method_key, diagnostics);
    if (summary) {
      appendArtifactNote(notes, bound.compiled.block.block_id, startIndex, seen, {
        code: summary.code,
        text: summary.text,
      });
    }
  }
  return notes;
}

function routineSurvivalPreflightSummary(methodKey: string, diagnostics: Array<{ code: string; message: string }>) {
  if (
    methodKey === "survival.logrank" ||
    diagnostics.some((diagnostic) => diagnostic.code === "stats.survival.logrank_preflight")
  ) {
    const preflight = diagnostics.find((diagnostic) => diagnostic.code === "stats.survival.logrank_preflight");
    if (!preflight) {
      return null;
    }
    const counts = diagnostics
      .filter((diagnostic) => diagnostic.code === "stats.survival.logrank_group_counts")
      .map((diagnostic) => parseLogrankGroupCount(diagnostic.message))
      .filter((count): count is LogrankGroupCount => Boolean(count));
    const compactCounts =
      counts.length > 0 && counts.length <= 3 && counts.every((count) => count.stratum === "overall" && !count.group.includes("comparison_id="))
        ? ` Group counts: ${counts.map(formatLogrankGroupCount).join("; ")}.`
        : "";
    const strataSummary = diagnostics
      .find((diagnostic) => diagnostic.code === "stats.survival.logrank_strata_summary")
      ?.message.match(/strata=(\d+), effective_strata=(\d+), skipped_strata=(\d+)/);
    const compactStrata = strataSummary
      ? ` Stratified analysis used ${strataSummary[2]}/${strataSummary[1]} effective strata (${strataSummary[3]} skipped).`
      : "";
    return {
      code: "stats.survival.logrank_preflight_summary",
      text: `${compactLogrankPreflight(preflight.message)}${compactCounts}${compactStrata}`,
    };
  }

  if (
    methodKey === "cox_ph.fit" ||
    diagnostics.some((diagnostic) => diagnostic.code === "stats.survival.cox_complete_case")
  ) {
    const completeCase = diagnostics.find((diagnostic) => diagnostic.code === "stats.survival.cox_complete_case");
    return completeCase
      ? {
          code: "stats.survival.cox_complete_case_summary",
          text: compactCompleteCasePreflight(completeCase.message),
        }
      : null;
  }

  if (
    methodKey === "rmst.regression.fit" ||
    diagnostics.some((diagnostic) => diagnostic.code === "stats.survival.rmst_regression_complete_case")
  ) {
    const completeCase = diagnostics.find((diagnostic) => diagnostic.code === "stats.survival.rmst_regression_complete_case");
    const pseudo = diagnostics.find((diagnostic) => diagnostic.code === "stats.survival.rmst_regression_pseudo_value");
    if (!completeCase && !pseudo) {
      return null;
    }
    return {
      code: "stats.survival.rmst_regression_preflight_summary",
      text: [completeCase ? compactCompleteCasePreflight(completeCase.message) : null, pseudo?.message]
        .filter(Boolean)
        .join(" "),
    };
  }

  if (
    methodKey === "survival.rmst_contrast" ||
    diagnostics.some((diagnostic) => diagnostic.code === "stats.survival.rmst_contrast_preflight")
  ) {
    const preflight = diagnostics.find((diagnostic) => diagnostic.code === "stats.survival.rmst_contrast_preflight");
    if (!preflight) {
      return null;
    }
    const groups = diagnostics.filter((diagnostic) => diagnostic.code === "stats.survival.rmst_contrast_group_counts");
    const maxFollowup = groups
      .map((diagnostic) => diagnostic.message.match(/max_followup=([0-9.]+)/)?.[1])
      .filter((value): value is string => Boolean(value));
    const range =
      maxFollowup.length > 0
        ? ` Group max follow-up range: ${Math.min(...maxFollowup.map(Number)).toFixed(4)}-${Math.max(...maxFollowup.map(Number)).toFixed(4)}.`
        : "";
    return {
      code: "stats.survival.rmst_contrast_preflight_summary",
      text: `${compactRmstContrastPreflight(preflight.message)}${range}`,
    };
  }

  return null;
}

function compactLogrankPreflight(message: string) {
  const total = message.match(/total observations=(\d+)/)?.[1];
  const complete = message.match(/complete observations=(\d+)/)?.[1];
  const excluded = message.match(/excluded observations=(\d+)/)?.[1];
  return total && complete && excluded
    ? `Log-rank used ${complete}/${total} complete observations (${excluded} excluded).`
    : message;
}

function compactCompleteCasePreflight(message: string) {
  const method = message.match(/^(.+?) complete-case preflight/)?.[1];
  const total = message.match(/total observations=(\d+)/)?.[1];
  const complete = message.match(/complete observations=(\d+)/)?.[1];
  const parameters = message.match(/parameters=(\d+)/)?.[1];
  const excluded = message.match(/excluded observations=(\d+)/)?.[1];
  return method && total && complete && parameters && excluded
    ? `${method} used ${complete}/${total} complete observations with ${parameters} parameters (${excluded} excluded).`
    : message;
}

function compactRmstContrastPreflight(message: string) {
  const total = message.match(/total observations=(\d+)/)?.[1];
  const groups = message.match(/groups=(\d+)/)?.[1];
  return total && groups ? `RMST contrast used ${total} observations across ${groups} groups.` : message;
}

type LogrankGroupCount = {
  group: string;
  stratum: string;
  n: string;
  events: string;
  censored: string;
};

function parseLogrankGroupCount(message: string): LogrankGroupCount | null {
  const match = message.match(/stratum=(.+?), group=(.+?), n=(\d+), events=(\d+), censored=(\d+)/);
  if (!match) {
    return null;
  }
  return {
    stratum: match[1],
    group: match[2],
    n: match[3],
    events: match[4],
    censored: match[5],
  };
}

function formatLogrankGroupCount(count: LogrankGroupCount) {
  const group = count.group.replace(/^TRT01A=/, "");
  return `${group} n=${count.n}, events=${count.events}, censored=${count.censored}`;
}

function appendArtifactNote(
  notes: ArtifactDisplayNoteV1[],
  blockId: string,
  startIndex: number,
  seen: Set<string>,
  note: { code: string; text: string },
) {
  const key = `info:${note.code}:${note.text}`;
  if (seen.has(key)) {
    return;
  }
  seen.add(key);
  notes.push({
    note_id: `${blockId}:note:${startIndex + notes.length}:${note.code}`,
    severity: "info",
    code: note.code,
    text: note.text,
  });
}

function diagnosticToArtifactNote(
  blockId: string,
  diagnostic: Diagnostic,
  index: number,
): ArtifactDisplayNoteV1 {
  return {
    note_id: `${blockId}:note:${index}:${diagnostic.code}`,
    severity: diagnostic.severity,
    code: diagnostic.code,
    text: diagnostic.message,
  };
}

type BindFigureResponse = FigureArtifactV1 | null | { error: string };

async function buildFigureArtifactFromWasm(
  compiled: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
  nodes: BoundExecutionNode[],
  boundArtifactById: Map<string, BoundArtifact>,
): Promise<FigureArtifactV1 | null> {
  const resultBundles = [
    ...nodes,
    ...referencedExecutionNodes(compiled, boundArtifactById),
  ]
    .filter((node): node is BoundExecutionNode & { bundle: NonNullable<BoundExecutionNode["bundle"]> } =>
      node.status === "executed" && Boolean(node.bundle),
    )
    .map((node) => normalizeBundleForRust(node.bundle));
  const engine = await loadFigureOutEngine();
  const response = JSON.parse(
    engine.bind_figure_json(
      JSON.stringify({
        canonical: compiled.result.canonical,
        result_bundles: resultBundles,
        dataset_profiles: registry.profiles(),
        x_order: inferredForestRowOrder(compiled, resultBundles),
      }),
    ),
  ) as BindFigureResponse;

  if (response && "error" in response) {
    throw new Error(response.error);
  }

  return response;
}

function referencedExecutionNodes(
  compiled: Extract<CompiledBlock, { kind: "figure" }>,
  boundArtifactById: Map<string, BoundArtifact>,
): BoundExecutionNode[] {
  const sourceResultId = compiled.result.canonical.source_result_id;
  if (!sourceResultId) {
    return [];
  }
  return boundArtifactById.get(sourceResultId)?.execution_nodes ?? [];
}

function inferredForestRowOrder(
  compiled: Extract<CompiledBlock, { kind: "figure" }>,
  bundles: ReturnType<typeof normalizeBundleForRust>[],
) {
  if (
    compiled.result.canonical.semantic_pattern !== "forest_plot_from_table" &&
    compiled.result.canonical.semantic_pattern !== "forest_plot_from_model" &&
    compiled.result.canonical.semantic_pattern !== "forest_plot_with_lm" &&
    compiled.result.canonical.semantic_pattern !== "forest_plot_with_logistic" &&
    compiled.result.canonical.semantic_pattern !== "forest_plot_with_cox"
  ) {
    return [];
  }
  const rowField = compiled.result.canonical.render_spec.x ?? "comparison_id";
  const seen = new Set<string>();
  const order: string[] = [];
  for (const atom of bundles.flatMap((bundle) => bundle.atoms)) {
    const value = atom.dimensions.find((dimension) => dimension.key === rowField)?.value;
    if (atom.result_family === "model_estimate" && value === "Intercept") {
      continue;
    }
    if (value && !seen.has(value)) {
      seen.add(value);
      order.push(value);
    }
  }
  return order;
}

function normalizeBundleForRust(bundle: NonNullable<BoundExecutionNode["bundle"]>) {
  return {
    ...bundle,
    atoms: bundle.atoms.map((atom) => ({
      unit: null,
      provenance_refs: [],
      ...atom,
      components: atom.components.map((component) => ({
        label: null,
        ...component,
      })),
    })),
  };
}

function nearestSectionForSpan(
  sections: ReportArtifactSection[],
  span: SourceSpan,
): ReportArtifactSection {
  let nearest = sections[0];
  for (const section of sections) {
    if (!section.source_span || section.source_span.start <= span.start) {
      nearest = section;
    } else {
      break;
    }
  }

  return nearest;
}

function artifactStart(artifact: ReportArtifact) {
  return artifactSourceSpan(artifact).start;
}

function artifactSourceSpan(artifact: ReportArtifact): SourceSpan {
  return artifact.source_span;
}

function buildSectionTree(sections: ReportArtifactSection[]): ReportArtifactSection[] {
  const roots: ReportArtifactSection[] = [];
  const stack: ReportArtifactSection[] = [];

  for (const section of sections) {
    section.children = [];
    while (stack.length > 0 && stack[stack.length - 1].level >= section.level) {
      stack.pop();
    }

    const parent = stack[stack.length - 1];
    if (parent) {
      parent.children.push(section);
    } else {
      roots.push(section);
    }

    stack.push(section);
  }

  return roots.flatMap((section) => {
    if (section.level === 0 && section.artifacts.length === 0) {
      return section.children.filter(shouldKeepSection);
    }

    return shouldKeepSection(section) ? [section] : [];
  });
}

function shouldKeepSection(section: ReportArtifactSection): boolean {
  if (section.level === 0) {
    return section.artifacts.length > 0 || section.children.some(shouldKeepSection);
  }

  return true;
}
