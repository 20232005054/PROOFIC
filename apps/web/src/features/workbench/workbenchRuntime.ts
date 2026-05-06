import {
  deleteRawDataset,
  deleteStoredProfile,
  getDefaultDatasetContextId,
  getRawDataset,
  listRawDatasets,
  getStoredProfile,
  saveDefaultDatasetContextId,
  saveRawDataset,
  saveRawDatasets,
  saveStoredProfile,
} from "./registry/indexedDbRegistry";
import {
  applyAuthoringMutationAndCompile,
  compileDsl,
  profileDataset,
  renderHtml,
} from "./services/wasmClient";
import {
  buildDemoRawDataset,
  demoDataset,
  isStoredProfileReady,
  normalizeStoredProfile,
} from "./workbenchBootstrap";
import type {
  AuthoringMutationAction,
  BootstrapStage,
  CompileDslResponse,
  DatasetContextSummary,
  DatasetSemanticProfile,
  DslBindingSnapshot,
  PreviewMode,
  RawDatasetRecord,
  RenderHtmlResponse,
  StoredProfile,
} from "./types";

export type WorkbenchSelections = {
  selectedVariableName: string;
  selectedPopulationVariable: string;
  selectedPopulationValue: string;
  selectedVisitVariable: string;
  selectedVisitValue: string;
};

export type WorkbenchCompileResult = {
  compileResponse: CompileDslResponse;
  renderResponse: RenderHtmlResponse;
  statusMessage: string;
};

export type WorkbenchMutationResult = {
  nextSource: string;
  lineNumber: number;
  lineText: string;
  compileResponse: CompileDslResponse;
  renderResponse: RenderHtmlResponse;
};

export type WorkbenchReprofileResult = {
  profile: StoredProfile;
  statusMessage: string;
};

export type WorkbenchBootstrapResult = {
  defaultDatasetContextId: string | null;
  datasetContexts: DatasetContextSummary[];
  rawDataset: RawDatasetRecord;
  profile: StoredProfile;
  compileResponse: CompileDslResponse;
  renderResponse: RenderHtmlResponse;
  selections: WorkbenchSelections;
};

// 运行时模块负责首屏初始化、重新 profile、编译 DSL 和当前激活绑定的解释，
// 组件层只消费这些结果并协调界面状态。
export async function bootstrapWorkbenchRuntime(
  dslSource: string,
  previewMode: PreviewMode,
  fallbackSelections: WorkbenchSelections,
  onStage?: (stage: BootstrapStage) => void,
): Promise<WorkbenchBootstrapResult> {
  await ensureDemoDatasetSeeded();
  const datasetContexts = await listDatasetContextsRuntime();
  const preferredDatasetContextId = await resolvePreferredDatasetContextId(datasetContexts);
  const initialDatasetContextId =
    preferredDatasetContextId ?? datasetContexts[0]?.datasetContextId ?? `${demoDataset.datasetName}::v1`;

  return loadDatasetContextRuntime(
    initialDatasetContextId,
    dslSource,
    previewMode,
    fallbackSelections,
    onStage,
  );
}

async function ensureDemoDatasetSeeded(): Promise<void> {
  const nextDemoRaw = buildDemoRawDataset();
  const existingRaw = await getRawDataset(nextDemoRaw.datasetContextId);

  if (!existingRaw) {
    await saveRawDataset(nextDemoRaw);
    return;
  }

  if (hasSameDemoSeed(existingRaw, nextDemoRaw)) {
    return;
  }

  // 浏览器 IndexedDB 里常会残留旧版 demo CSV。
  // 如果这里只在“完全不存在”时才 seed，后续 profile / authoring 会一直复用旧列集，
  // 导致 Analysis Variables 看起来像是前端还在筛选，实际上是 raw data 根本没更新。
  await saveRawDataset(nextDemoRaw);
  await deleteStoredProfile(nextDemoRaw.profileName);
}

function hasSameDemoSeed(left: RawDatasetRecord, right: RawDatasetRecord): boolean {
  return (
    left.datasetName === right.datasetName &&
    left.datasetId === right.datasetId &&
    left.datasetContextId === right.datasetContextId &&
    left.csvText === right.csvText
  );
}

