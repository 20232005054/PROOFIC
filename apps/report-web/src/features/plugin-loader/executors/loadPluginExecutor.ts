import { nativeImport, wasmRuntimeUrl } from "../../wasm-loader/nativeImport";
import { browserWasmExecutorUrls } from "../../wasm-loader/wasmAssets";
import type {
  CompiledBlock,
  CompileReportResponse,
  Diagnostic,
  ExecutionNode,
  ExecutionResultContract,
  ResultAtomDimension,
} from "../../../shared/contracts/report";
import { buildExecutionRequestFromDataset } from "../../data-workspace/buildExecutionRequest";
import type { DatasetRegistry } from "../../data-workspace/datasetRegistry";

type BrowserWasmExecutorModule = {
  default?: (options?: { module_or_path: string }) => Promise<unknown>;
  execute_method_json(methodKey: string, requestJson: string): string;
  manifest_json(): string;
  version(): string;
};

// Browser 侧只负责把 compile 产物里的 package 名解析成 wasm URL。
// 是否执行、如何分组、产出哪些 atom 由 Rust compile IR 和各统计包自己的 manifest 决定。
const browserWasmExecutorCache = new Map<string, Promise<BrowserWasmExecutorModule>>();

export type OneSampleTTestRequest = {
  values: number[];
  mu: number;
  ci_level?: number;
  tail?: "two_sided" | "greater" | "less";
  result_contract?: ExecutionResultContract;
};

export type TwoSampleTTestRequest = {
  group_a: number[];
  group_b: number[];
  group_a_label?: string;
  group_b_label?: string;
  ci_level?: number;
  tail?: "two_sided" | "greater" | "less";
  result_contract?: ExecutionResultContract;
};

export type PairedTTestRequest = {
  before: number[];
  after: number[];
  ci_level?: number;
  tail?: "two_sided" | "greater" | "less";
  result_contract?: ExecutionResultContract;
};

export type BinaryContrastRequest = {
  reference_success: number;
  reference_total: number;
  comparator_success: number;
  comparator_total: number;
  reference_label?: string;
  comparator_label?: string;
  ci_level?: number;
  effect?: string;
  ci_method?: string;
  test_method?: string;
  group_ci_method?: string;
  strata?: BinaryContrastStratum[];
  result_contract?: ExecutionResultContract;
};

export type BinaryContrastStratum = {
  stratum_id: string;
  levels: Array<{ variable: string; value: string }>;
  reference_success: number;
  reference_total: number;
  comparator_success: number;
  comparator_total: number;
};

export type SummaryStatRequest = {
  observations: Array<{
    value: number | null;
    dimensions: ResultAtomDimension[];
  }>;
  ci_level?: number;
  denominator?: number;
  result_contract?: ExecutionResultContract;
};

export type BaselineSummaryRequest = {
  observations: Array<{
    variable: string;
    group: string;
    value_number?: number | null;
    value_text?: string | null;
  }>;
  result_contract?: ExecutionResultContract;
};

export type SummaryCompareRequest = {
  observations: Array<{
    variable: string;
    group: string;
    value_number?: number | null;
    value_text?: string | null;
  }>;
  variable: string;
  value_type: "continuous" | "categorical" | "ordinal" | "boolean" | "unknown";
  group_levels: string[];
  levels?: string[];
  primary_row?: boolean;
  result_contract?: ExecutionResultContract;
};

export type LinearModelFitRequest = {
  response: string;
  predictors: string[];
  observations: Array<{
    response: number | null;
    predictors: Array<number | null>;
  }>;
  intercept?: boolean;
  ci_level?: number;
  marginal_standardizations?: LogisticMarginalStandardizationRequest[];
  logistic_options?: LogisticFitOptions | null;
  result_contract?: ExecutionResultContract;
};

export type LogisticFitOptions = {
  max_iterations?: number | null;
  convergence_tolerance?: number | null;
  ridge_penalty?: number | null;
};

export type LogisticMarginalStandardizationRequest = {
  standardization_id: string;
  effect: "risk_difference" | "risk_ratio";
  reference_rows: number[][];
  comparator_rows: number[][];
  dimensions?: Array<{ key: string; value: string }>;
};

export type SplineFitRequest = {
  x: string;
  y: string;
  observations: Array<{
    x: number | null;
    y: number | null;
    group?: string | null;
    style?: string | null;
  }>;
  ci_level?: number;
  df?: number;
  grid_points?: number;
  result_contract?: ExecutionResultContract;
};

export type MmrmFitRequest = {
  response: string;
  subject: string;
  visit: string;
  terms: string[];
  fixed_effects: string[];
  observations: Array<{
    response: number | null;
    subject: string | null;
    visit: string | null;
    predictors: Array<
      | { kind: "numeric"; value: number | null }
      | { kind: "categorical"; value: string | null }
    >;
  }>;
  covariance?: "un" | "cs" | "ar1" | "toep" | null;
  reml?: boolean | null;
  ci_level?: number;
  result_contract?: ExecutionResultContract;
};

export type KmRequest = {
  observations: Array<{
    time: number | null;
    event: boolean | null;
    dimensions: ResultAtomDimension[];
  }>;
  risk_table_times?: number[];
  result_contract?: ExecutionResultContract;
};

export type LogRankRequest = {
  observations: KmRequest["observations"];
  strata_keys?: string[];
  weight?: {
    rho?: number;
    gamma?: number;
  };
  result_contract?: ExecutionResultContract;
};

export type RmstContrastRequest = {
  observations: KmRequest["observations"];
  tau?: number | null;
  time_unit?: string | null;
  reference?: string | null;
  ci_level?: number;
  compare?: "pairwise" | "all_vs_control";
  result_contract?: ExecutionResultContract;
};

