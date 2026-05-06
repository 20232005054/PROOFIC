import type {
  CompiledBlock,
  DatasetProfile,
  ExecutionNode,
  ExecutionResultContract,
  LsMeanCovariateAtContract,
  LsMeanRequestContract,
  ModelDesignContract,
  ModelPredictorContract,
  ModelTermContract,
  ResultAtomDimension,
} from "../../shared/contracts/report";
import { numericColumn, numericColumnByGroup, pairedNumericColumns } from "./datasetView";
import type { DatasetView } from "./datasetView";
import type { DatasetRegistry } from "./datasetRegistry";
import type {
  BaselineSummaryRequest,
  BinaryContrastRequest,
  CoxPhFitRequest,
  LinearModelFitRequest,
  KmRequest,
  LogRankRequest,
  MmrmFitRequest,
  OneSampleTTestRequest,
  PairedTTestRequest,
  RmstContrastRequest,
  RmstRegressionFitRequest,
  SummaryCompareRequest,
  SummaryStatRequest,
  SplineFitRequest,
  TwoSampleTTestRequest,
} from "../plugin-loader/executors/loadPluginExecutor";

export type ExecutionRequestBuildResult =
  | {
      status: "ready";
      request: unknown;
    }
  | {
      status: "skipped";
      message: string;
    };

export function buildExecutionRequestFromDataset(
  node: ExecutionNode,
  block: CompiledBlock,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  if (block.kind === "figure" && node.method_key.startsWith("summary.")) {
    return buildFigureSummaryRequest(node, block, registry);
  }
  if (block.kind === "figure" && (node.method_key === "lm.fit" || node.method_key === "logistic.fit")) {
    return buildFigureModelFitRequest(node.method_key, block, registry);
  }
  if (block.kind === "figure" && node.method_key === "spline.fit") {
    return buildFigureSplineFitRequest(block, registry);
  }
  if (block.kind === "figure" && node.method_key === "cox_ph.fit") {
    return buildFigureCoxFitRequest(block, registry);
  }
  if (block.kind === "figure" && node.method_key === "survival.km") {
    return buildFigureKmRequest(block, registry);
  }

  if (block.kind !== "table") {
    return {
      status: "skipped",
      message: `${node.method_key} dataset binding is only implemented for table blocks.`,
    };
  }

  const canonical = block.result.canonical;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }

  const resultContract = resultContractForNode(block, node);
  const target =
    analysisVariableForSemanticUnit(block, resultContract.semantic_unit_id) ??
    canonical.semantic.analysis_variables[0]?.name;
  if (!target) {
    return {
      status: "skipped",
      message: `Cannot build ${node.method_key} request without a target variable.`,
    };
  }

  switch (node.method_key) {
    case "summary.baseline":
      return buildBaselineSummaryRequest(dataset, resultContract);
    case "summary.compare":
      return buildSummaryCompareRequest(dataset, resultContract, canonical.dataset, registry);
    case "survival.km":
      return buildTableKmRequest(dataset, target, block.result.document.event, resultContract);
    case "survival.logrank":
      return buildTableLogRankRequest(
        dataset,
        target,
        block.result.document.event,
        resultContract,
        canonical.semantic.grouping_dimensions.map((dimension) => dimension.variable),
        survivalOptionsFromDocument(block.result.document),
      );
    case "survival.rmst_contrast":
      return buildTableRmstContrastRequest(
        dataset,
        target,
        block.result.document.event,
        resultContract,
        canonical.semantic.grouping_dimensions.map((dimension) => dimension.variable),
        survivalOptionsFromDocument(block.result.document),
      );
    case "lm.fit":
    case "logistic.fit":
      return buildModelFitRequest(node.method_key, dataset, resultContract);
    case "cox_ph.fit":
      return buildTableCoxFitRequest(
        dataset,
        block.result.document.event,
        resultContract,
        survivalOptionsFromDocument(block.result.document),
      );
    case "rmst.regression.fit":
      return buildTableRmstRegressionRequest(
        dataset,
        block.result.document.event,
        resultContract,
        survivalOptionsFromDocument(block.result.document),
      );
    case "mmrm.fit":
      return buildMmrmFitRequest(dataset, resultContract);
    case "binary.risk_difference":
    case "binary.risk_ratio":
    case "binary.odds_ratio":
    case "binary.fisher_exact":
    case "binary.chi_square":
    case "binary.chi_square_yates":
      return buildBinaryContrastRequest(dataset, target, resultContract, canonical.population);
    case "summary.mean":
    case "summary.mean_se":
    case "summary.mean_ci":
    case "summary.median_q1q3":
    case "summary.count":
      return {
        status: "ready",
        request: {
          observations: resultContract.paired
            ? pairedSummaryObservations(dataset, target, resultContract)
            : tableSummaryObservations(
                dataset,
                target,
                summaryDimensionFieldsForContract(
                  canonical.semantic.grouping_dimensions.map((dimension) => dimension.variable),
                  resultContract.dimensions,
                ),
                resultContract.dimensions,
                resultContract.filters ?? [],
                resultContract.metrics.includes("n_pct") ? "USUBJID" : null,
                resultContract.safety_overview_rules ?? [],
              ),
          ci_level: ciLevelForContract(resultContract),
          denominator: resultContract.metrics.includes("n_pct")
            ? subjectDenominator(dataset, resultContract.dimensions, "USUBJID")
            : undefined,
          result_contract: resultContract,
        } satisfies SummaryStatRequest,
      };
    case "ttest.one_sample":
      return {
        status: "ready",
        request: {
          values: numericColumn(dataset, target),
          mu: 0,
          ci_level: ciLevelForContract(resultContract),
          tail: "two_sided",
          result_contract: resultContract,
        } satisfies OneSampleTTestRequest,
      };
    case "ttest.independent":
    case "ttest.welch": {
      const groupVariable =
        canonical.semantic.grouping_dimensions[0]?.variable ??
        canonical.projection.row_axes[0]?.source_dimension;
      if (!groupVariable) {
        return {
          status: "skipped",
          message: `Cannot build ${node.method_key} request without a group variable.`,
        };
      }

      const groups = [...numericColumnByGroup(dataset, target, groupVariable).entries()];
      if (groups.length < 2) {
        return {
          status: "skipped",
          message: `Cannot build ${node.method_key}; expected at least 2 groups in ${groupVariable}.`,
        };
      }
      const contrastGroups = groupsForContrast(block, groups, resultContract);

      return {
        status: "ready",
        request: {
          group_a: contrastGroups.group_a,
          group_b: contrastGroups.group_b,
          group_a_label: contrastGroups.group_a_label,
          group_b_label: contrastGroups.group_b_label,
          ci_level: ciLevelForContract(resultContract),
          tail: "two_sided",
          result_contract: resultContract,
        } satisfies TwoSampleTTestRequest,
      };
    }
    case "ttest.paired":
    case "wilcoxon.signed_rank": {
      const pair = pairedNumericColumnsForContract(dataset, resultContract, target);
      return {
        status: "ready",
        request: {
          before: pair.before,
          after: pair.after,
          ci_level: ciLevelForContract(resultContract),
          tail: "two_sided",
          result_contract: resultContract,
        } satisfies PairedTTestRequest,
      };
    }
    default:
      return {
        status: "skipped",
        message: `No dataset request builder is available for ${node.method_key}.`,
      };
  }
}

function buildBinaryContrastRequest(
  dataset: DatasetView,
  target: string,
  resultContract: ExecutionResultContract,
  population: string | null | undefined,
): ExecutionRequestBuildResult {
  const comparison = comparisonFromContract(resultContract);
  if (!comparison) {
    return {
      status: "skipped",
      message: "Cannot build binary contrast request without a reference/comparator comparison.",
    };
  }

  const matchedRows = dataset.rows
    .filter((row) => rowMatchesPopulation(row, population))
    .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
    .filter((row) => rowMatchesComparison(row, comparison));
  const successValues = resultContract.binary_success_values ?? [];
  const reference = binaryCounts(matchedRows, comparison.groupVariable, comparison.reference, target, successValues);
  const comparator = binaryCounts(matchedRows, comparison.groupVariable, comparison.comparator, target, successValues);
  const strata = binaryStrataCounts(matchedRows, comparison, target, successValues, resultContract.binary_strata ?? []);
  if (!reference || !comparator) {
    return {
      status: "skipped",
      message: `Cannot build binary contrast request; expected binary ${target} values for ${comparison.reference} and ${comparison.comparator}.`,
    };
  }

  return {
    status: "ready",
    request: {
      reference_success: reference.success,
      reference_total: reference.total,
      comparator_success: comparator.success,
      comparator_total: comparator.total,
      reference_label: comparison.reference,
      comparator_label: comparison.comparator,
      ci_level: ciLevelForContract(resultContract),
      effect: resultContract.binary_effect ?? undefined,
      ci_method: resultContract.binary_ci_method ?? undefined,
      test_method: resultContract.binary_test_method ?? undefined,
      group_ci_method: resultContract.binary_group_ci_method ?? undefined,
      strata,
      result_contract: resultContract,
    } satisfies BinaryContrastRequest,
  };
}

