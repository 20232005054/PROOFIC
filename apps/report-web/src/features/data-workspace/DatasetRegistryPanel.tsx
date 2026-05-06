import type { CompiledBlock, CompileReportResponse } from "../../shared/contracts/report";
import type { DatasetRegistry } from "./datasetRegistry";
import { datasetColumns, profileDataset } from "./datasetView";

type DatasetRegistryPanelProps = {
  result: CompileReportResponse | null;
  registry: DatasetRegistry;
};

type DatasetUsage = {
  name: string;
  block_ids: string[];
};

export function DatasetRegistryPanel({ result, registry }: DatasetRegistryPanelProps) {
  const availableProfiles = registry.profiles();
  const usages = result ? collectDatasetUsages(result.blocks) : [];

  return (
    <article className="artifact-card dataset-card">
      <header>
        <span className="pill">data</span>
        <strong>Dataset Registry</strong>
      </header>
      <p className="muted">
        当前是内置 demo registry；后续会替换为用户导入数据、schema profile 和变量角色绑定。
      </p>

      {usages.length > 0 ? (
        <div className="dataset-usage-list">
          {usages.map((usage) => {
            const dataset = registry.resolve(usage.name);
            const profile = dataset ? profileDataset(dataset) : null;
            const columns = dataset ? datasetColumns(dataset) : [];

            return (
              <div className="dataset-usage" key={usage.name}>
                <div>
                  <strong>{usage.name}</strong>
                  <span>{dataset ? `${dataset.rows.length} rows` : "missing"}</span>
                </div>
                <small>used by {usage.block_ids.join(", ")}</small>
                {profile ? (
                  <div className="column-strip">
                    {columns.map((column) => (
                      <span key={column}>{column}</span>
                    ))}
                  </div>
                ) : (
                  <p className="error-text">报告引用了该 dataset，但 registry 中没有可执行数据。</p>
                )}
              </div>
            );
          })}
        </div>
      ) : (
        <p className="muted">Compile 后会显示当前报告 block 引用的数据集。</p>
      )}

      <details className="registry-details">
        <summary>Available demo datasets</summary>
        <pre>{JSON.stringify(availableProfiles, null, 2)}</pre>
      </details>
    </article>
  );
}

function collectDatasetUsages(blocks: CompiledBlock[]): DatasetUsage[] {
  const usageByDataset = new Map<string, Set<string>>();

  for (const compiled of blocks) {
    if (compiled.kind === "unsupported") {
      continue;
    }

    const dataset = compiled.result.canonical.dataset;
    if (!dataset) {
      continue;
    }

    const blockIds = usageByDataset.get(dataset) ?? new Set<string>();
    blockIds.add(compiled.block.block_id);
    usageByDataset.set(dataset, blockIds);
  }

  return [...usageByDataset.entries()].map(([name, blockIds]) => ({
    name,
    block_ids: [...blockIds],
  }));
}
