import type { DataRow, DataValue, DatasetView } from "./datasetView";

export type DelimitedParseResult = {
  dataset: DatasetView;
  delimiter: string;
};

export function parseDelimitedDataset(
  text: string,
  datasetName: string,
  preferredDelimiter?: string,
): DelimitedParseResult {
  const normalizedText = text.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").trim();
  if (!normalizedText) {
    throw new Error("导入文件没有可解析的文本内容。");
  }

  const delimiter = preferredDelimiter ?? detectDelimiter(normalizedText);
  const records = parseDelimitedRecords(normalizedText, delimiter);
  if (records.length < 2) {
    throw new Error("导入文件至少需要一行表头和一行数据。");
  }

  const headers = normalizeHeaders(records[0]);
  const rows = records.slice(1).map((record) => recordToRow(headers, record));

  return {
    dataset: {
      name: normalizeDatasetName(datasetName),
      rows,
    },
    delimiter,
  };
}

export function datasetToCsv(dataset: DatasetView): string {
  const columns = collectColumns(dataset);
  const records = [
    columns,
    ...dataset.rows.map((row) => columns.map((column) => formatDataValue(row[column]))),
  ];

  return records.map((record) => record.map(escapeCsvCell).join(",")).join("\n");
}

export function normalizeDatasetName(name: string): string {
  const normalized = name
    .replace(/\.[^.]+$/, "")
    .replace(/[^A-Za-z0-9_]+/g, "_")
    .replace(/^_+|_+$/g, "")
    .toUpperCase();

  return normalized || "IMPORTED";
}

function detectDelimiter(text: string): string {
  const firstLine = text.split("\n")[0] ?? "";
  const candidates = [",", "\t", ";", "|"];
  return candidates
    .map((candidate) => ({
      delimiter: candidate,
      count: parseDelimitedRecords(firstLine, candidate)[0]?.length ?? 0,
    }))
    .sort((left, right) => right.count - left.count)[0]?.delimiter ?? ",";
}

function parseDelimitedRecords(text: string, delimiter: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let insideQuotes = false;

  for (let index = 0; index < text.length; index += 1) {
    const character = text[index];
    const nextCharacter = text[index + 1];

    if (character === '"') {
      if (insideQuotes && nextCharacter === '"') {
        cell += '"';
        index += 1;
      } else {
        insideQuotes = !insideQuotes;
      }
      continue;
    }

    if (!insideQuotes && character === delimiter) {
      row.push(cell);
      cell = "";
      continue;
    }

    if (!insideQuotes && character === "\n") {
      row.push(cell);
      rows.push(row);
      row = [];
      cell = "";
      continue;
    }

    cell += character;
  }

  row.push(cell);
  rows.push(row);

  return rows.filter((record) => record.some((value) => value.trim().length > 0));
}

function normalizeHeaders(headers: string[]): string[] {
  const seen = new Map<string, number>();
  return headers.map((header, index) => {
    const base =
      normalizeDatasetName(header.trim() || `VAR${index + 1}`).replace(/^\d/, "V$&") || `VAR${index + 1}`;
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    return count === 0 ? base : `${base}_${count + 1}`;
  });
}

function recordToRow(headers: string[], record: string[]): DataRow {
  return headers.reduce<DataRow>((row, header, index) => {
    row[header] = parseDataValue(record[index] ?? "");
    return row;
  }, {});
}

function parseDataValue(value: string): DataValue {
  const trimmed = value.trim();
  if (!trimmed) {
    return null;
  }
  if (/^(true|false)$/i.test(trimmed)) {
    return /^true$/i.test(trimmed);
  }
  if (/^-?(?:\d+|\d*\.\d+)(?:e[+-]?\d+)?$/i.test(trimmed)) {
    const numeric = Number(trimmed);
    if (Number.isFinite(numeric)) {
      return numeric;
    }
  }
  return trimmed;
}

function collectColumns(dataset: DatasetView): string[] {
  const columns = new Set<string>();
  for (const row of dataset.rows) {
    for (const column of Object.keys(row)) {
      columns.add(column);
    }
  }
  return [...columns].sort();
}

function formatDataValue(value: DataValue | undefined): string {
  if (value == null) {
    return "";
  }
  return String(value);
}

function escapeCsvCell(value: string): string {
  if (!/[",\n]/.test(value)) {
    return value;
  }
  return `"${value.replace(/"/g, '""')}"`;
}