function binaryStrataCounts(
  rows: Array<Record<string, unknown>>,
  comparison: ParsedComparison,
  target: string,
  successValues: string[],
  strataFields: string[],
) {
  if (strataFields.length === 0) {
    return undefined;
  }
  const rowsByStratum = new Map<string, Array<Record<string, unknown>>>();
  for (const row of rows) {
    const levels = strataFields.map((field) => `${field}=${String(row[field] ?? "")}`);
    if (levels.some((level) => level.endsWith("="))) {
      continue;
    }
    const key = levels.join("|");
    rowsByStratum.set(key, [...(rowsByStratum.get(key) ?? []), row]);
  }

  return [...rowsByStratum.entries()]
    .map(([stratumId, stratumRows]) => {
      const reference = binaryCounts(
        stratumRows,
        comparison.groupVariable,
        comparison.reference,
        target,
        successValues,
      );
      const comparator = binaryCounts(
        stratumRows,
        comparison.groupVariable,
        comparison.comparator,
        target,
        successValues,
      );
      if (!reference || !comparator) {
        return null;
      }
      return {
        stratum_id: stratumId,
        levels: strataFields.map((variable) => ({
          variable,
          value: String(stratumRows[0]?.[variable] ?? ""),
        })),
        reference_success: reference.success,
        reference_total: reference.total,
        comparator_success: comparator.success,
        comparator_total: comparator.total,
      };
    })
    .filter((stratum): stratum is NonNullable<typeof stratum> => stratum != null);
}

function binaryCounts(
  rows: Array<Record<string, unknown>>,
  groupVariable: string,
  groupValue: string,
  target: string,
  successValues: string[] = [],
) {
  const successSet = new Set(successValues.map(normalizeBinaryToken).filter(Boolean));
  const values = rows
    .filter((row) => String(row[groupVariable] ?? "") === groupValue)
    .map((row) => binaryValue(row[target], successSet))
    .filter((value): value is number => value != null);
  if (values.length === 0) {
    return null;
  }
  return {
    success: values.filter((value) => value >= 0.5).length,
    total: values.length,
  };
}

function binaryValue(value: unknown, successValues: Set<string>) {
  if (successValues.size > 0) {
    return successValues.has(normalizeBinaryToken(value)) ? 1 : 0;
  }
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  if (typeof value === "boolean") {
    return value ? 1 : 0;
  }
  const normalized = normalizeBinaryToken(value);
  if (["1", "Y", "YES", "TRUE", "RESPONDER", "RESPONSE"].includes(normalized)) {
    return 1;
  }
  if (["0", "N", "NO", "FALSE", "NONRESPONDER", "NON-RESPONDER", "PD"].includes(normalized)) {
    return 0;
  }
  return null;
}

function normalizeBinaryToken(value: unknown) {
  return String(value ?? "").trim().toUpperCase();
}

function pairedNumericColumnsForContract(
  dataset: DatasetView,
  resultContract: ExecutionResultContract,
  fallbackAfterVariable: string,
) {
  const paired = resultContract.paired;
  if (!paired) {
    return pairedNumericColumns(dataset, "BASE", fallbackAfterVariable);
  }

  const matchedRows = dataset.rows
    .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
    .filter((row) => rowMatchesResultDimensions(row, resultContract.dimensions));

  if (paired.value_mode === "long") {
    return pairedLongNumericColumns(
      matchedRows,
      paired.subject_variable,
      paired.value_variable ?? fallbackAfterVariable,
      paired.within_variable,
      paired.reference,
      paired.comparator,
    );
  }

  const beforeVariable = paired.before_variable ?? "BASE";
  const afterVariable = paired.after_variable ?? fallbackAfterVariable;
  const pairs = matchedRows
    .map((row) => ({
      before: row[beforeVariable],
      after: row[afterVariable],
    }))
    .filter(
      (row): row is { before: number; after: number } =>
        typeof row.before === "number" &&
        Number.isFinite(row.before) &&
        typeof row.after === "number" &&
        Number.isFinite(row.after),
    );

  return {
    before: pairs.map((row) => row.before),
    after: pairs.map((row) => row.after),
  };
}

function pairedLongNumericColumns(
  rows: Array<Record<string, unknown>>,
  subjectVariable: string,
  valueVariable: string,
  withinVariable: string | null | undefined,
  reference: string | null | undefined,
  comparator: string | null | undefined,
) {
  if (!withinVariable || !reference || !comparator) {
    return { before: [], after: [] };
  }

  const rowsBySubject = new Map<string, Array<Record<string, unknown>>>();
  for (const row of rows) {
    const subject = row[subjectVariable];
    if (subject == null) {
      continue;
    }
    const key = String(subject);
    rowsBySubject.set(key, [...(rowsBySubject.get(key) ?? []), row]);
  }

  const pairs = [...rowsBySubject.values()]
    .map((subjectRows) => {
      const before = subjectRows.find((row) => String(row[withinVariable] ?? "") === reference);
      const after = subjectRows.find((row) => String(row[withinVariable] ?? "") === comparator);
      return {
        before: before?.[valueVariable],
        after: after?.[valueVariable],
      };
    })
    .filter(
      (row): row is { before: number; after: number } =>
        typeof row.before === "number" &&
        Number.isFinite(row.before) &&
        typeof row.after === "number" &&
        Number.isFinite(row.after),
    );

  return {
    before: pairs.map((row) => row.before),
    after: pairs.map((row) => row.after),
  };
}

function buildTableKmRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  timeVariable: string,
  eventVariable: string | null | undefined,
  resultContract: ExecutionResultContract,
): ExecutionRequestBuildResult {
  if (!eventVariable) {
    return {
      status: "skipped",
      message: "Cannot build survival.km request without an event variable.",
    };
  }

  const dimensionFields = resultContract.dimensions.map((dimension) => dimension.key);
  const comparison = comparisonFromContract(resultContract);
  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .filter((row) => rowMatchesResultDimensions(row, resultContract.dimensions))
        .filter((row) => rowMatchesComparison(row, comparison))
        .map((row) => ({
          time: finiteNumberOrNull(row[timeVariable]),
          event: eventFlag(row[eventVariable]),
          dimensions: resultDimensionsForRow(row, resultContract.dimensions, dimensionFields),
        })),
      risk_table_times: [],
      result_contract: resultContract,
    } satisfies KmRequest,
  };
}

function buildTableLogRankRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  timeVariable: string,
  eventVariable: string | null | undefined,
  resultContract: ExecutionResultContract,
  groupingFields: string[],
  survivalOptions: SurvivalDslOptions,
): ExecutionRequestBuildResult {
  if (!eventVariable) {
    return {
      status: "skipped",
      message: "Cannot build survival.logrank request without an event variable.",
    };
  }

  const groupFields = groupFieldsForLogRank(
    resultContract,
    groupingFields.concat(survivalOptions.strataKeys),
  );
  if (groupFields.length === 0) {
    return {
      status: "skipped",
      message: "Cannot build survival.logrank request without group dimensions.",
    };
  }

  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .filter((row) => rowMatchesComparison(row, comparisonFromContract(resultContract)))
        .map((row) => ({
          time: finiteNumberOrNull(row[timeVariable]),
          event: eventFlag(row[eventVariable]),
          dimensions: survivalDimensionsForRow(row, groupFields, resultContract.dimensions),
        })),
      strata_keys: survivalOptions.strataKeys,
      weight: survivalOptions.weight,
      result_contract: resultContract,
    } satisfies LogRankRequest,
  };
}

function buildTableRmstContrastRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  timeVariable: string,
  eventVariable: string | null | undefined,
  resultContract: ExecutionResultContract,
  groupingFields: string[],
  survivalOptions: SurvivalDslOptions,
): ExecutionRequestBuildResult {
  if (!eventVariable) {
    return {
      status: "skipped",
      message: "Cannot build survival.rmst_contrast request without an event variable.",
    };
  }
  const groupFields = groupFieldsForLogRank(resultContract, groupingFields);
  if (groupFields.length === 0) {
    return {
      status: "skipped",
      message: "Cannot build survival.rmst_contrast request without group dimensions.",
    };
  }
  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .filter((row) => rowMatchesComparison(row, comparisonFromContract(resultContract)))
        .map((row) => ({
          time: finiteNumberOrNull(row[timeVariable]),
          event: eventFlag(row[eventVariable]),
          dimensions: survivalDimensionsForRow(row, groupFields, resultContract.dimensions),
        })),
      tau: survivalOptions.tau,
      time_unit: analysisTimeUnit(dataset.rows, timeVariable),
      reference: resultContract.comparison?.reference ?? null,
      compare: resultContract.comparison ? "all_vs_control" : "pairwise",
      ci_level: ciLevelForContract(resultContract),
      result_contract: resultContract,
    } satisfies RmstContrastRequest,
  };
}

function resultDimensionsForRow(
  row: Record<string, unknown>,
  dimensions: ResultAtomDimension[],
  dimensionFields: string[],
): ResultAtomDimension[] {
  return dimensions.map((dimension) => ({
    key: dimension.key,
    value: row[dimension.key] == null ? dimension.value : String(row[dimension.key]),
  })).filter((dimension) => dimension.value !== "");
}

function survivalDimensionsForRow(
  row: Record<string, unknown>,
  dimensionFields: string[],
  staticDimensions: ResultAtomDimension[],
): ResultAtomDimension[] {
  const byKey = new Map<string, ResultAtomDimension>();
  for (const dimension of staticDimensions) {
    byKey.set(dimension.key, { key: dimension.key, value: dimension.value });
  }
  for (const field of dimensionFields) {
    const rowValue = row[field];
    if (rowValue != null) {
      byKey.set(field, { key: field, value: String(rowValue) });
    }
  }
  return Array.from(byKey.values()).filter((dimension) => dimension.value !== "");
}

function rowMatchesResultDimensions(row: Record<string, unknown>, dimensions: ResultAtomDimension[]) {
  return dimensions.every((dimension) => row[dimension.key] == null || String(row[dimension.key]) === dimension.value);
}

type ParsedComparison = {
  groupVariable: string;
  comparator: string;
  reference: string;
};

