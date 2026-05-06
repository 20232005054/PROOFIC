import type { BoundTableV1, CompiledBlock } from "../../shared/contracts/report";
import type { BoundExecutionNode } from "../report-run/pluginResultBinding";
import { loadTableOutEngine } from "../wasm-loader/engines/tableoutEngine";

export type TableArtifactV1 = BoundTableV1;

type BindTableResponse = BoundTableV1 | { error: string };

export async function buildTableArtifactV1(
  compiled: Extract<CompiledBlock, { kind: "table" }>,
  nodes: BoundExecutionNode[],
): Promise<BoundTableV1 | null> {
  const resultBundles = nodes
    .filter((node): node is BoundExecutionNode & { bundle: NonNullable<BoundExecutionNode["bundle"]> } =>
      node.status === "executed" && Boolean(node.bundle),
    )
    .map((node) => normalizeBundleForRust(node.bundle));
  if (resultBundles.length === 0) {
    return null;
  }

  const engine = await loadTableOutEngine();
  const response = JSON.parse(
    engine.bind_table_json(
      JSON.stringify({
        canonical: compiled.result.canonical,
        result_bundles: resultBundles,
      }),
    ),
  ) as BindTableResponse;

  if ("error" in response) {
    throw new Error(response.error);
  }

  return response;
}

function normalizeBundleForRust(bundle: NonNullable<BoundExecutionNode["bundle"]>) {
  return {
    ...bundle,
    atoms: bundle.atoms.map((atom) => ({
      unit: null,
      provenance_refs: [],
      ...atom,
      components: atom.components.map((component) => ({
        label: null,
        ...component,
      })),
    })),
  };
}
