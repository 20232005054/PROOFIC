<script lang="ts">
  import { createEventDispatcher } from "svelte";
  import type { PreviewMode } from "../../workbench/types";

  export let html = "";
  export let previewMode: PreviewMode = "final";

  const dispatch = createEventDispatcher<{
    provenanceclick: {
      cellId: string | null;
      provenanceKey: string | null;
      inspectorKind: string | null;
      inspectorId: string | null;
      text: string;
    };
  }>();

  function handleClick(event: MouseEvent) {
    const target = event.target as HTMLElement | null;
    const provenanceElement = target?.closest<HTMLElement>(
      "[data-inspector-id], [data-provenance-key]",
    );

    if (!provenanceElement) {
      return;
    }

    // Preview 容器只转发后端已经编码好的 inspector 元数据。
    // 点击对象属于 value cell 还是 layout node，必须以后端 data-* 为准。
    dispatch("provenanceclick", {
      cellId: provenanceElement.dataset.cellId ?? null,
      provenanceKey: provenanceElement.dataset.provenanceKey ?? null,
      inspectorKind: provenanceElement.dataset.inspectorKind ?? null,
      inspectorId: provenanceElement.dataset.inspectorId ?? null,
      text: provenanceElement.textContent?.trim() ?? "",
    });
  }

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" || event.key === " ") {
      handleClick(event as unknown as MouseEvent);
    }
  }
</script>

<!-- Preview 区域只负责承载后端返回的 HTML 结构。
     统计计算、cell 绑定和 provenance 组织必须由后端统一生成。 -->
<div
  class="html-preview-panel"
  data-preview-root
  data-preview-mode={previewMode}
  role="button"
  tabindex="0"
  on:click={handleClick}
  on:keydown={handleKeydown}
>
  {@html html}
</div>