function comparisonFromContract(resultContract: ExecutionResultContract): ParsedComparison | null {
  if (resultContract.comparison) {
    return {
      groupVariable: resultContract.comparison.group_variable,
      comparator: resultContract.comparison.comparator,
      reference: resultContract.comparison.reference,
    };
  }
  const comparisonId = resultContract.dimensions.find((dimension) => dimension.key === "comparison_id")?.value;
  if (!comparisonId) {
    return null;
  }
  const match = comparisonId.match(/^comparison:([^:]+):([^:]+)_vs_([^:]+)/);
  if (!match) {
    return null;
  }
  return {
    groupVariable: match[1],
    comparator: match[2].replace(/_/g, " "),
    reference: match[3].replace(/_/g, " "),
  };
}

function rowMatchesComparison(row: Record<string, unknown>, comparison: ParsedComparison | null) {
  if (!comparison) {
    return true;
  }
  const value = row[comparison.groupVariable];
  return value != null && [comparison.comparator, comparison.reference].includes(String(value));
}

function groupFieldsForLogRank(resultContract: ExecutionResultContract, groupingFields: string[]): string[] {
  const filterVariables = new Set((resultContract.filters ?? []).map((filter) => filter.variable));
  return Array.from(
    new Set(
      groupingFields
        .concat(resultContract.model_design?.predictors.map((predictor) => predictor.variable) ?? [])
        .concat(resultContract.dimensions.map((dimension) => dimension.key)),
    ),
  ).filter((field) => !filterVariables.has(field));
}

type SurvivalDslOptions = {
  strataKeys: string[];
  ties: "efron" | "breslow";
  clusterKey: string | null;
  weight: { rho: number; gamma: number };
  tau: number | null;
};

function survivalOptionsFromDocument(
  document: Extract<CompiledBlock, { kind: "table" }>["result"]["document"],
): SurvivalDslOptions {
  const rawLines = document.statements.flatMap((statement) => statement.raw_lines ?? []);
  return {
    strataKeys: rawCommandValue(rawLines, "strata")
      .split(/[,+]/)
      .map((value) => value.trim())
      .filter(Boolean),
    ties: parseCoxTies(rawCommandValue(rawLines, "ties")),
    clusterKey: firstDslWordOrNull(rawCommandValue(rawLines, "cluster")),
    weight: parseLogRankWeight(rawCommandValue(rawLines, "weight")),
    tau: finiteDslNumberOrNull(rawCommandValue(rawLines, "tau")),
  };
}

function rawCommandValue(rawLines: string[], command: string) {
  const line = rawLines
    .map((item) => item.trim())
    .find((item) => item === command || item.startsWith(`${command} `));
  return line?.replace(new RegExp(`^${command}\\s*`), "").trim() ?? "";
}

function parseLogRankWeight(value: string): { rho: number; gamma: number } {
  if (!value.trim()) {
    return { rho: 0, gamma: 0 };
  }
  const lower = value.toLowerCase();
  if (lower === "early" || lower === "fh(1,0)") {
    return { rho: 1, gamma: 0 };
  }
  if (lower === "late" || lower === "fh(0,1)") {
    return { rho: 0, gamma: 1 };
  }
  const rho = namedNumber(value, "rho") ?? tupleNumber(value, 0) ?? 0;
  const gamma = namedNumber(value, "gamma") ?? tupleNumber(value, 1) ?? 0;
  return { rho, gamma };
}

function parseCoxTies(value: string): "efron" | "breslow" {
  const normalized = value.trim().toLowerCase();
  return normalized === "breslow" ? "breslow" : "efron";
}

function firstDslWordOrNull(value: string): string | null {
  const first = value.trim().split(/[,\s]+/).filter(Boolean)[0];
  return first ?? null;
}

function namedNumber(value: string, key: string): number | null {
  const match = value.match(new RegExp(`${key}\\s*=\\s*(-?\\d+(?:\\.\\d+)?)`, "i"));
  return match ? Number(match[1]) : null;
}

function tupleNumber(value: string, index: number): number | null {
  const match = value.match(/fh\s*\(\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\)/i);
  return match ? Number(match[index + 1]) : null;
}

function finiteDslNumberOrNull(value: string): number | null {
  const parsed = Number(value.trim());
  return Number.isFinite(parsed) ? parsed : null;
}

function buildTableCoxFitRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  eventVariable: string | null | undefined,
  resultContract: ExecutionResultContract,
  survivalOptions: SurvivalDslOptions,
): ExecutionRequestBuildResult {
  const design = resultContract.model_design;
  if (!design || !eventVariable) {
    return {
      status: "skipped",
      message: "Cannot build cox_ph.fit request without Rust model_design contract and event variable.",
    };
  }
  const encodedPredictors = encodedLinearPredictors(design);

  return {
    status: "ready",
    request: {
      time: design.response,
      event: eventVariable,
      predictors: encodedPredictors.map((predictor) => predictor.term),
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .map((row) => ({
          time: finiteNumberOrNull(row[design.response]),
          event: eventFlag(row[eventVariable]),
          predictors: encodedPredictors.map((predictor) => predictor.value(row)),
          strata: survivalDimensionsForRow(row, survivalOptions.strataKeys, []),
          cluster: survivalOptions.clusterKey ? stringOrNull(row[survivalOptions.clusterKey]) : null,
        })),
      ties: survivalOptions.ties,
      strata_keys: survivalOptions.strataKeys,
      cluster_key: survivalOptions.clusterKey,
      ci_level: ciLevelForContract(resultContract),
      result_contract: {
        ...resultContract,
        metrics: Array.from(new Set([...resultContract.metrics, "ph_test"])),
      },
    } satisfies CoxPhFitRequest,
  };
}

function buildTableRmstRegressionRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  eventVariable: string | null | undefined,
  resultContract: ExecutionResultContract,
  survivalOptions: SurvivalDslOptions,
): ExecutionRequestBuildResult {
  const design = resultContract.model_design;
  if (!design || !eventVariable) {
    return {
      status: "skipped",
      message: "Cannot build rmst.regression.fit request without Rust model_design contract and event variable.",
    };
  }
  const encodedPredictors = encodedLinearPredictors(design);

  return {
    status: "ready",
    request: {
      time: design.response,
      event: eventVariable,
      predictors: encodedPredictors.map((predictor) => predictor.term),
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .map((row) => ({
          time: finiteNumberOrNull(row[design.response]),
          event: eventFlag(row[eventVariable]),
          predictors: encodedPredictors.map((predictor) => predictor.value(row)),
      })),
      tau: survivalOptions.tau,
      time_unit: analysisTimeUnit(dataset.rows, design.response),
      ci_level: ciLevelForContract(resultContract),
      result_contract: resultContract,
    } satisfies RmstRegressionFitRequest,
  };
}

function analysisTimeUnit(rows: Array<Record<string, unknown>>, timeVariable: string): string | null {
  const unitVariable = `${timeVariable}U`;
  const value = rows.map((row) => row[unitVariable]).find((candidate) => stringOrNull(candidate) != null);
  return stringOrNull(value);
}

function buildBaselineSummaryRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  resultContract: ReturnType<typeof resultContractForNode>,
): ExecutionRequestBuildResult {
  const baselineRowId = resultContract.dimensions.find((dimension) => dimension.key === "baseline_row_id")?.value;
  const groupDimension = resultContract.dimensions.find((dimension) => dimension.key !== "baseline_row_id");
  if (!baselineRowId) {
    return {
      status: "skipped",
      message: "Cannot build summary.baseline request without baseline_row_id dimension.",
    };
  }
  const variable = baselineRowId.split(":")[0];
  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .map((row) => {
          const value = row[variable];
          return {
            variable,
            group: groupDimension?.key ? String(row[groupDimension.key] ?? "Overall") : "Overall",
            value_number: finiteNumberOrNull(value),
            value_text: value == null ? null : String(value),
          };
        }),
      result_contract: resultContract,
    } satisfies BaselineSummaryRequest,
  };
}

function buildSummaryCompareRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  resultContract: ReturnType<typeof resultContractForNode>,
  datasetName: string | null | undefined,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const baselineRowId = resultContract.dimensions.find((dimension) => dimension.key === "baseline_row_id")?.value;
  if (!baselineRowId) {
    return {
      status: "skipped",
      message: "Cannot build summary.compare request without baseline_row_id dimension.",
    };
  }

  const [variable, rowKind] = baselineRowId.split(":");
  const profile = registry.profiles().find((candidate) => candidate.dataset_name === datasetName);
  const variableProfile = profile?.variables.find((candidate) => candidate.name === variable);
  const groupVariable = baselineGroupVariable(profile, resultContract);
  if (!groupVariable) {
    return {
      status: "skipped",
      message: "Cannot build summary.compare request without a treatment/group variable.",
    };
  }
  const groupProfile = profile?.variables.find((candidate) => candidate.name === groupVariable);
  const groupLevels = groupProfile?.levels.map((level) => level.value) ?? distinctStringValues(dataset.rows, groupVariable);
  const levels = variableProfile?.levels.map((level) => level.value) ?? distinctStringValues(dataset.rows, variable);
  const primaryRow = rowKind === "variable";

  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
        .map((row) => {
          const value = row[variable];
          return {
            variable,
            group: String(row[groupVariable] ?? ""),
            value_number: finiteNumberOrNull(value),
            value_text: value == null ? null : String(value),
          };
        }),
      variable,
      value_type: variableProfile?.value_type ?? "unknown",
      group_levels: groupLevels,
      levels,
      primary_row: primaryRow,
      result_contract: resultContract,
    } satisfies SummaryCompareRequest,
  };
}

