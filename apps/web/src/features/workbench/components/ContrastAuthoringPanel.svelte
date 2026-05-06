<script lang="ts">
  import { createEmptyDslAlgorithmSnapshot, createEmptyDslBindingSnapshot } from "../authoringSnapshots";
  import AlgorithmWorkbenchPanel from "./AlgorithmWorkbenchPanel.svelte";
  import type {
    ContrastLevelCandidate,
    DslAlgorithmSnapshot,
    DslBindingSnapshot,
    PluginCapabilityDescriptor,
    StoredProfile,
  } from "../types";

  export let profile: StoredProfile | null = null;
  export let loading = false;
  export let dslBindings: DslBindingSnapshot = createEmptyDslBindingSnapshot();
  export let algorithmBindings: DslAlgorithmSnapshot = createEmptyDslAlgorithmSnapshot();
  export let capability: PluginCapabilityDescriptor | null = null;
  export let capabilityLoading = false;
  export let responseVariable: string | null = null;
  export let compareStrategyCandidates: string[] = [];
  export let referenceLevelCandidates: ContrastLevelCandidate[] = [];
  export let comparatorLevelCandidates: ContrastLevelCandidate[] = [];
  export let recommendedCompareStrategy: string | null = null;
  export let recommendedReferenceLevel: string | null = null;
  export let recommendedComparatorLevels: string[] = [];
  export let compareStrategyView = "";
  export let effectTypeCandidates: string[] = [];
  export let recommendedEffectType: string | null = null;
  export let recommendedSubjectVariable: string | null = null;
  export let recommendedSuccessLevel: string | null = null;
  export let successLevelCandidates: string[] = [];
  export let pairedVariable: string | null = null;
  export let pairedStrategyCandidates: string[] = [];
  export let pairedReferenceLevelCandidates: ContrastLevelCandidate[] = [];
  export let pairedComparatorLevelCandidates: ContrastLevelCandidate[] = [];
  export let recommendedPairedStrategy: string | null = null;
  export let recommendedPairedReferenceLevel: string | null = null;
  export let recommendedPairedComparatorLevels: string[] = [];
  export let pairedStrategyView = "";
  export let pairedWarning: string | null = null;
  export let visitMode: "filter" | "axis" | null = null;
  export let visitVariable: string | null = null;
  export let demoDslSource = "";
  export let onLoadDemoDsl: () => void | Promise<void> = () => {};
  export let onMethodChange: (methodName: string) => void | Promise<void> = () => {};
  export let onAdjustVariablesChange: (variableNames: string[]) => void | Promise<void> = () => {};
  export let onReportItemsChange: (reportItems: string[]) => void | Promise<void> = () => {};
  export let onCompareStrategyChange: (strategy: string) => void | Promise<void> = () => {};
  export let onCompareAllVsControlChange: (referenceLevel: string) => void | Promise<void> = () => {};
  export let onCompareReferenceVsChange: (
    referenceLevel: string,
    comparatorLevel: string,
  ) => void | Promise<void> = () => {};
  export let onEffectTypeChange: (effectType: string) => void | Promise<void> = () => {};
  export let onDecisionChange: (
    family: string,
    direction?: string | null,
    margin?: string | null,
    marginLower?: string | null,
    marginUpper?: string | null,
  ) => void | Promise<void> = () => {};
  export let onAlphaChange: (alpha: string) => void | Promise<void> = () => {};
  export let onSidednessChange: (sidedness: string) => void | Promise<void> = () => {};
  export let onPairedVariableChange: (variableName: string) => void | Promise<void> = () => {};
  export let onPairedStrategyChange: (strategy: string) => void | Promise<void> = () => {};
  export let onPairedAllVsControlChange: (referenceLevel: string) => void | Promise<void> = () => {};
  export let onPairedReferenceVsChange: (
    referenceLevel: string,
    comparatorLevel: string,
  ) => void | Promise<void> = () => {};
  export let onSubjectVariableChange: (variableName: string) => void | Promise<void> = () => {};
  export let onSuccessLevelChange: (successLevel: string) => void | Promise<void> = () => {};
  export let onVisitAxisEnable: (variableName: string) => void | Promise<void> = () => {};
  export let onVisitAxisDisable: () => void | Promise<void> = () => {};
  export let onPairedDisable: () => void | Promise<void> = () => {};

  const decisionFamilyCandidates = ["superiority", "non_inferiority", "equivalence"];
  const decisionDirectionCandidates = ["higher_better", "lower_better"];
  const sidednessCandidates = ["one_sided", "two_sided"];
  let layerExpanded = false;
  let pairedExpanded = false;
  let comparisonMode: "horizontal" | "longitudinal" = "horizontal";
  let userSelectedComparisonMode = false;
  let selectedReferenceLevel = "";
  let selectedComparatorLevel = "";
  let selectedPairedReferenceLevel = "";
  let selectedPairedComparatorLevel = "";
  let selectedLayerVariable = "";
  let selectedPairedVariable = "";
  let currentCompareStrategy = "pairwise";
  let currentPairedStrategy = "pairwise";

  function activeDecisionFamily() {
    return algorithmBindings.decisionFamily ?? "superiority";
  }

  function activeDecisionDirection() {
    return algorithmBindings.decisionDirection ?? "higher_better";
  }

  function defaultDecisionAlpha() {
    return "0.05";
  }

  function defaultDecisionSidedness() {
    return activeDecisionFamily() === "non_inferiority" ? "one_sided" : "two_sided";
  }

  function activeDecisionMargin() {
    return algorithmBindings.decisionMargin ?? "";
  }

  function activeDecisionMarginLower() {
    return algorithmBindings.decisionMarginLower ?? "";
  }

  function activeDecisionMarginUpper() {
    return algorithmBindings.decisionMarginUpper ?? "";
  }

  function equivalenceUsesSymmetricMargin() {
    const lower = activeDecisionMarginLower();
    const upper = activeDecisionMarginUpper();
    if (!lower || !upper) {
      return true;
    }
    return lower === upper;
  }

  function activeCompareStrategy() {
    return currentCompareStrategy;
  }

  function activePairedStrategy() {
    return currentPairedStrategy;
  }

  function selectedChip(
    currentValue: string | null | undefined,
    candidateValue: string,
    recommendedValue: string | null | undefined,
  ) {
    return currentValue === candidateValue || (!currentValue && recommendedValue === candidateValue);
  }

  function compareStrategyLabel(strategy: string) {
    if (strategy === "reference_vs") {
      return "Reference vs";
    }
    if (strategy === "all_vs_control") {
      return "All vs control";
    }
    if (strategy === "pairwise") {
      return "Pairwise";
    }
    return "Trend";
  }

  function activeReferenceSelection() {
    return selectedReferenceLevel || algorithmBindings.referenceLevel || recommendedReferenceLevel || "";
  }

  function activeComparatorSelection() {
    if (selectedComparatorLevel) {
      return selectedComparatorLevel;
    }
    if (algorithmBindings.compareStrategy === "reference_vs" && algorithmBindings.comparatorLevels.length > 0) {
      return algorithmBindings.comparatorLevels[0];
    }
    if (activeCompareStrategy() === "reference_vs" && recommendedComparatorLevels.length > 0) {
      return recommendedComparatorLevels[0];
    }
    return "";
  }

  function activePairedReferenceSelection() {
    return selectedPairedReferenceLevel || algorithmBindings.pairedReferenceLevel || recommendedPairedReferenceLevel || "";
  }

  function activePairedComparatorSelection() {
    if (selectedPairedComparatorLevel) {
      return selectedPairedComparatorLevel;
    }
    if (
      algorithmBindings.pairedStrategy === "reference_vs" &&
      algorithmBindings.pairedComparatorLevels.length > 0
    ) {
      return algorithmBindings.pairedComparatorLevels[0];
    }
    if (activePairedStrategy() === "reference_vs" && recommendedPairedComparatorLevels.length > 0) {
      return recommendedPairedComparatorLevels[0];
    }
    return "";
  }

  function horizontalStrategyDescription() {
    if (activeCompareStrategy() === "pairwise") {
      return "将按全部 treatment level 自动展开两两比较。";
    }
    if (activeCompareStrategy() === "trend") {
      return "将按组水平顺序或显式 score 执行趋势检验。";
    }
    if (activeCompareStrategy() === "all_vs_control") {
      return "选择一个 control，其余 level 自动作为 comparator 展开。";
    }
    return "手动指定一个 reference 和一个 comparator。";
  }

  function pairedStrategyDescription() {
    if (activePairedStrategy() === "pairwise") {
      return "默认两两比较。";
    }
    if (activePairedStrategy() === "all_vs_control") {
      return "选择一个 control visit。";
    }
    return "手动指定 reference 和 comparator。";
  }

  function candidateOptionsExceptKeepingSelected(
    candidates: ContrastLevelCandidate[],
    excludedValue: string,
    selectedValue: string,
  ) {
    return candidates.filter(
      (candidate) => candidate.value !== excludedValue || candidate.value === selectedValue,
    );
  }

  function changeCompareStrategy(strategy: string) {
    compareStrategyView = strategy;
    currentCompareStrategy = strategy;
    if (strategy === "pairwise" || strategy === "trend") {
      selectedComparatorLevel = "";
      void onCompareStrategyChange(strategy);
      return;
    }

    const nextReferenceLevel =
      activeReferenceSelection() || recommendedReferenceLevel || referenceLevelCandidates[0]?.value || "";
    if (nextReferenceLevel) {
      selectedReferenceLevel = nextReferenceLevel;
    }

    if (strategy === "all_vs_control") {
      selectedComparatorLevel = "";
      if (nextReferenceLevel) {
        void onCompareAllVsControlChange(nextReferenceLevel);
      }
      return;
    }

    if (strategy === "reference_vs") {
      const nextComparatorLevel =
        selectedComparatorLevel ||
        activeComparatorSelection() ||
        recommendedComparatorLevels.find((value) => value !== nextReferenceLevel) ||
        comparatorLevelCandidates.find((candidate) => candidate.value !== nextReferenceLevel)?.value ||
        "";

      if (nextComparatorLevel && nextComparatorLevel !== nextReferenceLevel) {
        selectedComparatorLevel = nextComparatorLevel;
        if (nextReferenceLevel) {
          void onCompareReferenceVsChange(nextReferenceLevel, nextComparatorLevel);
        }
      }
    }
  }

  function changePairedStrategy(strategy: string) {
    pairedStrategyView = strategy;
    currentPairedStrategy = strategy;
    if (strategy === "pairwise") {
      selectedPairedComparatorLevel = "";
      void onPairedStrategyChange(strategy);
      return;
    }

    const nextReferenceLevel =
      activePairedReferenceSelection() ||
      recommendedPairedReferenceLevel ||
      pairedReferenceLevelCandidates[0]?.value ||
      "";
    if (nextReferenceLevel) {
      selectedPairedReferenceLevel = nextReferenceLevel;
    }

    if (strategy === "all_vs_control") {
      selectedPairedComparatorLevel = "";
      if (nextReferenceLevel) {
        void onPairedAllVsControlChange(nextReferenceLevel);
      }
      return;
    }

    if (strategy === "reference_vs") {
      const nextComparatorLevel =
        selectedPairedComparatorLevel ||
        activePairedComparatorSelection() ||
        recommendedPairedComparatorLevels.find((value) => value !== nextReferenceLevel) ||
        pairedComparatorLevelCandidates.find((candidate) => candidate.value !== nextReferenceLevel)?.value ||
        "";

      if (nextComparatorLevel && nextComparatorLevel !== nextReferenceLevel) {
        selectedPairedComparatorLevel = nextComparatorLevel;
        if (nextReferenceLevel) {
          void onPairedReferenceVsChange(nextReferenceLevel, nextComparatorLevel);
        }
      }
    }
  }

  function changeReferenceSelection(level: string) {
    if (!level) {
      return;
    }
    selectedReferenceLevel = level;
    const comparatorLevel = activeComparatorSelection();
    if (activeCompareStrategy() === "all_vs_control") {
      void onCompareAllVsControlChange(level);
    } else if (comparatorLevel && comparatorLevel !== level) {
      void onCompareReferenceVsChange(level, comparatorLevel);
    }
  }

  function changeComparatorSelection(level: string) {
    if (!level) {
      return;
    }
    selectedComparatorLevel = level;
    const referenceLevel = activeReferenceSelection();
    if (referenceLevel && referenceLevel !== level) {
      void onCompareReferenceVsChange(referenceLevel, level);
    }
  }

  function changePairedReferenceSelection(level: string) {
    if (!level) {
      return;
    }
    selectedPairedReferenceLevel = level;
    const comparatorLevel = activePairedComparatorSelection();
    if (activePairedStrategy() === "all_vs_control") {
      void onPairedAllVsControlChange(level);
    } else if (comparatorLevel && comparatorLevel !== level) {
      void onPairedReferenceVsChange(level, comparatorLevel);
    }
  }

  function changePairedComparatorSelection(level: string) {
    if (!level) {
      return;
    }
    selectedPairedComparatorLevel = level;
    const referenceLevel = activePairedReferenceSelection();
    if (referenceLevel && referenceLevel !== level) {
      void onPairedReferenceVsChange(referenceLevel, level);
    }
  }

  function subjectCandidateVariables() {
    return (profile?.resolved_profile.variable_catalog ?? []).filter((variable) => {
      const semanticRole = (variable.semantic_role ?? "").toLowerCase();
      const technicalType = (variable.technical_type ?? "").toLowerCase();
      return (
        variable.name === recommendedSubjectVariable ||
        semanticRole.includes("subject") ||
        technicalType.includes("identifier") ||
        variable.name.toUpperCase() === "USUBJID" ||
        variable.name.toUpperCase() === "SUBJID"
      );
    });
  }

  function layerVariableOptions() {
    const catalog = profile?.resolved_profile.variable_catalog ?? [];
    if (!visitVariable || catalog.some((variable) => variable.name === visitVariable)) {
      return catalog;
    }

    return [
      {
        name: visitVariable,
        label: visitVariable,
        technical_type: null,
        analysis_type: null,
        semantic_role: null,
      },
      ...catalog,
    ];
  }

  function variableOptionsWithCurrent(variableName: string | null) {
    const catalog = profile?.resolved_profile.variable_catalog ?? [];
    if (!variableName || catalog.some((variable) => variable.name === variableName)) {
      return catalog;
    }

    return [
      {
        name: variableName,
        label: variableName,
        technical_type: null,
        analysis_type: null,
        semantic_role: null,
      },
      ...catalog,
    ];
  }

  function activeLayerVariable() {
    return selectedLayerVariable || visitVariable || "";
  }

  function activePairedVariable() {
    return selectedPairedVariable || pairedVariable || "";
  }

  function changeLayerVariable(variableName: string) {
    selectedLayerVariable = variableName;
    if (visitMode === "axis" && variableName) {
      void onVisitAxisEnable(variableName);
    }
  }

  function changePairedVariable(variableName: string) {
    selectedPairedVariable = variableName;
    if (algorithmBindings.pairedVariable && variableName) {
      void onPairedVariableChange(variableName);
    }
  }

  function enablePaired() {
    const variableName = activePairedVariable();
    if (!variableName) {
      pairedExpanded = true;
      return;
    }
    pairedExpanded = true;
    void onPairedVariableChange(variableName);
  }

  function disablePaired() {
    pairedExpanded = false;
    void onPairedDisable();
  }

  function switchToLongitudinal() {
    userSelectedComparisonMode = true;
    comparisonMode = "longitudinal";
    pairedExpanded = true;
    const variableName = activePairedVariable();
    if (variableName && !algorithmBindings.pairedVariable) {
      void onPairedVariableChange(variableName);
    }
  }

  function switchToHorizontal() {
    userSelectedComparisonMode = true;
    comparisonMode = "horizontal";
    pairedExpanded = false;
    if (algorithmBindings.pairedVariable) {
      void onPairedDisable();
    }
  }

  function toggleLayerAction() {
    if (visitMode === "axis") {
      layerExpanded = false;
      void onVisitAxisDisable();
      return;
    }

    const variableName = activeLayerVariable();
    if (!variableName) {
      layerExpanded = true;
      return;
    }
    layerExpanded = true;
    void onVisitAxisEnable(variableName);
  }

  function pairedStrategyLabel(strategy: string) {
    if (strategy === "all_vs_control") {
      return recommendedPairedReferenceLevel
        ? `Vs ${recommendedPairedReferenceLevel}`
        : "Vs baseline";
    }
    if (strategy === "reference_vs") {
      return "Custom vs";
    }
    return "All pairs";
  }

  function pairedStrategyHelp(strategy: string) {
    if (strategy === "all_vs_control") {
      return "一个基线/参考 visit 对所有后续 visit。";
    }
    if (strategy === "reference_vs") {
      return "手动选择 reference 和 comparator。";
    }
    return "所有 visit level 两两展开。";
  }

  $: if (!selectedLayerVariable && visitVariable) {
    selectedLayerVariable = visitVariable;
  }
  $: if (!selectedPairedVariable && pairedVariable) {
    selectedPairedVariable = pairedVariable;
  }
  $: currentCompareStrategy =
    compareStrategyView ||
    algorithmBindings.compareStrategy ||
    recommendedCompareStrategy ||
    "pairwise";
  $: currentPairedStrategy =
    pairedStrategyView ||
    algorithmBindings.pairedStrategy ||
    recommendedPairedStrategy ||
    "pairwise";
  $: if (!selectedReferenceLevel && algorithmBindings.referenceLevel) {
    selectedReferenceLevel = algorithmBindings.referenceLevel;
  }
  $: if (!selectedComparatorLevel && algorithmBindings.compareStrategy === "reference_vs" && algorithmBindings.comparatorLevels.length > 0) {
    selectedComparatorLevel = algorithmBindings.comparatorLevels[0];
  }
  $: if (!selectedPairedReferenceLevel && algorithmBindings.pairedReferenceLevel) {
    selectedPairedReferenceLevel = algorithmBindings.pairedReferenceLevel;
  }
  $: if (!selectedPairedComparatorLevel && algorithmBindings.pairedStrategy === "reference_vs" && algorithmBindings.pairedComparatorLevels.length > 0) {
    selectedPairedComparatorLevel = algorithmBindings.pairedComparatorLevels[0];
  }
  $: if (!userSelectedComparisonMode && algorithmBindings.pairedVariable && comparisonMode !== "longitudinal") {
    comparisonMode = "longitudinal";
    pairedExpanded = true;
  }
