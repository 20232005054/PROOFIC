<script lang="ts">
  import CollapsibleSectionHeader from "./CollapsibleSectionHeader.svelte";
  import type { DatasetSemanticProfile, DslBindingSnapshot, StoredProfile } from "../types";

  export let profile: StoredProfile | null = null;
  export let loading = false;
  export let resolvedSemanticProfile: DatasetSemanticProfile | null | undefined = null;
  export let dslBindings: DslBindingSnapshot;
  export let selectedPopulationVariable = "";
  export let selectedPopulationValue = "";
  export let selectedVisitVariable = "";
  export let selectedVisitValue = "";
  export let populationValueOptions: Array<{ value: string; count: number }> = [];
  export let visitValueOptions: Array<{ value: string; count: number }> = [];
  export let describeActivePopulationBinding: () => string = () => "未绑定";
  export let describeActiveVisitBinding: () => string = () => "未绑定";
  export let onUpdateDatasetOverride: (
    field: "subject_id_variable" | "treatment_variable" | "visit_variable" | "grain",
    value: string,
  ) => void = () => {};
  export let onUpdatePopulationVariables: (value: string) => void = () => {};
  export let onApplyPopulationSelectionToDsl: () => void = () => {};
  export let onApplyVisitSelectionToDsl: () => void = () => {};
  export let onApplyProfileTreatmentToDsl: () => void = () => {};

  const grainOptions = ["record", "subject", "visit"];
  let populationSearch = "";
  let populationDropdownOpen = false;
  let populationHelperVariableSearch = "";
  let populationHelperValueSearch = "";
  let populationHelperVariableOpen = false;
  let populationHelperValueOpen = false;
  let visitHelperVariableSearch = "";
  let visitHelperValueSearch = "";
  let visitHelperVariableOpen = false;
  let visitHelperValueOpen = false;
  let panelExpanded = false;

  function joinPopulationVariables(variableNames: string[]) {
    return variableNames.join(", ");
  }

  function togglePopulationVariable(variableName: string, checked: boolean) {
    const current = resolvedSemanticProfile?.population_variables ?? [];
    const next = checked
      ? [...new Set([...current, variableName])]
      : current.filter((name) => name !== variableName);
    onUpdatePopulationVariables(joinPopulationVariables(next));
  }

  function formatPopulationSummary(variableNames: string[]) {
    if (variableNames.length === 0) {
      return "未选";
    }

    return variableNames.length <= 2 ? variableNames.join(", ") : `${variableNames.length} vars`;
  }

  function normalizeSearchValue(value: string) {
    return value.trim().toLowerCase();
  }

  function closePopulationDropdown() {
    populationDropdownOpen = false;
    populationSearch = "";
  }

  function compactDslBinding(value: string, fallback = "未绑定") {
    const trimmed = value.trim();
    if (!trimmed) {
      return fallback;
    }

    return trimmed
      .replace(/^population\s+/i, "")
      .replace(/^visit\s+/i, "")
      .replace(/^where\s+/i, "")
      .replace(/^by\s+/i, "By: ")
      .replace(/\s*==\s*/g, "=");
  }

  function formatHelperSelection(value: string, fallback = "选择") {
    return value?.trim() ? value : fallback;
  }

  function choosePopulationVariable(variableName: string) {
    selectedPopulationVariable = variableName;
    populationHelperVariableOpen = false;
    populationHelperVariableSearch = "";
  }

  function choosePopulationValue(value: string) {
    selectedPopulationValue = value;
    populationHelperValueOpen = false;
    populationHelperValueSearch = "";
  }

  function chooseVisitVariable(variableName: string) {
    selectedVisitVariable = variableName;
    visitHelperVariableOpen = false;
    visitHelperVariableSearch = "";
  }

  function chooseVisitValue(value: string) {
    selectedVisitValue = value;
    visitHelperValueOpen = false;
    visitHelperValueSearch = "";
  }

  $: variableOptions = profile?.resolved_profile.variable_catalog ?? [];
  $: populationVariables = resolvedSemanticProfile?.population_variables ?? [];
  $: preferredPopulationValue =
    profile?.resolved_profile.variable_previews[selectedPopulationVariable]?.preferred_positive_value ?? "-";
  $: filteredPopulationOptions = variableOptions.filter((variable) =>
    normalizeSearchValue(`${variable.name} ${variable.label}`).includes(
      normalizeSearchValue(populationSearch),
    ),
  );
  $: filteredPopulationHelperVariables = populationVariables.filter((variableName) =>
    normalizeSearchValue(variableName).includes(normalizeSearchValue(populationHelperVariableSearch)),
  );
  $: filteredPopulationHelperValues = populationValueOptions.filter((option) =>
    normalizeSearchValue(option.value).includes(normalizeSearchValue(populationHelperValueSearch)),
  );
  $: filteredVisitHelperVariables = variableOptions.filter((variable) =>
    normalizeSearchValue(`${variable.name} ${variable.label}`).includes(
      normalizeSearchValue(visitHelperVariableSearch),
    ),
  );
  $: filteredVisitHelperValues = visitValueOptions.filter((option) =>
    normalizeSearchValue(option.value).includes(normalizeSearchValue(visitHelperValueSearch)),
  );