export type CoxPhFitRequest = {
  time: string;
  event: string;
  predictors: string[];
  observations: Array<{
    time: number | null;
    event: boolean | null;
    predictors: Array<number | null>;
    strata?: ResultAtomDimension[];
    cluster?: string | null;
  }>;
  ties?: "efron" | "breslow";
  strata_keys?: string[];
  cluster_key?: string | null;
  ci_level?: number;
  result_contract?: ExecutionResultContract;
};

export type RmstRegressionFitRequest = CoxPhFitRequest & {
  tau?: number | null;
  time_unit?: string | null;
};

export type PluginAtomBundle = {
  plugin_key: string;
  atoms: Array<{
    atom_id: string;
    semantic_unit_id: string;
    metric_key: string;
    result_family: "descriptive" | "inference" | "model_estimate" | "decision" | "listing_value";
    value: number | string | boolean | null;
    components: Array<{
      key: string;
      value: number | string | boolean | null;
      label?: string | null;
    }>;
    dimensions: ResultAtomDimension[];
  }>;
  diagnostics: Diagnostic[];
};

export type PluginExecutionOutcome = {
  node: ExecutionNode;
  block_id: string;
  status: "executed" | "skipped" | "failed";
  bundle?: PluginAtomBundle;
  message?: string;
};

export type ListingPreviewLimit = 25 | 50 | 100 | "all";

export type PluginExecutionOptions = {
  listingPreviewLimit?: ListingPreviewLimit;
};

export async function executePlannedPlugins(
  response: CompileReportResponse,
  registry: DatasetRegistry,
  options: PluginExecutionOptions = {},
) {
  const entries = collectExecutionNodes(response);
  return Promise.all(entries.map(({ block, node }) => executeExecutionNode(block, node, registry, options)));
}

export function collectExecutionNodes(response: CompileReportResponse) {
  return response.blocks.flatMap((compiled) => {
    if (compiled.kind === "unsupported") {
      return [];
    }

    return compiled.result.canonical.execution_plan.nodes.map((node) => ({
      block: compiled,
      node,
    }));
  });
}

async function executeExecutionNode(
  block: CompiledBlock,
  node: ExecutionNode,
  registry: DatasetRegistry,
  options: PluginExecutionOptions,
): Promise<PluginExecutionOutcome> {
  const block_id = block.block.block_id;

  if (node.method_key === "table.listing" && block.kind === "table") {
    const bundle = buildTableListingBundle(block, registry, options);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build table.listing bundle without dataset rows and listing columns.",
        );
  }

  if (node.method_key === "figure.identity" && block.kind === "figure") {
    const bundle = buildFigureIdentityBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.identity bundle without dataset rows and numeric y/x values.",
        );
  }

  if (node.method_key === "figure.regression_fit" && block.kind === "figure") {
    const bundle = buildFigureRegressionFitBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.regression_fit bundle without enough finite x/y observations.",
        );
  }

  if (node.method_key === "figure.inference_dataset" && block.kind === "figure") {
    const bundle = buildFigureInferenceDatasetBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.inference_dataset bundle without row id, numeric estimate, and CI columns.",
        );
  }

  if (node.method_key === "figure.response_summary" && block.kind === "figure") {
    const bundle = buildFigureResponseSummaryBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.response_summary bundle without treatment and response values.",
        );
  }

  if (node.method_key === "figure.shift_summary" && block.kind === "figure") {
    const bundle = buildFigureShiftSummaryBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.shift_summary bundle without subject, baseline grade, and post-baseline grade values.",
        );
  }

  if (node.method_key === "figure.bland_altman" && block.kind === "figure") {
    const bundle = buildFigureBlandAltmanBundle(block, registry);
    return bundle
      ? { node, block_id, status: "executed", bundle }
      : skippedExecutionOutcome(
          node,
          block_id,
          "executor.request.skipped",
          "Cannot build figure.bland_altman bundle without paired finite reference/comparator measurements.",
        );
  }

  if (node.loading.runtime_kind !== "wasm_package") {
    return skippedExecutionOutcome(
      node,
      block_id,
      "executor.runtime.unsupported",
      `Execution node ${node.node_id} is ${node.loading.runtime_kind}.`,
    );
  }

  if (!resolveBrowserWasmExecutorUrl(node.loading.package)) {
    return skippedExecutionOutcome(
      node,
      block_id,
      "executor.package.unwired",
      `No browser executor is wired for package ${node.loading.package ?? "<none>"}.`,
    );
  }

  if (node.loading.export_name !== "execute_method_json") {
    return skippedExecutionOutcome(
      node,
      block_id,
      "executor.export.unsupported",
      `Unsupported executor export ${node.loading.export_name ?? "<none>"}.`,
    );
  }

  const requestResult = buildExecutionRequestFromDataset(node, block, registry);
  if (requestResult.status === "skipped") {
    return skippedExecutionOutcome(node, block_id, "executor.request.skipped", requestResult.message);
  }

  try {
    const module = await loadBrowserWasmExecutor(node.loading.package);
    const bundle = JSON.parse(
      module.execute_method_json(node.method_key, JSON.stringify(requestResult.request)),
    ) as PluginAtomBundle;
    return { node, block_id, status: "executed", bundle };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return { node, block_id, status: "failed", message };
  }
}

function skippedExecutionOutcome(
  node: ExecutionNode,
  block_id: string,
  code: string,
  message: string,
): PluginExecutionOutcome {
  return {
    node,
    block_id,
    status: "skipped",
    message,
    bundle: {
      plugin_key: node.method_key,
      atoms: [],
      diagnostics: [
        {
          severity: "warning",
          code,
          message,
        },
      ],
    },
  };
}