function baselineGroupVariable(profile: DatasetProfile | undefined, resultContract: ExecutionResultContract): string | null {
  const dimensionKeys = new Set(resultContract.dimensions.map((dimension) => dimension.key));
  const treatment = profile?.variables.find((variable) => variable.role === "treatment")?.name;
  if (treatment) {
    return treatment;
  }
  return profile?.variables.find((variable) => variable.levels.length > 0 && !dimensionKeys.has(variable.name))?.name ?? null;
}

function distinctStringValues(rows: Array<Record<string, unknown>>, variable: string): string[] {
  return Array.from(
    new Set(rows.map((row) => row[variable]).filter((value) => value != null).map(String)),
  );
}

function buildModelFitRequest(
  methodKey: string,
  dataset: { rows: Array<Record<string, unknown>> },
  resultContract: ExecutionResultContract,
): ExecutionRequestBuildResult {
  const design = resultContract.model_design;
  if (!design) {
    return {
      status: "skipped",
      message: `Cannot build ${methodKey} request without Rust model_design contract.`,
    };
  }
  const encodedPredictors = encodedLinearPredictors(design);
  const filteredRows = dataset.rows.filter((row) => rowMatchesFilters(row, resultContract.filters ?? []));
  const lsmeans = linearLsMeanRequests(resultContract, design, encodedPredictors, filteredRows);
  const marginalStandardizations =
    methodKey === "logistic.fit"
      ? logisticMarginalStandardizations(resultContract, design, encodedPredictors, filteredRows)
      : [];

  return {
    status: "ready",
    request: {
      response: design.response,
      predictors: encodedPredictors.map((predictor) => predictor.term),
      observations: filteredRows.map((row) => ({
        response:
          methodKey === "logistic.fit" && (resultContract.binary_success_values ?? []).length > 0
            ? binaryValue(row[design.response], new Set((resultContract.binary_success_values ?? []).map(normalizeBinaryToken)))
            : finiteNumberOrNull(row[design.response]),
        predictors: encodedPredictors.map((predictor) => predictor.value(row)),
      })),
      intercept: design.intercept,
      ci_level: ciLevelForContract(resultContract),
      marginal_standardizations: marginalStandardizations,
      result_contract: { ...resultContract, lsmeans },
    } satisfies LinearModelFitRequest,
  };
}

function buildMmrmFitRequest(
  dataset: { rows: Array<Record<string, unknown>> },
  resultContract: ExecutionResultContract,
): ExecutionRequestBuildResult {
  const design = resultContract.mmrm_design;
  if (!design) {
    return {
      status: "skipped",
      message: "Cannot build mmrm.fit request without Rust mmrm_design contract.",
    };
  }

  const filteredRows = dataset.rows.filter((row) => rowMatchesFilters(row, resultContract.filters ?? []));
  const lsmeans = mmrmLsMeanRequests(resultContract, design, filteredRows);

  return {
    status: "ready",
    request: {
      response: design.response,
      subject: design.subject,
      visit: design.visit,
      terms: design.terms,
      fixed_effects: design.fixed_effects.map((predictor) => predictor.variable),
      observations: filteredRows.map((row) => ({
        response: finiteNumberOrNull(row[design.response]),
        subject: stringOrNull(row[design.subject]),
        visit: stringOrNull(row[design.visit]),
        predictors: design.fixed_effects.map((predictor) =>
          predictor.kind === "continuous"
            ? { kind: "numeric" as const, value: finiteNumberOrNull(row[predictor.variable]) }
            : { kind: "categorical" as const, value: stringOrNull(row[predictor.variable]) },
        ),
      })),
      covariance: mmrmCovarianceOrNull(design.covariance),
      reml: design.reml ?? true,
      ci_level: ciLevelForContract(resultContract),
      result_contract: { ...resultContract, lsmeans },
    } satisfies MmrmFitRequest,
  };
}

function buildFigureModelFitRequest(
  methodKey: "lm.fit" | "logistic.fit",
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }

  const parsed = parseModelFormula(spec.model_formula);
  if (!parsed) {
    return {
      status: "skipped",
      message: `Cannot build ${methodKey} request without a model formula.`,
    };
  }

  const profile = registry.profiles().find((candidate) => candidate.dataset_name === canonical.dataset);
  const encodedPredictors = encodedPredictorsForFormula(parsed, profile);
  const isAdjustedMean = isAdjustedMeanFigureStat(spec.stat);
  const metrics = isAdjustedMean
    ? figureAdjustedMeanMetrics(spec.y, spec.layers)
    : figureModelMetrics(methodKey, spec.y, spec.layers);
  const modelDesign: ModelDesignContract = {
    contract_version: "model_design.v1",
    response: parsed.response,
    intercept: true,
    coding: {
      scheme: "treatment",
      intercept: true,
      reference_source: "profile_order",
    },
    predictors: parsed.mainPredictors.map((variable) => modelPredictorForVariable(variable, profile)),
  };
  modelDesign.term_order = [
    "Intercept",
    ...modelDesign.predictors.flatMap((predictor) => predictor.terms.map((term) => term.term)),
  ];
  const filteredRows = dataset.rows.filter((row) =>
    rowMatchesFilters(row, [
      ...(canonical.population ? [{ variable: canonical.population, operator: "eq" as const, value: "Y" }] : []),
      ...(spec.filters ?? []),
    ]),
  );
  const lsmeanRequests =
    isAdjustedMean && spec.x
      ? figureAdjustedMeanRequests(spec.x, profile, filteredRows)
      : [];
  const resultContract: ExecutionResultContract = {
    semantic_unit_id: `${canonical.figure_id}:model`,
    metrics,
    dimensions: [],
    filters: [
      ...(canonical.population ? [{ variable: canonical.population, operator: "eq" as const, value: "Y" }] : []),
      ...(spec.filters ?? []),
    ],
    model_design: modelDesign,
    lsmeans: lsmeanRequests,
  };
  const lsmeans = linearLsMeanRequests(resultContract, modelDesign, encodedPredictors, filteredRows);

  return {
    status: "ready",
    request: {
      response: parsed.response,
      predictors: encodedPredictors.map((predictor) => predictor.term),
      observations: filteredRows.map((row) => ({
        response: finiteNumberOrNull(row[parsed.response]),
        predictors: encodedPredictors.map((predictor) => predictor.value(row)),
      })),
      intercept: true,
      ci_level: ciLevelForContract(resultContract),
      result_contract: { ...resultContract, lsmeans },
    } satisfies LinearModelFitRequest,
  };
}

function buildFigureCoxFitRequest(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }
  const parsed = parseModelFormula(spec.model_formula);
  if (!parsed || !spec.event) {
    return {
      status: "skipped",
      message: "Cannot build cox_ph.fit request without model formula and event mapping.",
    };
  }

  const profile = registry.profiles().find((candidate) => candidate.dataset_name === canonical.dataset);
  const encodedPredictors = parsed.predictors
    .map((variable) => modelPredictorForVariable(variable, profile))
    .flatMap((predictor) => encodedLinearPredictors({ response: parsed.response, intercept: false, predictors: [predictor] }));
  const filters = [
    ...(canonical.population ? [{ variable: canonical.population, operator: "eq" as const, value: "Y" }] : []),
    ...(spec.filters ?? []),
  ];
  const pointMetric = spec.y ?? "hazard_ratio";
  const intervalMetric =
    spec.layers.find((layer) => layer.geom === "errorbar" && layer.stat)?.stat ??
    (pointMetric === "hazard_ratio" ? "hazard_ratio_ci95" : "ci95");

  return {
    status: "ready",
    request: {
      time: parsed.response,
      event: spec.event,
      predictors: encodedPredictors.map((predictor) => predictor.term),
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, filters))
        .map((row) => ({
          time: finiteNumberOrNull(row[parsed.response]),
          event: eventFlag(row[spec.event as string]),
          predictors: encodedPredictors.map((predictor) => predictor.value(row)),
        })),
      ci_level: 0.95,
      result_contract: {
        semantic_unit_id: `${canonical.figure_id}:cox`,
        metrics: [...new Set([pointMetric, intervalMetric, "p_value"])],
        dimensions: [],
        filters,
      },
    } satisfies CoxPhFitRequest,
  };
}

function buildFigureKmRequest(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }
  if (!spec.x || !spec.event) {
    return {
      status: "skipped",
      message: "Cannot build survival.km request without time x mapping and event mapping.",
    };
  }
  const filters = [
    ...(canonical.population ? [{ variable: canonical.population, operator: "eq" as const, value: "Y" }] : []),
    ...(spec.filters ?? []),
  ];
  const strataFields = [spec.series ?? spec.color].filter((field): field is string => Boolean(field));
  const resultContract: ExecutionResultContract = {
    semantic_unit_id: `${canonical.figure_id}:km`,
    metrics: ["survival", "censor"],
    dimensions: [],
    filters,
  };

  return {
    status: "ready",
    request: {
      observations: dataset.rows
        .filter((row) => rowMatchesFilters(row, filters))
        .map((row) => ({
          time: finiteNumberOrNull(row[spec.x as string]),
          event: eventFlag(row[spec.event as string]),
          dimensions: strataFields
            .filter((field) => row[field] != null)
            .map((field) => ({ key: field, value: String(row[field]) })),
        })),
      risk_table_times: riskTableTimes(spec.panels),
      result_contract: resultContract,
    } satisfies KmRequest,
  };
}

