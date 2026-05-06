<script lang="ts">
  import { onMount } from "svelte";

  import InspectorDrawer from "../../provenance/components/InspectorDrawer.svelte";
  import ContrastAuthoringPanel from "./ContrastAuthoringPanel.svelte";
  import DataProfilePanel from "./DataProfilePanel.svelte";
  import DslAuthoringPanel from "./DslAuthoringPanel.svelte";
  import PreviewDiagnosticsPanel from "./PreviewDiagnosticsPanel.svelte";
  import SemanticBindingsPanel from "./SemanticBindingsPanel.svelte";
  import SummaryAuthoringPanel from "./SummaryAuthoringPanel.svelte";
  import VariableWorkbenchPanel from "./VariableWorkbenchPanel.svelte";
  import WorkbenchToolbar from "./WorkbenchToolbar.svelte";
  import { describePreviewMode } from "../previewModes";
  import {
    buildDslAlgorithmSnapshotFromCompile,
    buildDslBindingSnapshotFromCompile,
    buildWorkbenchAuthoringBlockEntries,
    createEmptyDslAlgorithmSnapshot,
    createEmptyDslBindingSnapshot,
    resolveActiveAuthoringBlockIndex,
    resolveWorkbenchAuthoringMode,
  } from "../authoringSnapshots";
  import {
    applyAiSuggestionsAction,
    generateAiReviewPacketAction,
    previewAiSuggestionsAction,
  } from "../workbenchAiActions";
  import {
    addVariableToSummaryAction,
    applyPopulationSelectionAction,
    applyVisitAxisAction,
    applyVisitSelectionAction,
    removeContrastPairedAction,
    removeVisitAxisAction,
    setSummaryCompareAction,
    setSummaryComparePolicyAction,
    setSummaryCompareResultColumnsAction,
    setSummaryCompareSettingAction,
    setSummaryOrdinalVariablesAction,
    setSummaryStatsAction,
    setSummaryVariablesAction,
    setContrastCompareReferenceAction,
    setContrastCompareStrategyAction,
    setContrastDecisionAction,
    setContrastEffectTypeAction,
    setContrastGroupByAction,
    setContrastPairedReferenceAction,
    setContrastPairedStrategyAction,
    setContrastPairedVariableAction,
    setContrastAlphaAction,
    setContrastResponseVariableAction,
    setContrastSidednessAction,
    setContrastSubjectVariableAction,
    setContrastSuccessLevelAction,
    setSummaryAdjustVariablesAction,
    setSummaryGroupByAction,
    setSummaryMethodAction,
    setSummaryReportItemsAction,
    writeWhereFilterAction,
  } from "../workbenchDslActions";
  import type { WorkbenchDslActionPlan } from "../workbenchDslActions";
  import {
    clearWorkbenchRegistry,
    saveStoredProfile,
  } from "../registry/indexedDbRegistry";
  import { bootstrapStageMessage, bootstrapStageToLabel } from "../workbenchBootstrap";
  import {
    applyProfileOverrides,
    buildDatasetOverride,
    buildPopulationVariablesOverride,
    buildVariableOverride,
  } from "../workbenchProfileActions";
  import {
    bootstrapWorkbenchRuntime,
    deleteDatasetContextRuntime,
    compileWorkbenchRuntime,
    describeActivePopulationBinding as describePopulationBindingFromRuntime,
    describeActiveVisitBinding as describeVisitBindingFromRuntime,
    importDatasetRuntime,
    listDatasetContextsRuntime,
    loadDatasetContextRuntime,
    mutateWorkbenchDslRuntime,
    renameDatasetGroupRuntime,
    rerenderWorkbenchRuntime,
    reprofileWorkbenchRuntime,
    setDefaultDatasetContextRuntime,
  } from "../workbenchRuntime";
  import {
    buildClosedProvenanceDrawerState,
    openProvenanceDrawerAction,
  } from "../workbenchProvenanceActions";
  import { describePluginCapability } from "../services/wasmClient";
  import type {
    BootstrapStage,
    CellProvenance,
    CompileDslResponse,
    ContrastAuthoringSnapshotPayload,
    ContrastLevelCandidate,
    DatasetContextSummary,
    DatasetSemanticProfile,
    DslAlgorithmSnapshot,
    DslMutation,
    DslBindingSnapshot,
    LayoutCell,
    LayoutNodeProvenance,
    PluginCapabilityDescriptor,
    PreviewMode,
    ProfileOverrides,
    RawDatasetRecord,
    RenderHtmlResponse,
    StoredProfile,
    SummaryAuthoringSnapshotPayload,
    WorkbenchAuthoringBlockEntry,
    WorkbenchAuthoringMode,
  } from "../types";

  const defaultDsl = `summary AGE+SEX by TRT01A
  use ADSL
  stats continuous=mean_sd,median_q1q3
  stats categorical=count_pct
  show total
  title "Table 1. Demography and Baseline Characteristics"
end`;

  // contrast demo 直接绑定当前唯一的 ADSL mock，确保模式切换后能立即编译出结果，
  // 避免 authoring UI 演示还停留在无数据可跑的占位 DSL。
  const defaultContrastDsl = `contrast AGE by TRT01A
  use ADSL
  population ITTFL
  superiority
end`;

  const contrastDslExamples = [
    {
      label: "ORR RD Score",
      description: "ORR all-vs-control，risk difference，score/Newcombe CI。",
      source: `contrast ORRFL by TRT01A
  use ADSL
  population ITTFL
  compare all_vs_control reference "Placebo"
  effect risk_difference
  success level "Y"
  method score
  title "ORR responder contrast: risk difference"
end`,
    },
    {
      label: "DCR Risk Ratio",
      description: "DCR all-vs-control，risk ratio，exact-hybrid/Fisher p 值。",
      source: `contrast DCRFL by TRT01A
  use ADSL
  population ITTFL
  compare all_vs_control reference "Placebo"
  effect risk_ratio
  success level "Y"
  method exact
  title "DCR responder contrast: risk ratio"
end`,
    },
    {
      label: "ORR Pairwise OR",
      description: "ORR pairwise odds ratio，logistic/Wald OR 展示。",
      source: `contrast ORRFL by TRT01A
  use ADSL
  population ITTFL
  compare pairwise
  effect odds_ratio
  success level "Y"
  method logistic
  title "ORR responder contrast: pairwise odds ratio"
end`,
    },
    {
      label: "Adjusted RD",
      description: "Logistic marginal standardization，输出 adjusted risk difference。",
      source: `contrast BOR by TRT01A
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_difference
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_difference, adjusted_risk_difference_ci95, p_value
  title "ORR adjusted risk difference via marginal standardization"
end`,
    },
    {
      label: "Adjusted RR",
      description: "Logistic marginal standardization，输出 adjusted risk ratio。",
      source: `contrast BOR by TRT01A
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_ratio
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_ratio, adjusted_risk_ratio_ci95, p_value
  title "ORR adjusted risk ratio via marginal standardization"
end`,
    },
  ];

  let rawDataset: RawDatasetRecord | null = null;
  let datasetContexts: DatasetContextSummary[] = [];
  let defaultDatasetContextId: string | null = null;
  let profile: StoredProfile | null = null;
  let compileResponse: CompileDslResponse | null = null;
  let renderResponse: RenderHtmlResponse | null = null;
  let previewMode: PreviewMode = "final";
  let dslSource = defaultContrastDsl;
  let authoringMode: WorkbenchAuthoringMode = "contrast";
  let resolvedAuthoringMode: WorkbenchAuthoringMode = "contrast";
  let activeAuthoringBlockIndex = 0;
  let dslEditor: HTMLTextAreaElement | null = null;
  let statusMessage = "正在准备 demo 数据与 profile...";
  let bootstrapStage: BootstrapStage = "idle";
  let loading = true;
  let selectedVariableName = "AGE";
  let selectedPopulationVariable = "ITTFL";
  let selectedPopulationValue = "Y";
  let selectedVisitVariable = "AVISIT";
  let selectedVisitValue = "Baseline";
  let aiGoal = "检查 treatment、population、visit 和基线变量角色是否合理。";
  let aiFocusVariables = "TRT01A, SAFFL, ITTFL, AVISIT, AGE, SEX";
  let aiReviewPacketText = "";
  let aiSuggestionText = `{
  "dataset_changes": [
    {
      "field": "visit_variable",
      "value": "AVISIT",
      "reason": "AVISIT 的值域更像访视。"
    }
  ],
  "variable_changes": [
    {
      "variable": "AVISIT",
      "field": "semantic_role",
      "value": "visit_variable",
      "reason": "取值是 Baseline / Week 12。"
    }
  ]
}`;
  let aiPatchPreview = "";
  let {
    open: provenanceDrawerOpen,
    selectedInspectorKind,
    selectedInspectorId,
    selectedCellId,
    selectedProvenanceKey,
    selectedCellText,
    selectedCellProvenance,
    selectedLayoutNodeProvenance,
    selectedLayoutCell,
  }: {
    open: boolean;
    selectedInspectorKind: string | null;
    selectedInspectorId: string | null;
    selectedCellId: string | null;
    selectedProvenanceKey: string | null;
    selectedCellText: string;
    selectedCellProvenance: CellProvenance | null;
    selectedLayoutNodeProvenance: LayoutNodeProvenance | null;
    selectedLayoutCell: LayoutCell | null;
  } = buildClosedProvenanceDrawerState();
  let lastDslMutation: DslMutation | null = null;
  let bootstrapError: string | null = null;
  let resolvedSemanticProfile: DatasetSemanticProfile | null = null;
  let dslBindings: DslBindingSnapshot = createEmptyDslBindingSnapshot();
  let algorithmBindings: DslAlgorithmSnapshot = createEmptyDslAlgorithmSnapshot();
  let algorithmCapability: PluginCapabilityDescriptor | null = null;
  let algorithmCapabilityLoading = false;
  let lastCapabilityMethod = "";
  let activeSummaryAuthoring: SummaryAuthoringSnapshotPayload | null = null;
  let activeContrastAuthoring: ContrastAuthoringSnapshotPayload | null = null;
  let authoringBlockEntries: WorkbenchAuthoringBlockEntry[] = [];
  let activeAuthoringBlockTitle = "当前 block";
  let activeBlockSummaryTitle = "当前 Block";
  let activeBlockSummaryItems: Array<{ label: string; value: string }> = [];
  let compareStrategyView = "";
  let pairedStrategyView = "";

  onMount(() => {
    void bootstrapWorkbench();
  });

  async function bootstrapWorkbench() {
    loading = true;
    bootstrapError = null;

    try {
      const result = await bootstrapWorkbenchRuntime(dslSource, previewMode, {
        selectedVariableName,
        selectedPopulationVariable,
        selectedPopulationValue,
        selectedVisitVariable,
        selectedVisitValue,
      }, setBootstrapStage);
      defaultDatasetContextId = result.defaultDatasetContextId;
      datasetContexts = result.datasetContexts;
      rawDataset = result.rawDataset;
      profile = result.profile;
      compileResponse = result.compileResponse;
      renderResponse = result.renderResponse;
      selectedVariableName = result.selections.selectedVariableName;
      selectedPopulationVariable = result.selections.selectedPopulationVariable;
      selectedPopulationValue = result.selections.selectedPopulationValue;
      selectedVisitVariable = result.selections.selectedVisitVariable;
      selectedVisitValue = result.selections.selectedVisitValue;
      statusMessage = `DSL 编译完成，当前预览模式：${previewMode}。`;
      setBootstrapStage("ready");
    } catch (error) {
      bootstrapError = error instanceof Error ? error.message : "未知启动错误";
      setBootstrapStage("error");
      statusMessage = `首屏初始化失败：${bootstrapError}`;
    } finally {
      loading = false;
    }
  }

  async function reprofileDataset() {
    if (!rawDataset) {
      return null;
    }

    loading = true;
    const result = await reprofileWorkbenchRuntime(rawDataset, () => {
      setBootstrapStage("reprofiling");
    });
    profile = result.profile;
    datasetContexts = await listDatasetContextsRuntime();
    statusMessage = result.statusMessage;
    loading = false;
    return result.profile;
  }

  async function selectDatasetContext(datasetContextId: string) {
    if (loading || datasetContextId === rawDataset?.datasetContextId) {
      return;
    }

    loading = true;
    bootstrapError = null;

    try {
      const result = await loadDatasetContextRuntime(
        datasetContextId,
        dslSource,
        previewMode,
        {
          selectedVariableName,
          selectedPopulationVariable,
          selectedPopulationValue,
          selectedVisitVariable,
          selectedVisitValue,
        },
        setBootstrapStage,
      );
      defaultDatasetContextId = result.defaultDatasetContextId;
      datasetContexts = result.datasetContexts;
      rawDataset = result.rawDataset;
      profile = result.profile;
      compileResponse = result.compileResponse;
      renderResponse = result.renderResponse;
      selectedVariableName = result.selections.selectedVariableName;
      selectedPopulationVariable = result.selections.selectedPopulationVariable;
      selectedPopulationValue = result.selections.selectedPopulationValue;
      selectedVisitVariable = result.selections.selectedVisitVariable;
      selectedVisitValue = result.selections.selectedVisitValue;
      closeProvenanceDrawer();
      statusMessage = `已切换到数据集 ${result.rawDataset.datasetName} v${result.rawDataset.versionNumber}。`;
      setBootstrapStage("ready");
    } catch (error) {
      bootstrapError = error instanceof Error ? error.message : "数据集切换失败";
      setBootstrapStage("error");
      statusMessage = `切换数据集失败：${bootstrapError}`;
    } finally {
      loading = false;
    }
  }

  async function importDataset(file: File) {
    await importDatasetAsNewVersion(file);
  }

  async function importDatasetAsNewVersion(
    file: File,
    options?: { datasetId?: string; datasetName?: string },
  ) {
    loading = true;
    bootstrapError = null;

    try {
      const result = await importDatasetRuntime(
        file,
        dslSource,
        previewMode,
        {
          selectedVariableName,
          selectedPopulationVariable,
          selectedPopulationValue,
          selectedVisitVariable,
          selectedVisitValue,
        },
        options,
      );
      defaultDatasetContextId = result.defaultDatasetContextId;
      datasetContexts = result.datasetContexts;
      rawDataset = result.rawDataset;
      profile = result.profile;
      compileResponse = result.compileResponse;
      renderResponse = result.renderResponse;
      selectedVariableName = result.selections.selectedVariableName;
      selectedPopulationVariable = result.selections.selectedPopulationVariable;
      selectedPopulationValue = result.selections.selectedPopulationValue;
      selectedVisitVariable = result.selections.selectedVisitVariable;
      selectedVisitValue = result.selections.selectedVisitValue;
      closeProvenanceDrawer();
      statusMessage = options?.datasetId
        ? `已导入 ${result.rawDataset.datasetName} 的新版本。`
        : `已导入数据集 ${result.rawDataset.datasetName}。`;
      setBootstrapStage("ready");
    } catch (error) {
      bootstrapError = error instanceof Error ? error.message : "数据导入失败";
      setBootstrapStage("error");
      statusMessage = `数据导入失败：${bootstrapError}`;
    } finally {
      loading = false;
    }
  }

  async function renameDatasetGroup(datasetId: string, datasetName: string) {
    if (loading) {
      return;
    }

    loading = true;
    bootstrapError = null;

    try {
      const result = await renameDatasetGroupRuntime(datasetId, datasetName);
      datasetContexts = result.datasetContexts;

      if (rawDataset?.datasetId === datasetId) {
        rawDataset = {
          ...rawDataset,
          datasetName: datasetName.trim(),
        };
      }

      if (profile?.dataset_name && rawDataset?.datasetId === datasetId) {
        profile = {
          ...profile,
          dataset_name: datasetName.trim(),
          inferred_profile: {
            ...profile.inferred_profile,
            dataset_profile: {
              ...profile.inferred_profile.dataset_profile,
              dataset_name: datasetName.trim(),
            },
            dataset_semantic_profile: {
              ...profile.inferred_profile.dataset_semantic_profile,
              dataset_name: datasetName.trim(),
            },
          },
          resolved_profile: {
            ...profile.resolved_profile,
            dataset_profile: {
              ...profile.resolved_profile.dataset_profile,
              dataset_name: datasetName.trim(),
            },
            dataset_semantic_profile: {
              ...profile.resolved_profile.dataset_semantic_profile,
              dataset_name: datasetName.trim(),
            },
          },
        };
      }

      statusMessage = `已将逻辑数据集重命名为 ${datasetName.trim()}。`;
    } catch (error) {
      bootstrapError = error instanceof Error ? error.message : "数据集重命名失败";
      setBootstrapStage("error");
      statusMessage = `重命名失败：${bootstrapError}`;
    } finally {
      loading = false;
    }
  }

  async function setDefaultDatasetContext(datasetContextId: string) {
    if (loading || datasetContextId === defaultDatasetContextId) {
      return;
    }

    loading = true;
    try {
      defaultDatasetContextId = await setDefaultDatasetContextRuntime(datasetContextId);
      statusMessage = `已将 ${datasetContextId} 设为默认数据版本。`;
    } finally {
      loading = false;
    }
  }

  async function deleteDatasetContext(datasetContextId: string) {
    if (loading) {
      return;
    }

    loading = true;
    bootstrapError = null;

    try {
      const result = await deleteDatasetContextRuntime(datasetContextId);
      datasetContexts = result.datasetContexts;
      defaultDatasetContextId = result.defaultDatasetContextId;

      if (rawDataset?.datasetContextId === datasetContextId) {
        if (result.nextDatasetContextId) {
          const nextResult = await loadDatasetContextRuntime(
            result.nextDatasetContextId,
            dslSource,
            previewMode,
            {
              selectedVariableName,
              selectedPopulationVariable,
              selectedPopulationValue,
              selectedVisitVariable,
              selectedVisitValue,
            },
            setBootstrapStage,
          );
          closeProvenanceDrawer();
          defaultDatasetContextId = nextResult.defaultDatasetContextId;
          datasetContexts = nextResult.datasetContexts;
          rawDataset = nextResult.rawDataset;
          profile = nextResult.profile;
          compileResponse = nextResult.compileResponse;
          renderResponse = nextResult.renderResponse;
          selectedVariableName = nextResult.selections.selectedVariableName;
          selectedPopulationVariable = nextResult.selections.selectedPopulationVariable;
          selectedPopulationValue = nextResult.selections.selectedPopulationValue;
          selectedVisitVariable = nextResult.selections.selectedVisitVariable;
          selectedVisitValue = nextResult.selections.selectedVisitValue;
          statusMessage = `已删除 ${datasetContextId}，并切换到 ${nextResult.rawDataset.datasetContextId}。`;
          setBootstrapStage("ready");
        } else {
          rawDataset = null;
          profile = null;
          compileResponse = null;
          renderResponse = null;
          closeProvenanceDrawer();
          statusMessage = `已删除 ${datasetContextId}。当前没有可用数据集。`;
          setBootstrapStage("idle");
        }
      } else {
        statusMessage = `已删除 ${datasetContextId}。`;
      }
    } catch (error) {
      bootstrapError = error instanceof Error ? error.message : "数据版本删除失败";
      setBootstrapStage("error");
      statusMessage = `删除数据版本失败：${bootstrapError}`;
    } finally {
      loading = false;
    }
  }

  async function compileCurrentDsl() {
    if (!profile) {
      return;
    }

    loading = true;
    statusMessage = "正在编译 DSL...";
    renderResponse = null;

    try {
      const result = await compileWorkbenchRuntime(
        profile,
        rawDataset,
        dslSource,
        previewMode,
        activeAuthoringBlockIndex,
      );
      compileResponse = result.compileResponse;
      renderResponse = result.renderResponse;
      statusMessage = result.statusMessage;
    } finally {
      loading = false;
    }
  }

  async function applyWorkbenchDslAction(plan: WorkbenchDslActionPlan | null) {
    if (!plan || !profile) {
      return false;
    }

    loading = true;
    statusMessage = "正在应用 DSL 变更...";

    try {
      const result = await mutateWorkbenchDslRuntime(
        profile,
        rawDataset,
        dslSource,
        plan.blockIndex,
        plan.action,
        previewMode,
      );
      dslSource = result.nextSource;
      compileResponse = result.compileResponse;
      renderResponse = result.renderResponse;
      lastDslMutation = {
        lineNumber: result.lineNumber,
        lineText: result.lineText,
        reason: plan.reason,
      };
      // 比较面板与语义绑定面板的写回属于配置交互，不自动抢焦点到 DSL 编辑器。
      statusMessage = plan.statusMessage;
      return true;
    } finally {
      loading = false;
    }
  }

  async function updatePreviewMode(nextMode: PreviewMode) {
    if (previewMode === nextMode) {
      return;
    }

    previewMode = nextMode;
    statusMessage = `正在切换 preview 模式到 ${nextMode}...`;

    if (profile) {
      renderResponse = null;
      await compileCurrentDsl();
    } else {
      statusMessage = `当前预览模式：${describePreviewMode(nextMode)}`;
    }
  }

  async function updateDatasetOverride(
    field: "subject_id_variable" | "treatment_variable" | "visit_variable" | "grain",
    value: string,
  ) {
    if (!profile) {
      return;
    }

    await persistProfileOverrides(buildDatasetOverride(profile, field, value));
  }

  async function updatePopulationVariables(value: string) {
    if (!profile) {
      return;
    }

    await persistProfileOverrides(buildPopulationVariablesOverride(profile, value));
  }

  async function updateVariableOverride(
    variableName: string,
    field: "label" | "analysis_type" | "semantic_role",
    value: string,
  ) {
    if (!profile) {
      return;
    }

    await persistProfileOverrides(buildVariableOverride(profile, variableName, field, value));
  }

  async function persistProfileOverrides(nextOverrides: ProfileOverrides) {
    if (!profile) {
      return;
    }

    profile = applyProfileOverrides(profile, nextOverrides);
    await saveStoredProfile(profile);
    statusMessage = "profile overrides 已更新。HTML 不会直接重算；请把需要的选择写回 DSL 后再编译。";
  }

  async function applyPopulationSelectionToDsl() {
    if (!selectedPopulationVariable || !selectedPopulationValue) {
      return;
    }

    const action = applyPopulationSelectionAction(
      activeAuthoringBlockIndex,
      selectedPopulationVariable,
      selectedPopulationValue,
    );
    await applyWorkbenchDslAction(action);
  }

  async function applyVisitSelectionToDsl() {
    if (!selectedVisitVariable || !selectedVisitValue) {
      return;
    }

    const action = applyVisitSelectionAction(
      activeAuthoringBlockIndex,
      selectedVisitVariable,
      selectedVisitValue,
    );
    await applyWorkbenchDslAction(action);
  }

  function selectVariable(variableName: string) {
    selectedVariableName = variableName;
  }

  async function addVariableToSummaryDsl(variableName = selectedVariableName) {
    const action =
      authoringMode === "contrast"
        ? setContrastResponseVariableAction(activeAuthoringBlockIndex, variableName)
        : addVariableToSummaryAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function setVariableAsGroupBy(variableName = selectedVariableName) {
    const action =
      authoringMode === "contrast"
        ? setContrastGroupByAction(activeAuthoringBlockIndex, variableName)
        : setSummaryGroupByAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function writeVariableFilterToDsl(variableName = selectedVariableName) {
    const action = writeWhereFilterAction(
      activeAuthoringBlockIndex,
      variableName,
      profile?.resolved_profile.variable_previews[variableName]?.top_values?.[0]?.value ?? "",
    );
    await applyWorkbenchDslAction(action);
  }

  function generateAiReviewPacket() {
    if (!profile || !rawDataset) {
      return;
    }

    const result = generateAiReviewPacketAction(
      profile,
      rawDataset,
      aiGoal,
      aiFocusVariables,
    );
    aiReviewPacketText = result.packetText;
    statusMessage = result.statusMessage;
  }

  function previewAiSuggestions() {
    const result = previewAiSuggestionsAction(aiSuggestionText);
    aiPatchPreview = result.patchPreview;
    statusMessage = result.statusMessage;
  }

  async function applyAiSuggestions() {
    if (!profile) {
      return;
    }

    const result = applyAiSuggestionsAction(profile, aiSuggestionText);
    aiPatchPreview = result.patchPreview;
    await persistProfileOverrides(result.nextOverrides);
    statusMessage = result.statusMessage;
  }

  async function resetWorkbench() {
    await clearWorkbenchRegistry();
    rawDataset = null;
    datasetContexts = [];
    defaultDatasetContextId = null;
    profile = null;
    compileResponse = null;
    renderResponse = null;
    authoringMode = "contrast";
    resolvedAuthoringMode = "contrast";
    activeAuthoringBlockIndex = 0;
    dslSource = defaultContrastDsl;
    aiReviewPacketText = "";
    aiPatchPreview = "";
    await bootstrapWorkbench();
  }

  async function switchAuthoringMode(nextMode: WorkbenchAuthoringMode) {
    if (authoringMode === nextMode) {
      return;
    }

    authoringMode = nextMode;
    compileResponse = null;
    activeAuthoringBlockIndex = 0;
    dslSource = nextMode === "contrast" ? defaultContrastDsl : defaultDsl;
    lastDslMutation = {
      lineNumber: 1,
      lineText: dslSource.split("\n")[0] ?? "",
      reason: "mode switch",
    };
    await compileCurrentDsl();
    statusMessage = `已切换到 ${nextMode} authoring 模式。`;
  }

  async function activateAuthoringBlock(blockIndex: number) {
    if (activeAuthoringBlockIndex === blockIndex) {
      return;
    }

    activeAuthoringBlockIndex = blockIndex;
    const nextEntry = authoringBlockEntries.find((entry) => entry.blockIndex === blockIndex);
    if (nextEntry) {
      authoringMode = nextEntry.mode;
      statusMessage = `已切换到 ${nextEntry.title}。`;
    }

    // 多 block 工作流里，preview/provenance 必须显式跟随当前激活 block，
    // 不能继续沿用上一个 block 的 HTML 与 cell provenance。
    closeProvenanceDrawer();
    if (profile && compileResponse) {
      loading = true;
      try {
        renderResponse = await rerenderWorkbenchRuntime(
          profile,
          rawDataset,
          dslSource,
          compileResponse,
          previewMode,
          blockIndex,
        );
      } finally {
        loading = false;
      }
    }
  }

  function isControlLikeLevel(value: string, label: string) {
    const text = `${value} ${label}`.toLowerCase();
    return ["placebo", "control", "vehicle", "standard"].some((token) => text.includes(token));
  }

  function buildContrastLevelCandidates(
    variableName: string | null | undefined,
    levelValues: string[],
    selectedValues: string[],
    recommendedValues: string[],
    recommendedSource: ContrastLevelCandidate["provenance_source"] = "control_heuristic",
  ): ContrastLevelCandidate[] {
    return levelValues.map((value) => {
      const levelProfile = profile?.resolved_profile.variable_domains[variableName ?? ""]?.levels.find(
        (level) => level.value === value,
      );
      const label = levelProfile?.label ?? value;
      const retained = selectedValues.includes(value);
      const recovered = recommendedValues.includes(value);
      return {
        value,
        label,
        provenance: retained ? "retained" : recovered ? "recovered" : "catalog",
        provenance_source: retained
          ? "dsl"
          : recovered
            ? recommendedSource
            : "domain_catalog",
        provenance_detail: retained
          ? "来自当前 DSL 中已保留的 compare/reference 语句。"
          : recovered
            ? recommendedSource === "normalized_intent"
              ? "来自 compile 后的 normalized contrast intent。"
              : "来自当前分组值域与 control-like 启发式推荐。"
            : "来自当前分组变量的值域目录。UI 仅把它作为可选 level 展示。",
        recommended_control: isControlLikeLevel(value, label),
      };
    });
  }

  $: resolvedSemanticProfile = profile?.resolved_profile.dataset_semantic_profile;
  $: selectedVariable =
    profile?.resolved_profile.variable_catalog.find((variable) => variable.name === selectedVariableName) ?? null;
  $: selectedVariableOverride =
    (profile && profile.overrides.variable_overrides[selectedVariableName]) ?? null;
  $: selectedVariablePreview = profile?.resolved_profile.variable_previews[selectedVariableName] ?? null;
  $: populationValueOptions =
    profile?.resolved_profile.variable_previews[selectedPopulationVariable]?.top_values ?? [];
  $: visitValueOptions =
    profile?.resolved_profile.variable_previews[selectedVisitVariable]?.top_values ?? [];
  $: authoringBlockEntries = buildWorkbenchAuthoringBlockEntries(compileResponse);
  $: if (
    authoringBlockEntries.length > 0 &&
    !authoringBlockEntries.some((entry) => entry.blockIndex === activeAuthoringBlockIndex)
  ) {
    activeAuthoringBlockIndex = authoringBlockEntries[0].blockIndex;
  }
  $: activeSummaryAuthoring =
    compileResponse?.authoring?.summary_snapshots?.find(
      (snapshot) => snapshot.block_index === activeAuthoringBlockIndex,
    ) ?? null;
  $: activeContrastAuthoring =
    compileResponse?.authoring?.contrast_snapshots?.find(
      (snapshot) => snapshot.block_index === activeAuthoringBlockIndex,
    ) ?? null;
  // workbench 现在不再自行正则解析 DSL，而是直接消费后端 compile 返回的 authoring snapshot。
  // 这样 DSL 语法一旦变化，只需更新 core parser/normalizer，前端回显会自动跟随。
  $: dslBindings = buildDslBindingSnapshotFromCompile(compileResponse, activeAuthoringBlockIndex);
  $: algorithmBindings = buildDslAlgorithmSnapshotFromCompile(
    compileResponse,
    activeAuthoringBlockIndex,
  );
  $: resolvedAuthoringMode = resolveWorkbenchAuthoringMode(compileResponse);
  $: if (compileResponse?.authoring?.active_block_kind && authoringBlockEntries.length === 0) {
    activeAuthoringBlockIndex = resolveActiveAuthoringBlockIndex(compileResponse);
  }
  $: if (authoringBlockEntries.length > 0) {
    authoringMode =
      authoringBlockEntries.find((entry) => entry.blockIndex === activeAuthoringBlockIndex)?.mode ??
      resolvedAuthoringMode;
  }
  $: activeAuthoringBlockTitle =
    authoringBlockEntries.find((entry) => entry.blockIndex === activeAuthoringBlockIndex)?.title ??
    `${authoringMode === "contrast" ? "Contrast" : "Summary"} #${activeAuthoringBlockIndex + 1}`;
  // contrast helper 优先吃 compile 后的标准化意图，再用 profile/preview 做 candidate autofill，
  // 避免前端重新复制 paired/binary 语义推断。
  $: activeContrastIntent = compileResponse?.normalized_contrasts?.[0] ?? null;
  $: contrastMode = (compileResponse?.normalized_contrasts?.length ?? 0) > 0;
  $: recommendedContrastSubjectVariable =
    activeContrastIntent?.subject_variable?.value?.value ??
    resolvedSemanticProfile?.subject_id_variable ??
    null;
  $: activeContrastResponseVariable =
    activeContrastAuthoring?.response_variable ??
    activeContrastIntent?.response_variable?.value ??
    null;
  $: compareStrategyCandidates = ["reference_vs", "all_vs_control", "pairwise", "trend"];
  $: groupLevelCandidates =
    (dslBindings.groupBy &&
      profile?.resolved_profile.variable_domains[dslBindings.groupBy]?.levels.map((level) => level.value)) ??
    [];
  $: recommendedReferenceLevel =
    algorithmBindings.referenceLevel ??
    activeContrastIntent?.contrast_scope?.reference?.level_value ??
    groupLevelCandidates.find((value) => {
      const level = profile?.resolved_profile.variable_domains[dslBindings.groupBy ?? ""]?.levels.find(
        (item) => item.value === value,
      );
      return isControlLikeLevel(value, level?.label ?? value);
    }) ??
    groupLevelCandidates[0] ??
    null;
  $: rawComparatorLevelCandidates = groupLevelCandidates.filter(
    (level) => level !== (algorithmBindings.referenceLevel ?? recommendedReferenceLevel),
  );
  $: recommendedComparatorLevels =
    algorithmBindings.comparatorLevels.length > 0
      ? algorithmBindings.comparatorLevels
      : rawComparatorLevelCandidates.slice(0, 1);
  $: referenceLevelCandidates = buildContrastLevelCandidates(
    dslBindings.groupBy,
    groupLevelCandidates,
    algorithmBindings.referenceLevel ? [algorithmBindings.referenceLevel] : [],
    recommendedReferenceLevel ? [recommendedReferenceLevel] : [],
    activeContrastIntent?.contrast_scope?.reference?.level_value ? "normalized_intent" : "control_heuristic",
  );
  $: comparatorLevelCandidates = buildContrastLevelCandidates(
    dslBindings.groupBy,
    groupLevelCandidates,
    algorithmBindings.comparatorLevels,
    recommendedComparatorLevels,
    "control_heuristic",
  );
  $: responseAnalysisType =
    (activeContrastResponseVariable &&
      profile?.resolved_profile.variable_catalog.find(
        (variable) => variable.name === activeContrastResponseVariable,
      )?.analysis_type?.toLowerCase()) ??
    "";
  $: effectTypeCandidates =
    responseAnalysisType === "binary" || responseAnalysisType === "categorical"
      ? ["risk_difference", "risk_ratio", "odds_ratio"]
      : [];
  $: pairedStrategyCandidates = ["all_vs_control", "reference_vs", "pairwise"];
  $: recommendedCompareStrategy =
    activeContrastIntent?.contrast_scope?.compare_strategy ?? "pairwise";
  $: recommendedEffectType =
    effectTypeCandidates.length > 0
      ? activeContrastIntent?.estimand?.value?.effect_type ?? (effectTypeCandidates[0] ?? null)
      : null;
  $: successLevelCandidates =
    (activeContrastResponseVariable &&
      profile?.resolved_profile.variable_previews[activeContrastResponseVariable]
        ?.positive_value_candidates) ??
    [];
  $: recommendedContrastSuccessLevel =
    activeContrastIntent?.binary_success_level?.value ??
    (activeContrastResponseVariable
      ? profile?.resolved_profile.variable_previews[activeContrastResponseVariable]
          ?.preferred_positive_value
      : null) ??
    successLevelCandidates[0] ??
    null;
  $: contrastVisitVariable =
    dslBindings.visitVariable ??
    activeContrastIntent?.contrast_scope?.visit_axis?.value ??
    resolvedSemanticProfile?.visit_variable ??
    null;
  $: pairedVariable =
    algorithmBindings.pairedVariable ??
    activeContrastIntent?.contrast_scope?.paired_variable?.value ??
    resolvedSemanticProfile?.visit_variable ??
    null;
  $: pairedLevelValues =
    (pairedVariable
      ? profile?.resolved_profile.variable_domains[pairedVariable]?.levels.map((level) => level.value)
      : []) ?? [];
  $: recommendedPairedReferenceLevel =
    algorithmBindings.pairedReferenceLevel ??
    activeContrastIntent?.contrast_scope?.paired_reference?.level_value ??
    pairedLevelValues.find((value) => value.toLowerCase().includes("base")) ??
    pairedLevelValues[0] ??
    null;
  $: rawPairedComparatorLevels = pairedLevelValues.filter(
    (level) => level !== (algorithmBindings.pairedReferenceLevel ?? recommendedPairedReferenceLevel),
  );
  $: recommendedPairedComparatorLevels =
    algorithmBindings.pairedComparatorLevels.length > 0
      ? algorithmBindings.pairedComparatorLevels
      : rawPairedComparatorLevels.slice(0, 1);
  $: pairedReferenceLevelCandidates = buildContrastLevelCandidates(
    pairedVariable,
    pairedLevelValues,
    algorithmBindings.pairedReferenceLevel ? [algorithmBindings.pairedReferenceLevel] : [],
    recommendedPairedReferenceLevel ? [recommendedPairedReferenceLevel] : [],
    activeContrastIntent?.contrast_scope?.paired_reference?.level_value
      ? "normalized_intent"
      : "control_heuristic",
  );
  $: pairedComparatorLevelCandidates = buildContrastLevelCandidates(
    pairedVariable,
    pairedLevelValues,
    algorithmBindings.pairedComparatorLevels,
    recommendedPairedComparatorLevels,
    "domain_catalog",
  );
  $: recommendedPairedStrategy =
    algorithmBindings.pairedStrategy ??
    activeContrastIntent?.contrast_scope?.paired_compare_strategy ??
    (pairedVariable ? "pairwise" : null);
  $: pairedSubjectVariable =
    algorithmBindings.subjectVariable ?? recommendedContrastSubjectVariable ?? null;
  $: pairedWarning =
    pairedVariable && !pairedSubjectVariable
      ? "当前还缺少 subject，paired provider 无法形成同一受试者的前后配对。"
      : null;
  $: if (
    populationValueOptions.length > 0 &&
    !populationValueOptions.some((item) => item.value === selectedPopulationValue)
  ) {
    selectedPopulationValue =
      profile?.resolved_profile.variable_previews[selectedPopulationVariable]?.preferred_positive_value ??
      populationValueOptions[0].value;
  }
  $: if (
    visitValueOptions.length > 0 &&
    !visitValueOptions.some((item) => item.value === selectedVisitValue)
  ) {
    selectedVisitValue = visitValueOptions[0].value;
  }
  $: bootstrapStageLabel = bootstrapStageToLabel(bootstrapStage);
  $: if (profile) {
    void refreshAlgorithmCapability(algorithmBindings.methodName ?? "auto");
  }

  function handleProvenanceClick(
    event: CustomEvent<{
      cellId: string | null;
      provenanceKey: string | null;
      inspectorKind: string | null;
      inspectorId: string | null;
      text: string;
    }>,
  ) {
    ({
      open: provenanceDrawerOpen,
      selectedInspectorKind,
      selectedInspectorId,
      selectedCellId,
      selectedProvenanceKey,
      selectedCellText,
      selectedCellProvenance,
      selectedLayoutNodeProvenance,
      selectedLayoutCell,
    } = openProvenanceDrawerAction(event.detail, renderResponse));
  }

  function closeProvenanceDrawer() {
    ({
      open: provenanceDrawerOpen,
      selectedInspectorKind,
      selectedInspectorId,
      selectedCellId,
      selectedProvenanceKey,
      selectedCellText,
      selectedCellProvenance,
      selectedLayoutNodeProvenance,
      selectedLayoutCell,
    } = buildClosedProvenanceDrawerState());
  }

  function focusDslMutation(mutation: DslMutation) {
    queueMicrotask(() => {
      if (!dslEditor) {
        return;
      }

      const lines = dslSource.split("\n");
      const lineIndex = mutation.lineNumber - 1;
      const start = lines.slice(0, lineIndex).reduce((total, line) => total + line.length + 1, 0);
      const end = start + (lines[lineIndex]?.length ?? 0);
      dslEditor.focus();
      dslEditor.setSelectionRange(start, end);
    });
  }

  function describeActivePopulationBinding() {
    return describePopulationBindingFromRuntime(dslBindings, resolvedSemanticProfile);
  }

  function describeActiveVisitBinding() {
    return describeVisitBindingFromRuntime(dslBindings, resolvedSemanticProfile);
  }

  async function applyProfileTreatmentToDsl() {
    const treatmentVariable = resolvedSemanticProfile?.treatment_variable?.trim();
    if (!treatmentVariable) {
      return;
    }

    selectedVariableName = treatmentVariable;
    await setVariableAsGroupBy();
    statusMessage = `已把 metadata 中的 treatment 变量写入 DSL by: ${treatmentVariable}`;
  }

  async function updateMethodInDsl(methodName: string) {
    const action = setSummaryMethodAction(activeAuthoringBlockIndex, methodName);
    await applyWorkbenchDslAction(action);
  }

  async function updateAnalysisVariablesInDsl(variableNames: string[]) {
    const action = setSummaryVariablesAction(activeAuthoringBlockIndex, variableNames);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryStatsInDsl(
    variableKind: "continuous" | "categorical" | "binary",
    metricNames: string[],
  ) {
    const action = setSummaryStatsAction(activeAuthoringBlockIndex, variableKind, metricNames);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryGroupVariableInDsl(variableName: string | null) {
    const action = setSummaryGroupByAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryCompareInDsl(enabled: boolean, methodName: string) {
    const action = setSummaryCompareAction(activeAuthoringBlockIndex, enabled, methodName);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryCompareResultColumnsInDsl(columnNames: string[]) {
    const action = setSummaryCompareResultColumnsAction(activeAuthoringBlockIndex, columnNames);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryComparePolicyInDsl(
    variableKind: "continuous" | "categorical",
    policyName: string,
  ) {
    const action = setSummaryComparePolicyAction(activeAuthoringBlockIndex, variableKind, policyName);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryCompareSettingInDsl(settingName: string, settingValue: string) {
    const action = setSummaryCompareSettingAction(activeAuthoringBlockIndex, settingName, settingValue);
    await applyWorkbenchDslAction(action);
  }

  async function updateSummaryOrdinalVariablesInDsl(variableNames: string[]) {
    const action = setSummaryOrdinalVariablesAction(activeAuthoringBlockIndex, variableNames);
    await applyWorkbenchDslAction(action);
  }

  async function updateAdjustVariablesInDsl(variableNames: string[]) {
    const action = setSummaryAdjustVariablesAction(activeAuthoringBlockIndex, variableNames);
    await applyWorkbenchDslAction(action);
  }

  async function updateSubjectVariableInDsl(variableName: string) {
    const action = setContrastSubjectVariableAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function enableVisitAxisInDsl(variableName: string) {
    const action = applyVisitAxisAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function updateSuccessLevelInDsl(successLevel: string) {
    const action = setContrastSuccessLevelAction(activeAuthoringBlockIndex, successLevel);
    await applyWorkbenchDslAction(action);
  }

  async function updateCompareStrategyInDsl(strategy: string) {
    const action = setContrastCompareStrategyAction(
      activeAuthoringBlockIndex,
      strategy,
      strategy === "all_vs_control" ? recommendedReferenceLevel : null,
    );
    await applyWorkbenchDslAction(action);
  }

  async function updateEffectTypeInDsl(effectType: string) {
    const action = setContrastEffectTypeAction(activeAuthoringBlockIndex, effectType);
    await applyWorkbenchDslAction(action);
  }

  async function updateDecisionInDsl(
    family: string,
    direction?: string | null,
    margin?: string | null,
    marginLower?: string | null,
    marginUpper?: string | null,
  ) {
    const action = setContrastDecisionAction(
      activeAuthoringBlockIndex,
      family,
      direction,
      margin?.trim() ?? null,
      marginLower?.trim() ?? null,
      marginUpper?.trim() ?? null,
    );
    await applyWorkbenchDslAction(action);
  }

  async function updateAlphaInDsl(alpha: string) {
    const action = setContrastAlphaAction(activeAuthoringBlockIndex, alpha.trim());
    await applyWorkbenchDslAction(action);
  }

  async function updateSidednessInDsl(sidedness: string) {
    const action = setContrastSidednessAction(activeAuthoringBlockIndex, sidedness);
    await applyWorkbenchDslAction(action);
  }

  async function updatePairedVariableInDsl(variableName: string) {
    const action = setContrastPairedVariableAction(activeAuthoringBlockIndex, variableName);
    await applyWorkbenchDslAction(action);
  }

  async function removeVisitAxisInDsl() {
    const action = removeVisitAxisAction(activeAuthoringBlockIndex);
    await applyWorkbenchDslAction(action);
  }

  async function removePairedInDsl() {
    const action = removeContrastPairedAction(activeAuthoringBlockIndex);
    await applyWorkbenchDslAction(action);
  }

  async function updatePairedStrategyInDsl(strategy: string) {
    const action = setContrastPairedStrategyAction(
      activeAuthoringBlockIndex,
      strategy,
      strategy === "all_vs_control" ? recommendedPairedReferenceLevel : null,
    );
    await applyWorkbenchDslAction(action);
  }

  async function updatePairedAllVsControlInDsl(referenceLevel: string) {
    const action = setContrastPairedStrategyAction(
      activeAuthoringBlockIndex,
      "all_vs_control",
      referenceLevel,
    );
    await applyWorkbenchDslAction(action);
  }

  async function updateCompareAllVsControlInDsl(referenceLevel: string) {
    const action = setContrastCompareStrategyAction(
      activeAuthoringBlockIndex,
      "all_vs_control",
      referenceLevel,
    );
    await applyWorkbenchDslAction(action);
  }

  async function updateCompareReferenceVsInDsl(referenceLevel: string, comparatorLevel: string) {
    if (!referenceLevel || !comparatorLevel || referenceLevel === comparatorLevel) {
      return;
    }

    const action = setContrastCompareReferenceAction(
      activeAuthoringBlockIndex,
      referenceLevel,
      [comparatorLevel],
    );
    await applyWorkbenchDslAction(action);
  }

  async function updatePairedReferenceVsInDsl(
    referenceLevel: string,
    comparatorLevel: string,
  ) {
    if (!referenceLevel || !comparatorLevel || referenceLevel === comparatorLevel) {
      return;
    }

    const action = setContrastPairedReferenceAction(
      activeAuthoringBlockIndex,
      referenceLevel,
      [comparatorLevel],
    );
    await applyWorkbenchDslAction(action);
  }

  async function updateReportItemsInDsl(reportItems: string[]) {
    const action = setSummaryReportItemsAction(activeAuthoringBlockIndex, reportItems);
    await applyWorkbenchDslAction(action);
  }

  async function refreshAlgorithmCapability(methodName: string) {
    if (lastCapabilityMethod === methodName && algorithmCapability) {
      return;
    }

    algorithmCapabilityLoading = true;
    try {
      algorithmCapability = await describePluginCapability(methodName);
      lastCapabilityMethod = methodName;
    } finally {
      algorithmCapabilityLoading = false;
    }
  }

  function setBootstrapStage(stage: BootstrapStage) {
    bootstrapStage = stage;
    statusMessage = bootstrapStageMessage(stage);
  }

  async function loadContrastDemoDsl() {
    dslSource = defaultContrastDsl;
    lastDslMutation = {
      lineNumber: 1,
      lineText: dslSource.split("\n")[0] ?? "",
      reason: "contrast demo reset",
    };
    focusDslMutation(lastDslMutation);
    await compileCurrentDsl();
    statusMessage = "已恢复可运行的 contrast demo DSL：ADSL / AGE / TRT01A / all_vs_control。";
  }

  function formatBlockValue(value: string | null | undefined, fallback = "-") {
    const trimmed = value?.trim() ?? "";
    return trimmed.length > 0 ? trimmed : fallback;
  }

  function buildActiveBlockSummaryItems(
    mode: WorkbenchAuthoringMode,
    bindingSnapshot: DslBindingSnapshot,
    currentProfile: StoredProfile | null,
    summarySnapshot: SummaryAuthoringSnapshotPayload | null,
    contrastSnapshot: ContrastAuthoringSnapshotPayload | null,
    algorithmSnapshot: DslAlgorithmSnapshot,
  ) {
    if (mode === "contrast") {
      return [
        {
          label: "Dataset",
          value: formatBlockValue(bindingSnapshot.datasetName ?? currentProfile?.dataset_name, "-"),
        },
        {
          label: "Endpoint",
          value: formatBlockValue(
            contrastSnapshot?.response_variable ??
              contrastSnapshot?.endpoint_variable ??
              contrastSnapshot?.analysis_variable,
            "-",
          ),
        },
        {
          label: "Group By",
          value: formatBlockValue(
            bindingSnapshot.groupBy ??
              currentProfile?.resolved_profile.dataset_semantic_profile.treatment_variable,
            "-",
          ),
        },
        {
          label: "Population",
          value: formatBlockValue(bindingSnapshot.populationVariable, "未写入"),
        },
      ];
    }

    return [
      {
        label: "Variables",
        value:
          summarySnapshot?.variables && summarySnapshot.variables.length > 0
            ? summarySnapshot.variables.join(" + ")
            : "-",
      },
      {
        label: "By",
        value: formatBlockValue(bindingSnapshot.groupBy, "Overall"),
      },
      {
        label: "Population",
        value: formatBlockValue(bindingSnapshot.populationVariable, "未写入"),
      },
      {
        label: "Simple Comparison",
        value: algorithmSnapshot.compareEnabled
          ? formatBlockValue(algorithmSnapshot.compareMethodName, "auto")
          : "未启用",
      },
    ];
  }

  $: activeBlockSummaryTitle = `当前 ${authoringMode === "contrast" ? "Contrast" : "Summary"} Block`;
  $: activeBlockSummaryItems = buildActiveBlockSummaryItems(
    authoringMode,
    dslBindings,
    profile,
    activeSummaryAuthoring,
    activeContrastAuthoring,
    algorithmBindings,
  );
</script>

<div class="table-workbench-surface">
  <WorkbenchToolbar
    {statusMessage}
    stage={bootstrapStage}
    stageLabel={bootstrapStageLabel}
    {loading}
    mode={authoringMode}
    activeBlockIndex={activeAuthoringBlockIndex}
    blockEntries={authoringBlockEntries}
    onReprofile={reprofileDataset}
    onCompile={compileCurrentDsl}
    onReset={resetWorkbench}
    onModeChange={switchAuthoringMode}
    onBlockSelect={activateAuthoringBlock}
  />

  {#if bootstrapError}
    <div class="bootstrap-banner">
      <strong>Bootstrap Error</strong>
      <span>{bootstrapError}</span>
    </div>
  {/if}

  <div class="grid">
    <div class="column-stack">
      <!-- 左列按“数据 -> 变量 -> 语义 -> DSL authoring”分层，前端只提供入口与状态展示。 -->
      <DataProfilePanel
        {datasetContexts}
        {defaultDatasetContextId}
        currentDatasetContextId={rawDataset?.datasetContextId ?? null}
        {loading}
        onSelectDataset={selectDatasetContext}
        onSetDefaultDataset={setDefaultDatasetContext}
        onDeleteDataset={deleteDatasetContext}
        onImportDataset={importDatasetAsNewVersion}
        onRenameDataset={renameDatasetGroup}
      />
      <VariableWorkbenchPanel
        {profile}
        {loading}
        bind:selectedVariableName
        onSelectVariable={selectVariable}
        onUpdateVariableOverride={updateVariableOverride}
        onAddVariableToSummaryDsl={addVariableToSummaryDsl}
        onSetVariableAsGroupBy={setVariableAsGroupBy}
        onWriteVariableFilterToDsl={writeVariableFilterToDsl}
      />
      <SemanticBindingsPanel
        {profile}
        {loading}
        {resolvedSemanticProfile}
        {dslBindings}
        bind:selectedPopulationVariable
        bind:selectedPopulationValue
        bind:selectedVisitVariable
        bind:selectedVisitValue
        {populationValueOptions}
        {visitValueOptions}
        {describeActivePopulationBinding}
        {describeActiveVisitBinding}
        onUpdateDatasetOverride={updateDatasetOverride}
        onUpdatePopulationVariables={updatePopulationVariables}
        onApplyPopulationSelectionToDsl={applyPopulationSelectionToDsl}
        onApplyVisitSelectionToDsl={applyVisitSelectionToDsl}
        onApplyProfileTreatmentToDsl={applyProfileTreatmentToDsl}
      />
      {#if authoringMode === "summary"}
        <SummaryAuthoringPanel
          {profile}
          rawCsvText={rawDataset?.csvText ?? null}
          {loading}
          {algorithmBindings}
          analysisVariables={activeSummaryAuthoring?.variables ?? []}
          groupVariable={dslBindings.groupBy}
          onAnalysisVariablesChange={updateAnalysisVariablesInDsl}
          onGroupVariableChange={updateSummaryGroupVariableInDsl}
          onStatsChange={updateSummaryStatsInDsl}
          onCompareChange={updateSummaryCompareInDsl}
          onCompareResultColumnsChange={updateSummaryCompareResultColumnsInDsl}
          onComparePolicyChange={updateSummaryComparePolicyInDsl}
          onCompareSettingChange={updateSummaryCompareSettingInDsl}
          onOrdinalVariablesChange={updateSummaryOrdinalVariablesInDsl}
        />
      {:else}
        <ContrastAuthoringPanel
          {profile}
          {loading}
          {dslBindings}
          {algorithmBindings}
          capability={algorithmCapability}
          capabilityLoading={algorithmCapabilityLoading}
          responseVariable={activeContrastResponseVariable}
          {compareStrategyCandidates}
          {referenceLevelCandidates}
          {comparatorLevelCandidates}
          {recommendedReferenceLevel}
          {recommendedComparatorLevels}
          {effectTypeCandidates}
          {recommendedCompareStrategy}
          bind:compareStrategyView
          {recommendedEffectType}
          recommendedSubjectVariable={recommendedContrastSubjectVariable}
          recommendedSuccessLevel={recommendedContrastSuccessLevel}
          {successLevelCandidates}
          pairedVariable={pairedVariable}
          pairedStrategyCandidates={pairedStrategyCandidates}
          pairedReferenceLevelCandidates={pairedReferenceLevelCandidates}
          pairedComparatorLevelCandidates={pairedComparatorLevelCandidates}
          recommendedPairedStrategy={recommendedPairedStrategy}
          bind:pairedStrategyView
          recommendedPairedReferenceLevel={recommendedPairedReferenceLevel}
          recommendedPairedComparatorLevels={recommendedPairedComparatorLevels}
          pairedWarning={pairedWarning}
          visitMode={dslBindings.visitMode}
          visitVariable={contrastVisitVariable}
          demoDslSource={defaultContrastDsl}
          onLoadDemoDsl={loadContrastDemoDsl}
          onMethodChange={updateMethodInDsl}
          onAdjustVariablesChange={updateAdjustVariablesInDsl}
          onReportItemsChange={updateReportItemsInDsl}
          onCompareStrategyChange={updateCompareStrategyInDsl}
          onCompareAllVsControlChange={updateCompareAllVsControlInDsl}
          onCompareReferenceVsChange={updateCompareReferenceVsInDsl}
          onEffectTypeChange={updateEffectTypeInDsl}
          onDecisionChange={updateDecisionInDsl}
          onAlphaChange={updateAlphaInDsl}
          onSidednessChange={updateSidednessInDsl}
          onPairedVariableChange={updatePairedVariableInDsl}
          onPairedStrategyChange={updatePairedStrategyInDsl}
          onPairedAllVsControlChange={updatePairedAllVsControlInDsl}
          onPairedReferenceVsChange={updatePairedReferenceVsInDsl}
          onSubjectVariableChange={updateSubjectVariableInDsl}
          onSuccessLevelChange={updateSuccessLevelInDsl}
          onVisitAxisEnable={enableVisitAxisInDsl}
          onVisitAxisDisable={removeVisitAxisInDsl}
          onPairedDisable={removePairedInDsl}
        />
      {/if}
    </div>

    <DslAuthoringPanel
      {profile}
      {rawDataset}
      bind:dslSource
      bind:aiGoal
      bind:aiFocusVariables
      bind:aiSuggestionText
      bind:editorElement={dslEditor}
      {aiReviewPacketText}
      {aiPatchPreview}
      {lastDslMutation}
      {activeBlockSummaryTitle}
      {activeBlockSummaryItems}
      dslExamples={resolvedAuthoringMode === "contrast" ? contrastDslExamples : []}
      onGenerateAiReviewPacket={generateAiReviewPacket}
      onPreviewAiSuggestions={previewAiSuggestions}
      onApplyAiSuggestions={applyAiSuggestions}
    />

    <PreviewDiagnosticsPanel
      {compileResponse}
      {renderResponse}
      {profile}
      activeBlockIndex={activeAuthoringBlockIndex}
      activeBlockTitle={activeAuthoringBlockTitle}
      activeBlockMode={authoringMode}
      {loading}
      selectedPreviewMode={previewMode}
      onPreviewModeChange={updatePreviewMode}
      onProvenanceClick={handleProvenanceClick}
    />
  </div>

  <InspectorDrawer
    open={provenanceDrawerOpen}
    inspectorKind={selectedInspectorKind}
    inspectorId={selectedInspectorId}
    cellId={selectedCellId}
    provenanceKey={selectedProvenanceKey}
    cellText={selectedCellText}
    valueProvenance={selectedCellProvenance}
    layoutNodeProvenance={selectedLayoutNodeProvenance}
    layoutCell={selectedLayoutCell}
    onClose={closeProvenanceDrawer}
  />
</div>

<style>
  .table-workbench-surface {
    padding: 24px;
    color: #162028;
    background:
      radial-gradient(circle at top left, rgba(206, 233, 225, 0.7), transparent 28%),
      linear-gradient(180deg, #f7f4ec 0%, #f2eee4 100%);
    min-height: 100vh;
    font-family: "Iowan Old Style", "Palatino Linotype", serif;
  }

  .column-stack {
    display: grid;
    gap: 18px;
    align-content: start;
  }

  .grid {
    display: grid;
    gap: 18px;
    align-items: start;
    grid-template-columns: 1.05fr 1.15fr 1fr;
  }

  .bootstrap-banner {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
    margin-bottom: 18px;
    border-radius: 16px;
    background: linear-gradient(135deg, #f1ddd7, #f7ece7);
    border: 1px solid rgba(128, 63, 43, 0.16);
    color: #6b2f20;
  }

  @media (max-width: 1100px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