function buildTableListingBundle(
  block: Extract<CompiledBlock, { kind: "table" }>,
  registry: DatasetRegistry,
  options: PluginExecutionOptions,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const listing = canonical.listing;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !listing || listing.columns.length === 0) {
    return null;
  }

  const filters = canonical.semantic.filters ?? [];
  const matchedRows = dataset.rows
    .map((row, sourceIndex) => ({ row, sourceIndex }))
    .filter(({ row }) => {
      if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
        return false;
      }
      return filters.every((filter) => {
        const value = row[filter.variable];
        const matched = value != null && String(value) === filter.value;
        return filter.operator === "eq" ? matched : !matched;
      });
    })
    .sort((left, right) => compareListingRows(left.row, right.row, listing.sort) || left.sourceIndex - right.sourceIndex);

  const previewLimit = effectiveListingPreviewLimit(options.listingPreviewLimit, listing.limit ?? null);
  const limitedRows = previewLimit ? matchedRows.slice(0, previewLimit) : matchedRows;
  const semanticUnitId = `${canonical.table_id}:listing`;
  const atoms = limitedRows.flatMap(({ row }, rowIndex) => {
    const recordId = listingRecordId(row, rowIndex);
    const groupDimensions = listing.group.flatMap((field) => {
      const value = row[field];
      return value == null ? [] : [{ key: `listing_group:${field}`, value: String(value) }];
    });
    const rowDimensions = [
      { key: "listing_record_id", value: recordId },
      { key: "listing_order", value: String(rowIndex) },
      ...groupDimensions,
    ];

    return listing.columns.map((column) => ({
      atom_id: `${semanticUnitId}:${recordId}:${column.key}`,
      semantic_unit_id: semanticUnitId,
      metric_key: column.key,
      result_family: "listing_value" as const,
      value: column.masked ? "Masked" : listingCellValue(row[column.key]),
      components: column.masked
        ? [{ key: "mask", value: true, label: "Masked by listing mask" }]
        : [],
      dimensions: rowDimensions,
    }));
  });

  return {
    plugin_key: "table.listing",
    atoms,
    diagnostics: [],
  };
}

function effectiveListingPreviewLimit(
  previewLimit: PluginExecutionOptions["listingPreviewLimit"],
  dslLimit: number | null,
) {
  if (previewLimit === "all") {
    return null;
  }
  if (typeof previewLimit === "number") {
    return previewLimit;
  }
  return dslLimit;
}

function compareListingRows(
  left: Record<string, unknown>,
  right: Record<string, unknown>,
  sort: Array<{ variable: string; direction: "asc" | "desc" }>,
) {
  for (const item of sort) {
    const result = compareListingValue(left[item.variable], right[item.variable]);
    if (result !== 0) {
      return item.direction === "desc" ? -result : result;
    }
  }
  return 0;
}

function compareListingValue(left: unknown, right: unknown) {
  if (left == null && right == null) {
    return 0;
  }
  if (left == null) {
    return 1;
  }
  if (right == null) {
    return -1;
  }
  if (typeof left === "number" && typeof right === "number") {
    return left - right;
  }
  return String(left).localeCompare(String(right), undefined, { numeric: true });
}

function listingRecordId(row: Record<string, unknown>, rowIndex: number) {
  const subject = row.USUBJID ?? row.SUBJID;
  return subject == null ? `record:${rowIndex}` : `${String(subject)}:${rowIndex}`;
}

function listingCellValue(value: unknown): string | number | boolean | null {
  if (value == null || typeof value === "string" || typeof value === "number" || typeof value === "boolean") {
    return value as string | number | boolean | null;
  }
  return String(value);
}

function buildFigureIdentityBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !spec.x || !spec.y) {
    return null;
  }

  const semanticUnitId = `${canonical.figure_id}:identity`;
  const atoms = dataset.rows.flatMap((row, index) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return [];
    }
    if (!rowMatchesSimpleFilters(row, spec.filters ?? [])) {
      return [];
    }
    const x = row[spec.x ?? ""];
    const y = row[spec.y ?? ""];
    if (x == null || typeof y !== "number" || !Number.isFinite(y)) {
      return [];
    }

    const dimensions = new Map<string, string>();
    dimensions.set(spec.x ?? "x", String(x));
    if (spec.shape) {
      const shapeValue = dimensionValueForField(row, spec.shape);
      if (shapeValue != null) {
        dimensions.set("FIGURE_SHAPE", shapeValue);
      }
    }
    const sizeValue = aestheticValueForRow(row, spec.size);
    if (sizeValue != null) {
      dimensions.set("FIGURE_SIZE", sizeValue);
    }
    const alphaValue = aestheticValueForRow(row, spec.alpha);
    if (alphaValue != null) {
      dimensions.set("FIGURE_ALPHA", alphaValue);
    }
    const jitterValue = aestheticValueForRow(row, spec.jitter);
    if (jitterValue != null) {
      dimensions.set("FIGURE_JITTER", jitterValue);
    }
    if (
      canonical.semantic_pattern === "regression_fit_plot" ||
      canonical.semantic_pattern === "smooth_fit_plot" ||
      canonical.semantic_pattern === "dose_response_curve"
    ) {
      const groupValue = regressionGroupValue(row, spec);
      const styleValue = regressionStyleValue(row, spec, groupValue);
      dimensions.set("FIGURE_SERIES", regressionSeriesKey(groupValue, "Observed"));
      dimensions.set("FIGURE_STYLE", styleValue ?? "Observed");
    }
    for (const field of [
      spec.series,
      spec.color,
      spec.shape,
      spec.size,
      spec.alpha,
      spec.jitter,
      spec.response,
      spec.event,
      spec.start,
      "USUBJID",
      ...spec.facet,
    ].filter(Boolean) as string[]) {
      const value = dimensionValueForField(row, field);
      if (value != null) {
        dimensions.set(field, value);
      }
    }
    const components = [];
    if (spec.start) {
      const start = row[spec.start];
      if (typeof start === "number" && Number.isFinite(start)) {
        components.push({ key: "start", value: start });
      }
    }
    const ongoing = row.ONGOING ?? row.ONGOINGFL;
    if (ongoing === true || ongoing === "Y") {
      components.push({ key: "ongoing", value: true });
    }

    return [
      {
        atom_id: `${semanticUnitId}:${index}:value`,
        semantic_unit_id: semanticUnitId,
        metric_key: "value",
        result_family: "listing_value" as const,
        value: y,
        components,
        dimensions: [...dimensions.entries()].map(([key, value]) => ({ key, value })),
      },
    ];
  });

  return atoms.length > 0
    ? {
        plugin_key: "figure.identity",
        atoms,
        diagnostics: [],
      }
    : null;
}

function buildFigureRegressionFitBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !spec.x || !spec.y) {
    return null;
  }

  const observations = dataset.rows.flatMap((row) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return [];
    }
    if (!rowMatchesSimpleFilters(row, spec.filters ?? [])) {
      return [];
    }
    const x = row[spec.x ?? ""];
    const y = row[spec.y ?? ""];
    return typeof x === "number" && Number.isFinite(x) && typeof y === "number" && Number.isFinite(y)
      ? [
          {
            x,
            y,
            group: regressionGroupValue(row, spec),
            style: regressionStyleValue(row, spec, regressionGroupValue(row, spec)),
          },
        ]
      : [];
  });
  if (observations.length < 4) {
    return null;
  }

  const groups = groupRegressionObservations(observations);
  const semanticUnitId = `${canonical.figure_id}:regression_fit`;
  const fitMethod = regressionFitMethod(spec);
  const atoms = groups.flatMap(({ key: groupValue, style, observations: groupObservations }, groupIndex) => {
    if (groupObservations.length < 4) {
      return [];
    }
    return buildRegressionFitAtoms({
      observations: groupObservations,
      xField: spec.x ?? "x",
      semanticUnitId,
      seriesKey: regressionSeriesKey(groupValue, "Fit"),
      styleKey: style ?? groupValue ?? "Fit",
      groupField: regressionGroupField(spec),
      groupValue,
      groupIndex,
      fitMethod,
    });
  });

  return atoms.length > 0
    ? {
        plugin_key: "figure.regression_fit",
        atoms,
        diagnostics: [],
      }
    : null;
}

function groupRegressionObservations(
  observations: Array<{ x: number; y: number; group: string | null; style: string | null }>,
) {
  const groups = new Map<
    string,
    { key: string | null; style: string | null; observations: Array<{ x: number; y: number }> }
  >();
  for (const observation of observations) {
    const mapKey = observation.group ?? "__overall__";
    const current = groups.get(mapKey) ?? {
      key: observation.group,
      style: observation.style,
      observations: [],
    };
    current.style = current.style ?? observation.style;
    current.observations.push({ x: observation.x, y: observation.y });
    groups.set(mapKey, current);
  }
  return [...groups.values()];
}

function buildRegressionFitAtoms(input: {
  observations: Array<{ x: number; y: number }>;
  xField: string;
  semanticUnitId: string;
  seriesKey: string;
  styleKey: string;
  groupField: string | null;
  groupValue: string | null;
  groupIndex: number;
  fitMethod: "linear" | "loess";
}): PluginAtomBundle["atoms"] {
  const { observations, xField, semanticUnitId, seriesKey, styleKey, groupField, groupValue, groupIndex, fitMethod } =
    input;
  const sortedObservations = [...observations].sort((left, right) => left.x - right.x);
  const minX = Math.min(...observations.map((item) => item.x));
  const maxX = Math.max(...observations.map((item) => item.x));
  const steps = 49;
  const grid = Array.from({ length: steps + 1 }, (_, index) => minX + ((maxX - minX) * index) / steps);
  const predictions =
    fitMethod === "loess"
      ? loessPredictionGrid(sortedObservations, grid)
      : linearPredictionGrid(sortedObservations, grid);
  return predictions.map((prediction, index) => {
    const dimensions = [
      { key: xField, value: String(prediction.x) },
      { key: "FIGURE_SERIES", value: seriesKey },
      { key: "FIGURE_STYLE", value: styleKey },
    ];
    if (groupField && groupValue) {
      dimensions.push({ key: groupField, value: groupValue });
    }
    return {
      atom_id: `${semanticUnitId}:${groupIndex}:${index}:value`,
      semantic_unit_id: semanticUnitId,
      metric_key: "value",
      result_family: "listing_value" as const,
      value: prediction.y,
      components: [
        { key: "lower", value: prediction.lower },
        { key: "upper", value: prediction.upper },
        { key: "fit_method", value: fitMethod },
      ],
      dimensions,
    };
  });
}

function regressionFitMethod(
  spec: Extract<CompiledBlock, { kind: "figure" }>["result"]["canonical"]["render_spec"],
): "linear" | "loess" {
  return spec.method === "loess" ? "loess" : "linear";
}

function linearPredictionGrid(observations: Array<{ x: number; y: number }>, grid: number[]) {
  const n = observations.length;
  const meanX = observations.reduce((sum, item) => sum + item.x, 0) / n;
  const meanY = observations.reduce((sum, item) => sum + item.y, 0) / n;
  const sxx = observations.reduce((sum, item) => sum + (item.x - meanX) ** 2, 0);
  if (sxx <= 0) {
    return [];
  }
  const slope = observations.reduce((sum, item) => sum + (item.x - meanX) * (item.y - meanY), 0) / sxx;
  const intercept = meanY - slope * meanX;
  const rss = observations.reduce((sum, item) => sum + (item.y - (intercept + slope * item.x)) ** 2, 0);
  const df = n - 2;
  if (df <= 0) {
    return [];
  }
  const mse = rss / df;
  const tCrit = 1.96;
  return grid.map((x) => {
    const y = intercept + slope * x;
    const seMean = Math.sqrt(mse * (1 / n + ((x - meanX) ** 2) / sxx));
    return { x, y, lower: y - tCrit * seMean, upper: y + tCrit * seMean };
  });
}

