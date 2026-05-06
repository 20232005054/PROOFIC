<script lang="ts">
  import HtmlPreviewPanel from "../../preview/components/HtmlPreviewPanel.svelte";
  import { describePreviewMode, previewModeOptions } from "../previewModes";
  import type {
    CompileDslResponse,
    PreviewMode,
    RenderHtmlResponse,
    StoredProfile,
    WorkbenchAuthoringMode,
  } from "../types";

  export let compileResponse: CompileDslResponse | null = null;
  export let renderResponse: RenderHtmlResponse | null = null;
  export let profile: StoredProfile | null = null;
  export let selectedPreviewMode: PreviewMode = "final";
  export let activeBlockIndex = 0;
  export let activeBlockTitle = "当前 block";
  export let activeBlockMode: WorkbenchAuthoringMode = "summary";
  export let loading = false;
  export let onPreviewModeChange: (previewMode: PreviewMode) => void = () => {};
  export let onProvenanceClick: (event: CustomEvent<{
    cellId: string | null;
    provenanceKey: string | null;
    inspectorKind: string | null;
    inspectorId: string | null;
    text: string;
  }>) => void = () => {};
  let displayedPreviewMode: PreviewMode = "final";
  $: hasContrast = activeBlockMode === "contrast";
  $: hasSummary = activeBlockMode === "summary";
  $: activeBlockKind = hasContrast ? "contrast" : hasSummary ? "summary" : "unknown";
  $: activeSummaryAuthoring =
    compileResponse?.authoring?.summary_snapshots?.find(
      (snapshot) => snapshot.block_index === activeBlockIndex,
    ) ?? null;
  $: activeContrastAuthoring =
    compileResponse?.authoring?.contrast_snapshots?.find(
      (snapshot) => snapshot.block_index === activeBlockIndex,
    ) ?? null;
  $: activeSummaryContracts =
    (compileResponse?.summary_contracts ?? []).filter(
      (contract) => contract.block_index === activeBlockIndex,
    );
  $: activeContrastContracts =
    (compileResponse?.contrast_contracts ?? []).filter(
      (contract) => contract.block_index === activeBlockIndex,
    );

  $: displayedPreviewMode =
    loading ? selectedPreviewMode : (renderResponse?.preview_mode ?? selectedPreviewMode);
</script>

