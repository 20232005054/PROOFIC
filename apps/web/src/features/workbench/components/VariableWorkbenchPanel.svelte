<script lang="ts">
  import CollapsibleSectionHeader from "./CollapsibleSectionHeader.svelte";
  import type {
    StoredProfile,
  } from "../types";

  export let profile: StoredProfile | null = null;
  export let loading = false;
  export let selectedVariableName = "";
  export let onSelectVariable: (variableName: string) => void = () => {};
  export let onUpdateVariableOverride: (
    variableName: string,
    field: "label" | "analysis_type" | "semantic_role",
    value: string,
  ) => void = () => {};
  export let onAddVariableToSummaryDsl: (variableName: string) => void = () => {};
  export let onSetVariableAsGroupBy: (variableName: string) => void = () => {};
  export let onWriteVariableFilterToDsl: (variableName: string) => void = () => {};

  let catalogCollapsed = true;

  const defaultAnalysisTypeOptions = [
    "Continuous",
    "Categorical",
    "Binary",
    "Ordinal",
    "Identifier",
    "Date",
  ];

  const defaultSemanticRoleOptions = [
    "analysis_value",
    "baseline_characteristic",
    "treatment_variable",
    "population_flag",
    "visit_variable",
    "subject_id",
    "endpoint",
    "covariate",
    "stratification_factor",
  ];

  function selectVariable(variableName: string) {
    const nextValue = selectedVariableName === variableName ? "" : variableName;
    selectedVariableName = nextValue;
    onSelectVariable(nextValue);
  }

  function distinctValues(values: Array<string | null | undefined>) {
    return [...new Set(values.map((value) => value?.trim()).filter(Boolean) as string[])];
  }

  $: analysisTypeOptions = distinctValues([
    ...defaultAnalysisTypeOptions,
    ...(profile?.resolved_profile.variable_catalog.map((variable) => variable.analysis_type) ?? []),
  ]);

  $: semanticRoleOptions = distinctValues([
    ...defaultSemanticRoleOptions,
    ...(profile?.resolved_profile.variable_catalog.map((variable) => variable.semantic_role) ?? []),
    ...(profile
      ? Object.values(profile.resolved_profile.variable_semantic_hints)
          .flat()
          .map((hint) => hint.role)
      : []),
  ]);
</script>