function loessPredictionGrid(observations: Array<{ x: number; y: number }>, grid: number[]) {
  const fittedAtObserved = observations.map((observation) => ({
    ...observation,
    fitted: loessPredictAt(observations, observation.x),
  }));
  const residuals = fittedAtObserved
    .map((item) => item.y - item.fitted.y)
    .filter((value) => Number.isFinite(value));
  if (residuals.length < 3) {
    return [];
  }
  const residualMean = residuals.reduce((sum, value) => sum + value, 0) / residuals.length;
  const residualSd = Math.sqrt(
    residuals.reduce((sum, value) => sum + (value - residualMean) ** 2, 0) / Math.max(1, residuals.length - 1),
  );
  return grid.map((x) => {
    const prediction = loessPredictAt(observations, x);
    // 这是 Figure 专用的近似 mean band：LOESS 先用于展示趋势，正式推断后续下沉到 stats kernel。
    const seMean = residualSd / Math.sqrt(Math.max(1, prediction.effectiveN));
    const halfWidth = 1.96 * seMean;
    return { x, y: prediction.y, lower: prediction.y - halfWidth, upper: prediction.y + halfWidth };
  });
}

function loessPredictAt(observations: Array<{ x: number; y: number }>, x: number) {
  const span = 0.75;
  const localCount = Math.min(observations.length, Math.max(4, Math.ceil(observations.length * span)));
  const distances = observations.map((item) => Math.abs(item.x - x)).sort((left, right) => left - right);
  const bandwidth = distances[Math.max(0, localCount - 1)] || distances[distances.length - 1] || 1;
  const weighted = observations
    .map((item) => {
      const scaledDistance = bandwidth <= 0 ? 0 : Math.abs(item.x - x) / bandwidth;
      const weight = scaledDistance >= 1 ? 0 : (1 - scaledDistance ** 3) ** 3;
      return { ...item, centeredX: item.x - x, weight };
    })
    .filter((item) => item.weight > 0);
  if (weighted.length === 0) {
    const nearest = observations.reduce((best, item) => (Math.abs(item.x - x) < Math.abs(best.x - x) ? item : best));
    return { y: nearest.y, effectiveN: 1 };
  }
  const sw = weighted.reduce((sum, item) => sum + item.weight, 0);
  const swx = weighted.reduce((sum, item) => sum + item.weight * item.centeredX, 0);
  const swy = weighted.reduce((sum, item) => sum + item.weight * item.y, 0);
  const swxx = weighted.reduce((sum, item) => sum + item.weight * item.centeredX * item.centeredX, 0);
  const swxy = weighted.reduce((sum, item) => sum + item.weight * item.centeredX * item.y, 0);
  const denominator = sw * swxx - swx * swx;
  const intercept = Math.abs(denominator) < 1e-12 ? swy / sw : (swy * swxx - swx * swxy) / denominator;
  const effectiveN = sw ** 2 / weighted.reduce((sum, item) => sum + item.weight ** 2, 0);
  return { y: intercept, effectiveN };
}

function regressionGroupField(spec: Extract<CompiledBlock, { kind: "figure" }>["result"]["canonical"]["render_spec"]) {
  return spec.series ?? spec.color ?? null;
}

function regressionGroupValue(
  row: Record<string, unknown>,
  spec: Extract<CompiledBlock, { kind: "figure" }>["result"]["canonical"]["render_spec"],
) {
  const field = regressionGroupField(spec);
  return field ? dimensionValueForField(row, field) : null;
}

function regressionStyleValue(
  row: Record<string, unknown>,
  spec: Extract<CompiledBlock, { kind: "figure" }>["result"]["canonical"]["render_spec"],
  fallbackGroup: string | null,
) {
  const field = spec.color ?? spec.series ?? null;
  return field ? dimensionValueForField(row, field) ?? fallbackGroup : fallbackGroup;
}

function regressionSeriesKey(groupValue: string | null, role: "Observed" | "Fit") {
  return groupValue ? `${groupValue} ${role}` : role;
}

function aestheticValueForRow(row: Record<string, unknown>, mapping: string | null | undefined) {
  if (!mapping) {
    return null;
  }
  const fieldValue = dimensionValueForField(row, mapping);
  if (fieldValue != null) {
    return fieldValue;
  }
  const numeric = Number(mapping);
  if (Number.isFinite(numeric)) {
    return String(numeric);
  }
  return mapping;
}

function rowMatchesSimpleFilters(
  row: Record<string, unknown>,
  filters: Array<{ variable: string; operator: "eq" | "ne"; value: string }>,
) {
  return filters.every((filter) => {
    const value = String(row[filter.variable] ?? "");
    return filter.operator === "ne" ? value !== filter.value : value === filter.value;
  });
}

function buildFigureInferenceDatasetBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !spec.x || !spec.y) {
    return null;
  }

  const intervalMetric =
    spec.layers.find((layer) => layer.geom === "errorbar")?.stat ??
    (spec.y === "odds_ratio" ? "odds_ratio_ci95" : "ci95");
  const intervalColumns = intervalColumnsForMetric(intervalMetric);
  const semanticUnitId = `${canonical.figure_id}:inference_dataset`;
  const atoms = dataset.rows.flatMap((row, index) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return [];
    }
    const rowKey = row[spec.x ?? ""];
    const estimate = row[spec.y ?? ""];
    const low = row[intervalColumns.low];
    const high = row[intervalColumns.high];
    if (
      rowKey == null ||
      typeof estimate !== "number" ||
      !Number.isFinite(estimate) ||
      typeof low !== "number" ||
      !Number.isFinite(low) ||
      typeof high !== "number" ||
      !Number.isFinite(high)
    ) {
      return [];
    }

    const dimensions = [{ key: spec.x ?? "row", value: String(rowKey) }];
    for (const field of ["subgroup", "subgroup_var", "subgroup_level", "comparison_label"]) {
      const value = row[field];
      if (value != null) {
        dimensions.push({ key: field, value: String(value) });
      }
    }
    const atoms = [
      {
        atom_id: `${semanticUnitId}:${index}:${spec.y}`,
        semantic_unit_id: semanticUnitId,
        metric_key: spec.y ?? "estimate",
        result_family: "inference" as const,
        value: estimate,
        components: [],
        dimensions,
      },
      {
        atom_id: `${semanticUnitId}:${index}:${intervalMetric}`,
        semantic_unit_id: semanticUnitId,
        metric_key: intervalMetric,
        result_family: "inference" as const,
        value: null,
        components: [
          { key: "lower", value: low },
          { key: "upper", value: high },
        ],
        dimensions,
      },
    ];
    if (typeof row.p_value === "number" && Number.isFinite(row.p_value)) {
      atoms.push({
        atom_id: `${semanticUnitId}:${index}:p_value`,
        semantic_unit_id: semanticUnitId,
        metric_key: "p_value",
        result_family: "inference" as const,
        value: row.p_value,
        components: [],
        dimensions,
      });
    }
    if (typeof row.p_interaction === "number" && Number.isFinite(row.p_interaction)) {
      atoms.push({
        atom_id: `${semanticUnitId}:${index}:p_interaction`,
        semantic_unit_id: semanticUnitId,
        metric_key: "p_interaction",
        result_family: "inference" as const,
        value: row.p_interaction,
        components: [],
        dimensions,
      });
    }
    for (const metric of ["n", "n_reference", "n_comparator"]) {
      const value = row[metric];
      if (typeof value === "number" && Number.isFinite(value)) {
        atoms.push({
          atom_id: `${semanticUnitId}:${index}:${metric}`,
          semantic_unit_id: semanticUnitId,
          metric_key: metric,
          result_family: "inference" as const,
          value,
          components: [],
          dimensions,
        });
      }
    }
    return atoms;
  });

  return atoms.length > 0
    ? {
        plugin_key: "figure.inference_dataset",
        atoms,
        diagnostics: [],
      }
    : null;
}

function buildFigureResponseSummaryBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !spec.x) {
    return null;
  }

  const inputResponseField = spec.response ?? spec.color ?? "BOR";
  const responseField = canonical.semantic_pattern === "responder_bar" ? "ENDPOINT" : inputResponseField;
  const subjectField = spec.y ?? "USUBJID";
  const groupFields = uniqueDefinedFields([spec.x, ...spec.facet]);
  const rows = dataset.rows.filter((row) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return false;
    }
    return rowMatchesSimpleFilters(row, spec.filters ?? []);
  });
  const denominatorByGroup = new Map<string, Set<string>>();
  const subjectByKey = new Map<string, { dimensions: Array<{ key: string; value: string }>; response: string; subjects: Set<string> }>();
  for (const row of rows) {
    const dimensions = groupFields
      .map((field) => {
        const value = dimensionValueForField(row, field);
        return value == null ? null : { key: field, value: String(value) };
      })
      .filter(Boolean) as Array<{ key: string; value: string }>;
    const subject = row[subjectField] ?? row.USUBJID ?? row.SUBJID;
    const bor = row[inputResponseField];
    if (dimensions.length !== groupFields.length || subject == null || bor == null) {
      continue;
    }
    const groupKey = dimensions.map((dimension) => `${dimension.key}=${dimension.value}`).join("\u0001");
    const subjectKey = String(subject);
    if (!denominatorByGroup.has(groupKey)) {
      denominatorByGroup.set(groupKey, new Set());
    }
    denominatorByGroup.get(groupKey)?.add(subjectKey);

    const responses =
      canonical.semantic_pattern === "responder_bar"
        ? responderEndpoints(String(bor))
        : [String(bor)];
    for (const response of responses) {
      const key = `${groupKey}\u0000${response}`;
      const current = subjectByKey.get(key) ?? { dimensions, response, subjects: new Set<string>() };
      current.subjects.add(subjectKey);
      subjectByKey.set(key, current);
    }
  }

  const semanticUnitId = `${canonical.figure_id}:response_summary`;
  const atoms = [...subjectByKey.values()].flatMap((item, index) => {
    const groupKey = item.dimensions.map((dimension) => `${dimension.key}=${dimension.value}`).join("\u0001");
    const denominator = denominatorByGroup.get(groupKey)?.size ?? 0;
    if (denominator === 0) {
      return [];
    }
    const count = item.subjects.size;
    const percent = (count / denominator) * 100;
    return [
      {
        atom_id: `${semanticUnitId}:${index}:percent`,
        semantic_unit_id: semanticUnitId,
        metric_key: "value",
        result_family: "listing_value" as const,
        value: percent,
        components: [
          { key: "n", value: count },
          { key: "denominator", value: denominator },
        ],
        dimensions: [
          ...item.dimensions,
          { key: responseField, value: item.response },
        ],
      },
    ];
  });

  return atoms.length > 0
    ? {
        plugin_key: "figure.response_summary",
        atoms,
        diagnostics: [],
      }
    : null;
}

function buildFigureShiftSummaryBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset || !spec.x || !spec.y) {
    return null;
  }

  const gradeField = spec.response ?? "LBTOXGR";
  const subjectField = "USUBJID";
  const facetFields = uniqueDefinedFields(spec.facet);
  const rows = dataset.rows.filter((row) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return false;
    }
    return rowMatchesSimpleFilters(row, spec.filters ?? []);
  });

  type SubjectShift = {
    facets: ResultAtomDimension[];
    baseline: string | null;
    worst: string | null;
    worstRank: number;
  };
  const bySubject = new Map<string, SubjectShift>();
  const levels = new Set<string>();

  for (const row of rows) {
    const subject = row[subjectField] ?? row.SUBJID;
    const gradeValue = dimensionValueForField(row, gradeField);
    if (subject == null || gradeValue == null) {
      continue;
    }
    const facets = facetFields
      .map((field) => {
        const value = dimensionValueForField(row, field);
        return value == null ? null : { key: field, value };
      })
      .filter(Boolean) as ResultAtomDimension[];
    if (facets.length !== facetFields.length) {
      continue;
    }
    const subjectKey = `${facets.map((dimension) => `${dimension.key}=${dimension.value}`).join("\u0001")}\u0000${String(subject)}`;
    const current = bySubject.get(subjectKey) ?? { facets, baseline: null, worst: null, worstRank: Number.NEGATIVE_INFINITY };
    const grade = normalizeShiftGrade(gradeValue);
    levels.add(grade);
    if (isBaselineRow(row)) {
      current.baseline = grade;
    } else if (isPostBaselineRow(row)) {
      const rank = shiftGradeRank(grade);
      if (current.worst == null || rank > current.worstRank) {
        current.worst = grade;
        current.worstRank = rank;
      }
    }
    bySubject.set(subjectKey, current);
  }

  const complete = [...bySubject.values()].filter((item) => item.baseline != null && item.worst != null) as Array<
    SubjectShift & { baseline: string; worst: string }
  >;
  if (complete.length === 0) {
    return null;
  }
  const orderedLevels = shiftLevels([...levels]);
  const denominatorByFacet = new Map<string, { dimensions: ResultAtomDimension[]; denominator: number }>();
  const countByCell = new Map<string, { dimensions: ResultAtomDimension[]; baseline: string; worst: string; count: number }>();
  for (const item of complete) {
    const facetKey = item.facets.map((dimension) => `${dimension.key}=${dimension.value}`).join("\u0001");
    const denominator = denominatorByFacet.get(facetKey) ?? { dimensions: item.facets, denominator: 0 };
    denominator.denominator += 1;
    denominatorByFacet.set(facetKey, denominator);
    const cellKey = `${facetKey}\u0000${item.baseline}\u0000${item.worst}`;
    const cell = countByCell.get(cellKey) ?? { dimensions: item.facets, baseline: item.baseline, worst: item.worst, count: 0 };
    cell.count += 1;
    countByCell.set(cellKey, cell);
  }

  const semanticUnitId = `${canonical.figure_id}:shift_summary`;
  const atoms: PluginAtomBundle["atoms"] = [];
  let index = 0;
  for (const facet of denominatorByFacet.values()) {
    const facetKey = facet.dimensions.map((dimension) => `${dimension.key}=${dimension.value}`).join("\u0001");
    for (const baseline of orderedLevels) {
      for (const worst of orderedLevels) {
        const cell = countByCell.get(`${facetKey}\u0000${baseline}\u0000${worst}`);
        const count = cell?.count ?? 0;
        const percent = facet.denominator > 0 ? (count / facet.denominator) * 100 : 0;
        atoms.push({
          atom_id: `${semanticUnitId}:${index++}:percent`,
          semantic_unit_id: semanticUnitId,
          metric_key: "value",
          result_family: "listing_value" as const,
          value: percent,
          components: [
            { key: "n", value: count },
            { key: "denominator", value: facet.denominator },
          ],
          dimensions: [
            ...facet.dimensions,
            { key: spec.y, value: baseline },
            { key: spec.x, value: worst },
          ],
        });
      }
    }
  }

  return atoms.length > 0
    ? {
        plugin_key: "figure.shift_summary",
        atoms,
        diagnostics: [],
      }
    : null;
}

function buildFigureBlandAltmanBundle(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): PluginAtomBundle | null {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  const referenceField = spec.reference;
  const comparatorField = spec.comparator;
  if (!dataset || !spec.x || !spec.y || !referenceField || !comparatorField) {
    return null;
  }
  const mode = (spec.method ?? "difference").toLowerCase();
  const subjectField = spec.series ?? "USUBJID";
  const rows = dataset.rows.filter((row) => {
    if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
      return false;
    }
    return rowMatchesSimpleFilters(row, spec.filters ?? []);
  });

  const paired = rows.flatMap((row, index) => {
    const reference = numericValue(row[referenceField]);
    const comparator = numericValue(row[comparatorField]);
    if (reference == null || comparator == null) {
      return [];
    }
    if (mode === "ratio" || mode === "log_ratio") {
      if (reference <= 0 || comparator <= 0) {
        return [];
      }
    }
    const mean = (reference + comparator) / 2;
    const difference =
      mode === "ratio" || mode === "log_ratio" ? Math.log(comparator / reference) : comparator - reference;
    if (!Number.isFinite(mean) || !Number.isFinite(difference)) {
      return [];
    }
    const dimensions = new Map<string, string>();
    dimensions.set(spec.x ?? "MEAN", String(mean));
    const subject = row[subjectField] ?? row.USUBJID ?? row.SUBJID ?? `record-${index + 1}`;
    dimensions.set(subjectField, String(subject));
    dimensions.set("reference_method", referenceField);
    dimensions.set("comparator_method", comparatorField);
    dimensions.set("reference_value", String(reference));
    dimensions.set("comparator_value", String(comparator));
    for (const field of [spec.color, spec.shape, spec.size, spec.alpha, ...spec.facet].filter(Boolean) as string[]) {
      const value = dimensionValueForField(row, field);
      if (value != null) {
        dimensions.set(field, value);
      }
    }
    return [{ mean, difference, dimensions: [...dimensions.entries()].map(([key, value]) => ({ key, value })) }];
  });

  if (paired.length < 2) {
    return null;
  }
  const differences = paired.map((item) => item.difference);
  const bias = meanOf(differences);
  const sd = sampleSd(differences, bias);
  const loaLower = bias - 1.96 * sd;
  const loaUpper = bias + 1.96 * sd;
  const semanticUnitId = `${canonical.figure_id}:bland_altman`;
  const pointAtoms = paired.map((item, index) => ({
    atom_id: `${semanticUnitId}:${index}:value`,
    semantic_unit_id: semanticUnitId,
    metric_key: "value",
    result_family: "listing_value" as const,
    value: item.difference,
    components: [],
    dimensions: item.dimensions,
  }));
  const summaryDimensions = [
    { key: "reference_method", value: referenceField },
    { key: "comparator_method", value: comparatorField },
    { key: "ba_method", value: mode },
  ];
  const summaryAtoms = [
    {
      atom_id: `${semanticUnitId}:bias`,
      semantic_unit_id: semanticUnitId,
      metric_key: "bias",
      result_family: "descriptive" as const,
      value: bias,
      components: [{ key: "n", value: paired.length }],
      dimensions: summaryDimensions,
    },
    {
      atom_id: `${semanticUnitId}:loa_lower`,
      semantic_unit_id: semanticUnitId,
      metric_key: "loa_lower",
      result_family: "descriptive" as const,
      value: loaLower,
      components: [{ key: "sd", value: sd }],
      dimensions: summaryDimensions,
    },
    {
      atom_id: `${semanticUnitId}:loa_upper`,
      semantic_unit_id: semanticUnitId,
      metric_key: "loa_upper",
      result_family: "descriptive" as const,
      value: loaUpper,
      components: [{ key: "sd", value: sd }],
      dimensions: summaryDimensions,
    },
  ];

  return {
    plugin_key: "figure.bland_altman",
    atoms: [...pointAtoms, ...summaryAtoms],
    diagnostics: [],
  };
}

