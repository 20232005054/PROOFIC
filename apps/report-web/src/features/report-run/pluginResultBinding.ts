import type { CompiledBlock, ExecutionNode } from "../../shared/contracts/report";
import type {
  PluginAtomBundle,
  PluginExecutionOutcome,
} from "../plugin-loader/executors/loadPluginExecutor";

export type BoundExecutionNode = {
  node: ExecutionNode;
  block_id: string;
  status: "pending" | "executed" | "skipped" | "failed";
  bundle?: PluginAtomBundle;
  message?: string;
};

export type BoundArtifact = {
  compiled: CompiledBlock;
  execution_nodes: BoundExecutionNode[];
};

export function bindPluginResultsToArtifacts(
  blocks: CompiledBlock[],
  outcomes: PluginExecutionOutcome[],
): BoundArtifact[] {
  const outcomeByKey = new Map<string, PluginExecutionOutcome>();
  for (const outcome of outcomes) {
    outcomeByKey.set(bindingKey(outcome.block_id, outcome.node.node_id), outcome);
  }

  return blocks.map((compiled) => {
    if (compiled.kind === "unsupported") {
      return {
        compiled,
        execution_nodes: [],
      };
    }

    return {
      compiled,
      execution_nodes: compiled.result.canonical.execution_plan.nodes.map((node) => {
        const outcome = outcomeByKey.get(bindingKey(compiled.block.block_id, node.node_id));
        if (!outcome) {
          return {
            node,
            block_id: compiled.block.block_id,
            status: "pending",
          };
        }

        return {
          node,
          block_id: outcome.block_id,
          status: outcome.status,
          bundle: outcome.bundle,
          message: outcome.message,
        };
      }),
    };
  });
}

function bindingKey(blockId: string, nodeId: string) {
  return `${blockId}::${nodeId}`;
}