<section class="variable-workspace">
  {#if profile}
      <CollapsibleSectionHeader
        title="变量管理"
        description="这里只做变量目录展示、override 编辑和 DSL 写入入口，不在前端重做变量语义判定。"
        expanded={!catalogCollapsed}
        buttonClass="collapse-toggle"
        onToggle={() => {
          selectedVariableName = "";
          onSelectVariable("");
          catalogCollapsed = !catalogCollapsed;
        }}
      />

      {#if !catalogCollapsed}
        <div class="catalog-table" role="table" aria-label="变量列表">
          <div class="catalog-row catalog-header" role="row">
            <span role="columnheader">变量</span>
            <span role="columnheader">Label</span>
            <span role="columnheader">Type</span>
            <span role="columnheader">Role</span>
            <span role="columnheader" class="actions-head">操作</span>
          </div>

          {#each profile.resolved_profile.variable_catalog as variable}
            {@const preview = profile.resolved_profile.variable_previews[variable.name]}
            {@const variableOverride = profile.overrides.variable_overrides[variable.name] ?? null}
            {@const variableHints = profile.resolved_profile.variable_semantic_hints[variable.name] ?? []}
            <div class="catalog-item">
              <div
                class:selected={variable.name === selectedVariableName}
                class="catalog-row interactive-row"
                role="row"
                tabindex="0"
                on:click={() => selectVariable(variable.name)}
                on:keydown={(event) => {
                  if (event.key === "Enter" || event.key === " ") {
                    event.preventDefault();
                    selectVariable(variable.name);
                  }
                }}
              >
                <span class="variable-name">{variable.name}</span>
                <span class="cell-text">{variable.label}</span>
                <span class="cell-text">{variable.analysis_type ?? "-"}</span>
                <span class="cell-text">{variable.semantic_role ?? "-"}</span>
                <div class="row-actions">
                  <button
                    type="button"
                    class="mini-action"
                    on:click|stopPropagation={() => {
                      selectVariable(variable.name);
                      onAddVariableToSummaryDsl(variable.name);
                    }}
                  >
                    分析
                  </button>
                  <button
                    type="button"
                    class="mini-action"
                    on:click|stopPropagation={() => {
                      selectVariable(variable.name);
                      onSetVariableAsGroupBy(variable.name);
                    }}
                  >
                    分组
                  </button>
                  <button
                    type="button"
                    class="mini-action"
                    disabled={!(preview?.top_values?.length ?? 0)}
                    title={preview?.top_values?.length ? "写入首个高频值作为 where 条件" : "当前没有可写入的值频预览"}
                    on:click|stopPropagation={() => {
                      selectVariable(variable.name);
                      onWriteVariableFilterToDsl(variable.name);
                    }}
                  >
                    过滤
                  </button>
                </div>
              </div>

              {#if variable.name === selectedVariableName}
                <div class="inline-detail">
                  <div class="detail-headline">
                    <strong>{variable.name}</strong>
                    <span>当前焦点变量的编辑和值域预览。这里的修改直接写入 profile override。</span>
                  </div>

                  <table class="detail-table">
                    <tbody>
                      <tr>
                        <th>Label</th>
                        <td>
                          <input
                            value={variableOverride?.label ?? variable.label}
                            on:change={(event) =>
                              onUpdateVariableOverride(
                                variable.name,
                                "label",
                                (event.currentTarget as HTMLInputElement).value,
                              )}
                          />
                        </td>
                        <td class="override-cell">
                          {variableOverride?.label ? "override" : "default"}
                        </td>
                      </tr>
                      <tr>
                        <th>Type</th>
                        <td>
                          <select
                            value={variableOverride?.analysis_type ?? variable.analysis_type ?? ""}
                            on:change={(event) =>
                              onUpdateVariableOverride(
                                variable.name,
                                "analysis_type",
                                (event.currentTarget as HTMLSelectElement).value,
                              )}
                          >
                            <option value="">-</option>
                            {#each analysisTypeOptions as option}
                              <option value={option}>{option}</option>
                            {/each}
                          </select>
                        </td>
                        <td class="override-cell">
                          {variableOverride?.analysis_type ? "override" : "default"}
                        </td>
                      </tr>
                      <tr>
                        <th>Role</th>
                        <td>
                          <select
                            value={variableOverride?.semantic_role ?? variable.semantic_role ?? ""}
                            on:change={(event) =>
                              onUpdateVariableOverride(
                                variable.name,
                                "semantic_role",
                                (event.currentTarget as HTMLSelectElement).value,
                              )}
                          >
                            <option value="">-</option>
                            {#each semanticRoleOptions as option}
                              <option value={option}>{option}</option>
                            {/each}
                          </select>
                        </td>
                        <td class="override-cell">
                          {variableOverride?.semantic_role ? "override" : "default"}
                        </td>
                      </tr>
                    </tbody>
                  </table>

                  {#if variableHints.length > 0}
                    <div class="hint-block">
                      <h5>Hints</h5>
                      <ul class="hint-list">
                        {#each variableHints as hint}
                          <li>{hint.role} ({hint.confidence}) - {hint.rationale}</li>
                        {/each}
                      </ul>
                    </div>
                  {/if}

                  <div class="variable-preview">
                    <table class="stats-table">
                      <tbody>
                        <tr>
                          <th>Non-missing</th>
                          <td>{preview?.non_missing_count ?? "-"}</td>
                          <th>Missing</th>
                          <td>{preview?.missing_count ?? "-"}</td>
                          <th>Unique</th>
                          <td>{preview?.unique_count ?? "-"}</td>
                        </tr>
                        <tr>
                          <th>Sample</th>
                          <td colspan="3">{preview?.sample_values.join(", ") ?? "-"}</td>
                          <th>Positive</th>
                          <td>{preview?.positive_value_candidates.join(", ") ?? "-"}</td>
                        </tr>
                        <tr>
                          <th>Preferred</th>
                          <td colspan="5">{preview?.preferred_positive_value ?? "-"}</td>
                        </tr>
                      </tbody>
                    </table>

                    <table class="mini-table">
                      <thead>
                        <tr>
                          <th>Value</th>
                          <th>Count</th>
                        </tr>
                      </thead>
                      <tbody>
                        {#each preview?.top_values ?? [] as item}
                          <tr>
                            <td>{item.value}</td>
                            <td>{item.count}</td>
                          </tr>
                        {/each}
                        {#if (preview?.top_values ?? []).length === 0}
                          <tr>
                            <td colspan="2">当前变量没有可展示的值频预览。</td>
                          </tr>
                        {/if}
                      </tbody>
                    </table>
                  </div>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {:else}
        <div class="catalog-collapsed-note">
          已收起。展开后可查看全量变量并直接写入 DSL。
        </div>
      {/if}

  {:else}
    <div class="empty-state-card">
      {#if loading}
        正在准备 profile，变量预览与编辑会在 profiling 完成后显示。
      {:else}
        当前还没有 profile，变量预览与编辑会在 profiling 完成后显示。
      {/if}
    </div>
  {/if}
</section>

<style>
  .variable-workspace {
    display: grid;
    gap: 14px;
    padding: 18px;
    background: rgba(255, 255, 255, 0.78);
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 20px;
    box-shadow: 0 20px 60px rgba(69, 66, 42, 0.06);
  }

  .catalog-item {
    display: grid;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
  }

  .catalog-item:last-child {
    border-bottom: none;
  }

  .catalog-table {
    display: grid;
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 14px;
    overflow: visible;
    background: rgba(255, 255, 255, 0.9);
  }

  .catalog-row {
    display: grid;
    grid-template-columns: minmax(82px, 0.84fr) minmax(0, 0.28fr) minmax(52px, 0.38fr) minmax(78px, 0.62fr) minmax(156px, 0.92fr);
    gap: 6px;
    align-items: center;
    padding: 10px 12px;
  }

  .interactive-row {
    cursor: pointer;
    width: 100%;
  }

  .catalog-header {
    background: #dde7df;
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #58655f;
  }

  .catalog-row.selected {
    background: rgba(207, 224, 214, 0.5);
  }

  .variable-name {
    font-weight: 700;
    color: #1f312b;
  }

  .cell-text {
    min-width: 0;
    color: #33423d;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .catalog-row > :nth-child(3),
  .catalog-row > :nth-child(4),
  .catalog-row > :nth-child(5) {
    justify-self: center;
    text-align: center;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-actions {
    display: flex;
    flex-direction: row;
    flex-wrap: nowrap;
    gap: 4px;
    justify-content: center;
    min-width: 156px;
    width: 100%;
    justify-self: stretch;
    overflow: hidden;
  }

  .actions-head {
    text-align: center;
  }

  .mini-action {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 22px;
    padding: 2px 6px;
    font-size: 0.76rem;
    line-height: 1.2;
    border-radius: 6px;
    white-space: nowrap;
    border: none;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
  }

  .mini-action:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .catalog-collapsed-note {
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.9);
    color: #44524d;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .detail-table {
    width: 100%;
    border-collapse: collapse;
    background: rgba(255, 255, 255, 0.88);
    border-radius: 12px;
    overflow: hidden;
  }

  .detail-table th,
  .detail-table td {
    padding: 10px 12px;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    text-align: left;
    vertical-align: middle;
  }

  .detail-table th {
    width: 92px;
    background: #dde7df;
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #51635d;
  }

  .detail-table tr:last-child th,
  .detail-table tr:last-child td {
    border-bottom: none;
  }

  .override-cell {
    width: 90px;
    color: #5c6f67;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .inline-detail {
    display: grid;
    gap: 12px;
    margin: 0 12px 12px 34px;
    padding: 0 12px 12px;
    background: rgba(244, 248, 245, 0.92);
    border-radius: 12px;
    border-top: 1px solid rgba(22, 32, 40, 0.06);
    border-left: 3px solid rgba(40, 90, 83, 0.18);
  }

  .detail-headline {
    display: grid;
    gap: 4px;
    padding-top: 12px;
  }

  .detail-headline strong {
    color: #1f312b;
  }

  .detail-headline span {
    color: #58655f;
    font-size: 0.85rem;
  }

  .hint-block {
    display: grid;
    gap: 8px;
  }

  .hint-block h5 {
    margin: 0;
    font-size: 0.82rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #58655f;
  }

  .hint-list {
    margin: 0;
    padding-left: 18px;
  }

  .variable-preview {
    display: grid;
    gap: 12px;
  }

  .stats-table {
    width: 100%;
    border-collapse: collapse;
    background: rgba(255, 255, 255, 0.88);
    border-radius: 12px;
    overflow: hidden;
  }

  .stats-table th,
  .stats-table td {
    padding: 8px 10px;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    text-align: left;
    vertical-align: top;
  }

  .stats-table tr:last-child th,
  .stats-table tr:last-child td {
    border-bottom: none;
  }

  .stats-table th {
    width: 82px;
    background: #dde7df;
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #51635d;
  }

  .mini-table {
    width: 100%;
    border-collapse: collapse;
    background: rgba(255, 255, 255, 0.9);
    border-radius: 12px;
    overflow: hidden;
  }

  .mini-table th,
  .mini-table td {
    padding: 10px 12px;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    text-align: left;
  }

  .mini-table th {
    background: #dde7df;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    font-size: 0.78rem;
  }

  .empty-state-card {
    padding: 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.86);
    color: #5a655f;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  input {
    width: 100%;
    min-width: 0;
  }

  select {
    width: 100%;
    min-width: 0;
  }

  @media (max-width: 980px) {
    .catalog-row {
      grid-template-columns: minmax(74px, 0.82fr) minmax(0, 0.2fr) minmax(46px, 0.32fr) minmax(70px, 0.56fr) minmax(148px, 0.9fr);
    }

  }

  @media (max-width: 720px) {
    .catalog-row {
      grid-template-columns: 1fr;
      gap: 8px;
    }

    .catalog-header {
      display: none;
    }

    .cell-text {
      white-space: normal;
    }

    .detail-table,
    .detail-table tbody,
    .detail-table tr,
    .detail-table th,
    .detail-table td {
      display: block;
      width: 100%;
    }

    .detail-table th {
      width: auto;
      border-bottom: none;
      padding-bottom: 4px;
    }

    .override-cell {
      width: auto;
      padding-top: 0;
    }

    .stats-table,
    .stats-table tbody,
    .stats-table tr,
    .stats-table th,
    .stats-table td {
      display: block;
      width: 100%;
    }

    .stats-table th {
      width: auto;
      border-bottom: none;
      padding-bottom: 4px;
    }

    .inline-detail {
      margin-left: 12px;
    }
  }
</style>
