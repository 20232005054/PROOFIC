<script lang="ts">
  import type {
    CellProvenance,
    LayoutCell,
    LayoutNodeProvenance,
  } from "../../workbench/types";

  export let open = false;
  export let inspectorKind: string | null = null;
  export let inspectorId: string | null = null;
  export let cellId: string | null = null;
  export let provenanceKey: string | null = null;
  export let cellText = "";
  export let valueProvenance: CellProvenance | null = null;
  export let layoutNodeProvenance: LayoutNodeProvenance | null = null;
  export let layoutCell: LayoutCell | null = null;

  export let onClose: () => void = () => {};

  let drawerShellElement: HTMLDivElement | null = null;

  $: inspectorTitle =
    inspectorKind === "value_cell"
      ? "Value Cell Inspector"
      : inspectorKind === "layout_node"
        ? "Layout Inspector"
        : "Inspector";
  $: inspectorSubtitle = cellText || "当前对象没有显示文本。";
  $: objectTypeLabel =
    inspectorKind === "value_cell"
      ? "值单元格"
      : inspectorKind === "layout_node"
        ? layoutCell?.kind === "header" || layoutCell?.kind === "stub"
          ? "结构节点"
          : "布局单元"
        : "未知对象";
  $: rowAxisPath = layoutCell?.row_axis_path.join(" / ") || "-";
  $: columnAxisPath = layoutCell?.column_axis_path.join(" / ") || "-";
  $: pageAxisPath = layoutCell?.page_axis_path.join(" / ") || "-";
  $: structureParentChain = layoutNodeProvenance?.structural_ref.parent_chain.join(" / ") || "-";
  $: structureDisplayRules = layoutNodeProvenance?.display_rules ?? [];
  $: structureExecutionNodes = layoutNodeProvenance?.execution_nodes ?? [];

  function handleWindowPointerDown(event: MouseEvent) {
    if (!open || !drawerShellElement) {
      return;
    }

    const eventTarget = event.target;
    if (eventTarget instanceof Node && !drawerShellElement.contains(eventTarget)) {
      onClose();
    }
  }
</script>

<svelte:window on:mousedown={handleWindowPointerDown} />