function numericValue(value: unknown) {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function meanOf(values: number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function sampleSd(values: number[], mean: number) {
  if (values.length < 2) {
    return 0;
  }
  const variance = values.reduce((sum, value) => sum + (value - mean) ** 2, 0) / (values.length - 1);
  return Math.sqrt(Math.max(variance, 0));
}

function isBaselineRow(row: Record<string, unknown>) {
  const visit = String(row.AVISIT ?? "").toLowerCase();
  if (visit === "baseline" || visit.includes("screening")) {
    return true;
  }
  const visitNumber = Number(row.AVISITN);
  return Number.isFinite(visitNumber) && visitNumber === 0;
}

function isPostBaselineRow(row: Record<string, unknown>) {
  if (isBaselineRow(row)) {
    return false;
  }
  const visitNumber = Number(row.AVISITN);
  if (Number.isFinite(visitNumber)) {
    return visitNumber > 0;
  }
  return row.AVISIT != null || row.ADY != null || row.ADT != null;
}

function normalizeShiftGrade(value: string) {
  const trimmed = value.trim();
  const match = trimmed.match(/-?\d+(?:\.\d+)?/);
  if (match) {
    return `Grade ${Number(match[0]).toString()}`;
  }
  return trimmed;
}

function shiftGradeRank(value: string) {
  const match = value.match(/-?\d+(?:\.\d+)?/);
  if (match) {
    return Number(match[0]);
  }
  const normalized = value.toUpperCase();
  const order = ["NORMAL", "LOW", "HIGH", "MILD", "MODERATE", "SEVERE", "LIFE-THREATENING"];
  const index = order.indexOf(normalized);
  return index >= 0 ? index : order.length;
}

function shiftLevels(values: string[]) {
  const unique = [...new Set(values)];
  unique.sort((left, right) => {
    const rankDelta = shiftGradeRank(left) - shiftGradeRank(right);
    return Math.abs(rankDelta) > 1e-9 ? rankDelta : left.localeCompare(right);
  });
  return unique;
}

function uniqueDefinedFields(fields: Array<string | undefined>) {
  const unique: string[] = [];
  for (const field of fields) {
    if (field && !unique.includes(field)) {
      unique.push(field);
    }
  }
  return unique;
}

function responderEndpoints(bor: string) {
  const normalized = bor.toUpperCase();
  const endpoints: string[] = [];
  if (normalized === "CR" || normalized === "PR") {
    endpoints.push("ORR");
  }
  if (normalized === "CR" || normalized === "PR" || normalized === "SD") {
    endpoints.push("DCR");
  }
  return endpoints;
}

function intervalColumnsForMetric(metricKey: string) {
  if (metricKey === "odds_ratio_ci95") {
    return { low: "odds_ratio_ci_low", high: "odds_ratio_ci_high" };
  }
  return { low: "ci_low", high: "ci_high" };
}

function dimensionValueForField(row: Record<string, unknown>, field: string) {
  if (field.includes("+")) {
    const parts = field.split("+").map((part) => part.trim()).filter(Boolean);
    const values = parts.map((part) => row[part]);
    if (values.some((value) => value == null)) {
      return null;
    }
    return values.map((value) => String(value)).join(" / ");
  }
  const value = row[field];
  return value == null ? null : String(value);
}

function resolveBrowserWasmExecutorUrl(packageName: string | null | undefined) {
  return packageName ? browserWasmExecutorUrls[packageName] : null;
}

async function loadBrowserWasmExecutor(packageName: string | null | undefined) {
  const url = resolveBrowserWasmExecutorUrl(packageName);
  if (!url || !packageName) {
    throw new Error(`No browser executor is wired for package ${packageName ?? "<none>"}.`);
  }

  const runtimeUrl = wasmRuntimeUrl(url);
  const cacheKey = `${packageName}:${runtimeUrl.moduleUrl}`;
  const cachedModule = browserWasmExecutorCache.get(cacheKey);
  if (cachedModule) {
    return cachedModule;
  }

  const modulePromise = nativeImport<BrowserWasmExecutorModule>(runtimeUrl.moduleUrl).then(async (module) => {
    await module.default?.({ module_or_path: runtimeUrl.wasmUrl });
    return module;
  });
  browserWasmExecutorCache.set(cacheKey, modulePromise);
  return modulePromise;
}
