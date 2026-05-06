<script lang="ts">
  import CollapsibleSectionHeader from "./CollapsibleSectionHeader.svelte";
  import { createEmptyDslAlgorithmSnapshot } from "../authoringSnapshots";
  import type { DslAlgorithmSnapshot, StoredProfile, VariableCatalogEntry } from "../types";

  export let profile: StoredProfile | null = null;
  export let rawCsvText: string | null = null;
  export let loading = false;
  export let algorithmBindings: DslAlgorithmSnapshot = createEmptyDslAlgorithmSnapshot();
  export let analysisVariables: string[] = [];
  export let groupVariable: string | null = null;
  export let onAnalysisVariablesChange: (variableNames: string[]) => void | Promise<void> = () => {};
  export let onGroupVariableChange: (variableName: string | null) => void | Promise<void> = () => {};
  export let onOrdinalVariablesChange: (variableNames: string[]) => void | Promise<void> = () => {};
  export let onStatsChange: (
    variableKind: "continuous" | "categorical" | "binary",
    metricNames: string[],
  ) => void | Promise<void> = () => {};
  export let onCompareChange: (enabled: boolean, methodName: string) => void | Promise<void> = () => {};
  export let onCompareResultColumnsChange: (columnNames: string[]) => void | Promise<void> = () => {};
  export let onComparePolicyChange: (
    variableKind: "continuous" | "categorical",
    policyName: string,
  ) => void | Promise<void> = () => {};
  export let onCompareSettingChange: (
    settingName: string,
    settingValue: string,
  ) => void | Promise<void> = () => {};

  const continuousMetricOptions = [
    { key: "n", label: "N" },
    { key: "mean_sd", label: "Mean (SD)" },
    { key: "median_q1q3", label: "Median (Q1, Q3)" },
    { key: "min_max", label: "Min, Max" },
    { key: "mean", label: "Mean" },
    { key: "sd", label: "SD" },
    { key: "median", label: "Median" },
    { key: "q1", label: "Q1" },
    { key: "q3", label: "Q3" },
    { key: "min", label: "Min" },
    { key: "max", label: "Max" },
  ];

  const categoricalMetricOptions = [
    { key: "count", label: "Count" },
    { key: "pct", label: "Percent" },
    { key: "count_pct", label: "Count (%)" },
  ];

  const compareResultColumnOptions = [
    { key: "statistic", label: "统计量" },
    { key: "p_value", label: "P 值" },
    { key: "method", label: "统计方法" },
  ];

  const continuousComparePolicyOptions = [
    { key: "auto_by_distribution", label: "Auto by Distribution" },
    { key: "parametric_only", label: "Parametric Only" },
    { key: "nonparametric_only", label: "Nonparametric Only" },
  ];

  const categoricalComparePolicyOptions = [
    { key: "auto_by_expected_count", label: "Auto by Expected Count" },
    { key: "chi_square_only", label: "Chi-square Only" },
    { key: "fisher_only", label: "Fisher Only" },
  ];

  const normalityRuleOptions = [
    { key: "jarque_bera", label: "Jarque-Bera" },
    { key: "skip_test", label: "Skip Test" },
  ];

  const pValueStyleOptions = [
    { key: "threshold", label: "Threshold" },
    { key: "fixed", label: "Fixed" },
  ];

  let dragAnalysisVariable: string | null = null;
  let dragMetric: { kind: "continuous" | "categorical"; key: string } | null = null;
  let dragCompareResultColumn: string | null = null;
  let descriptiveStatsExpanded = false;

  function isIdentifierLike(variable: VariableCatalogEntry) {
    const technicalType = (variable.technical_type ?? "").toLowerCase();
    const semanticRole = (variable.semantic_role ?? "").toLowerCase();
    const variableName = variable.name.toUpperCase();
    return (
      semanticRole.includes("subject") ||
      technicalType.includes("identifier") ||
      variableName === "USUBJID"
    );
  }

  function isAnalysisCandidate(variable: VariableCatalogEntry) {
    // summary authoring 这里直接展示全部变量，避免因为 profile 分类细节把候选筛空。
    return true;
  }

  function isGroupCandidate(variable: VariableCatalogEntry) {
    const analysisType = (variable.analysis_type ?? "").toLowerCase();
    const domainKind = (
      profile?.resolved_profile.variable_domains[variable.name]?.domain_kind ?? ""
    ).toLowerCase();

    if (isIdentifierLike(variable)) {
      return false;
    }

    if (analysisType.includes("continuous")) {
      return false;
    }

    return (
      analysisType.includes("categorical") ||
      analysisType.includes("binary") ||
      analysisType.includes("ordinal") ||
      analysisType.includes("flaglike") ||
      domainKind === "categorical" ||
      domainKind === "binary" ||
      domainKind === "ordinal" ||
      domainKind === "flag" ||
      analysisType.length === 0
    );
  }

  function extractHeaderVariables(csvText: string | null) {
    const headerLine = csvText?.split(/\r?\n/, 1)[0]?.trim() ?? "";
    if (!headerLine) {
      return [];
    }

    // 这里只兜底取 header 行，避免旧 profile / 旧 demo seed 把 Summary Authoring 的候选裁短。
    return headerLine
      .split(",")
      .map((value) => value.trim())
      .filter((value) => value.length > 0);
  }

  function buildAnalysisCatalog(
    catalog: VariableCatalogEntry[],
    csvText: string | null,
  ) {
    const catalogByName = new Map(catalog.map((variable) => [variable.name, variable]));
    const headerVariables = extractHeaderVariables(csvText);

    if (headerVariables.length === 0) {
      return catalog;
    }

    return headerVariables.map(
      (variableName) =>
        catalogByName.get(variableName) ?? {
          name: variableName,
          label: variableName,
          technical_type: null,
          analysis_type: null,
          semantic_role: null,
        },
    );
  }

  function variablesByType() {
    const catalog = profile?.resolved_profile.variable_catalog ?? [];
    const analysisCatalog = buildAnalysisCatalog(catalog, rawCsvText);
    return {
      analysis: analysisCatalog.filter(isAnalysisCandidate),
      group: catalog.filter(isGroupCandidate),
    };
  }

  function addAnalysisVariable(variableName: string) {
    if (!variableName || analysisVariables.includes(variableName)) {
      return;
    }

    void onAnalysisVariablesChange([...analysisVariables, variableName]);
  }

  async function removeAnalysisVariable(variableName: string) {
    await onAnalysisVariablesChange(analysisVariables.filter((item) => item !== variableName));
    if (ordinalSelected(variableName)) {
      await onOrdinalVariablesChange(
        algorithmBindings.ordinalVariables.filter((item) => item !== variableName),
      );
    }
  }

  function reorderItems(items: string[], active: string, target: string) {
    if (!active || !target || active === target) {
      return items;
    }

    const nextItems = items.filter((item) => item !== active);
    const targetIndex = nextItems.indexOf(target);
    if (targetIndex < 0) {
      return items;
    }
    nextItems.splice(targetIndex, 0, active);
    return nextItems;
  }

  function dropAnalysisVariable(target: string) {
    if (!dragAnalysisVariable) {
      return;
    }
    const nextItems = reorderItems(analysisVariables, dragAnalysisVariable, target);
    dragAnalysisVariable = null;
    if (nextItems !== analysisVariables) {
      void onAnalysisVariablesChange(nextItems);
    }
  }

  function toggleMetric(
    variableKind: "continuous" | "categorical" | "binary",
    metricKey: string,
    currentMetrics: string[],
  ) {
    const nextMetrics = currentMetrics.includes(metricKey)
      ? currentMetrics.filter((item) => item !== metricKey)
      : [...currentMetrics, metricKey];
    void onStatsChange(variableKind, nextMetrics);
  }

  async function toggleCategoricalMetric(metricKey: string, currentMetrics: string[]) {
    const nextMetrics = currentMetrics.includes(metricKey)
      ? currentMetrics.filter((item) => item !== metricKey)
      : [...currentMetrics, metricKey];
    await onStatsChange("categorical", nextMetrics);
    await onStatsChange("binary", nextMetrics);
  }

  async function dropMetric(
    variableKind: "continuous" | "categorical",
    currentMetrics: string[],
    targetMetric: string,
  ) {
    if (!dragMetric || dragMetric.kind !== variableKind) {
      return;
    }
    const nextMetrics = reorderItems(currentMetrics, dragMetric.key, targetMetric);
    dragMetric = null;
    if (nextMetrics !== currentMetrics) {
      await onStatsChange(variableKind, nextMetrics);
      if (variableKind === "categorical") {
        await onStatsChange("binary", nextMetrics);
      }
    }
  }

  function variableLabel(variableName: string) {
      return (
      buildAnalysisCatalog(profile?.resolved_profile.variable_catalog ?? [], rawCsvText).find(
        (item) => item.name === variableName,
      )?.label ??
      "未找到 label"
    );
  }

  function canSetOrdinal(variableName: string) {
    const variable = profile?.resolved_profile.variable_catalog.find((item) => item.name === variableName);
    const analysisType = (variable?.analysis_type ?? "").toLowerCase();
    return (
      analysisType.includes("categorical") ||
      analysisType.includes("ordinal") ||
      analysisType.includes("binary") ||
      analysisType.includes("flaglike")
    );
  }

  function ordinalSelected(variableName: string) {
    return algorithmBindings.ordinalVariables.includes(variableName);
  }

  function toggleOrdinalVariable(variableName: string) {
    if (!canSetOrdinal(variableName)) {
      return;
    }
    const nextVariables = ordinalSelected(variableName)
      ? algorithmBindings.ordinalVariables.filter((item) => item !== variableName)
      : [...algorithmBindings.ordinalVariables, variableName];
    void onOrdinalVariablesChange(nextVariables);
  }

  function currentGroupVariableOptions(candidates: VariableCatalogEntry[], currentValue: string | null) {
    if (!currentValue || candidates.some((variable) => variable.name === currentValue)) {
      return candidates;
    }

    const currentVariable = profile?.resolved_profile.variable_catalog.find(
      (variable) => variable.name === currentValue,
    );
    return currentVariable ? [currentVariable, ...candidates] : candidates;
  }

  function metricLabel(
    options: Array<{ key: string; label: string }>,
    metricKey: string,
  ) {
    return options.find((candidate) => candidate.key === metricKey)?.label ?? metricKey;
  }

  function toggleCompareResultColumn(columnKey: string) {
    const nextColumns = compareResultColumns.includes(columnKey)
      ? compareResultColumns.filter((item) => item !== columnKey)
      : [...compareResultColumns, columnKey];
    void onCompareResultColumnsChange(nextColumns);
  }

  function dropCompareResultColumn(targetColumn: string) {
    if (!dragCompareResultColumn) {
      return;
    }
    const nextColumns = reorderItems(compareResultColumns, dragCompareResultColumn, targetColumn);
    dragCompareResultColumn = null;
    if (nextColumns !== compareResultColumns) {
      void onCompareResultColumnsChange(nextColumns);
    }
  }

  function toggleCompareEnabled() {
    if (!groupVariable) {
      return;
    }
    void onCompareChange(!compareEnabled, compareMethodName);
  }

  // 这里必须把 profile/rawCsvText 显式写进响应式语句。
  // Svelte 不会追踪函数体内部读取到的闭包变量；如果只写 `$: variableCandidates = variablesByType()`，
  // 首屏在 profile=null 时会算出空候选，后续 profile 到位也不会自动刷新。
  $: analysisCatalog = buildAnalysisCatalog(
    profile?.resolved_profile.variable_catalog ?? [],
    rawCsvText,
  );
  $: groupCatalog = (profile?.resolved_profile.variable_catalog ?? []).filter((variable) =>
    isGroupCandidate(variable),
  );
  $: variableCandidates = {
    analysis: analysisCatalog.filter((variable) => isAnalysisCandidate(variable)),
    group: groupCatalog,
  };
  $: rawHeaderVariableCount = extractHeaderVariables(rawCsvText).length;
  $: resolvedCatalogCount = profile?.resolved_profile.variable_catalog.length ?? 0;
  $: groupVariableOptions = currentGroupVariableOptions(variableCandidates.group, groupVariable);
  $: continuousStats = algorithmBindings.continuousStats.length > 0
    ? algorithmBindings.continuousStats
    : ["mean_sd"];
  $: categoricalStats = algorithmBindings.categoricalStats.length > 0
    ? algorithmBindings.categoricalStats
    : ["count_pct"];
  $: compareEnabled = algorithmBindings.compareEnabled;
  $: compareMethodName = algorithmBindings.compareMethodName ?? "auto";
  $: compareResultColumns = algorithmBindings.compareResultColumns.length > 0
    ? algorithmBindings.compareResultColumns
    : ["statistic", "p_value", "method"];
  $: continuousComparePolicy = algorithmBindings.continuousComparePolicy ?? "auto_by_distribution";
  $: categoricalComparePolicy = algorithmBindings.categoricalComparePolicy ?? "auto_by_expected_count";
  $: normalityRule = algorithmBindings.normalityRule ?? "jarque_bera";
  $: normalityAlpha = algorithmBindings.normalityAlpha ?? "0.05";
  $: expectedCountThreshold = algorithmBindings.expectedCountThreshold ?? "5";
  $: sparseCellRatioThreshold = algorithmBindings.sparseCellRatioThreshold ?? "0.2";
  $: smallSampleTotalThreshold = algorithmBindings.smallSampleTotalThreshold ?? "40";
  $: pValueDigits = algorithmBindings.pValueDigits ?? "4";
  $: pValueFloor = algorithmBindings.pValueFloor ?? "0.0001";
  $: pValueStyle = algorithmBindings.pValueStyle ?? "threshold";
