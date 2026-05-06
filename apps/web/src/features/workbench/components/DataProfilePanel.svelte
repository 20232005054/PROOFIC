<script lang="ts">
  import type {
    DatasetContextSummary,
  } from "../types";

  export let datasetContexts: DatasetContextSummary[] = [];
  export let defaultDatasetContextId: string | null = null;
  export let currentDatasetContextId: string | null = null;
  export let loading = false;
  export let onSelectDataset: (datasetContextId: string) => void | Promise<void> = () => {};
  export let onSetDefaultDataset: (datasetContextId: string) => void | Promise<void> = () => {};
  export let onDeleteDataset: (datasetContextId: string) => void | Promise<void> = () => {};
  export let onImportDataset: (
    file: File,
    options?: { datasetId?: string; datasetName?: string },
  ) => void | Promise<void> = () => {};
  export let onRenameDataset: (datasetId: string, datasetName: string) => void | Promise<void> = () => {};

  let expandedDatasetId: string | null = null;
  let expandedGroupId: string | null = null;
  let renameDrafts: Record<string, string> = {};

  function formatDatasetTitle(entry: DatasetContextSummary) {
    return entry.datasetName;
  }

  $: datasetGroups = datasetContexts.reduce<
    Array<{ datasetId: string; datasetName: string; entries: DatasetContextSummary[] }>
  >((groups, entry) => {
    const existingGroup = groups.find((group) => group.datasetId === entry.datasetId);
    if (existingGroup) {
      existingGroup.entries.push(entry);
    } else {
      groups.push({
        datasetId: entry.datasetId,
        datasetName: entry.datasetName,
        entries: [entry],
      });
    }

    return groups;
  }, []);

  function formatImportedAt(value: string) {
    if (!value) {
      return "-";
    }

    const parsed = new Date(value);
    return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString();
  }

  function formatImportedShort(value: string) {
    if (!value) {
      return "-";
    }

    const parsed = new Date(value);
    if (Number.isNaN(parsed.getTime())) {
      return value;
    }

    return parsed.toLocaleString([], {
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  function handleImport(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) {
      void onImportDataset(file);
    }
    input.value = "";
  }

  function handleGroupImport(event: Event, datasetId: string, datasetName: string) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (file) {
      void onImportDataset(file, { datasetId, datasetName });
    }
    input.value = "";
  }

  $: if (!expandedGroupId && currentDatasetContextId) {
    const activeGroup = datasetGroups.find((group) =>
      group.entries.some((entry) => entry.datasetContextId === currentDatasetContextId),
    );
    expandedGroupId = activeGroup?.datasetId ?? null;
  }

  $: for (const group of datasetGroups) {
    renameDrafts[group.datasetId] ??= group.datasetName;
  }
</script>

<section class="panel workspace-panel">
  <div class="section-toolbar">
    <div class="section-head">
      <h2>数据管理</h2>
      <p class="muted">这里只管理数据集与版本切换；profile 细节仅用于展示，不在这里承接变量编辑或 DSL 语义。</p>
    </div>
    <label class="import-button">
      导入数据
      <input type="file" accept=".csv,text/csv" disabled={loading} on:change={handleImport} />
    </label>
  </div>

  {#if datasetContexts.length > 0}
    <div class="dataset-list">
      {#each datasetGroups as group}
        <section class="dataset-group">
          <div class="group-head">
            <button
              type="button"
              class="group-toggle"
              disabled={loading}
              aria-expanded={expandedGroupId === group.datasetId}
              on:click={() => {
                expandedGroupId = expandedGroupId === group.datasetId ? null : group.datasetId;
              }}
            >
              <strong>{group.datasetName}</strong>
              <span>{group.entries.length} versions</span>
            </button>
            <div class="group-actions">
              <input
                class="group-rename-input"
                value={renameDrafts[group.datasetId]}
                disabled={loading}
                on:input={(event) => {
                  renameDrafts[group.datasetId] = (event.currentTarget as HTMLInputElement).value;
                }}
              />
              <button
                type="button"
                class="action-button subtle-button"
                disabled={loading || !renameDrafts[group.datasetId]?.trim() || renameDrafts[group.datasetId]?.trim() === group.datasetName}
                on:click={() => onRenameDataset(group.datasetId, renameDrafts[group.datasetId])}
              >
                重命名
              </button>
              <label class="action-button subtle-button import-inline-button">
                导入新版本
                <input
                  type="file"
                  accept=".csv,text/csv"
                  disabled={loading}
                  on:change={(event) => handleGroupImport(event, group.datasetId, group.datasetName)}
                />
              </label>
            </div>
          </div>

          {#if expandedGroupId === group.datasetId}
            <div class="group-body">
              {#each group.entries as entry}
                <article
                  class:active={entry.datasetContextId === currentDatasetContextId}
                  class="dataset-card"
                >
                  <div class="dataset-row">
                    <button
                      type="button"
                      class="dataset-switch"
                      disabled={loading}
                      aria-pressed={entry.datasetContextId === currentDatasetContextId}
                      on:click={() => onSelectDataset(entry.datasetContextId)}
                    >
                      <div class="dataset-primary">
                        <strong>{formatDatasetTitle(entry)}</strong>
                        <span>{formatImportedShort(entry.importedAt)}</span>
                      </div>
                      <div class="dataset-secondary">
                        <span>{entry.datasetClass ?? "-"}</span>
                        <span>{entry.rowCount ?? "-"} rows</span>
                        <span>{entry.columnCount ?? "-"} cols</span>
                      </div>
                    </button>
                    <div class="dataset-actions">
                      <button
                        type="button"
                        class:active={entry.datasetContextId === defaultDatasetContextId}
                        class="action-button subtle-button"
                        disabled={loading}
                        on:click={() => onSetDefaultDataset(entry.datasetContextId)}
                      >
                        {#if entry.datasetContextId === defaultDatasetContextId}默认{:else}设默认{/if}
                      </button>
                      <button
                        type="button"
                        class="action-button danger-button"
                        disabled={loading}
                        on:click={() => onDeleteDataset(entry.datasetContextId)}
                      >
                        删除
                      </button>
                      <button
                        type="button"
                        class="expand-button"
                        disabled={loading}
                        aria-expanded={expandedDatasetId === entry.datasetContextId}
                        on:click={() => {
                          expandedDatasetId =
                            expandedDatasetId === entry.datasetContextId
                              ? null
                              : entry.datasetContextId;
                        }}
                      >
                        {#if expandedDatasetId === entry.datasetContextId}收起{:else}展开{/if}
                      </button>
                    </div>
                  </div>

                  {#if expandedDatasetId === entry.datasetContextId}
                    <div class="dataset-detail">
                      <table class="detail-table">
                        <tbody>
                          <tr><th>Dataset</th><td>{entry.datasetName}</td></tr>
                          <tr><th>Dataset ID</th><td>{entry.datasetId}</td></tr>
                          <tr><th>Imported</th><td>{formatImportedAt(entry.importedAt)}</td></tr>
                          <tr><th>Context ID</th><td>{entry.datasetContextId}</td></tr>
                          <tr><th>Raw Ref</th><td>{entry.rawDataRef}</td></tr>
                          <tr><th>Profile</th><td>{entry.profileName ?? "-"}</td></tr>
                          <tr><th>Rows</th><td>{entry.rowCount ?? "-"}</td></tr>
                          <tr><th>Cols</th><td>{entry.columnCount ?? "-"}</td></tr>
                          <tr><th>Class</th><td>{entry.datasetClass ?? "-"}</td></tr>
                          <tr><th>File</th><td>{entry.fileName ?? "-"}</td></tr>
                        </tbody>
                      </table>
                    </div>
                  {/if}
                </article>
              {/each}
            </div>
          {/if}
        </section>
      {/each}
    </div>
  {:else}
    <div class="empty-state-card">当前还没有已加载的数据集。</div>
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

  .workspace-panel {
    align-content: start;
  }

  .section-head {
    display: grid;
    gap: 4px;
  }

  .section-head h2,
  .section-head p {
    margin: 0;
  }

  .muted {
    color: #56626d;
    font-size: 0.88rem;
    line-height: 1.4;
  }

  .section-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .import-button,
  .expand-button {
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

  .import-button input {
    display: none;
  }

  .dataset-list {
    display: grid;
    gap: 10px;
  }

  .dataset-group,
  .group-body {
    display: grid;
    gap: 8px;
  }

  .group-head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
  }

  .group-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 10px;
    border: 1px solid rgba(40, 90, 83, 0.14);
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.72);
    color: inherit;
    cursor: pointer;
    font: inherit;
    text-align: left;
  }

  .group-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    min-width: 0;
  }

  .group-rename-input {
    width: 148px;
    min-width: 0;
    min-height: 28px;
    padding: 3px 8px;
    border-radius: 6px;
    border: 1px solid rgba(22, 32, 40, 0.12);
    background: rgba(255, 255, 255, 0.88);
    font: inherit;
    color: inherit;
    font-size: 0.86rem;
  }

  .dataset-card {
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.84);
    overflow: hidden;
  }

  .dataset-card.active {
    border-color: rgba(40, 90, 83, 0.32);
    box-shadow: 0 0 0 1px rgba(40, 90, 83, 0.12);
  }

  .dataset-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
  }

  .dataset-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .dataset-switch {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    border: none;
    background: transparent;
    text-align: left;
    cursor: pointer;
    font: inherit;
    color: inherit;
    min-width: 0;
    padding: 0;
  }

  .action-button,
  .dataset-primary,
  .dataset-secondary {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .action-button {
    border: 1px solid transparent;
    justify-content: center;
    min-height: 28px;
    padding: 3px 9px;
    border-radius: 6px;
    cursor: pointer;
    font: inherit;
    white-space: nowrap;
    font-size: 0.84rem;
  }

  .dataset-primary strong {
    color: #1f312b;
  }

  .dataset-primary span,
  .dataset-secondary span {
    color: #5a655f;
    font-size: 0.84rem;
    white-space: nowrap;
  }

  .subtle-button {
    background: #fffdf8;
    color: #285a53;
    border: 1px solid rgba(40, 90, 83, 0.18);
  }

  .subtle-button.active {
    background: #285a53;
    color: #fffdf8;
  }

  .danger-button {
    background: #f7ece7;
    color: #8b3a25;
    border: 1px solid rgba(139, 58, 37, 0.18);
  }

  .import-inline-button {
    position: relative;
    overflow: hidden;
  }

  .import-inline-button input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }

  @media (max-width: 900px) {
    .group-head {
      grid-template-columns: 1fr;
    }

    .group-actions {
      justify-content: flex-start;
      flex-wrap: wrap;
    }

    .group-rename-input {
      width: 100%;
    }
  }

  .dataset-detail {
    padding: 0 12px 12px;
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
    padding: 9px 12px;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    text-align: left;
    vertical-align: top;
  }

  .detail-table tr:last-child th,
  .detail-table tr:last-child td {
    border-bottom: none;
  }

  .detail-table th {
    width: 96px;
    background: #dde7df;
    font-size: 0.76rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #596862;
  }

  .detail-table td {
    word-break: break-word;
    color: #20322d;
    font-weight: 600;
  }

  .empty-state-card {
    padding: 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.76);
    color: #5a655f;
    border: 1px dashed rgba(40, 90, 83, 0.24);
  }

  @media (max-width: 860px) {
    .section-toolbar,
    .dataset-row,
    .dataset-switch {
      flex-direction: column;
      align-items: stretch;
    }

    .dataset-primary,
    .dataset-secondary {
      flex-wrap: wrap;
    }
  }

  @media (max-width: 640px) {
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
  }
</style>