</script>

<section class="panel contrast-shell">
  <div class="hero-card">
    <div class="hero-copy">
      <p class="eyebrow">Contrast Workbench</p>
      <h2>显式比较语义 authoring</h2>
      <p>
        这一版 UI 不再把 contrast 当作 summary 的附属设置，而是按
        <code>比较设置</code>、<code>效应与判定准备</code>、<code>方法与输出</code>
        三段组织。默认 demo 直接绑定当前 ADSL mock，可立即出结果。
      </p>
    </div>
    <div class="hero-actions">
      <button type="button" class="primary-button" on:click={() => void onLoadDemoDsl()}>
        恢复 Contrast Demo
      </button>
      <div class="hero-note">
        <strong>可运行示例</strong>
        <span>ADSL / AGE / TRT01A / ITTFL / superiority</span>
      </div>
    </div>
  </div>

  <div class="section-card">
    <div class="section-head">
      <div>
        <p class="eyebrow">Step 1</p>
        <h3>Comparison Setup</h3>
      </div>
      <p class="section-copy">
        先确定组间 compare、visit-aware 以及组内 paired 比较。这里的每一步都会直接回写 DSL，而不是停留在本地表单状态。
      </p>
    </div>

    {#if comparisonMode === "horizontal"}
      <div class="field-block">
        <div class="paired-toolbar">
          <div class="paired-head">
            <h2>Compare Strategy</h2>
            <p>横向组间比较，决定 request fan-out 和表壳语义。</p>
          </div>
          <button type="button" class="paired-toggle" on:click={switchToLongitudinal}>
            改为纵向比较
          </button>
        </div>

        <div class="chip-row">
          {#each compareStrategyCandidates as candidate}
            <button
              type="button"
              class:selected={currentCompareStrategy === candidate}
              class="choice-chip"
              on:click={() => changeCompareStrategy(candidate)}
            >
              <span>{compareStrategyLabel(candidate)}</span>
              <small>{candidate === "all_vs_control"
                ? "一对多"
                : candidate === "reference_vs"
                  ? "指定对照"
                  : candidate === "pairwise"
                    ? "自动两两展开"
                    : "趋势检验"}</small>
            </button>
          {/each}
        </div>

        {#key currentCompareStrategy}
          {#if currentCompareStrategy === "reference_vs"}
            <div class="selection-inline-card">
              <div class="selection-inline-head">
                <strong>比较组别</strong>
                <span>{horizontalStrategyDescription()}</span>
              </div>
              <div class="select-pair-row">
                <label class="inline-select">
                  <span>Reference</span>
                  <select
                    value={activeReferenceSelection()}
                    on:change={(event) =>
                      changeReferenceSelection((event.currentTarget as HTMLSelectElement).value)}
                  >
                    <option value="">选择 reference</option>
                    {#each candidateOptionsExceptKeepingSelected(referenceLevelCandidates, activeComparatorSelection(), activeReferenceSelection()) as candidate}
                      <option value={candidate.value}>{candidate.label}</option>
                    {/each}
                  </select>
                </label>
                <label class="inline-select">
                  <span>Comparator</span>
                  <select
                    value={activeComparatorSelection()}
                    on:change={(event) =>
                      changeComparatorSelection((event.currentTarget as HTMLSelectElement).value)}
                  >
                    <option value="">选择 comparator</option>
                    {#each candidateOptionsExceptKeepingSelected(comparatorLevelCandidates, activeReferenceSelection(), activeComparatorSelection()) as candidate}
                      <option value={candidate.value}>{candidate.label}</option>
                    {/each}
                  </select>
                </label>
              </div>
            </div>
          {:else if currentCompareStrategy === "all_vs_control"}
            <div class="selection-inline-card single-select-card">
              <div class="selection-inline-head">
                <strong>比较组别</strong>
                <span>{horizontalStrategyDescription()}</span>
              </div>
              <label class="inline-select">
                <span>Control</span>
                <select
                  value={activeReferenceSelection()}
                  on:change={(event) =>
                    changeReferenceSelection((event.currentTarget as HTMLSelectElement).value)}
                >
                  <option value="">选择 control</option>
                  {#each candidateOptionsExceptKeepingSelected(referenceLevelCandidates, "", activeReferenceSelection()) as candidate}
                    <option value={candidate.value}>{candidate.label}</option>
                  {/each}
                </select>
              </label>
            </div>
          {:else}
            <div class="strategy-note-card">
              <strong>当前模式</strong>
              <span>{horizontalStrategyDescription()}</span>
            </div>
          {/if}
        {/key}
      </div>

      <div class="field-block">
        <div class="paired-toolbar">
          <div class="paired-head">
            <h2>分层展开</h2>
            <p>按一个分层变量展开输出；默认候选来自 visit metadata，DSL 仍写成 visit &lt;变量&gt;。</p>
          </div>
          <button
            type="button"
            class="paired-toggle"
            on:click={toggleLayerAction}
          >
            {visitMode === "axis" ? "取消分层" : "分层展开"}
          </button>
        </div>
        {#if layerExpanded}
          <div class="visit-axis-card layer-config-card">
            <div class="visit-axis-copy">
              <strong>{activeLayerVariable() || "未选择分层变量"}</strong>
              <small>
                {#if visitMode === "axis" && visitVariable}
                  DSL: <code>visit {visitVariable}</code>
                {:else if visitMode === "filter" && dslBindings.visitVariable && dslBindings.visitValue}
                  单 visit 过滤：<code>visit {dslBindings.visitVariable} = "{dslBindings.visitValue}"</code>
                {:else}
                  未启用。
                {/if}
              </small>
            </div>
            <label class="inline-select">
              <span>分层变量</span>
              <select
                value={activeLayerVariable()}
                on:change={(event) =>
                  changeLayerVariable((event.currentTarget as HTMLSelectElement).value)}
              >
                <option value="">选择变量</option>
                {#each layerVariableOptions() as variable}
                  <option value={variable.name}>{variable.name}</option>
                {/each}
              </select>
            </label>
          </div>
        {/if}
      </div>
    {:else}
      <div class="field-block">
        <div class="paired-toolbar">
          <div class="paired-head">
            <h2>组内纵向比较</h2>
            <p>在每个 treatment 组内，按 visit 做 paired comparison。</p>
          </div>
          <button type="button" class="paired-toggle" on:click={switchToHorizontal}>
            改为横向比较
          </button>
        </div>

        {#if pairedExpanded}
          <div class="visit-axis-card layer-config-card">
            <div class="visit-axis-copy">
              <strong>{activePairedVariable() || "未选择 paired 变量"}</strong>
              <small>
                {#if algorithmBindings.pairedVariable}
                  DSL: <code>paired {algorithmBindings.pairedVariable}</code>
                {:else}
                  选择变量后写入 paired 语义。
                {/if}
              </small>
            </div>
            <label class="inline-select">
              <span>Paired 变量</span>
              <select
                value={activePairedVariable()}
                on:change={(event) =>
                  changePairedVariable((event.currentTarget as HTMLSelectElement).value)}
              >
                <option value="">选择变量</option>
                {#each variableOptionsWithCurrent(pairedVariable) as variable}
                  <option value={variable.name}>{variable.name}</option>
                {/each}
              </select>
            </label>
          </div>

          <div class="chip-row compact-row">
            {#each pairedStrategyCandidates as candidate}
              <button
                type="button"
                class:selected={currentPairedStrategy === candidate}
                class="choice-chip compact-chip"
                on:click={() => changePairedStrategy(candidate)}
              >
                <span>{pairedStrategyLabel(candidate)}</span>
                <small>{pairedStrategyHelp(candidate)}</small>
              </button>
            {/each}
          </div>

          {#key currentPairedStrategy}
            {#if currentPairedStrategy === "reference_vs"}
              <div class="selection-inline-card">
                <div class="selection-inline-head">
                  <strong>比较组别</strong>
                  <span>{pairedStrategyDescription()}</span>
                </div>
                <div class="select-pair-row">
                  <label class="inline-select">
                    <span>Reference</span>
                    <select
                      value={activePairedReferenceSelection()}
                      on:change={(event) =>
                        changePairedReferenceSelection((event.currentTarget as HTMLSelectElement).value)}
                  >
                    <option value="">选择 reference</option>
                    {#each candidateOptionsExceptKeepingSelected(pairedReferenceLevelCandidates, activePairedComparatorSelection(), activePairedReferenceSelection()) as candidate}
                      <option value={candidate.value}>{candidate.label}</option>
                    {/each}
                  </select>
                </label>
                  <label class="inline-select">
                    <span>Comparator</span>
                    <select
                      value={activePairedComparatorSelection()}
                      on:change={(event) =>
                        changePairedComparatorSelection((event.currentTarget as HTMLSelectElement).value)}
                    >
                      <option value="">选择 comparator</option>
                      {#each candidateOptionsExceptKeepingSelected(pairedComparatorLevelCandidates, activePairedReferenceSelection(), activePairedComparatorSelection()) as candidate}
                        <option value={candidate.value}>{candidate.label}</option>
                      {/each}
                    </select>
                  </label>
                </div>
              </div>
            {:else if currentPairedStrategy === "all_vs_control"}
              <div class="selection-inline-card single-select-card">
                <div class="selection-inline-head">
                  <strong>比较组别</strong>
                  <span>{pairedStrategyDescription()}</span>
                </div>
                <label class="inline-select">
                  <span>Control</span>
                  <select
                    value={activePairedReferenceSelection()}
                    on:change={(event) =>
                      changePairedReferenceSelection((event.currentTarget as HTMLSelectElement).value)}
                  >
                    <option value="">选择 control</option>
                    {#each candidateOptionsExceptKeepingSelected(pairedReferenceLevelCandidates, "", activePairedReferenceSelection()) as candidate}
                      <option value={candidate.value}>{candidate.label}</option>
                    {/each}
                  </select>
                </label>
              </div>
            {:else}
              <div class="strategy-note-card">
                <strong>当前模式</strong>
                <span>{pairedStrategyDescription()}</span>
              </div>
            {/if}
          {/key}

          <div class="field-block subject-field">
            <div class="paired-toolbar subject-toolbar">
              <div class="paired-head subject-head">
                <h2>Subject</h2>
              </div>
              <div class="chip-row compact-row subject-chip-row">
              {#each subjectCandidateVariables() as variable}
                <button
                  type="button"
                  class:selected={selectedChip(algorithmBindings.subjectVariable, variable.name, recommendedSubjectVariable)}
                  class="choice-chip compact-chip"
                  on:click={() => void onSubjectVariableChange(variable.name)}
                  >
                  {variable.name}
                </button>
              {/each}
              </div>
            </div>
          </div>

          {#if pairedWarning}
            <div class="pairing-note warning-note">
              <strong>Paired 暂不可执行</strong>
              <span>{pairedWarning}</span>
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </div>

  <div class="section-card warm-card">
    <div class="section-head">
      <div>
        <p class="eyebrow">Step 2</p>
        <h3>Effect / Decision Readiness</h3>
      </div>
      <p class="section-copy">
        这一段现在直接回写 `superiority / non_inferiority / equivalence` 语句族。
        界值一律按正幅度 author，符号统一交给 normalize 层处理。
      </p>
    </div>

    {#if effectTypeCandidates.length > 0}
    <div class="field-block">
      <div class="field-head">
        <strong>Effect Type</strong>
        <span>这里只保留会实质改变执行语义的 effect；连续型差值不再要求显式 author。</span>
      </div>
      <div class="chip-row">
        {#each effectTypeCandidates as candidate}
          <button
            type="button"
            class:selected={selectedChip(algorithmBindings.effectType, candidate, recommendedEffectType)}
            class="choice-chip"
            on:click={() => void onEffectTypeChange(candidate)}
          >
            <span>{candidate}</span>
            <small>{candidate.includes("ratio") ? "比值尺度" : "差值尺度"}</small>
          </button>
        {/each}
        </div>
      </div>
    {/if}

    <div class="field-block">
      <div class="field-head">
        <strong>Decision Family</strong>
        <span>直接决定 DSL 会写成 `superiority`、`non_inferiority` 或 `equivalence`。</span>
      </div>
      <div class="chip-row compact-row">
        {#each decisionFamilyCandidates as candidate}
          <button
            type="button"
            class:selected={selectedChip(algorithmBindings.decisionFamily, candidate, activeDecisionFamily())}
            class="choice-chip compact-chip"
            on:click={() =>
              void onDecisionChange(
                candidate,
                candidate === "equivalence" ? null : activeDecisionDirection(),
                candidate === "equivalence" && !equivalenceUsesSymmetricMargin() ? null : activeDecisionMargin(),
                candidate === "equivalence" ? activeDecisionMarginLower() : null,
                candidate === "equivalence" ? activeDecisionMarginUpper() : null,
              )}
          >
            {candidate}
          </button>
        {/each}
      </div>
    </div>

    {#if activeDecisionFamily() !== "equivalence"}
      <div class="three-column-grid">
        <div class="input-card">
          <span>Direction</span>
          <div class="chip-row compact-row">
            {#each decisionDirectionCandidates as candidate}
              <button
                type="button"
                class:selected={selectedChip(algorithmBindings.decisionDirection, candidate, activeDecisionDirection())}
                class="choice-chip compact-chip"
                on:click={() =>
                  void onDecisionChange(
                    activeDecisionFamily(),
                    candidate,
                    activeDecisionMargin(),
                    null,
                    null,
                  )}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <small>方向语义显式写在 DSL 上，不再让正负号承担含义。</small>
        </div>

        <label class="input-card">
          <span>Margin</span>
          <input
            type="text"
            value={activeDecisionMargin()}
            placeholder='例如 3'
            on:change={(event) =>
              void onDecisionChange(
                activeDecisionFamily(),
                activeDecisionDirection(),
                (event.currentTarget as HTMLInputElement).value,
                null,
                null,
              )}
          />
          <small>{activeDecisionFamily() === "non_inferiority" ? "非劣界值幅度，内部会自动补方向符号。" : "优效界值幅度；留空时写成无界值的 `superiority`。"}</small>
        </label>

        <label class="input-card">
          <span>Alpha</span>
          <input
            type="text"
            value={algorithmBindings.alpha ?? defaultDecisionAlpha()}
            placeholder='例如 0.025'
            on:change={(event) => void onAlphaChange((event.currentTarget as HTMLInputElement).value)}
          />
          <small>按 family-wise alpha 解释；默认 0.05 不显式写回 DSL，当前主线默认折算到每侧 0.025。</small>
        </label>

        <div class="input-card">
          <span>Sidedness</span>
          <div class="chip-row compact-row">
            {#each sidednessCandidates as candidate}
              <button
                type="button"
                class:selected={selectedChip(algorithmBindings.sidedness, candidate, defaultDecisionSidedness())}
                class="choice-chip compact-chip"
                on:click={() => void onSidednessChange(candidate)}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <small>superiority 默认双侧；non_inferiority 默认单侧；equivalence 按双单侧口径解释。</small>
        </div>
      </div>
    {:else}
      <div class="three-column-grid">
        <label class="input-card">
          <span>Symmetric Margin</span>
          <input
            type="text"
            value={equivalenceUsesSymmetricMargin() ? activeDecisionMarginLower() || activeDecisionMargin() : ""}
            placeholder='例如 3'
            on:change={(event) => {
              const value = (event.currentTarget as HTMLInputElement).value;
              void onDecisionChange("equivalence", null, value, value, value);
            }}
          />
          <small>写成 `equivalence 3`，内部归一成 `[-3, 3]`。</small>
        </label>

        <label class="input-card">
          <span>Lower Margin</span>
          <input
            type="text"
            value={activeDecisionMarginLower()}
            placeholder='例如 3'
            on:change={(event) =>
              void onDecisionChange(
                "equivalence",
                null,
                null,
                (event.currentTarget as HTMLInputElement).value,
                activeDecisionMarginUpper(),
              )}
          />
          <small>写正幅度，normalize 会自动转成负下界。</small>
        </label>

        <label class="input-card">
          <span>Upper Margin</span>
          <input
            type="text"
            value={activeDecisionMarginUpper()}
            placeholder='例如 2'
            on:change={(event) =>
              void onDecisionChange(
                "equivalence",
                null,
                null,
                activeDecisionMarginLower(),
                (event.currentTarget as HTMLInputElement).value,
              )}
          />
          <small>当上下界不同，DSL 会写成 `equivalence lower x upper y`。</small>
        </label>
      </div>

      <div class="three-column-grid">
        <label class="input-card">
          <span>Alpha</span>
          <input
            type="text"
            value={algorithmBindings.alpha ?? defaultDecisionAlpha()}
            placeholder='例如 0.025'
            on:change={(event) => void onAlphaChange((event.currentTarget as HTMLInputElement).value)}
          />
          <small>按 family-wise alpha 解释；默认 0.05 不显式写回 DSL。</small>
        </label>

        <div class="input-card">
          <span>Sidedness</span>
          <div class="chip-row compact-row">
            {#each sidednessCandidates as candidate}
              <button
                type="button"
                class:selected={selectedChip(algorithmBindings.sidedness, candidate, defaultDecisionSidedness())}
                class="choice-chip compact-chip"
                on:click={() => void onSidednessChange(candidate)}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <small>等效当前默认按 TOST 口径解释。</small>
        </div>
      </div>
    {/if}

    {#if successLevelCandidates.length > 0}
      <div class="field-block">
        <div class="field-head">
          <strong>Success Level</strong>
          <span>仅二分类 contrast 需要；优先回写显式 `success level`。</span>
        </div>
        <div class="chip-row compact-row">
          {#each successLevelCandidates as candidate}
            <button
              type="button"
              class:selected={selectedChip(algorithmBindings.successLevel, candidate, recommendedSuccessLevel)}
              class="choice-chip compact-chip"
              on:click={() => void onSuccessLevelChange(candidate)}
            >
              {candidate}
            </button>
          {/each}
        </div>
      </div>
    {:else}
      <div class="readiness-card">
        <strong>当前 endpoint 更像连续变量</strong>
        <span>
          这一版 demo 以 <code>{responseVariable ?? "AGE"}</code> 做 continuous contrast，因此 success level 不会成为必填项。
        </span>
      </div>
    {/if}

    <div class="readiness-grid">
      <div class="readiness-card">
        <strong>当前 effect</strong>
        <span>{algorithmBindings.effectType ?? recommendedEffectType ?? "默认差值（不显式写 DSL）"}</span>
      </div>
      <div class="readiness-card">
        <strong>当前 decision</strong>
        <span>{activeDecisionFamily()}</span>
      </div>
      <div class="readiness-card">
        <strong>当前 reference</strong>
        <span>{algorithmBindings.referenceLevel ?? recommendedReferenceLevel ?? "未写入"}</span>
      </div>
      <div class="readiness-card">
        <strong>当前 comparators</strong>
        <span>{algorithmBindings.comparatorLevels.length > 0
          ? algorithmBindings.comparatorLevels.join(", ")
          : "自动展开"}</span>
      </div>
      <div class="readiness-card">
        <strong>Margin / Alpha</strong>
        <span>{activeDecisionFamily() === "equivalence"
          ? `${activeDecisionMarginLower() || "-"} ~ ${activeDecisionMarginUpper() || "-"}`
          : activeDecisionMargin() || "-"} / {algorithmBindings.alpha ?? defaultDecisionAlpha()}</span>
      </div>
      <div class="readiness-card">
        <strong>Sidedness</strong>
        <span>{algorithmBindings.sidedness ?? defaultDecisionSidedness()}</span>
      </div>
    </div>
  </div>

  <div class="demo-shell">
    <div class="section-head">
      <div>
        <p class="eyebrow">Demo Source</p>
        <h3>可运行 DSL 示例</h3>
      </div>
      <p class="section-copy">
        这里展示当前第一版 UI 对应的默认 contrast demo。它使用现有 ADSL mock，因此 compile 和 preview 应该立即有结果。
      </p>
    </div>
    <pre>{demoDslSource}</pre>
  </div>

  <AlgorithmWorkbenchPanel
    {profile}
    {loading}
    {algorithmBindings}
    {capability}
    {capabilityLoading}
    contrastMode={false}
    {onMethodChange}
    {onAdjustVariablesChange}
    {onReportItemsChange}
  />
</section>

<style>
  .contrast-shell {
    display: grid;
    gap: 14px;
  }

  .panel {
    display: grid;
    gap: 14px;
  }

  .hero-card,
  .section-card,
  .demo-shell {
    padding: 18px;
    border-radius: 22px;
    border: 1px solid rgba(22, 32, 40, 0.08);
    background: rgba(255, 255, 255, 0.82);
    box-shadow: 0 20px 60px rgba(69, 66, 42, 0.06);
  }

  .hero-card {
    display: grid;
    grid-template-columns: 1.5fr minmax(240px, 0.8fr);
    gap: 18px;
    background:
      radial-gradient(circle at top left, rgba(242, 220, 180, 0.55), transparent 42%),
      linear-gradient(135deg, rgba(255, 251, 243, 0.96), rgba(243, 247, 241, 0.92));
  }

  .hero-copy,
  .hero-actions,
  .section-head,
  .field-head,
  .hero-note,
  .readiness-card {
    display: grid;
    gap: 6px;
  }

  .hero-copy h2,
  .hero-copy p,
  .section-head h3,
  .section-copy,
  .eyebrow,
  .field-head span,
  .hero-note span {
    margin: 0;
  }

  .eyebrow {
    color: #7d5f2f;
    font-size: 0.74rem;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .hero-copy h2,
  .section-head h3 {
    margin: 0;
    color: #213632;
  }

  .hero-copy p,
  .section-copy,
  .field-head span,
  .hero-note span {
    color: #58655f;
    font-size: 0.92rem;
    line-height: 1.5;
  }

  .primary-button {
    font: inherit;
    padding: 12px 16px;
    border: none;
    border-radius: 999px;
    background: #21413b;
    color: #fffdf8;
    cursor: pointer;
  }

  .hero-note {
    padding: 12px 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.78);
    border: 1px solid rgba(33, 65, 59, 0.1);
  }

  .readiness-grid {
    display: grid;
    gap: 12px;
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .readiness-card {
    padding: 14px 16px;
    border-radius: 18px;
    background: rgba(245, 247, 242, 0.96);
    border: 1px solid rgba(40, 90, 83, 0.12);
  }

  .warm-card {
    background:
      linear-gradient(180deg, rgba(255, 249, 238, 0.95), rgba(255, 255, 255, 0.88));
  }

  .section-head {
    grid-template-columns: minmax(0, 0.75fr) minmax(0, 1.25fr);
    align-items: start;
    margin-bottom: 12px;
  }

  .field-block {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: 18px;
    background: #eef2eb;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .paired-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .paired-head {
    display: grid;
    gap: 4px;
  }

  .paired-head h2,
  .paired-head p {
    margin: 0;
  }

  .paired-head h2 {
    font-size: 1.5em;
  }

  .subject-head h2 {
    font-size: 1.05em;
  }

  .paired-head p {
    color: #58655f;
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .paired-toggle {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 28px;
    padding: 4px 10px;
    border-radius: 6px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
    border: none;
    font: inherit;
    white-space: nowrap;
  }

  .paired-toggle:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .chip-row,
  .three-column-grid {
    display: grid;
    gap: 10px;
  }

  .chip-row {
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
  }

  .compact-row {
    grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
  }

  .subject-field {
    grid-column: 1 / -1;
  }

  .subject-toolbar {
    align-items: center;
    grid-template-columns: minmax(0, 0.24fr) minmax(0, 1fr);
  }

  .subject-chip-row {
    display: flex;
    flex-wrap: nowrap;
    justify-content: flex-end;
    gap: 8px;
    min-width: 0;
    overflow-x: auto;
  }

  .subject-chip-row .choice-chip {
    flex: 0 0 auto;
    min-width: 0;
  }

  .three-column-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .visit-axis-card,
  .visit-axis-copy {
    display: grid;
    gap: 6px;
  }

  .visit-axis-card {
    grid-template-columns: minmax(0, 1fr) minmax(170px, 220px) auto;
    align-items: center;
    padding: 12px 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.7);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .layer-config-card {
    grid-template-columns: minmax(0, 1fr) minmax(170px, 220px);
  }

  .visit-axis-copy small {
    color: #58655f;
    line-height: 1.5;
  }

  .inline-select {
    display: grid;
    gap: 4px;
  }

  .inline-select span {
    color: #58655f;
    font-size: 0.74rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .inline-select select {
    width: 100%;
    min-height: 38px;
    padding: 6px 8px;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.95);
    color: #162028;
    font: inherit;
  }

  .select-pair-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: end;
    gap: 10px;
  }

  .selection-inline-card {
    display: grid;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.78);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .single-select-card {
    grid-template-columns: minmax(0, 1fr);
  }

  .strategy-note-card {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.72);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .strategy-note-card strong,
  .strategy-note-card span {
    margin: 0;
  }

  .strategy-note-card span {
    color: #58655f;
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .selection-inline-head {
    display: grid;
    gap: 4px;
  }

  .selection-inline-head strong,
  .selection-inline-head span {
    margin: 0;
  }

  .selection-inline-head span {
    color: #58655f;
    font-size: 0.86rem;
    line-height: 1.45;
  }

  .choice-chip {
    font: inherit;
    text-align: left;
    cursor: pointer;
    border: 1px solid rgba(22, 32, 40, 0.08);
    background: rgba(255, 255, 255, 0.88);
    color: #21413b;
  }

  .choice-chip {
    display: grid;
    gap: 4px;
    padding: 12px 14px;
    border-radius: 16px;
  }

  .compact-chip {
    place-items: center;
  }

  .compact-chip small {
    color: #58655f;
    font-size: 0.76rem;
    line-height: 1.25;
    text-align: center;
  }

  .choice-chip.selected {
    background: #21413b;
    color: #fffdf8;
    border-color: #21413b;
  }

  .choice-chip.selected small {
    color: rgba(255, 253, 248, 0.82);
  }

  .pairing-note {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(226, 236, 231, 0.88);
    border: 1px solid rgba(33, 65, 59, 0.12);
    color: #365049;
  }

  .pairing-note.warning-note {
    background: rgba(255, 244, 221, 0.92);
    border-color: rgba(180, 118, 24, 0.18);
    color: #7a5312;
  }

  .pairing-note strong,
  .pairing-note span {
    margin: 0;
  }

  .input-card {
    display: grid;
    gap: 8px;
    padding: 14px;
    border-radius: 18px;
    background: rgba(255, 255, 255, 0.88);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .input-card span,
  .input-card small {
    color: #58655f;
  }

  .input-card input {
    font: inherit;
    padding: 10px 12px;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 12px;
    background: #fff;
    color: #162028;
  }

  .demo-shell pre {
    margin: 0;
    overflow-x: auto;
    padding: 16px;
    border-radius: 18px;
    background: #1f2d2a;
    color: #f6f3eb;
    font-size: 0.88rem;
    line-height: 1.55;
  }

  @media (max-width: 1100px) {
    .hero-card,
    .section-head,
    .readiness-grid,
    .three-column-grid {
      grid-template-columns: 1fr;
    }

    .visit-axis-card {
      grid-template-columns: 1fr;
    }

    .layer-config-card {
      grid-template-columns: 1fr;
    }

    .select-pair-row {
      grid-template-columns: 1fr;
    }

    .paired-toolbar {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>