function riskTableTimes(panels: Array<{ kind: string; times: string[] }> | undefined) {
  return (
    panels
      ?.find((panel) => panel.kind === "risk_table")
      ?.times.map((value) => Number(value))
      .filter((value) => Number.isFinite(value)) ?? []
  );
}

type EncodedLinearPredictor = {
  term: string;
  value(row: Record<string, unknown>): number | null;
};

function encodedLinearPredictors(design: ModelDesignContract): EncodedLinearPredictor[] {
  const encoded = design.predictors.flatMap((predictor) => {
    switch (predictor.kind) {
      case "continuous":
        return predictor.terms.map((term) => encodedTermPredictor(term));
      case "categorical":
        return predictor.terms.map((term) => encodedCategoricalPredictor(term));
    }
  });
  const termOrder = (design.term_order ?? []).filter((term) => term !== "Intercept");
  if (termOrder.length === 0) {
    return encoded;
  }
  const byTerm = new Map(encoded.map((predictor) => [predictor.term, predictor]));
  const ordered = termOrder.flatMap((term) => {
    const predictor = byTerm.get(term);
    return predictor ? [predictor] : [];
  });
  const orderedTerms = new Set(ordered.map((predictor) => predictor.term));
  return [...ordered, ...encoded.filter((predictor) => !orderedTerms.has(predictor.term))];
}

function encodedPredictorsForFormula(
  formula: NonNullable<ReturnType<typeof parseModelFormula>>,
  profile: DatasetProfile | undefined,
): EncodedLinearPredictor[] {
  const mainPredictors = formula.mainPredictors.flatMap((variable) =>
    encodedLinearPredictors({
      response: formula.response,
      intercept: false,
      predictors: [modelPredictorForVariable(variable, profile)],
    }),
  );
  const interactionPredictors = formula.interactions.flatMap((interaction) =>
    encodedInteractionPredictors(interaction, formula.response, profile),
  );
  const seen = new Set<string>();
  return [...mainPredictors, ...interactionPredictors].filter((predictor) => {
    if (seen.has(predictor.term)) {
      return false;
    }
    seen.add(predictor.term);
    return true;
  });
}

function encodedInteractionPredictors(
  variables: string[],
  response: string,
  profile: DatasetProfile | undefined,
): EncodedLinearPredictor[] {
  const encodedByVariable = variables.map((variable) =>
    encodedLinearPredictors({
      response,
      intercept: false,
      predictors: [modelPredictorForVariable(variable, profile)],
    }),
  );
  if (encodedByVariable.some((terms) => terms.length === 0)) {
    return [];
  }
  return cartesianPredictors(encodedByVariable).map((terms) => ({
    term: terms.map((term) => term.term).join(":"),
    value(row) {
      let product = 1;
      for (const term of terms) {
        const value = term.value(row);
        if (value == null) {
          return null;
        }
        product *= value;
      }
      return product;
    },
  }));
}

function cartesianPredictors(groups: EncodedLinearPredictor[][]): EncodedLinearPredictor[][] {
  return groups.reduce<EncodedLinearPredictor[][]>(
    (accumulator, group) => accumulator.flatMap((prefix) => group.map((term) => [...prefix, term])),
    [[]],
  );
}

function encodedContinuousPredictor(term: ModelTermContract): EncodedLinearPredictor {
  return {
    term: term.term,
    value: (row: Record<string, unknown>) => finiteNumberOrNull(row[term.variable]),
  };
}

function encodedTermPredictor(term: ModelTermContract): EncodedLinearPredictor {
  if (term.factors && term.factors.length > 0) {
    return {
      term: term.term,
      value(row) {
        let product = 1;
        for (const factor of term.factors ?? []) {
          const value = encodedModelTermFactorValue(row, factor);
          if (value == null) {
            return null;
          }
          product *= value;
        }
        return product;
      },
    };
  }
  if (!term.term.includes(":")) {
    return encodedContinuousPredictor(term);
  }
  const parts = term.term.split(":").map((part) => part.trim()).filter(Boolean);
  return {
    term: term.term,
    value(row) {
      let product = 1;
      for (const part of parts) {
        const value = encodedFormulaTermValue(row, part);
        if (value == null) {
          return null;
        }
        product *= value;
      }
      return product;
    },
  };
}

function encodedFormulaTermValue(row: Record<string, unknown>, term: string): number | null {
  const categorical = term.match(/^([^=]+)=(.+)$/);
  if (categorical) {
    const variable = categorical[1].trim();
    const level = categorical[2].trim();
    const value = row[variable];
    return value == null ? null : String(value) === level ? 1 : 0;
  }
  return finiteNumberOrNull(row[term]);
}

function encodedModelTermFactorValue(
  row: Record<string, unknown>,
  factor: NonNullable<ModelTermContract["factors"]>[number],
): number | null {
  if (factor.kind === "categorical") {
    const value = row[factor.variable];
    return value == null || factor.level == null ? null : String(value) === factor.level ? 1 : 0;
  }
  return finiteNumberOrNull(row[factor.variable]);
}

function encodedCategoricalPredictor(term: ModelTermContract): EncodedLinearPredictor {
  if (term.factors && term.factors.length > 0) {
    return encodedTermPredictor(term);
  }
  return {
    term: term.term,
    value(row) {
      const value = row[term.variable];
      if (value == null || term.level == null) {
        return null;
      }
      return String(value) === term.level ? 1 : 0;
    },
  };
}

function linearLsMeanRequests(
  resultContract: ExecutionResultContract,
  design: ModelDesignContract,
  encodedPredictors: EncodedLinearPredictor[],
  rows: Array<Record<string, unknown>>,
) {
  return (resultContract.lsmeans ?? []).map((request) => {
    const at = request.at ?? [];
    const referenceAt = request.reference_at ?? [];
    if (referenceAt.length > 0) {
      const comparatorRow = representativeModelRow(at, design.predictors, rows);
      const referenceRow = representativeModelRow(referenceAt, design.predictors, rows);
      const covariateAt = resolvedCovariateAt(request.covariate_at, at, design.predictors, rows, comparatorRow);
      const comparatorDesignRow = [
        ...(design.intercept ? [1] : []),
        ...encodedPredictors.map((predictor) => predictor.value(comparatorRow) ?? 0),
      ];
      const referenceDesignRow = [
        ...(design.intercept ? [1] : []),
        ...encodedPredictors.map((predictor) => predictor.value(referenceRow) ?? 0),
      ];
      return {
        ...request,
        sample_size: countRowsAt(rows, at),
        covariate_at: covariateAt,
        provenance_refs: [designRowProvenanceId(request.lsmean_id)],
        design_row_provenance: designRowProvenance(request, "contrast", encodedPredictors, covariateAt),
        design_row: comparatorDesignRow.map((value, index) => value - referenceDesignRow[index]),
      };
    }
    const row = representativeModelRow(at, design.predictors, rows);
    const covariateAt = resolvedCovariateAt(request.covariate_at, at, design.predictors, rows, row);
    return {
      ...request,
      sample_size: countRowsAt(rows, at),
      covariate_at: covariateAt,
      provenance_refs: [designRowProvenanceId(request.lsmean_id)],
      design_row_provenance: designRowProvenance(request, "lsmean", encodedPredictors, covariateAt),
      design_row: [
        ...(design.intercept ? [1] : []),
        ...encodedPredictors.map((predictor) => predictor.value(row) ?? 0),
      ],
    };
  });
}

function logisticMarginalStandardizations(
  resultContract: ExecutionResultContract,
  design: ModelDesignContract,
  encodedPredictors: EncodedLinearPredictor[],
  rows: Array<Record<string, unknown>>,
) {
  const comparison = resultContract.comparison;
  const effect = resultContract.binary_effect;
  if (
    !comparison ||
    resultContract.binary_standardization?.toLowerCase() !== "marginal" ||
    (effect !== "risk_difference" && effect !== "risk_ratio")
  ) {
    return [];
  }
  const marginalEffect: "risk_difference" | "risk_ratio" = effect;

  return [
    {
      standardization_id: comparison.comparison_id,
      effect: marginalEffect,
      reference_rows: rows.map((row) =>
        logisticStandardizationDesignRow(row, comparison.group_variable, comparison.reference, design, encodedPredictors),
      ),
      comparator_rows: rows.map((row) =>
        logisticStandardizationDesignRow(
          row,
          comparison.group_variable,
          comparison.comparator,
          design,
          encodedPredictors,
        ),
      ),
      dimensions: resultContract.dimensions,
    },
  ];
}

function logisticStandardizationDesignRow(
  row: Record<string, unknown>,
  treatmentVariable: string,
  treatmentValue: string,
  design: ModelDesignContract,
  encodedPredictors: EncodedLinearPredictor[],
) {
  const scenario = { ...row, [treatmentVariable]: treatmentValue };
  return [
    ...(design.intercept ? [1] : []),
    ...encodedPredictors.map((predictor) => predictor.value(scenario) ?? 0),
  ];
}