</script>

<section class="panel">
  <CollapsibleSectionHeader
    title="语义绑定"
    description="这里只展示和编辑 profile metadata，并提供把已选绑定写回 DSL 的入口；真正语义仍以后端编译与 profile 解析为准。"
    expanded={panelExpanded}
    onToggle={() => {
      panelExpanded = !panelExpanded;
    }}
  />

  {#if !panelExpanded}
    <div class="empty-state-card">
      当前已收起。展开后可查看 metadata 绑定、当前 DSL 生效态，以及 population / visit helper。
    </div>
  {:else if profile}
    <table class="binding-table">
      <thead>
        <tr>
          <th>Concept</th>
          <th>Metadata</th>
          <th>DSL Active</th>
          <th>Helper</th>
          <th>Action</th>
        </tr>
      </thead>
      <tbody>
          <tr>
            <td>Treatment / By</td>
            <td>
              <select
                value={resolvedSemanticProfile?.treatment_variable ?? ""}
                on:change={(event) =>
                  onUpdateDatasetOverride(
                    "treatment_variable",
                    (event.currentTarget as HTMLSelectElement).value,
                  )}
              >
                <option value="">-</option>
                {#each variableOptions as variable}
                  <option value={variable.name}>{variable.name}</option>
                {/each}
              </select>
            </td>
            <td><span class="binding-badge">{dslBindings.groupBy ? `By: ${dslBindings.groupBy}` : "未绑定"}</span></td>
            <td>
              <span class="subtle-line">-</span>
            </td>
            <td>
              <button
                class="action-button"
                on:click={onApplyProfileTreatmentToDsl}
                disabled={!resolvedSemanticProfile?.treatment_variable}
              >
                写入 By
              </button>
            </td>
          </tr>

          <tr>
            <td>Population</td>
            <td>
              <div class="cell-stack">
                <div class="multi-select">
                  <button
                    type="button"
                    class="search-toggle"
                    on:click={() => {
                      populationDropdownOpen = !populationDropdownOpen;
                    }}
                  >
                    {formatPopulationSummary(populationVariables)}
                  </button>
                  {#if populationDropdownOpen}
                    <div class="dropdown-panel">
                      <input
                        class="search-input"
                        placeholder="搜索变量"
                        bind:value={populationSearch}
                      />
                      <div class="checklist">
                        {#each filteredPopulationOptions as variable}
                          <label class="check-item">
                            <input
                              type="checkbox"
                              checked={populationVariables.includes(variable.name)}
                              on:change={(event) =>
                                togglePopulationVariable(
                                  variable.name,
                                  (event.currentTarget as HTMLInputElement).checked,
                                )}
                            />
                            <span>{variable.name}</span>
                          </label>
                        {/each}
                      </div>
                      <button type="button" class="ghost-button" on:click={closePopulationDropdown}>
                        收起
                      </button>
                    </div>
                  {/if}
                </div>
                <span class="subtle-line">阳性值优先: {preferredPopulationValue}</span>
              </div>
            </td>
            <td><span class="binding-badge">{compactDslBinding(describeActivePopulationBinding())}</span></td>
            <td>
              <div class="helper-stack">
                <div class="compact-picker">
                  <button
                    type="button"
                    class="search-toggle"
                    on:click={() => {
                      populationHelperVariableOpen = !populationHelperVariableOpen;
                      populationHelperValueOpen = false;
                    }}
                  >
                    {formatHelperSelection(selectedPopulationVariable, "选择变量")}
                  </button>
                  {#if populationHelperVariableOpen}
                    <div class="dropdown-panel">
                      <input
                        class="search-input"
                        placeholder="搜索变量"
                        bind:value={populationHelperVariableSearch}
                      />
                      <div class="option-list">
                        {#each filteredPopulationHelperVariables as variableName}
                          <button
                            type="button"
                            class="option-button"
                            on:click={() => choosePopulationVariable(variableName)}
                          >
                            {variableName}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>
                <div class="compact-picker">
                  <button
                    type="button"
                    class="search-toggle"
                    on:click={() => {
                      populationHelperValueOpen = !populationHelperValueOpen;
                      populationHelperVariableOpen = false;
                    }}
                  >
                    {formatHelperSelection(selectedPopulationValue, "选择值")}
                  </button>
                  {#if populationHelperValueOpen}
                    <div class="dropdown-panel">
                      <input
                        class="search-input"
                        placeholder="搜索值"
                        bind:value={populationHelperValueSearch}
                      />
                      <div class="option-list">
                        {#each filteredPopulationHelperValues as option}
                          <button
                            type="button"
                            class="option-button"
                            on:click={() => choosePopulationValue(option.value)}
                          >
                            {option.value} ({option.count})
                          </button>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>
              </div>
            </td>
            <td>
              <button
                class="action-button"
                on:click={onApplyPopulationSelectionToDsl}
                disabled={!selectedPopulationVariable}
              >
                写入 DSL
              </button>
            </td>
          </tr>

          <tr>
            <td>Visit</td>
            <td>
              <select
                value={resolvedSemanticProfile?.visit_variable ?? ""}
                on:change={(event) =>
                  onUpdateDatasetOverride(
                    "visit_variable",
                    (event.currentTarget as HTMLSelectElement).value,
                  )}
              >
                <option value="">-</option>
                {#each variableOptions as variable}
                  <option value={variable.name}>{variable.name}</option>
                {/each}
              </select>
            </td>
            <td><span class="binding-badge">{compactDslBinding(describeActiveVisitBinding())}</span></td>
            <td>
              <div class="helper-stack">
                <div class="compact-picker">
                  <button
                    type="button"
                    class="search-toggle"
                    on:click={() => {
                      visitHelperVariableOpen = !visitHelperVariableOpen;
                      visitHelperValueOpen = false;
                    }}
                  >
                    {formatHelperSelection(selectedVisitVariable, "选择变量")}
                  </button>
                  {#if visitHelperVariableOpen}
                    <div class="dropdown-panel">
                      <input
                        class="search-input"
                        placeholder="搜索变量"
                        bind:value={visitHelperVariableSearch}
                      />
                      <div class="option-list">
                        {#each filteredVisitHelperVariables as variable}
                          <button
                            type="button"
                            class="option-button"
                            on:click={() => chooseVisitVariable(variable.name)}
                          >
                            {variable.name}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>
                <div class="compact-picker">
                  <button
                    type="button"
                    class="search-toggle"
                    on:click={() => {
                      visitHelperValueOpen = !visitHelperValueOpen;
                      visitHelperVariableOpen = false;
                    }}
                  >
                    {formatHelperSelection(selectedVisitValue, "选择值")}
                  </button>
                  {#if visitHelperValueOpen}
                    <div class="dropdown-panel">
                      <input
                        class="search-input"
                        placeholder="搜索值"
                        bind:value={visitHelperValueSearch}
                      />
                      <div class="option-list">
                        {#each filteredVisitHelperValues as option}
                          <button
                            type="button"
                            class="option-button"
                            on:click={() => chooseVisitValue(option.value)}
                          >
                            {option.value} ({option.count})
                          </button>
                        {/each}
                      </div>
                    </div>
                  {/if}
                </div>
              </div>
            </td>
            <td>
              <button
                class="action-button"
                on:click={onApplyVisitSelectionToDsl}
                disabled={!selectedVisitVariable || !selectedVisitValue}
              >
                写入 DSL
              </button>
            </td>
          </tr>

          <tr>
            <td>Grain</td>
            <td>
              <select
                value={resolvedSemanticProfile?.grain ?? ""}
                on:change={(event) =>
                  onUpdateDatasetOverride("grain", (event.currentTarget as HTMLSelectElement).value)}
              >
                {#each grainOptions as option}
                  <option value={option}>{option}</option>
                {/each}
              </select>
            </td>
            <td><span class="binding-badge subtle-badge">Metadata</span></td>
            <td><span class="subtle-line">-</span></td>
            <td><span class="subtle-line">Metadata 控制</span></td>
          </tr>

          <tr>
            <td>Subject ID</td>
            <td>
              <select
                value={resolvedSemanticProfile?.subject_id_variable ?? ""}
                on:change={(event) =>
                  onUpdateDatasetOverride(
                    "subject_id_variable",
                    (event.currentTarget as HTMLSelectElement).value,
                  )}
              >
                <option value="">-</option>
                {#each variableOptions as variable}
                  <option value={variable.name}>{variable.name}</option>
                {/each}
              </select>
            </td>
            <td><span class="binding-badge subtle-badge">Metadata</span></td>
            <td><span class="subtle-line">-</span></td>
            <td><span class="subtle-line">Metadata 控制</span></td>
          </tr>
      </tbody>
    </table>
  {:else}
    <div class="empty-state-card">
      {#if loading}
        正在准备 profile，语义绑定会在 profiling 完成后显示。
      {:else}
        当前还没有 profile，语义绑定会在 profiling 完成后显示。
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

  .subtle-line {
    color: #58655f;
    font-size: 0.86rem;
    line-height: 1.4;
  }

  .binding-badge {
    display: inline-flex;
    align-items: center;
    min-height: 24px;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgba(40, 90, 83, 0.1);
    color: #23433d;
    font-size: 0.82rem;
    white-space: nowrap;
  }

  .subtle-badge {
    background: rgba(22, 32, 40, 0.07);
    color: #56626d;
  }

  .binding-table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
    background: rgba(255, 255, 255, 0.9);
    border-radius: 14px;
    overflow: hidden;
  }

  .binding-table th,
  .binding-table td {
    padding: 9px 10px;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    text-align: left;
    vertical-align: top;
    word-break: break-word;
  }

  .binding-table th {
    background: #dde7df;
    font-size: 0.75rem;
    letter-spacing: 0.03em;
    text-transform: uppercase;
  }

  .binding-table th:nth-child(1) { width: 15%; }
  .binding-table th:nth-child(2) { width: 23%; }
  .binding-table th:nth-child(3) { width: 16%; }
  .binding-table th:nth-child(4) { width: 24%; }
  .binding-table th:nth-child(5) { width: 22%; }

  .cell-stack,
  .helper-stack {
    display: grid;
    gap: 6px;
  }

  .compact-picker {
    position: relative;
  }

  .multi-select {
    position: relative;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.96);
  }

  .search-toggle,
  .ghost-button {
    font: inherit;
  }

  .search-toggle {
    width: 100%;
    min-height: 32px;
    padding: 4px 8px;
    border: none;
    border-radius: 8px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
    text-align: left;
  }

  .dropdown-panel {
    display: grid;
    gap: 6px;
    padding: 0 8px 8px;
  }

  .option-list {
    display: grid;
    gap: 4px;
    max-height: 176px;
    overflow: auto;
  }

  .option-button {
    min-height: 28px;
    padding: 4px 8px;
    border: 1px solid rgba(22, 32, 40, 0.12);
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.9);
    color: #162028;
    cursor: pointer;
    text-align: left;
  }

  .search-input {
    width: 100%;
    min-height: 32px;
    padding: 4px 8px;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.95);
  }

  .checklist {
    display: grid;
    gap: 4px;
    max-height: 176px;
    overflow: auto;
    padding: 0 10px 10px;
  }

  .check-item {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.88rem;
  }

  select,
  button,
  input {
    font: inherit;
  }

  select {
    width: 100%;
    min-height: 32px;
    padding: 4px 8px;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.95);
    color: #162028;
  }

  .action-button {
    min-height: 32px;
    padding: 4px 10px;
    border: none;
    border-radius: 8px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
    white-space: nowrap;
  }

  .action-button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .ghost-button {
    min-height: 28px;
    padding: 4px 8px;
    border: none;
    border-radius: 8px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
  }

  .empty-state-card {
    padding: 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.86);
    color: #5a655f;
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  @media (max-width: 980px) {
    .binding-table {
      table-layout: auto;
    }
  }
</style>
