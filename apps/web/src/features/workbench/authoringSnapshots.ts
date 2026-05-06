import type {
  CompileDslResponse,
  ContrastAuthoringSnapshotPayload,
  DslAlgorithmSnapshot,
  DslBindingSnapshot,
  SummaryAuthoringSnapshotPayload,
  WorkbenchAuthoringBlockEntry,
  WorkbenchAuthoringMode,
} from "./types";

// workbench 的 summary / contrast 面板都依赖同一批 DSL snapshot 默认值。
// 抽到单点后可以避免三四处复制，后续再细分 Summary / Contrast snapshot 时只改这里。
export function createEmptyDslBindingSnapshot(): DslBindingSnapshot {
  return {
    datasetName: null,
    groupBy: null,
    populationVariable: null,
    visitVariable: null,
    visitValue: null,
    visitMode: null,
    whereClauses: [],
  };
}

export function createEmptyDslAlgorithmSnapshot(): DslAlgorithmSnapshot {
  return {
    methodName: null,
    compareEnabled: false,
    compareMethodName: null,
    compareResultColumns: ["statistic", "p_value", "method"],
    continuousComparePolicy: "auto_by_distribution",
    categoricalComparePolicy: "auto_by_expected_count",
    normalityRule: "jarque_bera",
    normalityAlpha: "0.05",
    expectedCountThreshold: "5",
    sparseCellRatioThreshold: "0.2",
    smallSampleTotalThreshold: "40",
    pValueDigits: "4",
    pValueFloor: "0.0001",
    pValueStyle: "threshold",
    continuousStats: [],
    categoricalStats: [],
    binaryStats: [],
    ordinalVariables: [],
    subjectVariable: null,
    successLevel: null,
    compareStrategy: null,
    referenceLevel: null,
    comparatorLevels: [],
    effectType: null,
    pairedVariable: null,
    pairedStrategy: null,
    pairedReferenceLevel: null,
    pairedComparatorLevels: [],
    decisionFamily: null,
    decisionDirection: null,
    decisionMargin: null,
    decisionMarginLower: null,
    decisionMarginUpper: null,
    alpha: null,
    sidedness: null,
    adjustVariables: [],
    reportItems: [],
  };
}

export function resolveWorkbenchAuthoringMode(
  compileResponse: CompileDslResponse | null,
): WorkbenchAuthoringMode {
  return getCompileAuthoring(compileResponse)?.active_block_kind === "contrast"
    ? "contrast"
    : "summary";
}

export function resolveActiveAuthoringBlockIndex(
  compileResponse: CompileDslResponse | null,
): number {
  return getCompileAuthoring(compileResponse)?.active_block_index ?? 0;
}

export function buildDslBindingSnapshotFromCompile(
  compileResponse: CompileDslResponse | null,
  activeBlockIndex = resolveActiveAuthoringBlockIndex(compileResponse),
): DslBindingSnapshot {
  const authoring = getCompileAuthoring(compileResponse);
  const binding =
    authoring?.summary_snapshots.find((snapshot) => snapshot.block_index === activeBlockIndex)
      ?.binding ??
    authoring?.contrast_snapshots.find((snapshot) => snapshot.block_index === activeBlockIndex)
      ?.binding;

  if (!binding) {
    return createEmptyDslBindingSnapshot();
  }

  return {
    datasetName: binding.dataset_name ?? null,
    groupBy: binding.group_by ?? null,
    populationVariable: binding.population_variable ?? null,
    visitVariable: binding.visit_variable ?? null,
    visitValue: binding.visit_value ?? null,
    visitMode: binding.visit_mode ?? null,
    whereClauses: binding.where_clauses ?? [],
  };
}

export function buildDslAlgorithmSnapshotFromCompile(
  compileResponse: CompileDslResponse | null,
  activeBlockIndex = resolveActiveAuthoringBlockIndex(compileResponse),
): DslAlgorithmSnapshot {
  const empty = createEmptyDslAlgorithmSnapshot();
  const authoring = getCompileAuthoring(compileResponse);
  const activeSummarySnapshot =
    authoring?.summary_snapshots.find((snapshot) => snapshot.block_index === activeBlockIndex) ??
    null;
  const activeContrastSnapshot =
    authoring?.contrast_snapshots.find((snapshot) => snapshot.block_index === activeBlockIndex) ??
    null;

  if (activeContrastSnapshot) {
    return buildContrastAlgorithmSnapshot(activeContrastSnapshot, empty);
  }

  return buildSummaryAlgorithmSnapshot(activeSummarySnapshot, empty);
}

