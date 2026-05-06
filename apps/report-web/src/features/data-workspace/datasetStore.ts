import { useEffect, useMemo, useState } from "react";
import type { DatasetView } from "./datasetView";
import { createDatasetRegistry } from "./datasetRegistry";
import type { DatasetRegistry } from "./datasetRegistry";
import { demoDatasets } from "./demoDatasets";
import { normalizeDatasetName, parseDelimitedDataset } from "./delimitedText";

const IMPORTED_DATASETS_STORAGE_KEY = "proofic.report.imported_datasets.v1";
const DATASET_STORE_EVENT = "proofic-dataset-store-change";

export type ImportedDatasetRecord = {
  dataset: DatasetView;
  fileName: string;
  importedAt: string;
  sourceFormat: "csv" | "tsv" | "excel" | "sas" | "text";
};

export type DatasetStoreSnapshot = {
  datasets: Record<string, DatasetView>;
  importedRecords: ImportedDatasetRecord[];
};

export type DatasetImportResult = {
  record: ImportedDatasetRecord;
  delimiter?: string;
};

export function useDatasetStore(): DatasetStoreSnapshot & { registry: DatasetRegistry } {
  const [importedRecords, setImportedRecords] = useState(() => loadImportedDatasetRecords());

  useEffect(() => {
    function refresh() {
      setImportedRecords(loadImportedDatasetRecords());
    }

    window.addEventListener("storage", refresh);
    window.addEventListener(DATASET_STORE_EVENT, refresh);
    return () => {
      window.removeEventListener("storage", refresh);
      window.removeEventListener(DATASET_STORE_EVENT, refresh);
    };
  }, []);

  const datasets = useMemo(
    () => ({
      ...demoDatasets,
      ...Object.fromEntries(importedRecords.map((record) => [record.dataset.name, record.dataset])),
    }),
    [importedRecords],
  );

  const registry = useMemo(() => createDatasetRegistry(datasets), [datasets]);

  return {
    datasets,
    importedRecords,
    registry,
  };
}

export function loadDatasetStoreSnapshot(): DatasetStoreSnapshot {
  const importedRecords = loadImportedDatasetRecords();
  return {
    datasets: {
      ...demoDatasets,
      ...Object.fromEntries(importedRecords.map((record) => [record.dataset.name, record.dataset])),
    },
    importedRecords,
  };
}

export async function importDatasetFile(file: File): Promise<DatasetImportResult> {
  const sourceFormat = detectSourceFormat(file.name);

  if (sourceFormat === "excel") {
    const record = await importExcelDatasetFile(file);
    saveImportedDatasetRecord(record);
    return { record };
  }
  if (sourceFormat === "sas") {
    throw new Error("SAS 导入入口已保留；当前前端还未接入 sas7bdat/xpt 解析适配器。请先转为 CSV 导入。");
  }

  const text = await file.text();
  const delimiter = sourceFormat === "tsv" ? "\t" : undefined;
  const parsed = parseDelimitedDataset(text, normalizeDatasetName(file.name), delimiter);
  const record: ImportedDatasetRecord = {
    dataset: parsed.dataset,
    fileName: file.name,
    importedAt: new Date().toISOString(),
    sourceFormat,
  };

  saveImportedDatasetRecord(record);

  return {
    record,
    delimiter: parsed.delimiter,
  };
}

async function importExcelDatasetFile(file: File): Promise<ImportedDatasetRecord> {
  const workbookModule = await import("xlsx");
  const workbook = workbookModule.read(await file.arrayBuffer(), { type: "array" });
  const firstSheetName = workbook.SheetNames[0];
  if (!firstSheetName) {
    throw new Error("Excel 文件没有可导入的 worksheet。");
  }

  const worksheet = workbook.Sheets[firstSheetName];
  const csvText = workbookModule.utils.sheet_to_csv(worksheet, { blankrows: false });
  const parsed = parseDelimitedDataset(csvText, normalizeDatasetName(file.name));

  return {
    dataset: parsed.dataset,
    fileName: file.name,
    importedAt: new Date().toISOString(),
    sourceFormat: "excel",
  };
}

export function deleteImportedDataset(datasetName: string): void {
  const records = loadImportedDatasetRecords().filter((record) => record.dataset.name !== datasetName);
  saveImportedDatasetRecords(records);
}

function loadImportedDatasetRecords(): ImportedDatasetRecord[] {
  const raw = window.localStorage.getItem(IMPORTED_DATASETS_STORAGE_KEY);
  if (!raw) {
    return [];
  }

  try {
    const parsed = JSON.parse(raw) as ImportedDatasetRecord[];
    return parsed.filter((record) => record?.dataset?.name && Array.isArray(record.dataset.rows));
  } catch {
    return [];
  }
}

function saveImportedDatasetRecord(record: ImportedDatasetRecord): void {
  const records = [
    ...loadImportedDatasetRecords().filter((candidate) => candidate.dataset.name !== record.dataset.name),
    record,
  ].sort((left, right) => left.dataset.name.localeCompare(right.dataset.name));
  saveImportedDatasetRecords(records);
}

function saveImportedDatasetRecords(records: ImportedDatasetRecord[]): void {
  window.localStorage.setItem(IMPORTED_DATASETS_STORAGE_KEY, JSON.stringify(records));
  window.dispatchEvent(new CustomEvent(DATASET_STORE_EVENT));
}

function detectSourceFormat(fileName: string): ImportedDatasetRecord["sourceFormat"] {
  const extension = fileName.split(".").pop()?.toLowerCase();
  if (extension === "csv") {
    return "csv";
  }
  if (extension === "tsv" || extension === "tab") {
    return "tsv";
  }
  if (extension === "xlsx" || extension === "xls") {
    return "excel";
  }
  if (extension === "sas7bdat" || extension === "xpt" || extension === "sas") {
    return "sas";
  }
  return "text";
}