function mmrmLsMeanRequests(
  resultContract: ExecutionResultContract,
  design: NonNullable<ExecutionResultContract["mmrm_design"]>,
  rows: Array<Record<string, unknown>>,
) {
  const designTerms = mmrmDesignTerms(design, rows);
  return (resultContract.lsmeans ?? []).map((request) => {
    const atValues = request.at ?? [];
    const referenceAt = request.reference_at ?? [];
    if (referenceAt.length > 0) {
      const comparatorRow = representativeModelRow(atValues, design.fixed_effects, rows);
      const referenceRow = representativeModelRow(referenceAt, design.fixed_effects, rows);
      for (const at of atValues) {
        comparatorRow[at.variable] = at.value;
      }
      for (const at of referenceAt) {
        referenceRow[at.variable] = at.value;
      }
      const comparatorDesignRow = designTerms.map((term) => designTermValue(term, comparatorRow));
      const referenceDesignRow = designTerms.map((term) => designTermValue(term, referenceRow));
      const covariateAt = resolvedCovariateAt(request.covariate_at, atValues, design.fixed_effects, rows, comparatorRow);
      return {
        ...request,
        sample_size: countRowsAt(rows, atValues),
        covariate_at: covariateAt,
        provenance_refs: [designRowProvenanceId(request.lsmean_id)],
        design_row_provenance: designRowProvenanceFromTerms(request, "contrast", designTerms, covariateAt),
        design_row: comparatorDesignRow.map((value, index) => value - referenceDesignRow[index]),
      };
    }
    const row = representativeModelRow(atValues, design.fixed_effects, rows);
    for (const at of atValues) {
      row[at.variable] = at.value;
    }
    const covariateAt = resolvedCovariateAt(request.covariate_at, atValues, design.fixed_effects, rows, row);
    return {
      ...request,
      sample_size: countRowsAt(rows, atValues),
      covariate_at: covariateAt,
      provenance_refs: [designRowProvenanceId(request.lsmean_id)],
      design_row_provenance: designRowProvenanceFromTerms(request, "lsmean", designTerms, covariateAt),
      design_row: designTerms.map((term) => designTermValue(term, row)),
    };
  });
}

function countRowsAt(rows: Array<Record<string, unknown>>, at: Array<{ variable: string; value: string }>): number {
  if (at.length === 0) {
    return rows.length;
  }
  return rows.filter((row) => at.every((value) => String(row[value.variable] ?? "") === value.value)).length;
}

function representativeModelRow(
  at: Array<{ variable: string; value: string }>,
  predictors: ModelDesignContract["predictors"],
  rows: Array<Record<string, unknown>>,
) {
  const row: Record<string, unknown> = {};
  for (const predictor of predictors) {
    if (predictor.kind === "continuous") {
      row[predictor.variable] = meanForVariable(rows, predictor.variable);
    } else {
      row[predictor.variable] =
        predictor.reference_level ?? predictor.levels[0] ?? firstStringValue(rows, predictor.variable);
    }
  }
  for (const value of at) {
    row[value.variable] = value.value;
  }
  return row;
}

function resolvedCovariateAt(
  requested: LsMeanCovariateAtContract[] | undefined,
  at: Array<{ variable: string; value: string }>,
  predictors: ModelDesignContract["predictors"],
  rows: Array<Record<string, unknown>>,
  row: Record<string, unknown>,
): LsMeanCovariateAtContract[] {
  const requestedByVariable = new Map((requested ?? []).map((item) => [item.variable, item]));
  const fixedVariables = new Set(at.map((item) => item.variable));
  return predictors
    .filter((predictor) => !predictor.variable.includes(":"))
    .filter((predictor) => !fixedVariables.has(predictor.variable))
    .map((predictor) => {
      const existing = requestedByVariable.get(predictor.variable);
      const strategy =
        existing?.strategy ?? (predictor.kind === "continuous" ? "mean" : "reference");
      return {
        variable: predictor.variable,
        strategy,
        value: lsmeanCovariateAtValue(strategy, predictor, rows, row),
        source: existing?.source ?? "execution_resolved",
      };
    });
}

function designRowProvenanceId(lsmeanId: string): string {
  return `design_row:${lsmeanId}`;
}

function designRowProvenance(
  request: LsMeanRequestContract,
  rowKind: "lsmean" | "contrast",
  encodedPredictors: EncodedLinearPredictor[],
  covariateAt: LsMeanCovariateAtContract[],
): NonNullable<LsMeanRequestContract["design_row_provenance"]> {
  return designRowProvenanceFromTerms(
    request,
    rowKind,
    encodedPredictors.map((predictor) => predictor.term),
    covariateAt,
  );
}

function designRowProvenanceFromTerms(
  request: LsMeanRequestContract,
  rowKind: "lsmean" | "contrast",
  terms: string[],
  covariateAt: LsMeanCovariateAtContract[],
): NonNullable<LsMeanRequestContract["design_row_provenance"]> {
  return {
    provenance_id: designRowProvenanceId(request.lsmean_id),
    row_kind: rowKind,
    terms,
    at: request.at ?? [],
    reference_at: request.reference_at ?? [],
    covariate_at: covariateAt,
  };
}

function lsmeanCovariateAtValue(
  strategy: LsMeanCovariateAtContract["strategy"],
  predictor: ModelPredictorContract,
  rows: Array<Record<string, unknown>>,
  row: Record<string, unknown>,
) {
  if (strategy === "observed_marginal") {
    return null;
  }
  if (strategy === "mean") {
    const value = finiteNumberOrNull(row[predictor.variable]) ?? meanForVariable(rows, predictor.variable);
    return Number.isFinite(value) ? String(value) : null;
  }
  if (strategy === "reference") {
    return String(
      row[predictor.variable] ??
        predictor.reference_level ??
        predictor.levels[0] ??
        firstStringValue(rows, predictor.variable),
    );
  }
  return row[predictor.variable] == null ? null : String(row[predictor.variable]);
}

function mmrmDesignTerms(
  design: NonNullable<ExecutionResultContract["mmrm_design"]>,
  rows: Array<Record<string, unknown>>,
) {
  const terms = ["Intercept"];
  const visitLevels = distinctStringValues(rows, design.visit);
  for (const modelTerm of design.terms) {
    if (modelTerm.includes(":")) {
      const parts = modelTerm.split(":").map((part) => part.trim()).filter(Boolean);
      const expanded = parts.map((part) => mmrmMainEffectTerms(part, design, visitLevels));
      for (const combo of cartesianStrings(expanded)) {
        terms.push(combo.join(":"));
      }
    } else {
      terms.push(...mmrmMainEffectTerms(modelTerm, design, visitLevels));
    }
  }
  return [...new Set(terms)];
}

function mmrmMainEffectTerms(
  variable: string,
  design: NonNullable<ExecutionResultContract["mmrm_design"]>,
  visitLevels: string[],
) {
  if (variable === design.visit) {
    return visitLevels.slice(1).map((level) => `${variable}=${level}`);
  }
  const predictor = design.fixed_effects.find((candidate) => candidate.variable === variable);
  if (!predictor) {
    return [];
  }
  if (predictor.kind === "continuous") {
    return [variable];
  }
  return predictor.levels.slice(1).map((level) => `${variable}=${level}`);
}

function cartesianStrings(groups: string[][]): string[][] {
  return groups.reduce<string[][]>(
    (accumulator, group) => accumulator.flatMap((prefix) => group.map((term) => [...prefix, term])),
    [[]],
  );
}

function designTermValue(term: string, row: Record<string, unknown>): number {
  if (term === "Intercept") {
    return 1;
  }
  if (term.includes(":")) {
    return term
      .split(":")
      .map((part) => designTermValue(part, row))
      .reduce((product, value) => product * value, 1);
  }
  const [variable, level] = term.split("=");
  if (level == null) {
    return finiteNumberOrNull(row[variable]) ?? 0;
  }
  return String(row[variable]) === level ? 1 : 0;
}

function meanForVariable(rows: Array<Record<string, unknown>>, variable: string) {
  const values = rows.map((row) => finiteNumberOrNull(row[variable])).filter((value): value is number => value != null);
  return values.length > 0 ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;
}

function firstStringValue(rows: Array<Record<string, unknown>>, variable: string) {
  return rows.find((row) => row[variable] != null)?.[variable]?.toString() ?? "";
}

function parseModelFormula(formula: string | null | undefined) {
  if (!formula) {
    return null;
  }
  const [responsePart, predictorPart] = formula.split("~").map((part) => part.trim());
  if (!responsePart || !predictorPart) {
    return null;
  }
  const terms = predictorPart
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean);
  if (terms.length === 0) {
    return null;
  }
  const mainPredictors: string[] = [];
  const interactions: string[][] = [];
  for (const term of terms) {
    if (term.includes("*")) {
      const variables = term.split("*").map((part) => part.trim()).filter(Boolean);
      for (const variable of variables) {
        mainPredictors.push(variable);
      }
      if (variables.length > 1) {
        interactions.push(variables);
      }
    } else if (term.includes(":")) {
      const variables = term.split(":").map((part) => part.trim()).filter(Boolean);
      if (variables.length > 1) {
        interactions.push(variables);
      }
    } else {
      mainPredictors.push(term);
    }
  }
  return {
    response: responsePart,
    predictors: [...new Set([...mainPredictors, ...interactions.map((interaction) => interaction.join(":"))])],
    mainPredictors: [...new Set(mainPredictors)],
    interactions,
  };
}

function figureModelMetrics(
  methodKey: "lm.fit" | "logistic.fit",
  y: string | undefined,
  layers: Array<{ geom: string; stat?: string }>,
) {
  const pointMetric = y ?? (methodKey === "logistic.fit" ? "odds_ratio" : "estimate");
  const intervalMetric =
    layers.find((layer) => layer.geom === "errorbar" && layer.stat)?.stat ??
    (pointMetric === "odds_ratio" ? "odds_ratio_ci95" : "ci95");
  return [...new Set([pointMetric, intervalMetric, "p_value", "p_interaction"])];
}

function isAdjustedMeanFigureStat(stat: string | null | undefined) {
  return stat === "adjusted_mean_ci" || stat === "lsmean_ci";
}

function figureAdjustedMeanMetrics(
  y: string | undefined,
  layers: Array<{ geom: string; stat?: string }>,
) {
  const pointMetric = y ?? "estimate";
  const intervalMetric =
    layers.find((layer) => layer.geom === "errorbar" && layer.stat)?.stat ?? "ci95";
  return [...new Set([pointMetric, intervalMetric])];
}