export async function listDatasetContextsRuntime(): Promise<DatasetContextSummary[]> {
  const rawDatasets = await listRawDatasets();
  const contexts = await Promise.all(
    rawDatasets.map(async (rawDataset) => {
      const profileName = `${rawDataset.datasetName}.profile`;
      const profile = await getStoredProfile(rawDataset.profileName ?? profileName);

      return {
        datasetContextId: rawDataset.datasetContextId,
        datasetId: rawDataset.datasetId,
        datasetName: rawDataset.datasetName,
        versionNumber: rawDataset.versionNumber,
        fileName: rawDataset.fileName,
        rawDataRef: rawDataset.rawDataRef,
        profileName: profile?.profile_name ?? rawDataset.profileName ?? profileName,
        rowCount: profile?.resolved_profile.dataset_profile.row_count ?? null,
        columnCount: profile?.resolved_profile.dataset_profile.column_count ?? null,
        datasetClass: profile?.resolved_profile.dataset_profile.dataset_class_guess ?? null,
        importedAt: rawDataset.importedAt,
        profileReady: Boolean(profile && isStoredProfileReady(profile)),
      } satisfies DatasetContextSummary;
    }),
  );

  return contexts.sort((left, right) => {
    const datasetOrder = left.datasetName.localeCompare(right.datasetName);
    if (datasetOrder !== 0) {
      return datasetOrder;
    }

    return right.versionNumber - left.versionNumber;
  });
}

export async function loadDatasetContextRuntime(
  datasetContextId: string,
  dslSource: string,
  previewMode: PreviewMode,
  fallbackSelections: WorkbenchSelections,
  onStage?: (stage: BootstrapStage) => void,
): Promise<WorkbenchBootstrapResult> {
  onStage?.("reading_raw");
  const rawDataset = await getRawDataset(datasetContextId);
  if (!rawDataset) {
    throw new Error(`数据上下文 ${datasetContextId} 不存在于 registry。`);
  }

  onStage?.("checking_profile");
  const profileName = rawDataset.profileName;
  const existingProfile = await getStoredProfile(profileName);
  const profile =
    existingProfile && isStoredProfileReady(existingProfile)
      ? existingProfile
      : (
          await reprofileWorkbenchRuntime(rawDataset, () => {
            onStage?.("reprofiling");
          })
        ).profile;

  onStage?.("hydrating");
  const selections = hydrateProfileSelections(profile, fallbackSelections);
  onStage?.("compiling");
  const { compileResponse, renderResponse } = await compileWorkbenchRuntime(
    profile,
    rawDataset,
    dslSource,
    previewMode,
  );

  return {
    defaultDatasetContextId: await resolvePreferredDatasetContextId(),
    datasetContexts: await listDatasetContextsRuntime(),
    rawDataset,
    profile,
    compileResponse,
    renderResponse,
    selections,
  };
}

async function resolvePreferredDatasetContextId(
  datasetContexts?: DatasetContextSummary[],
): Promise<string | null> {
  const preferredDatasetContextId = await getDefaultDatasetContextId();
  if (!preferredDatasetContextId) {
    return null;
  }

  const contexts = datasetContexts ?? (await listDatasetContextsRuntime());
  return contexts.some((entry) => entry.datasetContextId === preferredDatasetContextId)
    ? preferredDatasetContextId
    : null;
}

export async function reprofileWorkbenchRuntime(
  rawDataset: RawDatasetRecord,
  onStart?: () => void,
): Promise<WorkbenchReprofileResult> {
  onStart?.();
  const result = await profileDataset({
    dataset_name: rawDataset.datasetName,
    raw_data_ref: rawDataset.rawDataRef,
    file_path: rawDataset.fileName,
    csv_text: rawDataset.csvText,
    project_metadata: null,
  });
  const normalizedProfile = normalizeStoredProfile(result.profile);
  normalizedProfile.profile_name = rawDataset.profileName;
  normalizedProfile.raw_data_ref = rawDataset.rawDataRef;
  normalizedProfile.file_path = rawDataset.fileName;

  await saveStoredProfile(normalizedProfile);

  return {
    profile: normalizedProfile,
    statusMessage: `已生成 ${rawDataset.profileName}。`,
  };
}

export async function importDatasetRuntime(
  file: File,
  dslSource: string,
  previewMode: PreviewMode,
  fallbackSelections: WorkbenchSelections,
  options?: {
    datasetId?: string;
    datasetName?: string;
  },
): Promise<WorkbenchBootstrapResult> {
  const csvText = await file.text();
  const derivedDatasetName = (file.name.replace(/\.[^.]+$/, "") || "IMPORTED").toUpperCase();
  const datasetId = options?.datasetId ?? derivedDatasetName;
  const datasetName = options?.datasetName ?? derivedDatasetName;
  const existingRawDatasets = await listRawDatasets();
  const versionNumber =
    existingRawDatasets
      .filter((entry) => entry.datasetId === datasetId)
      .reduce((maxVersion, entry) => Math.max(maxVersion, entry.versionNumber), 0) + 1;
  const datasetContextId = `${datasetId}::v${versionNumber}`;
  const rawDataset: RawDatasetRecord = {
    datasetContextId,
    datasetId,
    datasetName,
    versionNumber,
    rawDataRef: `indexeddb://raw_datasets/${datasetContextId}.raw`,
    profileName: `${datasetContextId}.profile`,
    fileName: file.name,
    csvText,
    importedAt: new Date().toISOString(),
  };

  await saveRawDataset(rawDataset);
  await reprofileWorkbenchRuntime(rawDataset);

  return loadDatasetContextRuntime(datasetContextId, dslSource, previewMode, fallbackSelections);
}

