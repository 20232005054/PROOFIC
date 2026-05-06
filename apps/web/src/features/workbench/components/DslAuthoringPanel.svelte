<script lang="ts">
  import type { DslMutation, RawDatasetRecord, StoredProfile } from "../types";

  type ActiveBlockSummaryItem = {
    label: string;
    value: string;
  };

  type DslExample = {
    label: string;
    description: string;
    source: string;
  };

  export let profile: StoredProfile | null = null;
  export let rawDataset: RawDatasetRecord | null = null;
  export let dslSource = "";
  export let aiGoal = "";
  export let aiFocusVariables = "";
  export let aiReviewPacketText = "";
  export let aiSuggestionText = "";
  export let aiPatchPreview = "";
  export let lastDslMutation: DslMutation | null = null;
  export let activeBlockSummaryTitle = "当前 Block";
  export let activeBlockSummaryItems: ActiveBlockSummaryItem[] = [];
  export let dslExamples: DslExample[] = [];
  export let editorElement: HTMLTextAreaElement | null = null;
  export let onGenerateAiReviewPacket: () => void = () => {};
  export let onPreviewAiSuggestions: () => void = () => {};
  export let onApplyAiSuggestions: () => void = () => {};
</script>

<section class="panel">
  <h2>DSL 与 AI Suggest</h2>
  <p class="muted">DSL 是唯一出表入口。左侧 profile / 变量操作只负责帮助 authoring，最终都要写回 DSL 再编译。</p>

  <div class="authoring-flow">
    <strong>Authoring Flow</strong>
    <span>Profile / 变量预览 -> 写回 DSL -> 编译 DSL -> 后端 render HTML</span>
  </div>

  <div class="active-block-card">
    <div class="active-block-head">
      <strong>{activeBlockSummaryTitle}</strong>
      <span>来自当前 compile snapshot 的 active block 摘要。</span>
    </div>
    {#if activeBlockSummaryItems.length > 0}
      <div class="active-block-grid">
        {#each activeBlockSummaryItems as item}
          <div class="active-block-item">
            <span>{item.label}</span>
            <strong>{item.value || "-"}</strong>
          </div>
        {/each}
      </div>
    {:else}
      <div class="active-block-empty">当前还没有可展示的 block 摘要。</div>
    {/if}
  </div>

  {#if lastDslMutation}
    <div class="dsl-mutation-banner">
      <strong>最近 helper 改动</strong>
      <span>Line {lastDslMutation.lineNumber} via {lastDslMutation.reason}</span>
      <code>{lastDslMutation.lineText}</code>
    </div>
  {/if}

  <label>
    <span>DSL Source</span>
    <textarea bind:this={editorElement} bind:value={dslSource} rows="12"></textarea>
  </label>

  {#if dslExamples.length > 0}
    <div class="example-strip" aria-label="DSL demo examples">
      {#each dslExamples as example}
        <button type="button" on:click={() => (dslSource = example.source)}>
          <strong>{example.label}</strong>
          <span>{example.description}</span>
        </button>
      {/each}
    </div>
  {/if}

  <div class="two-columns">
    <label>
      <span>AI Goal</span>
      <textarea bind:value={aiGoal} rows="4"></textarea>
    </label>
    <label>
      <span>Focus Variables</span>
      <textarea bind:value={aiFocusVariables} rows="4"></textarea>
    </label>
  </div>

  <div class="toolbar-actions">
    <button on:click={onGenerateAiReviewPacket} disabled={!profile || !rawDataset}>
      生成 Review Packet
    </button>
    <button on:click={onPreviewAiSuggestions}>预览 AI Suggestions</button>
    <button on:click={onApplyAiSuggestions} disabled={!profile}>应用 AI Suggestions</button>
  </div>

  <label>
    <span>Review Packet</span>
    <textarea value={aiReviewPacketText} rows="12" readonly></textarea>
  </label>

  <label>
    <span>AI Suggestion Batch</span>
    <textarea bind:value={aiSuggestionText} rows="12"></textarea>
  </label>

  <label>
    <span>Patch Preview</span>
    <textarea value={aiPatchPreview} rows="10" readonly></textarea>
  </label>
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

  .authoring-flow {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
    border-radius: 16px;
    background: linear-gradient(135deg, #e8efe7, #f4f1e6);
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .authoring-flow strong {
    font-size: 0.82rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #2b554f;
  }

  .authoring-flow span {
    color: #33443e;
    line-height: 1.5;
  }

  .active-block-card {
    display: grid;
    gap: 12px;
    padding: 14px 16px;
    border-radius: 16px;
    background: rgba(245, 247, 242, 0.96);
    border: 1px solid rgba(40, 90, 83, 0.14);
  }

  .active-block-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }

  .active-block-head strong {
    color: #23433d;
  }

  .active-block-head span,
  .active-block-empty {
    color: #58655f;
    font-size: 0.88rem;
  }

  .active-block-grid {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }

  .active-block-item {
    display: grid;
    gap: 4px;
    min-width: 0;
    padding: 10px 12px;
    border-radius: 8px;
    background: rgba(255, 255, 255, 0.88);
    border: 1px solid rgba(22, 32, 40, 0.08);
  }

  .active-block-item span {
    color: #6d5b37;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .active-block-item strong {
    overflow-wrap: anywhere;
    color: #162028;
    font-size: 1rem;
  }

  .dsl-mutation-banner {
    display: grid;
    gap: 6px;
    padding: 14px 16px;
    border-radius: 16px;
    background: linear-gradient(135deg, #efe6d4, #f7f1e4);
    border: 1px solid rgba(122, 92, 41, 0.14);
  }

  .dsl-mutation-banner strong {
    font-size: 0.82rem;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #6c4f1b;
  }

  .dsl-mutation-banner span {
    color: #6a614e;
  }

  .dsl-mutation-banner code {
    padding: 8px 10px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.84);
    color: #2d332c;
  }

  .toolbar-actions,
  .two-columns {
    display: flex;
    gap: 12px;
  }

  .two-columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .example-strip {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .example-strip button {
    display: grid;
    gap: 4px;
    min-height: 74px;
    padding: 12px;
    text-align: left;
    border: 1px solid rgba(32, 76, 82, 0.16);
    border-radius: 8px;
    background: rgba(242, 247, 246, 0.94);
    color: #1d3437;
    cursor: pointer;
  }

  .example-strip button:hover {
    border-color: rgba(32, 76, 82, 0.34);
    background: rgba(235, 244, 242, 0.98);
  }

  .example-strip strong,
  .example-strip span {
    overflow-wrap: anywhere;
  }

  .example-strip span {
    color: #56666a;
    font-size: 0.82rem;
    line-height: 1.35;
  }

  label {
    display: grid;
    gap: 6px;
  }

  label span {
    font-size: 0.82rem;
    font-weight: 700;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    color: #4c584b;
  }

  textarea,
  button {
    font: inherit;
  }

  textarea {
    width: 100%;
    padding: 10px 12px;
    border: 1px solid rgba(22, 32, 40, 0.14);
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.95);
    color: #162028;
    min-height: 120px;
  }

  button {
    padding: 10px 14px;
    border: none;
    border-radius: 999px;
    background: #285a53;
    color: #fffdf8;
    cursor: pointer;
  }

  button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  @media (max-width: 980px) {
    .active-block-head {
      display: grid;
    }

    .active-block-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 620px) {
    .active-block-grid,
    .example-strip,
    .two-columns {
      grid-template-columns: 1fr;
    }
  }
</style>