function figureAdjustedMeanRequests(
  groupVariable: string,
  profile: DatasetProfile | undefined,
  rows: Array<Record<string, unknown>>,
) {
  const groupProfile = profile?.variables.find((candidate) => candidate.name === groupVariable);
  const levels =
    groupProfile?.levels.map((level) => level.value).filter((level) =>
      rows.some((row) => String(row[groupVariable] ?? "") === level),
    ) ?? distinctStringValues(rows, groupVariable);
  return levels.map((level) => ({
    lsmean_id: `${groupVariable}=${level}`,
    label: level,
    dimensions: [{ key: groupVariable, value: level }],
    at: [{ variable: groupVariable, value: level }],
    group_label: level,
    output_prefix: null,
  }));
}

function modelPredictorForVariable(variable: string, profile: DatasetProfile | undefined): ModelPredictorContract {
  const variableProfile = profile?.variables.find((candidate) => candidate.name === variable);
  const levels = variableProfile?.levels.map((level) => level.value) ?? [];
  if ((variableProfile?.value_type === "categorical" || levels.length > 0) && levels.length > 0) {
    const [referenceLevel, ...comparisonLevels] = levels;
    const referenceProfile = variableProfile?.levels.find((level) => level.value === referenceLevel);
    return {
      variable,
      label: variableProfile?.label ?? null,
      kind: "categorical",
      reference_level: referenceLevel,
      reference_level_label: referenceProfile?.label ?? referenceLevel,
      reference_source: "profile_order",
      levels,
      level_metadata: variableProfile?.levels.map((level, index) => ({
        value: level.value,
        label: level.label,
        order: level.order,
        is_reference: index === 0,
      })),
      terms: comparisonLevels.map((level) => ({
        term: `${variable}=${level}`,
        variable,
        level,
        role: "main_effect",
        source_variables: [variable],
        factors: [{ variable, level, kind: "categorical" }],
      })),
    };
  }

  return {
    variable,
    label: variableProfile?.label ?? null,
    kind: "continuous",
    reference_source: "none",
    levels: [],
    terms: [{
      term: variable,
      variable,
      role: "main_effect",
      source_variables: [variable],
      factors: [{ variable, kind: "continuous" }],
    }],
  };
}

function buildFigureSummaryRequest(
  node: ExecutionNode,
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }
  if (!spec.y) {
    return {
      status: "skipped",
      message: `Cannot build ${node.method_key} request without a y variable.`,
    };
  }

  return {
    status: "ready",
    request: {
      observations: figureSummaryObservations(
        dataset,
        spec.y,
        [spec.x, spec.series ?? spec.color, ...spec.facet],
        canonical.population,
        spec.filters ?? [],
      ),
      ci_level: 0.95,
    } satisfies SummaryStatRequest,
  };
}

function buildFigureSplineFitRequest(
  block: Extract<CompiledBlock, { kind: "figure" }>,
  registry: DatasetRegistry,
): ExecutionRequestBuildResult {
  const canonical = block.result.canonical;
  const spec = canonical.render_spec;
  const dataset = registry.resolve(canonical.dataset);
  if (!dataset) {
    return {
      status: "skipped",
      message: `Dataset ${canonical.dataset ?? "<missing>"} is not available in demo registry.`,
    };
  }
  if (!spec.x || !spec.y) {
    return {
      status: "skipped",
      message: "Cannot build spline.fit request without x and y variables.",
    };
  }
  const groupField = spec.series ?? spec.color ?? null;
  const styleField = spec.color ?? spec.series ?? null;
  return {
    status: "ready",
    request: {
      x: spec.x,
      y: spec.y,
      observations: dataset.rows
        .filter((row) => {
          if (canonical.population && row[canonical.population] !== "Y" && row[canonical.population] !== true) {
            return false;
          }
          return rowMatchesFilters(row, spec.filters ?? []);
        })
        .map((row) => ({
          x: finiteNumberOrNull(row[spec.x ?? ""]),
          y: finiteNumberOrNull(row[spec.y ?? ""]),
          group: groupField ? stringOrNull(row[groupField]) : null,
          style: styleField ? stringOrNull(row[styleField]) : null,
        })),
      ci_level: 0.95,
      df: 4,
      grid_points: 50,
      result_contract: {
        semantic_unit_id: `${canonical.figure_id}:spline_fit`,
        metrics: ["value", "ci95"],
        dimensions: [],
      },
    } satisfies SplineFitRequest,
  };
}

function tableSummaryObservations(
  dataset: { rows: Array<Record<string, unknown>> },
  target: string,
  dimensions: string[],
  boundDimensions: Array<{ key: string; value: string }>,
  filters: NonNullable<ReturnType<typeof resultContractForNode>["filters"]>,
  distinctSubjectVariable: string | null = null,
  safetyOverviewRules: NonNullable<ExecutionResultContract["safety_overview_rules"]> = [],
) {
  const seenSubjects = new Set<string>();
  return dataset.rows
    .filter((row) => rowMatchesFilters(row, filters))
    .filter((row) =>
      boundDimensions.every((dimension) => rowMatchesBoundDimension(row, dimension, safetyOverviewRules)),
    )
    .filter((row) => {
      if (!distinctSubjectVariable) {
        return true;
      }
      const subject = row[distinctSubjectVariable];
      if (subject == null) {
        return false;
      }
      const subjectKey = String(subject);
      if (seenSubjects.has(subjectKey)) {
        return false;
      }
      seenSubjects.add(subjectKey);
      return true;
    })
    .map((row) => ({
      value: distinctSubjectVariable ? 1 : finiteNumberOrNull(row[target]),
      dimensions: dimensions
        .filter((dimension) => row[dimension] != null || boundDimensionValue(boundDimensions, dimension) != null)
        .map((dimension) => ({
          key: dimension,
          value: boundDimensionValue(boundDimensions, dimension) ?? String(row[dimension]),
        })),
    }))
    .filter((observation) => observation.value != null);
}

function pairedSummaryObservations(
  dataset: { rows: Array<Record<string, unknown>> },
  target: string,
  resultContract: ExecutionResultContract,
) {
  const paired = resultContract.paired;
  const measure = boundDimensionValue(resultContract.dimensions, "paired_measure");
  if (!paired || !measure) {
    return [];
  }

  const dataDimensions = resultContract.dimensions.filter((dimension) => dimension.key !== "paired_measure");
  const rows = dataset.rows
    .filter((row) => rowMatchesFilters(row, resultContract.filters ?? []))
    .filter((row) => rowMatchesResultDimensions(row, dataDimensions));

  const values =
    paired.value_mode === "long"
      ? pairedLongSummaryValues(rows, paired, target, measure)
      : pairedWideSummaryValues(rows, paired, target, measure);

  return values.map((value) => ({
    value,
    dimensions: resultContract.dimensions.map((dimension) => ({
      key: dimension.key,
      value: dimension.value,
    })),
  }));
}

function pairedWideSummaryValues(
  rows: Array<Record<string, unknown>>,
  paired: NonNullable<ExecutionResultContract["paired"]>,
  fallbackAfterVariable: string,
  measure: string,
) {
  const beforeVariable = paired.before_variable ?? "BASE";
  const afterVariable = paired.after_variable ?? fallbackAfterVariable;
  const pairs = rows
    .map((row) => ({
      before: finiteNumberOrNull(row[beforeVariable]),
      after: finiteNumberOrNull(row[afterVariable]),
    }));
  const auditCount = pairedAuditCount(
    pairs.map((pair) => ({
      hasBefore: pair.before != null,
      hasAfter: pair.after != null,
    })),
    measure,
  );
  if (auditCount != null) {
    return repeatedAuditValues(auditCount);
  }
  return pairs
    .filter((pair): pair is { before: number; after: number } => pair.before != null && pair.after != null)
    .map((pair) => pairedSummaryValueForMeasure(pair.before, pair.after, measure))
    .filter((value): value is number => value != null);
}

function pairedLongSummaryValues(
  rows: Array<Record<string, unknown>>,
  paired: NonNullable<ExecutionResultContract["paired"]>,
  fallbackValueVariable: string,
  measure: string,
) {
  const valueVariable = paired.value_variable ?? fallbackValueVariable;
  const withinVariable = paired.within_variable;
  const reference = paired.reference;
  const comparator = paired.comparator;
  if (!withinVariable || reference == null || comparator == null) {
    return [];
  }

  const bySubject = new Map<string, { before?: number; after?: number }>();
  for (const row of rows) {
    const subject = row[paired.subject_variable];
    if (subject == null) {
      continue;
    }
    const value = finiteNumberOrNull(row[valueVariable]);
    if (value == null) {
      continue;
    }
    const subjectPairs = bySubject.get(String(subject)) ?? {};
    const withinValue = String(row[withinVariable] ?? "");
    if (withinValue === reference) {
      subjectPairs.before = value;
    }
    if (withinValue === comparator) {
      subjectPairs.after = value;
    }
    bySubject.set(String(subject), subjectPairs);
  }

  const auditCount = pairedAuditCount(
    [...bySubject.values()].map((pair) => ({
      hasBefore: pair.before != null,
      hasAfter: pair.after != null,
    })),
    measure,
  );
  if (auditCount != null) {
    return repeatedAuditValues(auditCount);
  }

  return [...bySubject.values()]
    .filter((pair): pair is { before: number; after: number } => pair.before != null && pair.after != null)
    .map((pair) => pairedSummaryValueForMeasure(pair.before, pair.after, measure))
    .filter((value): value is number => value != null);
}