<section class="panel">
  <div class="panel-header">
    <div class="panel-copy">
      <h2>Compile 与 Preview</h2>
      <p class="muted">右侧直接渲染后端 wasm/core 返回的 HTML，不在前端拼表。</p>
      <p class="muted">
        当前激活 block：<strong>{activeBlockTitle}</strong>（index {activeBlockIndex}）
      </p>
      <div class="compile-kind-banner" data-kind={activeBlockKind}>
        {#if activeBlockKind === "contrast"}
          当前编译块：Contrast
        {:else if activeBlockKind === "summary"}
          当前编译块：Summary
        {:else}
          当前未识别到 summary / contrast block
        {/if}
      </div>
      <div class="preview-mode-row">
        <div class="mode-copy">
          <span class="preview-badge" data-mode={displayedPreviewMode}>
            {displayedPreviewMode === "shell" ? "Shell Preview" : "Final Preview"}
          </span>
          <span>{describePreviewMode(displayedPreviewMode)}</span>
        </div>
        <div class="preview-mode-buttons" role="tablist" aria-label="Preview mode">
          {#each previewModeOptions as option}
            <button
              type="button"
              class:selected={selectedPreviewMode === option.value}
              aria-pressed={selectedPreviewMode === option.value}
              on:click={() => onPreviewModeChange(option.value)}
              disabled={loading}
            >
              {option.label}
            </button>
          {/each}
        </div>
      </div>
    </div>
  </div>

  <div class="preview-shell">
    {#if renderResponse}
      {#key `${renderResponse.preview_mode}:${renderResponse.html}`}
        <HtmlPreviewPanel
          html={renderResponse.html}
          previewMode={renderResponse.preview_mode}
          on:provenanceclick={onProvenanceClick}
        />
      {/key}
    {:else}
      <div class="preview-placeholder">
        <strong>HTML Preview</strong>
        <p>等待后端返回 HTML 结构。</p>
      </div>
    {/if}
  </div>

  <h3>Diagnostics</h3>
  <ul class="diagnostic-list">
    {#each compileResponse?.diagnostics ?? [] as diagnostic}
      <li>{diagnostic.message}</li>
    {/each}
    {#if (compileResponse?.diagnostics ?? []).length === 0}
      <li>无 diagnostics。</li>
    {/if}
  </ul>

  <h3>Active Block Authoring Snapshot</h3>
  <pre>{JSON.stringify(hasContrast ? activeContrastAuthoring : activeSummaryAuthoring, null, 2)}</pre>

  {#if hasContrast}
    <h3>Active Contrast Contracts</h3>
    <pre>{JSON.stringify(activeContrastContracts, null, 2)}</pre>
  {/if}

  {#if hasSummary || !hasContrast}
    <h3>Active Summary Contracts</h3>
    <pre>{JSON.stringify(activeSummaryContracts, null, 2)}</pre>
  {/if}

  <h3>Profile Notices</h3>
  <ul class="diagnostic-list">
    {#each profile?.notices ?? [] as notice}
      <li>{notice.level}: {notice.message}</li>
    {/each}
  </ul>

  <h3>Render Diagnostics</h3>
  <ul class="diagnostic-list">
    {#each renderResponse?.diagnostics ?? [] as diagnostic}
      <li>{diagnostic}</li>
    {/each}
    {#if (renderResponse?.diagnostics ?? []).length === 0}
      <li>无 render diagnostics。</li>
    {/if}
  </ul>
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

  .muted {
    margin: 0;
    color: #56626d;
    font-size: 0.92rem;
  }

  .panel-header {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    align-items: start;
  }

  .panel-copy {
    display: grid;
    gap: 8px;
  }

  .preview-mode-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }

  .compile-kind-banner {
    display: inline-flex;
    width: fit-content;
    padding: 6px 10px;
    border-radius: 999px;
    font-size: 0.76rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    background: rgba(22, 32, 40, 0.06);
    color: #56626d;
  }

  .compile-kind-banner[data-kind="contrast"] {
    background: rgba(128, 94, 37, 0.14);
    color: #805e25;
  }

  .compile-kind-banner[data-kind="summary"] {
    background: rgba(40, 90, 83, 0.12);
    color: #285a53;
  }

  .mode-copy {
    display: grid;
    gap: 3px;
    margin: 0;
    color: #42514b;
    font-size: 0.86rem;
  }

  .mode-copy span {
    color: #6a736d;
  }

  .preview-badge {
    display: inline-flex;
    align-items: center;
    width: fit-content;
    padding: 6px 10px;
    border-radius: 999px;
    font-size: 0.76rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    background: rgba(40, 90, 83, 0.12);
    color: #285a53;
  }

  .preview-badge[data-mode="shell"] {
    background: rgba(128, 94, 37, 0.14);
    color: #805e25;
  }

  .preview-badge[data-mode="final"] {
    background: rgba(40, 90, 83, 0.12);
    color: #285a53;
  }

  .preview-mode-buttons {
    display: inline-flex;
    gap: 8px;
    padding: 4px;
    border-radius: 999px;
    background: rgba(22, 32, 40, 0.05);
  }

  .preview-mode-buttons button {
    padding: 8px 14px;
    border: none;
    border-radius: 999px;
    background: transparent;
    color: #485149;
    font: inherit;
    cursor: pointer;
  }

  .preview-mode-buttons button.selected {
    background: #285a53;
    color: #fffdf8;
  }

  .preview-mode-buttons button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .preview-shell {
    min-height: 220px;
    padding: 16px;
    overflow-x: auto;
    overflow-y: hidden;
    border-radius: 18px;
    background:
      linear-gradient(135deg, rgba(255, 255, 255, 0.9), rgba(240, 234, 220, 0.75)),
      repeating-linear-gradient(
        135deg,
        rgba(40, 90, 83, 0.04),
        rgba(40, 90, 83, 0.04) 12px,
        transparent 12px,
        transparent 24px
      );
  }

  .preview-placeholder {
    display: grid;
    place-items: center;
    min-height: 180px;
    text-align: center;
    border: 1px dashed rgba(40, 90, 83, 0.25);
    border-radius: 14px;
  }

  @media (max-width: 900px) {
    .panel-header {
      flex-direction: column;
    }
  }

  .diagnostic-list {
    margin: 0;
    padding-left: 18px;
  }

  pre {
    margin: 0;
    padding: 12px;
    overflow: auto;
    background: #17211d;
    color: #eef3ef;
    border-radius: 14px;
  }

  :global(.html-preview-panel section.rendered-summary) {
    display: grid;
    gap: 14px;
  }

  :global(.html-preview-panel) {
    display: block;
    width: max-content;
    min-width: 100%;
  }

  :global(.html-preview-panel .eyebrow) {
    margin: 0;
    color: #61726a;
    font-size: 0.76rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  :global(.html-preview-panel h2) {
    margin: 0;
  }

  :global(.html-preview-panel .summary-context) {
    display: grid;
    gap: 6px;
  }

  :global(.html-preview-panel .summary-meta) {
    margin: 0;
    color: #485149;
  }

  :global(.html-preview-panel .summary-context-label) {
    display: inline-block;
    min-width: 82px;
    margin-right: 8px;
    color: #61726a;
    font-size: 0.82rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  :global(.html-preview-panel table.summary-table) {
    width: max-content;
    min-width: 100%;
    border-collapse: collapse;
    background: rgba(255, 255, 255, 0.9);
    overflow: hidden;
    border-radius: 14px;
  }

  :global(.html-preview-panel th),
  :global(.html-preview-panel td) {
    padding: 12px 10px;
    text-align: left;
    border-bottom: 1px solid rgba(22, 32, 40, 0.08);
    vertical-align: top;
  }

  :global(.html-preview-panel th) {
    background: #edf1eb;
    font-size: 0.82rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  :global(.html-preview-panel [data-inspector-id]),
  :global(.html-preview-panel [data-provenance-key]) {
    cursor: pointer;
  }

  :global(.html-preview-panel [data-inspector-id]:hover),
  :global(.html-preview-panel [data-provenance-key]:hover) {
    background: rgba(40, 90, 83, 0.08);
  }

  :global(.html-preview-panel[data-preview-mode="shell"] td[data-cell-id]:empty::before) {
    content: "";
    display: block;
    min-height: 0.95rem;
    border-radius: 999px;
    background: linear-gradient(90deg, rgba(40, 90, 83, 0.12), rgba(40, 90, 83, 0.22));
  }
</style>
