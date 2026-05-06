<script lang="ts">
  export let title = "";
  export let description = "";
  export let expanded = false;
  export let buttonClass = "expand-button";
  export let onToggle: () => void = () => {};
</script>

<div class="section-toolbar">
  <div class="section-head">
    <h2>{title}</h2>
    {#if description}
      <p>{description}</p>
    {/if}
  </div>
  <button
    type="button"
    class={buttonClass}
    aria-expanded={expanded}
    on:click={onToggle}
  >
    {#if expanded}收起{:else}展开{/if}
  </button>
</div>

<style>
  .section-toolbar {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 12px;
  }

  .section-head {
    display: grid;
    gap: 4px;
  }

  .section-head h2,
  .section-head p {
    margin: 0;
  }

  .section-head p {
    color: #58655f;
    font-size: 0.9rem;
    line-height: 1.45;
  }

  .expand-button,
  .collapse-toggle {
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

  @media (max-width: 980px) {
    .section-toolbar {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>