function pairedAuditCount(pairs: Array<{ hasBefore: boolean; hasAfter: boolean }>, measure: string) {
  switch (measure) {
    case "n_before":
      return pairs.filter((pair) => pair.hasBefore).length;
    case "n_after":
      return pairs.filter((pair) => pair.hasAfter).length;
    case "n_pairs":
      return pairs.filter((pair) => pair.hasBefore && pair.hasAfter).length;
    case "n_incomplete":
      return pairs.filter((pair) => pair.hasBefore !== pair.hasAfter).length;
    default:
      return null;
  }
}

function repeatedAuditValues(count: number) {
  return Array.from({ length: count }, () => 1);
}

function pairedSummaryValueForMeasure(before: number, after: number, measure: string) {
  switch (measure) {
    case "before":
      return before;
    case "after":
      return after;
    case "change":
      return after - before;
    default:
      return null;
  }
}

function rowMatchesFilters(
  row: Record<string, unknown>,
  filters: NonNullable<ReturnType<typeof resultContractForNode>["filters"]>,
) {
  return filters.every((filter) => {
    const value = String(row[filter.variable] ?? "");
    switch (filter.operator) {
      case "eq":
        return value === filter.value;
      case "ne":
        return value !== filter.value;
      default:
        return true;
    }
  });
}

function rowMatchesPopulation(row: Record<string, unknown>, population: string | null | undefined) {
  if (!population) {
    return true;
  }
  return row[population] === "Y" || row[population] === true;
}

function rowMatchesBoundDimension(
  row: Record<string, unknown>,
  dimension: { key: string; value: string },
  safetyOverviewRules: NonNullable<ExecutionResultContract["safety_overview_rules"]>,
) {
  if (dimension.value === "Overall") {
    return true;
  }
  if (dimension.key === "safety_overview_item") {
    return rowMatchesSafetyOverviewItem(row, dimension.value, safetyOverviewRules);
  }
  return String(row[dimension.key]) === dimension.value;
}

function rowMatchesSafetyOverviewItem(
  row: Record<string, unknown>,
  item: string,
  safetyOverviewRules: NonNullable<ExecutionResultContract["safety_overview_rules"]>,
) {
  const teaeRules = safetyOverviewRules.filter((rule) => rule.item === "teae");
  const itemRules = safetyOverviewRules.filter((rule) => rule.item === item);
  if (item === "teae") {
    return teaeRules.some((rule) => rowMatchesSafetyOverviewRule(row, rule));
  }
  if (teaeRules.length === 0 || itemRules.length === 0) {
    return false;
  }
  return (
    teaeRules.some((rule) => rowMatchesSafetyOverviewRule(row, rule)) &&
    itemRules.some((rule) => rowMatchesSafetyOverviewRule(row, rule))
  );
}

function rowMatchesSafetyOverviewRule(
  row: Record<string, unknown>,
  rule: NonNullable<ExecutionResultContract["safety_overview_rules"]>[number],
) {
  const value = String(row[rule.variable] ?? "");
  switch (rule.operator) {
    case "eq":
      return value === rule.value;
    case "ne":
      return value !== rule.value;
    default:
      return false;
  }
}

function summaryDimensionFieldsForContract(
  groupingDimensions: string[],
  boundDimensions: Array<{ key: string; value: string }>,
) {
  const boundDimensionKeys = new Set(boundDimensions.map((dimension) => dimension.key));
  return [
    ...groupingDimensions.filter((dimension) => boundDimensionKeys.has(dimension)),
    ...boundDimensions
      .map((dimension) => dimension.key)
      .filter((dimension) => dimension === "safety_overview_item"),
  ];
}

function subjectDenominator(
  dataset: { rows: Array<Record<string, unknown>> },
  boundDimensions: Array<{ key: string; value: string }>,
  subjectVariable: string,
) {
  const treatmentDimensions = boundDimensions.filter((dimension) =>
    dimension.key.toUpperCase().includes("TRT") || dimension.key.toUpperCase().includes("ARM"),
  );
  const subjects = new Set<string>();
  for (const row of dataset.rows) {
    if (
      !treatmentDimensions.every(
        (dimension) => dimension.value === "Overall" || String(row[dimension.key]) === dimension.value,
      )
    ) {
      continue;
    }
    const subject = row[subjectVariable];
    if (subject != null) {
      subjects.add(String(subject));
    }
  }
  return subjects.size;
}

function boundDimensionValue(boundDimensions: Array<{ key: string; value: string }>, key: string) {
  return boundDimensions.find((dimension) => dimension.key === key)?.value;
}

function figureSummaryObservations(
  dataset: { rows: Array<Record<string, unknown>> },
  target: string,
  dimensions: Array<string | undefined | null>,
  population: string | null | undefined = null,
  filters: NonNullable<ReturnType<typeof resultContractForNode>["filters"]> = [],
) {
  const dimensionFields = [...new Set(dimensions.filter((dimension): dimension is string => Boolean(dimension)))];
  return dataset.rows
    .filter((row) => rowMatchesPopulation(row, population))
    .filter((row) => rowMatchesFilters(row, filters))
    .map((row) => ({
      value: finiteNumberOrNull(row[target]),
      dimensions: dimensionFields
        .filter((dimension) => row[dimension] != null)
        .map((dimension) => ({
          key: dimension,
          value: String(row[dimension]),
        })),
    }))
    .filter((observation) => observation.value != null);
}

function finiteNumberOrNull(value: unknown) {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function stringOrNull(value: unknown) {
  return value == null || value === "" ? null : String(value);
}

function mmrmCovarianceOrNull(value: string | null | undefined): MmrmFitRequest["covariance"] {
  const normalized = value?.toLowerCase();
  return normalized === "un" || normalized === "cs" || normalized === "ar1" || normalized === "toep"
    ? normalized
    : null;
}

function eventFlag(value: unknown) {
  if (typeof value === "boolean") {
    return value;
  }
  if (typeof value === "number" && Number.isFinite(value)) {
    return value === 0;
  }
  if (typeof value === "string") {
    const normalized = value.trim().toUpperCase();
    if (normalized === "Y" || normalized === "EVENT" || normalized === "1") {
      return true;
    }
    if (normalized === "N" || normalized === "CENSOR" || normalized === "CENSORED" || normalized === "0") {
      return false;
    }
  }
  return null;
}

function resultContractForNode(block: Extract<CompiledBlock, { kind: "table" }>, node: ExecutionNode) {
  if (node.result_contract) {
    return node.result_contract;
  }

  const slots = block.result.canonical.projection.cell_slots.filter(
    (slot) => !slot.expected_result.method_key || slot.expected_result.method_key === node.method_key,
  );
  const semanticUnitId =
    slots[0]?.expected_result.semantic_unit_id ??
    block.result.canonical.semantic.semantic_units[0]?.semantic_unit_id ??
    "table";
  const metrics = [...new Set(slots.map((slot) => slot.expected_result.metric_key))];

  return {
    semantic_unit_id: semanticUnitId,
    metrics:
      metrics.length > 0
        ? metrics
        : block.result.canonical.projection.metric_bundles.flatMap((bundle) =>
            bundle.metrics.map((metric) => metric.metric_key),
          ),
    dimensions: slots[0]?.expected_result.dimensions ?? [],
    filters: block.result.canonical.semantic.filters ?? [],
  };
}

function ciLevelForContract(resultContract: ExecutionResultContract) {
  const parsed = Number(resultContract.ci_level);
  return Number.isFinite(parsed) && parsed > 0 && parsed < 1 ? parsed : 0.95;
}

function analysisVariableForSemanticUnit(
  block: Extract<CompiledBlock, { kind: "table" }>,
  semanticUnitId: string,
) {
  const semanticUnit = block.result.canonical.semantic.semantic_units.find(
    (unit) => unit.semantic_unit_id === semanticUnitId,
  );
  if (semanticUnit?.analysis_variable) {
    return semanticUnit.analysis_variable;
  }

  const marker = ":target:";
  const markerIndex = semanticUnitId.indexOf(marker);
  if (markerIndex < 0) {
    return null;
  }
  const afterMarker = semanticUnitId.slice(markerIndex + marker.length);
  return afterMarker.split(":")[0] || null;
}

function groupsForContrast(
  block: Extract<CompiledBlock, { kind: "table" }>,
  groups: Array<[string, number[]]>,
  resultContract: ReturnType<typeof resultContractForNode>,
) {
  const parsed = comparisonFromContract(resultContract);
  const comparisonId = resultContract.dimensions.find((dimension) => dimension.key === "comparison_id")?.value;
  const rowAxis = block.result.canonical.projection.row_axes.find((axis) => axis.role === "comparison");
  const memberValue = rowAxis?.members.find((member) => member.member_id === comparisonId)?.value;
  const [memberComparator, memberReference] = memberValue?.split("|") ?? [];
  const comparator = parsed?.comparator ?? memberComparator;
  const reference =
    parsed?.reference ??
    memberReference ??
    block.result.canonical.semantic.comparison_units.find((unit) => unit.family === "all_vs_control")?.reference;
  const groupMap = new Map(groups);

  if (comparator && reference && groupMap.has(comparator) && groupMap.has(reference)) {
    return {
      group_a: groupMap.get(comparator) ?? [],
      group_b: groupMap.get(reference) ?? [],
      group_a_label: comparator,
      group_b_label: reference,
    };
  }

  return {
    group_a: groups[0][1],
    group_b: groups[1][1],
    group_a_label: groups[0][0],
    group_b_label: groups[1][0],
  };
}
