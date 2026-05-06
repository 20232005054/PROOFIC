import type { ReportDatasetSnapshotV1 } from "../../shared/contracts/report";
import { datasetColumns, profileDataset, type DatasetProfile, type DatasetView } from "./datasetView";

export type DatasetRegistry = {
  resolve(name?: string): DatasetView | null;
  profiles(): DatasetProfile[];
  snapshot(): ReportDatasetSnapshotV1;
};

export function createDatasetRegistry(datasets: Record<string, DatasetView>): DatasetRegistry {
  const orderedDatasets = () =>
    Object.values(datasets).sort((left, right) => left.name.localeCompare(right.name));

  return {
    resolve(name) {
      if (!name) {
        return null;
      }

      return datasets[name] ?? null;
    },
    profiles() {
      return orderedDatasets().map(profileDataset);
    },
    snapshot() {
      const profiles = orderedDatasets().map(profileDataset);
      return {
        contract_version: "report_dataset_snapshot.v1",
        datasets: orderedDatasets().map((dataset) => ({
          dataset_name: dataset.name,
          row_count: dataset.rows.length,
          variable_count: datasetColumns(dataset).length,
        })),
        profiles,
      };
    },
  };
}