</script>

<section class="panel summary-panel">
  <div class="section-head">
    <h2>Summary 编写</h2>
    <p>前端只负责把变量、描述统计和 simple comparison 写回 DSL；summary 语义仍以 Rust 后端编译结果为准。</p>
  </div>

  {#if loading}
    <div class="summary-note">
      <strong>正在同步 DSL 与预览</strong>
      <span>当前选择会在 compile 后回写到 summary block。</span>
    </div>
  {/if}

  <div class="section-card">
    <div class="sub-head">
      <h3>Variables</h3>
      <span class="subtle-line">选中即加入。已选项可删除、可拖动排序。</span>
    </div>

    <div class="two-column-grid">
      <div class="field-block">
        <label class="field-shell">
          <span>Analysis Variables</span>
          <select
            on:change={(event) => {
              const target = event.currentTarget as HTMLSelectElement;
              const nextValue = target.value;
              addAnalysisVariable(nextValue);
              target.value = "";
            }}
          >
            <option value="">选择后直接加入</option>
            {#each variableCandidates.analysis as variable}
              <option value={variable.name}>
                {variable.name} · {variable.label}{analysisVariables.includes(variable.name) ? "（已选）" : ""}
              </option>
            {/each}
          </select>
        </label>

        {#if variableCandidates.analysis.length === 0}
          <div class="summary-note">
            <strong>暂无可分析变量候选</strong>
            <span>当前 profile 的 variable catalog 里没有可用于 summary 的变量，请先检查 Profile / Variable 管理。</span>
          </div>
        {:else if rawHeaderVariableCount > resolvedCatalogCount}
          <div class="summary-note">
            <strong>已启用 raw header 兜底</strong>
            <span>当前 raw header 共 {rawHeaderVariableCount} 列，profile catalog 仅 {resolvedCatalogCount} 列；Analysis Variables 已按 raw CSV 全量补齐。</span>
          </div>
        {/if}

        <div class="sortable-list">
          {#each analysisVariables as variableName}
            <div
              class="sortable-item"
              role="listitem"
              draggable="true"
              on:dragstart={() => {
                dragAnalysisVariable = variableName;
              }}
              on:dragend={() => {
                dragAnalysisVariable = null;
              }}
              on:dragover|preventDefault
              on:drop|preventDefault={() => dropAnalysisVariable(variableName)}
            >
              <div class="drag-handle">⋮⋮</div>
              <div class="item-copy">
                <strong>{variableName}</strong>
                <span>{variableLabel(variableName)}</span>
              </div>
              <div class="item-actions">
                {#if canSetOrdinal(variableName)}
                  <button
                    type="button"
                    class:selected={ordinalSelected(variableName)}
                    class="tag-button"
                    on:click={() => toggleOrdinalVariable(variableName)}
                  >
                    Ordinal
                  </button>
                {/if}
                <button type="button" class="ghost-button" on:click={() => removeAnalysisVariable(variableName)}>
                  删除
                </button>
              </div>
            </div>
          {/each}
        </div>
      </div>

      <div class="field-block">
        <label class="field-shell">
          <span>Group Variable</span>
          <select
            value={groupVariable ?? ""}
            on:change={(event) => {
              const nextValue = (event.currentTarget as HTMLSelectElement).value;
              void onGroupVariableChange(nextValue || null);
            }}
          >
            <option value="">Overall / No Group</option>
            {#each groupVariableOptions as variable}
              <option value={variable.name}>{variable.name} · {variable.label}</option>
            {/each}
          </select>
        </label>

        <div class="summary-note">
          <strong>{groupVariable ?? "Overall"}</strong>
          <span>当前先只支持一级 `by`。二级嵌套分组后续再走 DSL / layout 正式升级。</span>
        </div>
      </div>
    </div>
  </div>

  <div class="section-card">
    <CollapsibleSectionHeader
      title="Descriptive Statistics"
      description="这里直接映射 `stats continuous=...` 和 `stats categorical=...`。分类与二分类当前共用同一组描述统计。"
      expanded={descriptiveStatsExpanded}
      onToggle={() => {
        descriptiveStatsExpanded = !descriptiveStatsExpanded;
      }}
    />

    {#if descriptiveStatsExpanded}
      <div class="metric-stack">
        <div class="metric-row-block">
          <div class="metric-header">
            <h4>Continuous</h4>
            <span>左侧是备选，右侧是已选且可排序的输出顺序。</span>
          </div>
          <div class="metric-dual-pane">
            <div class="metric-pane">
              <h5>备选</h5>
              <div class="fixed-option-grid">
                {#each continuousMetricOptions as option}
                  <button
                    type="button"
                    class:selected={continuousStats.includes(option.key)}
                    class="metric-button"
                    on:click={() => toggleMetric("continuous", option.key, continuousStats)}
                  >
                    {option.label}
                  </button>
                {/each}
              </div>
            </div>
            <div class="metric-pane">
              <h5>已选</h5>
              <div class="sortable-list">
                {#each continuousStats as metricKey}
                  <div
                    class="sortable-item"
                    role="listitem"
                    draggable="true"
                    on:dragstart={() => {
                      dragMetric = { kind: "continuous", key: metricKey };
                    }}
                    on:dragend={() => {
                      dragMetric = null;
                    }}
                    on:dragover|preventDefault
                    on:drop|preventDefault={() => void dropMetric("continuous", continuousStats, metricKey)}
                  >
                    <div class="drag-handle">⋮⋮</div>
                    <div class="item-copy">
                      <strong>{metricLabel(continuousMetricOptions, metricKey)}</strong>
                      <span>{metricKey}</span>
                    </div>
                    <button type="button" class="ghost-button" on:click={() => toggleMetric("continuous", metricKey, continuousStats)}>
                      删除
                    </button>
                  </div>
                {/each}
              </div>
            </div>
          </div>
        </div>

        <div class="metric-row-block">
          <div class="metric-header">
            <h4>Categorical / Binary</h4>
            <span>当前同步回写 `stats categorical` 与 `stats binary`，不再锁死默认 `count_pct`。</span>
          </div>
          <div class="metric-dual-pane">
            <div class="metric-pane">
              <h5>备选</h5>
              <div class="fixed-option-grid compact">
                {#each categoricalMetricOptions as option}
                  <button
                    type="button"
                    class:selected={categoricalStats.includes(option.key)}
                    class="metric-button"
                    on:click={() => void toggleCategoricalMetric(option.key, categoricalStats)}
                  >
                    {option.label}
                  </button>
                {/each}
              </div>
            </div>
            <div class="metric-pane">
              <h5>已选</h5>
              <div class="sortable-list">
                {#each categoricalStats as metricKey}
                  <div
                    class="sortable-item"
                    role="listitem"
                    draggable="true"
                    on:dragstart={() => {
                      dragMetric = { kind: "categorical", key: metricKey };
                    }}
                    on:dragend={() => {
                      dragMetric = null;
                    }}
                    on:dragover|preventDefault
                    on:drop|preventDefault={() => void dropMetric("categorical", categoricalStats, metricKey)}
                  >
                    <div class="drag-handle">⋮⋮</div>
                    <div class="item-copy">
                      <strong>{metricLabel(categoricalMetricOptions, metricKey)}</strong>
                      <span>{metricKey}</span>
                    </div>
                    <button
                      type="button"
                      class="ghost-button"
                      on:click={() => void toggleCategoricalMetric(metricKey, categoricalStats)}
                    >
                      删除
                    </button>
                  </div>
                {/each}
              </div>
            </div>
          </div>
        </div>
      </div>
    {:else}
      <div class="summary-note">
        <strong>Descriptive Statistics 已收起</strong>
        <span>展开后可继续配置 continuous 与 categorical / binary 的统计项及排序。</span>
      </div>
    {/if}
  </div>

  <div class="section-card">
    <div class="section-toolbar">
      <div class="sub-head">
        <h3>Simple Comparison</h3>
        <span class="subtle-line">
          {#if groupVariable}
            当前继承主句 `by={groupVariable}` 做 simple comparison。
          {:else}
            先选择 Group Variable，再启用组间比较。
          {/if}
        </span>
      </div>
      <button
        type="button"
        class="panel-toggle-button"
        disabled={!groupVariable}
        on:click={toggleCompareEnabled}
      >
        {compareEnabled ? "关闭组间比较" : "启用组间比较"}
      </button>
    </div>

    {#if compareEnabled}
      <div class="compare-stack">
        <div class="compare-panel">
          <div class="metric-header">
            <h4>结果列</h4>
            <span>这里决定 compare 结果列的列标目与顺序。左侧备选，右侧已选且可排序。</span>
          </div>
          <div class="metric-dual-pane">
            <div class="metric-pane">
              <h5>备选</h5>
              <div class="fixed-option-grid compact">
                {#each compareResultColumnOptions as option}
                  <button
                    type="button"
                    class:selected={compareResultColumns.includes(option.key)}
                    class="metric-button"
                    on:click={() => toggleCompareResultColumn(option.key)}
                  >
                    {option.label}
                  </button>
                {/each}
              </div>
            </div>
            <div class="metric-pane">
              <h5>已选</h5>
              <div class="sortable-list">
                {#each compareResultColumns as columnKey}
                  <div
                    class="sortable-item"
                    role="listitem"
                    draggable="true"
                    on:dragstart={() => {
                      dragCompareResultColumn = columnKey;
                    }}
                    on:dragend={() => {
                      dragCompareResultColumn = null;
                    }}
                    on:dragover|preventDefault
                    on:drop|preventDefault={() => dropCompareResultColumn(columnKey)}
                  >
                    <div class="drag-handle">⋮⋮</div>
                    <div class="item-copy">
                      <strong>{metricLabel(compareResultColumnOptions, columnKey)}</strong>
                      <span>{columnKey}</span>
                    </div>
                    <button type="button" class="ghost-button" on:click={() => toggleCompareResultColumn(columnKey)}>
                      删除
                    </button>
                  </div>
                {/each}
              </div>
            </div>
          </div>
        </div>

        <div class="compare-panel">
          <div class="metric-header">
            <h4>方法设定</h4>
            <span>这里按连续型和分类变量分别确认规则，再由内核自动路由到对应检验。</span>
          </div>

          <div class="compare-policy-stack">
            <div class="metric-pane">
              <h5>连续型变量</h5>
              <div class="fixed-option-grid policy-grid">
                {#each continuousComparePolicyOptions as option}
                  <button
                    type="button"
                    class:selected={continuousComparePolicy === option.key}
                    class="metric-button"
                    on:click={() => void onComparePolicyChange("continuous", option.key)}
                  >
                    {option.label}
                  </button>
                {/each}
              </div>
              <div class="setting-grid">
                <label class="field-shell compact-field">
                  <span>Normality Rule</span>
                  <select
                    value={normalityRule}
                    on:change={(event) =>
                      void onCompareSettingChange(
                        "normality_rule",
                        (event.currentTarget as HTMLSelectElement).value,
                      )}
                  >
                    {#each normalityRuleOptions as option}
                      <option value={option.key}>{option.label}</option>
                    {/each}
                  </select>
                </label>
                <label class="field-shell compact-field">
                  <span>Normality Alpha</span>
                  <input
                    type="number"
                    min="0"
                    max="1"
                    step="0.001"
                    value={normalityAlpha}
                    on:change={(event) =>
                      void onCompareSettingChange(
                        "normality_alpha",
                        (event.currentTarget as HTMLInputElement).value,
                      )}
                  />
                </label>
              </div>
            </div>

            <div class="metric-pane">
              <h5>分类变量</h5>
              <div class="fixed-option-grid policy-grid">
                {#each categoricalComparePolicyOptions as option}
                  <button
                    type="button"
                    class:selected={categoricalComparePolicy === option.key}
                    class="metric-button"
                    on:click={() => void onComparePolicyChange("categorical", option.key)}
                  >
                    {option.label}
                  </button>
                {/each}
              </div>
              <div class="setting-grid threshold-grid">
                <label class="field-shell compact-field">
                  <span>Expected Count Threshold</span>
                  <input
                    type="number"
                    min="0"
                    step="1"
                    value={expectedCountThreshold}
                    on:change={(event) =>
                      void onCompareSettingChange(
                        "expected_count_threshold",
                        (event.currentTarget as HTMLInputElement).value,
                      )}
                  />
                </label>
                <label class="field-shell compact-field">
                  <span>Sparse Cell Ratio Threshold</span>
                  <input
                    type="number"
                    min="0"
                    max="1"
                    step="0.05"
                    value={sparseCellRatioThreshold}
                    on:change={(event) =>
                      void onCompareSettingChange(
                        "sparse_cell_ratio_threshold",
                        (event.currentTarget as HTMLInputElement).value,
                      )}
                  />
                </label>
                <label class="field-shell compact-field">
                  <span>Small Sample Total Threshold</span>
                  <input
                    type="number"
                    min="0"
                    step="1"
                    value={smallSampleTotalThreshold}
                    on:change={(event) =>
                      void onCompareSettingChange(
                        "small_sample_total_threshold",
                        (event.currentTarget as HTMLInputElement).value,
                      )}
                  />
                </label>
              </div>
            </div>
          </div>

          <div class="metric-pane">
            <h5>P 值展示</h5>
            <div class="setting-grid threshold-grid">
              <label class="field-shell compact-field">
                <span>P Value Digits</span>
                <input
                  type="number"
                  min="0"
                  step="1"
                  value={pValueDigits}
                  on:change={(event) =>
                    void onCompareSettingChange(
                      "p_value_digits",
                      (event.currentTarget as HTMLInputElement).value,
                    )}
                />
              </label>
              <label class="field-shell compact-field">
                <span>P Value Floor</span>
                <input
                  type="number"
                  min="0"
                  max="1"
                  step="0.0001"
                  value={pValueFloor}
                  on:change={(event) =>
                    void onCompareSettingChange(
                      "p_value_floor",
                      (event.currentTarget as HTMLInputElement).value,
                    )}
                />
              </label>
              <label class="field-shell compact-field">
                <span>P Value Style</span>
                <select
                  value={pValueStyle}
                  on:change={(event) =>
                    void onCompareSettingChange(
                      "p_value_style",
                      (event.currentTarget as HTMLSelectElement).value,
                    )}
                >
                  {#each pValueStyleOptions as option}
                    <option value={option.key}>{option.label}</option>
                  {/each}
                </select>
              </label>
            </div>
          </div>
        </div>
      </div>
    {/if}
  </div>
</section>

<style>
  .panel {
    display: grid;
    gap: 12px;
    padding: 18px;
    background: rgba(255, 255, 255, 0.78);
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 20px;
    box-shadow: 0 20px 60px rgba(69, 66, 42, 0.06);
  }

  .section-head,
  .sub-head,
  .metric-header {
    display: grid;
    gap: 4px;
  }

  .section-head h2,
  .section-head p,
  .sub-head h3,
  .sub-head span,
  .metric-header h4,
  .metric-header span,
  .item-copy strong,
  .item-copy span,
  .summary-note strong,
  .summary-note span {
    margin: 0;
  }

  .section-head p,
  .subtle-line,
  .metric-header span,
  .item-copy span,
  .summary-note span {
    color: #58655f;
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .section-card,
  .field-block,
  .metric-row-block,
  .metric-pane,
  .compare-panel {
    display: grid;
    gap: 10px;
  }

  .section-card {
    padding: 12px 14px;
    border-radius: 16px;
    background: #eef2eb;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .two-column-grid {
    display: grid;
    gap: 12px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .section-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .metric-stack,
  .compare-stack {
    display: grid;
    gap: 14px;
  }

  .compare-policy-stack {
    display: grid;
    gap: 12px;
  }

  .setting-grid {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .threshold-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .metric-dual-pane {
    display: grid;
    gap: 14px;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: start;
  }

  .field-shell {
    display: grid;
    gap: 6px;
  }

  .compact-field {
    gap: 4px;
  }

  .field-shell span {
    font-size: 0.82rem;
    color: #44524c;
  }

  .fixed-option-grid,
  .sortable-list {
    display: grid;
    gap: 10px;
  }

  .fixed-option-grid {
    grid-template-columns: repeat(3, minmax(0, 132px));
  }

  .fixed-option-grid.compact {
    grid-template-columns: repeat(3, minmax(0, 132px));
  }

  .fixed-option-grid.policy-grid {
    grid-template-columns: repeat(3, minmax(0, 168px));
  }

  .metric-button,
  .ghost-button {
    border: 1px solid rgba(22, 32, 40, 0.1);
    background: rgba(255, 255, 255, 0.9);
    color: #32413b;
    border-radius: 10px;
    padding: 8px 10px;
  }

  .tag-button {
    border: 1px solid rgba(25, 72, 55, 0.16);
    background: rgba(255, 255, 255, 0.96);
    color: #24463a;
    border-radius: 999px;
    padding: 6px 10px;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    transition: 140ms ease;
  }

  .tag-button.selected {
    background: #24463a;
    border-color: #24463a;
    color: #fffdf7;
  }

  .panel-toggle-button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 32px;
    padding: 6px 12px;
    border-radius: 8px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
    border: none;
    font: inherit;
    font-weight: 700;
    white-space: nowrap;
  }

  .panel-toggle-button:disabled {
    background: #94a39c;
    cursor: not-allowed;
  }

  .metric-button.selected {
    background: #d8e8df;
    border-color: rgba(40, 90, 83, 0.28);
  }

  .sortable-item,
  .summary-note {
    display: grid;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.82);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .sortable-item {
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
  }

  .item-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    flex-wrap: nowrap;
  }

  .item-actions :global(button) {
    flex: 0 0 auto;
  }

  .drag-handle {
    color: #738078;
    cursor: grab;
    user-select: none;
  }

  .item-copy {
    display: grid;
    gap: 2px;
    min-width: 0;
  }

  @media (max-width: 980px) {
    .two-column-grid,
    .metric-dual-pane {
      grid-template-columns: minmax(0, 1fr);
    }

    .section-toolbar {
      flex-direction: column;
      align-items: stretch;
    }

    .fixed-option-grid,
    .fixed-option-grid.compact,
    .fixed-option-grid.policy-grid {
      grid-template-columns: repeat(2, minmax(0, 132px));
    }

    .setting-grid,
    .threshold-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