export async function renameDatasetGroupRuntime(
  datasetId: string,
  nextDatasetName: string,
): Promise<{
  datasetContexts: DatasetContextSummary[];
}> {
  const trimmedDatasetName = nextDatasetName.trim();
  if (!trimmedDatasetName) {
    throw new Error("数据集名称不能为空。");
  }

  const rawDatasets = await listRawDatasets();
  const targetDatasets = rawDatasets.filter((entry) => entry.datasetId === datasetId);
  if (targetDatasets.length === 0) {
    return {
      datasetContexts: await listDatasetContextsRuntime(),
    };
  }

  await saveRawDatasets(
    targetDatasets.map((entry) => ({
      ...entry,
      datasetName: trimmedDatasetName,
    })),
  );

  for (const entry of targetDatasets) {
    const profile = await getStoredProfile(entry.profileName);
    if (!profile) {
      continue;
    }

    const nextProfile = normalizeStoredProfile({
      ...profile,
      dataset_name: trimmedDatasetName,
      inferred_profile: {
        ...profile.inferred_profile,
        dataset_profile: {
          ...profile.inferred_profile.dataset_profile,
          dataset_name: trimmedDatasetName,
        },
        dataset_semantic_profile: {
          ...profile.inferred_profile.dataset_semantic_profile,
          dataset_name: trimmedDatasetName,
        },
      },
      resolved_profile: {
        ...profile.resolved_profile,
        dataset_profile: {
          ...profile.resolved_profile.dataset_profile,
          dataset_name: trimmedDatasetName,
        },
        dataset_semantic_profile: {
          ...profile.resolved_profile.dataset_semantic_profile,
          dataset_name: trimmedDatasetName,
        },
      },
    });

    await saveStoredProfile(nextProfile);
  }

  return {
    datasetContexts: await listDatasetContextsRuntime(),
  };
}

export async function setDefaultDatasetContextRuntime(datasetContextId: string): Promise<string> {
  await saveDefaultDatasetContextId(datasetContextId);
  return datasetContextId;
}

export async function deleteDatasetContextRuntime(
  datasetContextId: string,
): Promise<{
  datasetContexts: DatasetContextSummary[];
  deletedDatasetContextId: string;
  nextDatasetContextId: string | null;
  defaultDatasetContextId: string | null;
}> {
  const rawDataset = await getRawDataset(datasetContextId);
  if (!rawDataset) {
    return {
      datasetContexts: await listDatasetContextsRuntime(),
      deletedDatasetContextId: datasetContextId,
      nextDatasetContextId: await resolvePreferredDatasetContextId(),
      defaultDatasetContextId: await resolvePreferredDatasetContextId(),
    };
  }

  await deleteRawDataset(datasetContextId);
  await deleteStoredProfile(rawDataset.profileName);

  const datasetContexts = await listDatasetContextsRuntime();
  const currentDefaultDatasetContextId = await getDefaultDatasetContextId();

  if (currentDefaultDatasetContextId === datasetContextId) {
    const fallbackDefaultId = datasetContexts[0]?.datasetContextId ?? null;
    await saveDefaultDatasetContextId(fallbackDefaultId);
  }

  const defaultDatasetContextId = await resolvePreferredDatasetContextId(datasetContexts);

  return {
    datasetContexts,
    deletedDatasetContextId: datasetContextId,
    nextDatasetContextId: defaultDatasetContextId ?? datasetContexts[0]?.datasetContextId ?? null,
    defaultDatasetContextId,
  };
}

export async function compileWorkbenchRuntime(
  profile: StoredProfile,
  rawDataset: RawDatasetRecord | null,
  dslSource: string,
  previewMode: PreviewMode,
  activeBlockIndex = 0,
): Promise<WorkbenchCompileResult> {
  const compileRequest = {
    source: dslSource,
    dataset_name: profile.dataset_name,
    dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
    variable_catalog: profile.resolved_profile.variable_catalog,
    // 历史缓存可能缺少值域切片；这里兜底为空 map，避免 wasm 初始化前就在前端崩溃。
    variable_domains: profile.resolved_profile.variable_domains ?? {},
  };

  const compileResponse = await compileDsl(compileRequest);
  // shell mode 现在走 pre-execution 主线：
  // core 会先 compile_shell / render_shell_html，再决定是否继续执行并绑定真实值。
  const renderResponse = await renderHtml({
    compile_request: compileRequest,
    compile_response: compileResponse,
    active_block_index: activeBlockIndex,
    dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
    csv_text: rawDataset?.csvText ?? "",
    preview_mode: previewMode,
  });

  return {
    compileResponse,
    renderResponse,
    statusMessage: `DSL 编译完成，当前预览模式：${previewMode}。`,
  };
}