{#if open}
  <!-- 弹窗模式的 drawer 需要支持点击外部关闭，避免用户必须回到右上角找关闭按钮。 -->
  <div class="inspector-backdrop" aria-hidden="true">
    <aside class="inspector-drawer">
      <div class="inspector-drawer-shell" bind:this={drawerShellElement}>
      <div class="drawer-header">
        <div class="header-copy">
          <p class="drawer-kicker">{inspectorTitle}</p>
          <h3>{provenanceKey ?? inspectorId ?? "未命中 inspector id"}</h3>
          <p class="drawer-subtitle">{inspectorSubtitle}</p>
        </div>
        <button type="button" on:click={onClose}>关闭</button>
      </div>

      <section class="summary-grid">
        <article class="summary-card">
          <h4>Object Snapshot</h4>
          <table>
            <tbody>
              <tr><th>Type</th><td>{objectTypeLabel}</td></tr>
              <tr><th>Inspector Kind</th><td>{inspectorKind ?? "-"}</td></tr>
              <tr><th>Inspector ID</th><td>{inspectorId ?? "-"}</td></tr>
              <tr><th>Cell ID</th><td>{cellId ?? "-"}</td></tr>
            </tbody>
          </table>
        </article>

        <article class="summary-card">
          <h4>Layout Snapshot</h4>
          <table>
            <tbody>
              <tr><th>Layout Cell</th><td>{layoutCell?.id ?? "-"}</td></tr>
              <tr><th>Kind</th><td>{layoutCell?.kind ?? "-"}</td></tr>
              <tr><th>Region</th><td>{layoutCell?.region ?? "-"}</td></tr>
              <tr><th>Grid</th><td>{layoutCell ? `r${layoutCell.grid_row} c${layoutCell.grid_column}` : "-"}</td></tr>
            </tbody>
          </table>
        </article>
      </section>

      {#if inspectorKind === "value_cell" && valueProvenance}
        <section class="summary-grid">
          <article class="summary-card">
            <h4>Value Summary</h4>
            <table>
              <tbody>
                <tr><th>Result Key</th><td>{valueProvenance.result_key}</td></tr>
                <tr><th>Dataset</th><td>{valueProvenance.dataset_ref.dataset_name}</td></tr>
                <tr><th>Subset</th><td>{valueProvenance.dataset_ref.subset ?? "-"}</td></tr>
                <tr><th>Variables</th><td>{valueProvenance.variable_refs.join(", ") || "-"}</td></tr>
                <tr><th>Kind</th><td>{valueProvenance.rule_refs.summary_kind ?? "-"}</td></tr>
              </tbody>
            </table>
          </article>

          <article class="summary-card">
            <h4>Rule Summary</h4>
            <table>
              <tbody>
                <tr><th>Metrics</th><td>{valueProvenance.rule_refs.metrics.join(", ") || "-"}</td></tr>
                <tr><th>Compare</th><td>{valueProvenance.rule_refs.compare ?? "-"}</td></tr>
                <tr><th>DSL</th><td>{valueProvenance.dsl_ref.statement_refs.join(", ") || "-"}</td></tr>
                <tr><th>Row Path</th><td>{valueProvenance.binding_ref.row_path.join(" / ") || "-"}</td></tr>
                <tr><th>Column Path</th><td>{valueProvenance.binding_ref.column_path.join(" / ") || "-"}</td></tr>
              </tbody>
            </table>
          </article>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Filter Sources</h4>
            <p>值单元格的过滤来源完全以后端 provenance 为准。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Source Kind</th>
                <th>Expression</th>
                <th>Statement Ref</th>
              </tr>
            </thead>
            <tbody>
              {#each valueProvenance.filter_refs as filterRef}
                <tr>
                  <td>{filterRef.source_kind}</td>
                  <td>{filterRef.expression}</td>
                  <td>{filterRef.statement_ref}</td>
                </tr>
              {/each}
              {#if valueProvenance.filter_refs.length === 0}
                <tr>
                  <td colspan="3">当前值单元格没有显式过滤来源。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Default Resolution Trace</h4>
            <p>说明这个值依赖哪些显式定义，哪些依赖系统默认补齐。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Field</th>
                <th>Resolved Value</th>
                <th>Origin</th>
                <th>Reason</th>
                <th>Source</th>
              </tr>
            </thead>
            <tbody>
              {#each valueProvenance.default_resolution_trace as step}
                <tr>
                  <td>{step.field}</td>
                  <td>{step.resolved_value}</td>
                  <td>{step.origin}</td>
                  <td>{step.reason}</td>
                  <td>{step.source}</td>
                </tr>
              {/each}
              {#if valueProvenance.default_resolution_trace.length === 0}
                <tr>
                  <td colspan="5">无默认值补全过程。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Execution Nodes</h4>
            <p>说明这个值走过的后端执行节点。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Stage</th>
                <th>Label</th>
                <th>Engine</th>
                <th>Detail</th>
              </tr>
            </thead>
            <tbody>
              {#each valueProvenance.execution_nodes as node}
                <tr>
                  <td>{node.stage}</td>
                  <td>{node.label}</td>
                  <td>{node.engine}</td>
                  <td>{node.detail}</td>
                </tr>
              {/each}
              {#if valueProvenance.execution_nodes.length === 0}
                <tr>
                  <td colspan="4">无执行节点。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>
      {/if}

      {#if inspectorKind === "layout_node" && layoutNodeProvenance}
        <section class="summary-grid">
          <article class="summary-card">
            <h4>Structure Summary</h4>
            <table>
              <tbody>
                <tr><th>Role</th><td>{layoutNodeProvenance.role}</td></tr>
                <tr><th>Axis</th><td>{layoutNodeProvenance.axis ?? "-"}</td></tr>
                <tr><th>Node ID</th><td>{layoutNodeProvenance.structural_ref.node_id ?? "-"}</td></tr>
                <tr><th>Lineage Key</th><td>{layoutNodeProvenance.structural_ref.lineage_key ?? "-"}</td></tr>
                <tr><th>Dataset</th><td>{layoutNodeProvenance.dataset_ref.dataset_name}</td></tr>
              </tbody>
            </table>
          </article>

          <article class="summary-card">
            <h4>Parentage</h4>
            <table>
              <tbody>
                <tr><th>Parent ID</th><td>{layoutNodeProvenance.structural_ref.parent_id ?? "-"}</td></tr>
                <tr><th>Parent Chain</th><td>{structureParentChain}</td></tr>
                <tr><th>Row Path</th><td>{rowAxisPath}</td></tr>
                <tr><th>Column Path</th><td>{columnAxisPath}</td></tr>
                <tr><th>Page Path</th><td>{pageAxisPath}</td></tr>
              </tbody>
            </table>
          </article>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Display Rules</h4>
            <p>说明当前结构节点为什么显示成这个样子，例如 cohort size 显示模式。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Rule Kind</th>
                <th>Target IDs</th>
                <th>Resolved Value</th>
                <th>Source</th>
              </tr>
            </thead>
            <tbody>
              {#each structureDisplayRules as rule}
                <tr>
                  <td>{rule.rule_kind}</td>
                  <td>{rule.target_ids.join(", ") || "-"}</td>
                  <td>{rule.resolved_value}</td>
                  <td>{rule.source}</td>
                </tr>
              {/each}
              {#if structureDisplayRules.length === 0}
                <tr>
                  <td colspan="4">当前结构节点没有单独记录 display rule。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Filter Sources</h4>
            <p>结构节点也需要解释自己处于哪个数据子集和分析上下文中。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Source Kind</th>
                <th>Expression</th>
                <th>Statement Ref</th>
              </tr>
            </thead>
            <tbody>
              {#each layoutNodeProvenance.filter_refs as filterRef}
                <tr>
                  <td>{filterRef.source_kind}</td>
                  <td>{filterRef.expression}</td>
                  <td>{filterRef.statement_ref}</td>
                </tr>
              {/each}
              {#if layoutNodeProvenance.filter_refs.length === 0}
                <tr>
                  <td colspan="3">当前结构节点没有显式过滤来源。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>

        <section class="detail-block">
          <div class="detail-header">
            <h4>Execution Nodes</h4>
            <p>说明结构节点是如何从后端 layout graph 构建出来的。</p>
          </div>
          <table class="trace-table">
            <thead>
              <tr>
                <th>Stage</th>
                <th>Label</th>
                <th>Engine</th>
                <th>Detail</th>
              </tr>
            </thead>
            <tbody>
              {#each structureExecutionNodes as node}
                <tr>
                  <td>{node.stage}</td>
                  <td>{node.label}</td>
                  <td>{node.engine}</td>
                  <td>{node.detail}</td>
                </tr>
              {/each}
              {#if structureExecutionNodes.length === 0}
                <tr>
                  <td colspan="4">无执行节点。</td>
                </tr>
              {/if}
            </tbody>
          </table>
        </section>
      {/if}
      </div>
    </aside>
  </div>
{/if}

<style>
  .inspector-backdrop {
    position: fixed;
    inset: 0;
    display: flex;
    justify-content: flex-end;
    padding: 18px;
    background: rgba(10, 16, 20, 0.18);
    backdrop-filter: blur(2px);
    z-index: 29;
  }

  .inspector-drawer {
    width: min(920px, calc(100vw - 36px));
    max-height: calc(100vh - 36px);
    outline: none;
  }

  .inspector-drawer-shell {
    max-height: calc(100vh - 36px);
    overflow: auto;
    padding: 22px;
    border-radius: 22px;
    background:
      linear-gradient(180deg, rgba(21, 30, 36, 0.98), rgba(13, 20, 25, 0.98)),
      radial-gradient(circle at top right, rgba(61, 123, 112, 0.22), transparent 26%);
    color: #f3f6f4;
    box-shadow: 0 26px 80px rgba(9, 12, 15, 0.34);
  }

  .drawer-header {
    display: flex;
    justify-content: space-between;
    gap: 18px;
    align-items: start;
    margin-bottom: 18px;
  }

  .header-copy {
    display: grid;
    gap: 6px;
  }

  .drawer-kicker {
    margin: 0;
    color: #97b8ac;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    font-size: 0.75rem;
  }

  h3,
  h4 {
    margin: 0;
  }

  .drawer-subtitle {
    margin: 0;
    color: #c7d5cf;
    line-height: 1.5;
  }

  button {
    padding: 8px 14px;
    border: none;
    border-radius: 999px;
    background: #3d7b70;
    color: #f3f6f4;
    cursor: pointer;
  }

  .summary-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 18px;
  }

  .summary-card,
  .detail-block {
    padding: 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.06);
  }

  .detail-block {
    display: grid;
    gap: 10px;
    margin-top: 14px;
  }

  .detail-header {
    display: grid;
    gap: 4px;
  }

  .detail-header p {
    margin: 0;
    color: #b8c6c0;
    line-height: 1.5;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  th,
  td {
    padding: 9px 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    vertical-align: top;
    text-align: left;
  }

  th {
    width: 33%;
    color: #9cc3b7;
    font-weight: 600;
  }

  .trace-table th,
  .trace-table td {
    font-size: 0.92rem;
  }

  @media (max-width: 900px) {
    .inspector-backdrop {
      padding: 10px;
    }

    .inspector-drawer {
      width: calc(100vw - 20px);
    }

    .inspector-drawer-shell {
      padding: 16px;
    }

    .summary-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
