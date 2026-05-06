<script lang="ts">
  import type {
    BootstrapStage,
    WorkbenchAuthoringBlockEntry,
    WorkbenchAuthoringMode,
  } from "../types";

  export let statusMessage = "";
  export let stageLabel = "";
  export let stage: BootstrapStage = "idle";
  export let loading = false;
  export let mode: WorkbenchAuthoringMode = "summary";
  export let activeBlockIndex = 0;
  export let blockEntries: WorkbenchAuthoringBlockEntry[] = [];
  export let onReprofile: () => void = () => {};
  export let onCompile: () => void = () => {};
  export let onReset: () => void = () => {};
  export let onModeChange: (mode: WorkbenchAuthoringMode) => void | Promise<void> = () => {};
  export let onBlockSelect: (blockIndex: number) => void | Promise<void> = () => {};
</script>

<div class="toolbar">
  <div class="status-copy">
    <strong>Workbench</strong>
    <span>{statusMessage}</span>
    <small>{stageLabel || stage}</small>
  </div>
  <div class="mode-switch">
    <button
      class:active={mode === "summary"}
      on:click={() => onModeChange("summary")}
      disabled={loading}
    >
      Summary
    </button>
    <button
      class:active={mode === "contrast"}
      on:click={() => onModeChange("contrast")}
      disabled={loading}
    >
      Contrast
    </button>
  </div>
  <div class="block-switch">
    {#if blockEntries.length > 0}
      {#each blockEntries as block}
        <button
          class:active={block.blockIndex === activeBlockIndex}
          class="block-chip"
          on:click={() => onBlockSelect(block.blockIndex)}
          disabled={loading}
          title={block.subtitle}
        >
          <strong>{block.title}</strong>
          <small>{block.subtitle}</small>
        </button>
      {/each}
    {:else}
      <span class="block-empty">当前文档尚未解析出可导航 block。</span>
    {/if}
  </div>
  <div class="toolbar-actions">
    <button on:click={onReprofile} disabled={loading}>重新 Profile</button>
    <button on:click={onCompile} disabled={loading}>编译 DSL</button>
    <button on:click={onReset} disabled={loading}>重置 Registry</button>
  </div>
</div>

<style>
  .toolbar,
  .toolbar-actions,
  .block-switch {
    display: flex;
    gap: 12px;
  }

  .mode-switch {
    display: flex;
    gap: 8px;
    padding: 6px;
    border-radius: 999px;
    background: rgba(22, 32, 40, 0.05);
  }

  .toolbar {
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    margin-bottom: 20px;
    padding: 16px 18px;
    background: rgba(255, 252, 246, 0.9);
    border: 1px solid rgba(22, 32, 40, 0.08);
    border-radius: 18px;
  }

  .status-copy {
    display: grid;
    gap: 4px;
  }

  .block-switch {
    flex-wrap: wrap;
    align-items: center;
    max-width: min(100%, 560px);
  }

  .block-chip {
    display: grid;
    gap: 2px;
    min-width: 128px;
    padding: 10px 12px;
    border-radius: 14px;
    text-align: left;
    background: rgba(255, 255, 255, 0.7);
    color: #21413b;
    border: 1px solid rgba(33, 65, 59, 0.12);
  }

  .block-chip.active {
    background: #21413b;
    color: #fffdf8;
  }

  .block-chip small,
  .block-empty {
    color: inherit;
    font-size: 0.78rem;
    line-height: 1.35;
  }

  .status-copy small {
    color: #6b756f;
    font-size: 0.78rem;
    letter-spacing: 0.04em;
    text-transform: uppercase;
  }

  button {
    font: inherit;
    padding: 10px 14px;
    border: none;
    border-radius: 999px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
  }

  .mode-switch button {
    background: transparent;
    color: #285a53;
  }

  .mode-switch button.active {
    background: #285a53;
    color: #fffdf8;
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
</style>