export async function mutateWorkbenchDslRuntime(
  profile: StoredProfile,
  rawDataset: RawDatasetRecord | null,
  source: string,
  blockIndex: number,
  action: AuthoringMutationAction,
  previewMode: PreviewMode,
): Promise<WorkbenchMutationResult> {
  const mutationResponse = await applyAuthoringMutationAndCompile({
    source,
    block_index: blockIndex,
    action,
    compile_context: {
      dataset_name: profile.dataset_name,
      dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
      variable_catalog: profile.resolved_profile.variable_catalog,
      variable_domains: profile.resolved_profile.variable_domains ?? {},
    },
  });

  const nextSource = mutationResponse.mutation.next_source;
  const renderResponse = await renderHtml({
    compile_request: {
      source: nextSource,
      dataset_name: profile.dataset_name,
      dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
      variable_catalog: profile.resolved_profile.variable_catalog,
      variable_domains: profile.resolved_profile.variable_domains ?? {},
    },
    compile_response: mutationResponse.compile_response,
    active_block_index: blockIndex,
    dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
    csv_text: rawDataset?.csvText ?? "",
    preview_mode: previewMode,
  });

  return {
    nextSource,
    lineNumber: mutationResponse.mutation.line_index + 1,
    lineText: mutationResponse.mutation.line_text,
    compileResponse: mutationResponse.compile_response,
    renderResponse,
  };
}

export async function rerenderWorkbenchRuntime(
  profile: StoredProfile,
  rawDataset: RawDatasetRecord | null,
  dslSource: string,
  compileResponse: CompileDslResponse,
  previewMode: PreviewMode,
  activeBlockIndex: number,
): Promise<RenderHtmlResponse> {
  return renderHtml({
    compile_request: {
      source: dslSource,
      dataset_name: profile.dataset_name,
      dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
      variable_catalog: profile.resolved_profile.variable_catalog,
      variable_domains: profile.resolved_profile.variable_domains ?? {},
    },
    compile_response: compileResponse,
    active_block_index: activeBlockIndex,
    dataset_semantic_profile: profile.resolved_profile.dataset_semantic_profile,
    csv_text: rawDataset?.csvText ?? "",
    preview_mode: previewMode,
  });
}

export function hydrateProfileSelections(
  profile: StoredProfile,
  fallbackSelections: WorkbenchSelections,
): WorkbenchSelections {
  const selectedPopulationVariable =
    profile.resolved_profile.dataset_semantic_profile.population_variables?.[0] ??
    fallbackSelections.selectedPopulationVariable;

  return {
    selectedVariableName:
      profile.resolved_profile.variable_catalog[0]?.name ??
      fallbackSelections.selectedVariableName,
    selectedPopulationVariable,
    selectedPopulationValue:
      profile.resolved_profile.variable_previews[selectedPopulationVariable]
        ?.preferred_positive_value ?? fallbackSelections.selectedPopulationValue,
    selectedVisitVariable:
      profile.resolved_profile.dataset_semantic_profile.visit_variable ??
      fallbackSelections.selectedVisitVariable,
    selectedVisitValue: fallbackSelections.selectedVisitValue,
  };
}

export function describeActivePopulationBinding(
  dslBindings: DslBindingSnapshot,
  resolvedSemanticProfile: DatasetSemanticProfile | null | undefined,
): string {
  if (dslBindings.populationVariable) {
    return `population ${dslBindings.populationVariable}`;
  }

  const matchedWhere = dslBindings.whereClauses.find((clause) =>
    (resolvedSemanticProfile?.population_variables ?? []).some((variableName) =>
      clause.startsWith(`${variableName} == `),
    ),
  );

  return matchedWhere ? `where ${matchedWhere}` : "未绑定";
}

export function describeActiveVisitBinding(
  dslBindings: DslBindingSnapshot,
  resolvedSemanticProfile: DatasetSemanticProfile | null | undefined,
): string {
  if (dslBindings.visitMode === "axis" && dslBindings.visitVariable) {
    return `visit ${dslBindings.visitVariable}`;
  }

  if (dslBindings.visitVariable && dslBindings.visitValue) {
    return `visit ${dslBindings.visitVariable} = "${dslBindings.visitValue}"`;
  }

  const visitCandidate = resolvedSemanticProfile?.visit_variable;
  const matchedWhere =
    visitCandidate &&
    dslBindings.whereClauses.find((clause) => clause.startsWith(`${visitCandidate} == `));

  return matchedWhere ? `where ${matchedWhere}` : "未绑定";
}
