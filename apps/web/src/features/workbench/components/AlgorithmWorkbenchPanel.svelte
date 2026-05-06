<script lang="ts">
  import { createEmptyDslAlgorithmSnapshot } from "../authoringSnapshots";
  import type {
    ContrastLevelCandidate,
    DslAlgorithmSnapshot,
    PluginCapabilityDescriptor,
    PluginInputControl,
    PluginParameterControl,
    StoredProfile,
    VariableCatalogEntry,
  } from "../types";

  export let profile: StoredProfile | null = null;
  export let loading = false;
  export let algorithmBindings: DslAlgorithmSnapshot = createEmptyDslAlgorithmSnapshot();
  export let capability: PluginCapabilityDescriptor | null = null;
  export let capabilityLoading = false;
  export let contrastMode = false;
  export let recommendedCompareStrategy: string | null = null;
  export let recommendedReferenceLevel: string | null = null;
  export let recommendedComparatorLevels: string[] = [];
  export let recommendedEffectType: string | null = null;
  export let compareStrategyCandidates: string[] = [];
  export let referenceLevelCandidates: ContrastLevelCandidate[] = [];
  export let comparatorLevelCandidates: ContrastLevelCandidate[] = [];
  export let effectTypeCandidates: string[] = [];
  export let recommendedSubjectVariable: string | null = null;
  export let recommendedSuccessLevel: string | null = null;
  export let successLevelCandidates: string[] = [];
  export let onMethodChange: (methodName: string) => void | Promise<void> = () => {};
  export let onAdjustVariablesChange: (variableNames: string[]) => void | Promise<void> = () => {};
  export let onReportItemsChange: (reportItems: string[]) => void | Promise<void> = () => {};
  export let onCompareStrategyChange: (strategy: string) => void | Promise<void> = () => {};
  export let onReferenceLevelChange: (level: string) => void | Promise<void> = () => {};
  export let onComparatorLevelsChange: (levels: string[]) => void | Promise<void> = () => {};
  export let onEffectTypeChange: (effectType: string) => void | Promise<void> = () => {};
  export let onSubjectVariableChange: (variableName: string) => void | Promise<void> = () => {};
  export let onSuccessLevelChange: (successLevel: string) => void | Promise<void> = () => {};

  const methodOptions = [
    { value: "auto", label: "auto" },
    { value: "ancova", label: "ancova" },
    { value: "anova", label: "anova" },
    { value: "linear", label: "linear" },
    { value: "logistic", label: "logistic" },
    { value: "cox", label: "cox" },
    { value: "mmrm", label: "mmrm" },
  ];

  function reportItemChecked(key: string) {
    const activeItems =
      algorithmBindings.reportItems.length > 0
        ? algorithmBindings.reportItems
        : capability?.default_report_items ?? [];
    return activeItems.includes(key);
  }

  function toggleReportItem(key: string, checked: boolean) {
    const baseItems =
      algorithmBindings.reportItems.length > 0
        ? algorithmBindings.reportItems
        : capability?.default_report_items ?? [];
    const nextItems = checked
      ? [...baseItems, key]
      : baseItems.filter((item) => item !== key);
    void onReportItemsChange(Array.from(new Set(nextItems)));
  }

  function variableMatchesControl(variable: VariableCatalogEntry, control: PluginInputControl) {
    if (control.allowed_variable_kinds.length === 0) {
      return true;
    }

    const analysisType = (variable.analysis_type ?? "").toLowerCase();
    const technicalType = (variable.technical_type ?? "").toLowerCase();
    const semanticRole = (variable.semantic_role ?? "").toLowerCase();

    return control.allowed_variable_kinds.some((kind) => {
      const normalizedKind = kind.toLowerCase();
      if (normalizedKind === "identifier") {
        return (
          semanticRole.includes("subject") ||
          technicalType.includes("identifier") ||
          variable.name.toUpperCase() === "USUBJID"
        );
      }
      return analysisType.includes(normalizedKind) || technicalType.includes(normalizedKind);
    });
  }

  function candidateVariables(control: PluginInputControl) {
    return (profile?.resolved_profile.variable_catalog ?? []).filter((variable) =>
      variableMatchesControl(variable, control),
    );
  }

  function isDslWritableControl(control: PluginInputControl) {
    return control.role === "covariate";
  }

  function isDslWritableParameter(control: PluginParameterControl) {
    return false;
  }

  function adjustChecked(variableName: string) {
    return algorithmBindings.adjustVariables.includes(variableName);
  }

  function toggleAdjustVariable(variableName: string, checked: boolean) {
    const baseVariables = algorithmBindings.adjustVariables;
    const nextVariables = checked
      ? [...baseVariables, variableName]
      : baseVariables.filter((item) => item !== variableName);
    void onAdjustVariablesChange(Array.from(new Set(nextVariables)));
  }

  function subjectCandidateVariables() {
    return (profile?.resolved_profile.variable_catalog ?? []).filter((variable) => {
      const semanticRole = (variable.semantic_role ?? "").toLowerCase();
      const technicalType = (variable.technical_type ?? "").toLowerCase();
      return (
        semanticRole.includes("subject") ||
        technicalType.includes("identifier") ||
        variable.name.toUpperCase() === "USUBJID"
      );
    });
  }

  function currentComparatorLevels() {
    return algorithmBindings.comparatorLevels.length > 0
      ? algorithmBindings.comparatorLevels
      : recommendedComparatorLevels;
  }

  function candidateBadgeText(candidate: ContrastLevelCandidate) {
    if (candidate.provenance === "retained") {
      return "retained";
    }
    if (candidate.provenance === "recovered") {
      return "recovered";
    }
    return candidate.recommended_control ? "control" : "catalog";
  }
