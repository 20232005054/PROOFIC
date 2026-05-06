import type {
  CellProvenance,
  LayoutCell,
  LayoutNodeProvenance,
  RenderHtmlResponse,
} from "./types";

export type ProvenanceSelectionEvent = {
  cellId: string | null;
  provenanceKey: string | null;
  inspectorKind: string | null;
  inspectorId: string | null;
  text: string;
};

export type ProvenanceDrawerState = {
  open: boolean;
  selectedInspectorKind: string | null;
  selectedInspectorId: string | null;
  selectedCellId: string | null;
  selectedProvenanceKey: string | null;
  selectedCellText: string;
  selectedCellProvenance: CellProvenance | null;
  selectedLayoutNodeProvenance: LayoutNodeProvenance | null;
  selectedLayoutCell: LayoutCell | null;
};

export function buildClosedProvenanceDrawerState(): ProvenanceDrawerState {
  return {
    open: false,
    selectedInspectorKind: null,
    selectedInspectorId: null,
    selectedCellId: null,
    selectedProvenanceKey: null,
    selectedCellText: "",
    selectedCellProvenance: null,
    selectedLayoutNodeProvenance: null,
    selectedLayoutCell: null,
  };
}

function findLayoutCell(
  renderResponse: RenderHtmlResponse | null,
  inspectorId: string | null,
): LayoutCell | null {
  if (!renderResponse || !inspectorId) {
    return null;
  }

  return (
    renderResponse.layout_graph.grid.find((cell) => cell.provenance_id === inspectorId) ?? null
  );
}

// Inspector 动作模块只解释“当前点击对象在只读 drawer 里该展示哪类信息”。
// 结构判断严格依赖后端返回的 inspector kind / id，前端不再根据 DOM 或文本猜语义。
export function openProvenanceDrawerAction(
  event: ProvenanceSelectionEvent,
  renderResponse: RenderHtmlResponse | null,
): ProvenanceDrawerState {
  const fallbackCellId = event.cellId ?? event.inspectorId;
  const selectedCellProvenance =
    (fallbackCellId &&
      (renderResponse?.provenance_index.value_cells[fallbackCellId] ??
        renderResponse?.provenance_index.cells[fallbackCellId])) ||
    null;
  // 点击值单元格时，前端优先相信 provenance 实体是否存在，而不是死依赖某个 DOM 标记。
  // 这样即使浏览器端拿到的是旧 HTML 或 inspector kind 缺失，也不会把 value cell 误判成 layout node。
  const inspectorKind =
    event.inspectorKind ?? (selectedCellProvenance ? "value_cell" : fallbackCellId ? "value_cell" : null);
  const inspectorId = event.inspectorId ?? fallbackCellId;
  const selectedLayoutNodeProvenance =
    (inspectorKind === "layout_node" &&
      inspectorId &&
      renderResponse?.provenance_index.layout_nodes[inspectorId]) ||
    null;

  return {
    open: true,
    selectedInspectorKind: inspectorKind,
    selectedInspectorId: inspectorId,
    selectedCellId: event.cellId,
    selectedProvenanceKey: event.provenanceKey,
    selectedCellText: event.text,
    selectedCellProvenance,
    selectedLayoutNodeProvenance,
    selectedLayoutCell: findLayoutCell(renderResponse, inspectorId),
  };
}
