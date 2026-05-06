import type { ArtifactAnchor, CompiledBlock } from "../../shared/contracts/report";

export function anchorsForCompiledBlock(compiled: CompiledBlock): ArtifactAnchor[] {
  if (compiled.kind === "unsupported") {
    return [blockAnchor(compiled.block.block_id, compiled.block.block_id, compiled.block.span)];
  }

  if (compiled.kind === "table") {
    const tableId = compiled.result.canonical.table_id;
    const block = blockAnchor(tableId, compiled.block.block_id, compiled.block.span);
    const rowAnchors = compiled.result.canonical.projection.row_axes.map((axis, index) =>
      cellAnchor(tableId, compiled.block.block_id, `row:${axis.source_dimension ?? axis.role}`, [
        "projection",
        "row_axes",
        String(index),
      ]),
    );
    const columnAnchors = compiled.result.canonical.projection.column_axes.map((axis, index) =>
      cellAnchor(tableId, compiled.block.block_id, `column:${axis.source_dimension ?? axis.role}`, [
        "projection",
        "column_axes",
        String(index),
      ]),
    );
    const valueAnchors = compiled.result.canonical.projection.cell_slots.map((slot, index) =>
      cellAnchor(tableId, compiled.block.block_id, `cell:${slot.metric_key}`, [
        "projection",
        "cell_slots",
        String(index),
      ]),
    );

    return [block, ...rowAnchors, ...columnAnchors, ...valueAnchors];
  }

  const figureId = compiled.result.canonical.figure_id;
  const block = blockAnchor(figureId, compiled.block.block_id, compiled.block.span);
  const layerAnchors = compiled.result.canonical.render_spec.layers.map((layer, index) =>
    markAnchor(figureId, compiled.block.block_id, `layer:${layer.geom}`, [
      "render_spec",
      "layers",
      String(index),
    ]),
  );

  return [block, ...layerAnchors];
}

function blockAnchor(
  artifactId: string,
  blockId: string,
  sourceSpan: ArtifactAnchor["source_span"],
): ArtifactAnchor {
  return {
    anchor_id: `${artifactId}:block`,
    kind: "block",
    artifact_id: artifactId,
    block_id: blockId,
    label: artifactId,
    source_span: sourceSpan,
    path: [],
  };
}

function cellAnchor(
  artifactId: string,
  blockId: string,
  label: string,
  path: string[],
): ArtifactAnchor {
  return {
    anchor_id: `${artifactId}:cell:${path.join(".")}`,
    kind: "cell",
    artifact_id: artifactId,
    block_id: blockId,
    label,
    source_span: null,
    path,
  };
}

function markAnchor(
  artifactId: string,
  blockId: string,
  label: string,
  path: string[],
): ArtifactAnchor {
  return {
    anchor_id: `${artifactId}:mark:${path.join(".")}`,
    kind: "mark",
    artifact_id: artifactId,
    block_id: blockId,
    label,
    source_span: null,
    path,
  };
}