</script>

<section class="panel algorithm-panel">
  <div class="section-head">
    <h2>算法配置与 Report</h2>
    <p>面板由 capability 元数据驱动。当前先接通 `adjust` 和 `report` 回写 DSL，其余输入和参数先作为同一框架下的预留槽位展示。</p>
  </div>

  {#if profile}
    <div class="algorithm-grid">
      <label>
        <span>Method</span>
        <select
          value={algorithmBindings.methodName ?? "auto"}
          on:change={(event) => onMethodChange((event.currentTarget as HTMLSelectElement).value)}
        >
          {#each methodOptions as option}
            <option value={option.value}>{option.label}</option>
          {/each}
        </select>
      </label>
    </div>

    {#if contrastMode}
      <div class="control-stack">
        <div class="input-block">
          <div class="sub-head">
            <h3>Compare Strategy</h3>
            <span class="subtle-line">
              compare strategy 决定 request fan-out 与 provider route；这里先提供稳定候选，不让作者手敲。
            </span>
          </div>
          <div class="chip-list">
            {#each compareStrategyCandidates as candidate}
              <button
                type="button"
                class:selected={algorithmBindings.compareStrategy === candidate || (!algorithmBindings.compareStrategy && recommendedCompareStrategy === candidate)}
                class="chip-button"
                on:click={() => void onCompareStrategyChange(candidate)}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <div class="subtle-line">
            当前 DSL: {algorithmBindings.compareStrategy ?? "未写入"} | 推荐: {recommendedCompareStrategy ?? "-"}
          </div>
        </div>

        {#if (algorithmBindings.compareStrategy ?? recommendedCompareStrategy) === "all_vs_control"}
          <div class="input-block">
            <div class="sub-head">
              <h3>Reference Level</h3>
              <span class="subtle-line">
                `all_vs_control` 只需要 control/reference；其余组会自动 fan-out。
              </span>
            </div>
            <div class="chip-list">
              {#each referenceLevelCandidates as candidate}
                <button
                  type="button"
                  class:selected={algorithmBindings.referenceLevel === candidate.value || (!algorithmBindings.referenceLevel && recommendedReferenceLevel === candidate.value)}
                  class="chip-button"
                  on:click={() => void onReferenceLevelChange(candidate.value)}
                >
                  <span>{candidate.label}</span>
                  <small>{candidate.value} · {candidateBadgeText(candidate)}</small>
                </button>
              {/each}
            </div>
            <div class="subtle-line">
              当前 DSL: {algorithmBindings.referenceLevel ?? "未写入"} | 推荐: {recommendedReferenceLevel ?? "-"}
            </div>
          </div>
        {:else if (algorithmBindings.compareStrategy ?? recommendedCompareStrategy) === "reference_vs"}
          <div class="input-block">
            <div class="sub-head">
              <h3>Reference Level</h3>
              <span class="subtle-line">
                `reference_vs` 需要明确 reference，后面可选择一个或多个 comparator。
              </span>
            </div>
            <div class="chip-list">
              {#each referenceLevelCandidates as candidate}
                <button
                  type="button"
                  class:selected={algorithmBindings.referenceLevel === candidate.value || (!algorithmBindings.referenceLevel && recommendedReferenceLevel === candidate.value)}
                  class="chip-button"
                  on:click={() => void onReferenceLevelChange(candidate.value)}
                >
                  <span>{candidate.label}</span>
                  <small>{candidate.value} · {candidateBadgeText(candidate)}</small>
                </button>
              {/each}
            </div>
          </div>

          <div class="input-block">
            <div class="sub-head">
              <h3>Comparator Levels</h3>
              <span class="subtle-line">
                这里支持多 comparator；最终会回写成一个 `compare reference ... vs a, b, c` 语句。
              </span>
            </div>
            <div class="chip-list">
              {#each comparatorLevelCandidates as candidate}
                <button
                  type="button"
                  class:selected={currentComparatorLevels().includes(candidate.value)}
                  class="chip-button"
                  on:click={() =>
                    void onComparatorLevelsChange(
                      currentComparatorLevels().includes(candidate.value)
                        ? currentComparatorLevels().filter((item) => item !== candidate.value)
                        : [...currentComparatorLevels(), candidate.value].filter(
                            (item, index, values) => values.indexOf(item) === index,
                          ),
                    )}
                >
                  <span>{candidate.label}</span>
                  <small>{candidate.value} · {candidateBadgeText(candidate)}</small>
                </button>
              {/each}
            </div>
            <div class="subtle-line">
              当前 DSL:
              {algorithmBindings.comparatorLevels.length > 0
                ? algorithmBindings.comparatorLevels.join(", ")
                : "未写入"} | 推荐:
              {recommendedComparatorLevels.join(", ") || "-"}
            </div>
          </div>
        {:else if (algorithmBindings.compareStrategy ?? recommendedCompareStrategy) === "pairwise"}
          <div class="empty-state-card compact">
            `pairwise` 会基于当前分组变量的全部 level 自动展开所有两两比较，不需要显式 reference/comparator。
          </div>
        {:else if (algorithmBindings.compareStrategy ?? recommendedCompareStrategy) === "trend"}
          <div class="empty-state-card compact">
            `trend` 会基于有序组或显式 `score` 变量执行趋势检验，不需要显式 reference/comparator。
          </div>
        {/if}

        {#if effectTypeCandidates.length > 0}
        <div class="input-block">
          <div class="sub-head">
            <h3>Effect Type</h3>
            <span class="subtle-line">
              这里只暴露真正会切换执行语义的 effect；连续型默认差值不再显式写回 DSL。
            </span>
          </div>
          <div class="chip-list">
            {#each effectTypeCandidates as candidate}
              <button
                type="button"
                class:selected={algorithmBindings.effectType === candidate || (!algorithmBindings.effectType && recommendedEffectType === candidate)}
                class="chip-button"
                on:click={() => void onEffectTypeChange(candidate)}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <div class="subtle-line">
            当前 DSL: {algorithmBindings.effectType ?? "未写入"} | 推荐: {recommendedEffectType ?? "-"}
          </div>
        </div>
        {/if}

        <div class="input-block">
          <div class="sub-head">
            <h3>Subject Variable</h3>
            <span class="subtle-line">
              paired contrast 优先消费显式 `subject`；这里用语义画像和标识类变量做候选/autofill。
            </span>
          </div>
          <div class="chip-list">
            {#each subjectCandidateVariables() as variable}
              <button
                type="button"
                class:selected={algorithmBindings.subjectVariable === variable.name || (!algorithmBindings.subjectVariable && recommendedSubjectVariable === variable.name)}
                class="chip-button"
                on:click={() => void onSubjectVariableChange(variable.name)}
              >
                {variable.name}
              </button>
            {/each}
          </div>
          <div class="subtle-line">
            当前 DSL: {algorithmBindings.subjectVariable ?? "未写入"} | 推荐: {recommendedSubjectVariable ?? "-"}
          </div>
        </div>

        <div class="input-block">
          <div class="sub-head">
            <h3>Success Level</h3>
            <span class="subtle-line">
              binary contrast 优先消费显式 `success level`；这里用响应变量的正向值候选做 autofill。
            </span>
          </div>
          <div class="chip-list">
            {#each successLevelCandidates as candidate}
              <button
                type="button"
                class:selected={algorithmBindings.successLevel === candidate || (!algorithmBindings.successLevel && recommendedSuccessLevel === candidate)}
                class="chip-button"
                on:click={() => void onSuccessLevelChange(candidate)}
              >
                {candidate}
              </button>
            {/each}
          </div>
          <div class="subtle-line">
            当前 DSL: {algorithmBindings.successLevel ?? "未写入"} | 推荐: {recommendedSuccessLevel ?? "-"}
          </div>
        </div>
      </div>
    {/if}

    <div class="capability-block">
      <div class="sub-head">
        <h3>当前方法能力</h3>
        {#if capabilityLoading}
          <span class="subtle-line">正在读取 capability...</span>
        {:else if capability}
          <span class="subtle-line">{capability.plugin_key} / {capability.family}</span>
        {/if}
      </div>

      {#if capability}
        <div class="mini-grid">
          <div>
            <dt>支持输入</dt>
            <dd>{capability.input_controls.map((control) => control.label).join(", ") || "-"}</dd>
          </div>
          <div>
            <dt>可调参数</dt>
            <dd>{capability.parameter_controls.map((control) => control.label).join(", ") || "当前方法无额外参数"}</dd>
          </div>
          <div>
            <dt>默认 Report</dt>
            <dd>{capability.default_report_items.join(", ") || "-"}</dd>
          </div>
        </div>

        <div class="control-stack">
          {#each capability.input_controls as control}
            <div class="input-block">
              <div class="sub-head">
                <h3>{control.label}</h3>
                <span class="subtle-line">
                  role: {control.role} | source: {control.value_source} | mode: {control.selection_mode}
                </span>
              </div>

              {#if control.role === "covariate"}
                <div class="chip-list">
                  {#each candidateVariables(control) as variable}
                    <label class="chip-option">
                      <input
                        type="checkbox"
                        checked={adjustChecked(variable.name)}
                        on:change={(event) =>
                          toggleAdjustVariable(
                            variable.name,
                            (event.currentTarget as HTMLInputElement).checked,
                          )}
                      />
                      <span>{variable.name}</span>
                    </label>
                  {/each}
                </div>
                <div class="subtle-line">
                  当前会回写为 `adjust ...`。后续如果 method 能力声明更多可写角色，这里沿同一机制扩展。
                </div>
              {:else}
                <div class="empty-state-card compact">
                  已识别到这个输入角色，但当前 DSL/UI 只正式接通 `covariate -> adjust`。
                  {#if isDslWritableControl(control)}
                    这个角色已经可回写 DSL。
                  {:else}
                    这个角色会在后续接 `subject / time` 等 DSL 语句时启用。
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>

        <div class="control-stack">
          {#each capability.parameter_controls as parameter}
            <div class="input-block">
              <div class="sub-head">
                <h3>{parameter.label}</h3>
                <span class="subtle-line">
                  key: {parameter.key} | type: {parameter.value_type} | default: {parameter.default_value ?? "-"}
                </span>
              </div>
              <div class="empty-state-card compact">
                当前 capability 已暴露这个参数，便于 UI 先识别方法能力。
                {#if isDslWritableParameter(parameter)}
                  这个参数已经可回写 DSL。
                {:else}
                  DSL 侧还未正式接通该语句，后续将按 `covariance / ddfm` 等语法逐步放开。
                {/if}
              </div>
            </div>
          {/each}
        </div>

        <div class="report-block">
          <div class="sub-head">
            <h3>Report Items</h3>
            <span class="subtle-line">
              这里的每个 item 都代表一个默认 slot。比如 `lsmean_ci` 是一列，`lsmean + ci` 是两列。
            </span>
          </div>
          <div class="report-list">
            {#each capability.report_items as item}
              <label class="report-item">
                <input
                  type="checkbox"
                  checked={reportItemChecked(item.key)}
                  on:change={(event) =>
                    toggleReportItem(item.key, (event.currentTarget as HTMLInputElement).checked)}
                />
                <div>
                  <strong>{item.label}</strong>
                  <div class="subtle-line">
                    key: {item.key} | fields: {item.value_fields.join(", ")} | mode: {item.render_mode}
                  </div>
                  <div class="description">{item.description}</div>
                </div>
              </label>
            {/each}
          </div>
        </div>
      {:else}
        <div class="empty-state-card">
          当前还没有 capability。请先确保 DSL 中存在 `summary ... end`，并选择一个 method。
        </div>
      {/if}
    </div>
  {:else}
    <div class="empty-state-card">
      {#if loading}
        正在准备 profile，算法配置面板会在初始化完成后显示。
      {:else}
        当前还没有 profile，算法配置面板会在 profiling 完成后显示。
      {/if}
    </div>
  {/if}
</section>

<style>
  .panel {
    display: grid;
    gap: 14px;
    padding: 18px;
    background: rgba(255, 255, 255, 0.78);
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 20px;
    box-shadow: 0 20px 60px rgba(69, 66, 42, 0.06);
  }

  .algorithm-panel {
    align-content: start;
  }

  .section-head,
  .sub-head {
    display: grid;
    gap: 4px;
  }

  .section-head h2,
  .section-head p,
  .sub-head h3 {
    margin: 0;
  }

  .section-head p,
  .subtle-line,
  .description {
    color: #58655f;
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .algorithm-grid,
  .mini-grid,
  .control-stack {
    display: grid;
    gap: 12px;
  }

  .mini-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .mini-grid div,
  .report-block,
  .input-block {
    padding: 12px 14px;
    border-radius: 16px;
    background: #eef2eb;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .mini-grid dt,
  .mini-grid dd {
    margin: 0;
  }

  .mini-grid dt {
    font-size: 0.78rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: #6c786f;
    margin-bottom: 6px;
  }

  .chip-list,
  .report-list {
    display: grid;
    gap: 10px;
    margin-top: 10px;
  }

  .chip-button,
  .chip-option,
  .report-item {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 10px;
    align-items: start;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.82);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .chip-button {
    grid-template-columns: 1fr;
    cursor: pointer;
    text-align: left;
    color: #21413b;
  }

  .chip-button.selected {
    background: #21413b;
    color: #fff;
    border-color: #21413b;
  }

  .empty-state-card {
    padding: 14px;
    border-radius: 16px;
    background: rgba(240, 237, 228, 0.9);
    color: #4c5b52;
  }

  .compact {
    margin-top: 10px;
  }

  @media (max-width: 900px) {
    .mini-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