function buildSummaryAlgorithmSnapshot(
  snapshot: SummaryAuthoringSnapshotPayload | null,
  base: DslAlgorithmSnapshot,
): DslAlgorithmSnapshot {
  if (!snapshot) {
    return base;
  }

  return {
    ...base,
    methodName: snapshot.method_name ?? null,
    compareEnabled: snapshot.compare_enabled ?? false,
    compareMethodName: snapshot.compare_method_name ?? null,
    compareResultColumns: snapshot.compare_result_columns ?? ["statistic", "p_value", "method"],
    continuousComparePolicy: snapshot.continuous_compare_policy ?? "auto_by_distribution",
    categoricalComparePolicy: snapshot.categorical_compare_policy ?? "auto_by_expected_count",
    normalityRule: snapshot.normality_rule ?? "jarque_bera",
    normalityAlpha: snapshot.normality_alpha ?? "0.05",
    expectedCountThreshold: snapshot.expected_count_threshold ?? "5",
    sparseCellRatioThreshold: snapshot.sparse_cell_ratio_threshold ?? "0.2",
    smallSampleTotalThreshold: snapshot.small_sample_total_threshold ?? "40",
    pValueDigits: snapshot.p_value_digits ?? "4",
    pValueFloor: snapshot.p_value_floor ?? "0.0001",
    pValueStyle: snapshot.p_value_style ?? "threshold",
    continuousStats: snapshot.continuous_stats ?? [],
    categoricalStats: snapshot.categorical_stats ?? [],
    binaryStats: snapshot.binary_stats ?? [],
    ordinalVariables: snapshot.ordinal_variables ?? [],
    adjustVariables: snapshot.adjust_variables ?? [],
    reportItems: snapshot.report_items ?? [],
  };
}

export function buildWorkbenchAuthoringBlockEntries(
  compileResponse: CompileDslResponse | null,
): WorkbenchAuthoringBlockEntry[] {
  const authoring = getCompileAuthoring(compileResponse);

  if (!authoring) {
    return [];
  }

  const summaryEntries = (authoring.summary_snapshots ?? []).map((snapshot) => ({
    blockIndex: snapshot.block_index,
    mode: "summary" as const,
    title: `Summary #${snapshot.block_index + 1}`,
    subtitle:
      snapshot.variables.length > 0
        ? snapshot.binding.group_by
          ? `${snapshot.variables.join(" + ")} by ${snapshot.binding.group_by}`
          : snapshot.variables.join(" + ")
        : snapshot.binding.group_by
          ? `by ${snapshot.binding.group_by}`
          : "overall",
  }));

  const contrastEntries = (authoring.contrast_snapshots ?? []).map((snapshot) => ({
    blockIndex: snapshot.block_index,
    mode: "contrast" as const,
    title: `Contrast #${snapshot.block_index + 1}`,
    subtitle: `${snapshot.response_variable ?? snapshot.endpoint_variable ?? "-"} by ${
      snapshot.binding.group_by ?? "-"
    }`,
  }));

  return [...summaryEntries, ...contrastEntries].sort(
    (left, right) => left.blockIndex - right.blockIndex,
  );
}

function buildContrastAlgorithmSnapshot(
  snapshot: ContrastAuthoringSnapshotPayload | null,
  base: DslAlgorithmSnapshot,
): DslAlgorithmSnapshot {
  if (!snapshot) {
    return base;
  }

  return {
    ...base,
    methodName: snapshot.method_name ?? null,
    subjectVariable: snapshot.subject_variable ?? null,
    successLevel: snapshot.success_level ?? null,
    compareStrategy: snapshot.compare_strategy ?? null,
    referenceLevel: snapshot.reference_level ?? null,
    comparatorLevels: snapshot.comparator_levels ?? [],
    effectType: snapshot.effect_type ?? null,
    pairedVariable: snapshot.paired_variable ?? null,
    pairedStrategy: snapshot.paired_strategy ?? null,
    pairedReferenceLevel: snapshot.paired_reference_level ?? null,
    pairedComparatorLevels: snapshot.paired_comparator_levels ?? [],
    decisionFamily: snapshot.decision_family ?? null,
    decisionDirection: snapshot.decision_direction ?? null,
    decisionMargin: snapshot.decision_margin ?? null,
    decisionMarginLower: snapshot.decision_margin_lower ?? null,
    decisionMarginUpper: snapshot.decision_margin_upper ?? null,
    alpha: snapshot.alpha ?? null,
    sidedness: snapshot.sidedness ?? null,
    adjustVariables: snapshot.adjust_variables ?? [],
    reportItems: snapshot.report_items ?? [],
  };
}

function getCompileAuthoring(compileResponse: CompileDslResponse | null) {
  // workbench 需要兼容浏览器里可能残留的旧版 wasm 响应。
  // 当 compile JSON 里还没有 authoring 字段时，这里统一回退为空，避免响应式链路直接崩溃。
  return compileResponse?.authoring ?? null;
}
