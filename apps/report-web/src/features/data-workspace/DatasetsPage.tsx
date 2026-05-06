import { useMemo, useState } from "react";
import { datasetColumns, profileDataset, type DatasetView } from "./datasetView";
import { datasetToCsv } from "./delimitedText";
import {
  deleteImportedDataset,
  importDatasetFile,
  useDatasetStore,
  type ImportedDatasetRecord,
} from "./datasetStore";

export function DatasetsPage() {
  const { datasets, importedRecords } = useDatasetStore();
  const datasetList = useMemo(
    () => Object.values(datasets).sort((left, right) => left.name.localeCompare(right.name)),
    [datasets],
  );
  const [selectedDatasetName, setSelectedDatasetName] = useState(datasetList[0]?.name ?? "");
  const [detailTab, setDetailTab] = useState<"variables" | "raw">("variables");
  const [status, setStatus] = useState("Ready");
  const [error, setError] = useState<string | null>(null);

  const selectedDataset = datasets[selectedDatasetName] ?? datasetList[0] ?? null;
  const selectedProfile = selectedDataset ? profileDataset(selectedDataset) : null;
  const selectedColumns = selectedDataset ? datasetColumns(selectedDataset) : [];
  const importedByName = new Map(importedRecords.map((record) => [record.dataset.name, record]));

  async function handleFileChange(file: File | null) {
    if (!file) {
      return;
    }

    setError(null);
    setStatus(`Importing ${file.name}...`);
    try {
      const result = await importDatasetFile(file);
      setSelectedDatasetName(result.record.dataset.name);
      setStatus(
        `Imported ${result.record.dataset.name}: ${result.record.dataset.rows.length} rows, ${
          datasetColumns(result.record.dataset).length
        } variables.`,
      );
    } catch (importError) {
      const message = importError instanceof Error ? importError.message : String(importError);
      setError(message);
      setStatus("Import failed.");
    }
  }

  function exportSelectedDataset() {
    if (!selectedDataset) {
      return;
    }

    const blob = new Blob([datasetToCsv(selectedDataset)], { type: "text/csv;charset=utf-8" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = `${selectedDataset.name}.csv`;
    link.click();
    URL.revokeObjectURL(link.href);
    setStatus(`Exported ${selectedDataset.name}.csv`);
  }

  function deleteSelectedImportedDataset() {
    if (!selectedDataset || !importedByName.has(selectedDataset.name)) {
      return;
    }

    deleteImportedDataset(selectedDataset.name);
    const nextDataset = datasetList.find((dataset) => dataset.name !== selectedDataset.name);
    setSelectedDatasetName(nextDataset?.name ?? "");
    setStatus(`Deleted imported dataset ${selectedDataset.name}.`);
  }

  return (
    <main className="shell datasets-shell">
      <header className="topbar topbar-with-actions">
        <strong>Proofic Report</strong>
        <nav className="topbar-actions" aria-label="Primary">
          <a className="secondary-button topbar-link" href="/">
            Workbench
          </a>
        </nav>
      </header>

      <section className="datasets-page">
        <header className="datasets-heading">
          <div>
            <h1>Datasets</h1>
            <p className="muted">查看 registry 中的数据集、变量 profile，并导入或导出项目数据。</p>
          </div>
          <label className="primary-button dataset-import-button">
            Import Dataset
            <input
              accept=".csv,.tsv,.txt,.xlsx,.xls,.sas7bdat,.xpt,.sas"
              type="file"
              onChange={(event) => {
                void handleFileChange(event.currentTarget.files?.[0] ?? null);
                event.currentTarget.value = "";
              }}
            />
          </label>
        </header>

        <div className="datasets-status-row">
          <span className="status-line">{status}</span>
          {error ? <span className="error-text">{error}</span> : null}
        </div>

        <div className="datasets-layout">
          <aside className="dataset-list-panel panel">
            <div className="pane-title">
              <strong>Registry</strong>
              <span>{datasetList.length} datasets</span>
            </div>
            <div className="dataset-list">
              {datasetList.map((dataset) => (
                <DatasetListItem
                  dataset={dataset}
                  importedRecord={importedByName.get(dataset.name)}
                  key={dataset.name}
                  selected={selectedDataset?.name === dataset.name}
                  onSelect={() => setSelectedDatasetName(dataset.name)}
                />
              ))}
            </div>
          </aside>

          <section className="dataset-detail-panel panel">
            {selectedDataset && selectedProfile ? (
              <>
                <header className="dataset-detail-heading">
                  <div>
                    <span className="pill">{importedByName.has(selectedDataset.name) ? "imported" : "demo"}</span>
                    <h1>{selectedDataset.name}</h1>
                    <p className="muted">
                      {selectedDataset.rows.length} rows · {selectedProfile.variables.length} variables
                    </p>
                  </div>
                  <div className="dataset-detail-actions">
                    <button className="secondary-button" type="button" onClick={exportSelectedDataset}>
                      Export CSV
                    </button>
                    <button
                      className="secondary-button"
                      disabled={!importedByName.has(selectedDataset.name)}
                      type="button"
                      onClick={deleteSelectedImportedDataset}
                    >
                      Delete Import
                    </button>
                  </div>
                </header>

                <section className="dataset-detail-tabs">
                  <div className="dataset-tab-toolbar">
                    <div className="segmented-control" role="tablist" aria-label="Dataset detail views">
                      <button
                        className={detailTab === "variables" ? "active" : ""}
                        role="tab"
                        type="button"
                        aria-selected={detailTab === "variables"}
                        onClick={() => setDetailTab("variables")}
                      >
                        Variables
                      </button>
                      <button
                        className={detailTab === "raw" ? "active" : ""}
                        role="tab"
                        type="button"
                        aria-selected={detailTab === "raw"}
                        onClick={() => setDetailTab("raw")}
                      >
                        Raw Data
                      </button>
                    </div>
                    <span>
                      {detailTab === "variables"
                        ? `${selectedProfile.variables.length} variables`
                        : `${selectedDataset.rows.length} rows`}
                    </span>
                  </div>

                  {detailTab === "variables" ? (
                    <div className="dataset-table-scroll">
                      <table className="dataset-variable-table">
                        <thead>
                          <tr>
                            <th>Name</th>
                            <th>Label</th>
                            <th>Type</th>
                            <th>Role</th>
                            <th>Levels</th>
                          </tr>
                        </thead>
                        <tbody>
                          {selectedProfile.variables.map((variable) => (
                            <tr key={variable.name}>
                              <td>{variable.name}</td>
                              <td>{variable.label ?? "-"}</td>
                              <td>{variable.value_type ?? "unknown"}</td>
                              <td>{variable.role ?? "-"}</td>
                              <td>
                                {variable.levels.length > 0
                                  ? variable.levels
                                      .slice(0, 8)
                                      .map((level) => level.label)
                                      .join(", ")
                                  : "-"}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : (
                    <div className="dataset-table-scroll">
                      <table className="dataset-raw-table">
                        <thead>
                          <tr>
                            <th>#</th>
                            {selectedColumns.map((column) => (
                              <th key={column}>{column}</th>
                            ))}
                          </tr>
                        </thead>
                        <tbody>
                          {selectedDataset.rows.map((row, rowIndex) => (
                            <tr key={rowIndex}>
                              <td>{rowIndex + 1}</td>
                              {selectedColumns.map((column) => (
                                <td key={column}>{formatRawCell(row[column])}</td>
                              ))}
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  )}
                </section>
              </>
            ) : (
              <p className="muted">当前没有可展示的数据集。</p>
            )}
          </section>
        </div>
      </section>
    </main>
  );
}

function formatRawCell(value: DatasetView["rows"][number][string] | undefined) {
  if (value == null) {
    return "";
  }
  return String(value);
}

function DatasetListItem({
  dataset,
  importedRecord,
  selected,
  onSelect,
}: {
  dataset: DatasetView;
  importedRecord?: ImportedDatasetRecord;
  selected: boolean;
  onSelect(): void;
}) {
  const columns = datasetColumns(dataset);

  return (
    <button
      className={`dataset-list-item${selected ? " dataset-list-item-selected" : ""}`}
      type="button"
      onClick={onSelect}
    >
      <span>{importedRecord ? "imported" : "demo"}</span>
      <strong>{dataset.name}</strong>
      <small>
        {dataset.rows.length} rows · {columns.length} vars
      </small>
      {importedRecord ? <em>{importedRecord.fileName}</em> : null}
    </button>
  );
}
