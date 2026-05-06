import type {
  DatasetProfile,
  LevelPathProfile,
  LevelProfile,
  VariableValueType,
  VariableProfileRole,
} from "../../shared/contracts/report";

export type { DatasetProfile };

export type DataValue = string | number | boolean | null;

export type DataRow = Record<string, DataValue>;

export type DatasetView = {
  name: string;
  rows: DataRow[];
};

export function profileDataset(dataset: DatasetView): DatasetProfile {
  const columns = collectColumns(dataset);

  return {
    dataset_name: dataset.name,
    variables: columns.map((name) => {
      const role = inferVariableRole(name, dataset);
      const levels = levelProfiles(dataset, name);
      return {
        name,
        label: commonVariableLabel(name),
        value_type: inferVariableValueType(dataset, name, role, levels),
        role,
        levels,
      };
    }),
    level_paths: levelPathProfiles(dataset, columns),
  };
}

function commonVariableLabel(name: string): string {
  const labels: Record<string, string> = {
    USUBJID: "Subject ID",
    SUBJID: "Subject",
    TRT01A: "Treatment",
    TRT01P: "Planned Treatment",
    SAFFL: "Safety Population",
    EFFFL: "Efficacy Population",
    ITTFL: "ITT Population",
    AGE: "Age",
    SEX: "Sex",
    RACE: "Race",
    REGION: "Region",
    SITEID: "Site",
    AEBODSYS: "System Organ Class",
    AEDECOD: "Preferred Term",
    AETERM: "Reported Term",
    AESTDTC: "Start Date",
    AEENDTC: "End Date",
    AESEV: "Severity",
    AESER: "Serious",
    CMDECOD: "Medication",
    CMINDC: "Indication",
    CMSTDTC: "Start Date",
    CMENDTC: "End Date",
    AVISIT: "Visit",
    PARAM: "Test",
    AVAL: "Result",
    AVALU: "Unit",
    ANRIND: "Reference Range",
    DVDECOD: "Deviation Category",
    DVTERM: "Deviation",
    DVSTDTC: "Deviation Date",
    EOSSTT: "Disposition Status",
    EOSDTC: "Disposition Date",
    DCSREAS: "Discontinuation Reason",
  };
  return labels[name] ?? name;
}

export function datasetColumns(dataset: DatasetView): string[] {
  return collectColumns(dataset);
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

function levelProfiles(dataset: DatasetView, variable: string): LevelProfile[] {
  if (isNumericVariable(dataset, variable)) {
    return [];
  }

  const orderVariable = `${variable}N`;
  const values = new Map<string, LevelProfile>();
  for (const row of dataset.rows) {
    const value = row[variable];
    if (value == null) {
      continue;
    }

    const key = String(value);
    const orderValue = row[orderVariable];
    const order =
      typeof orderValue === "number" && Number.isFinite(orderValue) ? orderValue : values.size;
    if (!values.has(key)) {
      values.set(key, {
        value: key,
        label: key,
        order,
      });
    } else {
      const existing = values.get(key);
      if (existing && order < existing.order) {
        values.set(key, { ...existing, order });
      }
    }
  }

  return [...values.values()].sort((left, right) => left.order - right.order || left.value.localeCompare(right.value));
}

function levelPathProfiles(dataset: DatasetView, columns: string[]): LevelPathProfile[] {
  return [
    ...collectLevelPaths(dataset, columns, ["AEBODSYS", "AEDECOD"]),
    ...collectLevelPaths(dataset, columns, ["EOSSTT", "DCSREAS"]),
  ];
}

function collectLevelPaths(
  dataset: DatasetView,
  columns: string[],
  variables: string[],
): LevelPathProfile[] {
  if (!variables.every((variable) => columns.includes(variable))) {
    return [];
  }

  const values = new Map<string, LevelPathProfile>();
  for (const row of dataset.rows) {
    const members = variables
      .map((variable) => {
        const value = String(row[variable] ?? "");
        return { variable, value, label: value };
      })
      .filter((member) => member.value.length > 0);
    if (members.length === 0) {
      continue;
    }

    const key = members.map((member) => `${member.variable}=${member.value}`).join("|");
    if (!values.has(key)) {
      values.set(key, {
        variables,
        members,
        order: values.size,
      });
    }
  }

  return [...values.values()];
}

function inferVariableRole(variable: string, dataset: DatasetView): VariableProfileRole {
  const normalized = variable.toUpperCase();
  if (normalized === "USUBJID" || normalized.endsWith("SUBJID")) {
    return "subject";
  }
  if (normalized === "TRT01A" || normalized.startsWith("TRT")) {
    return "treatment";
  }
  if (normalized.includes("VISIT")) {
    return "visit";
  }
  if (normalized.endsWith("FL")) {
    return "population";
  }
  if (isNumericVariable(dataset, variable)) {
    return "analysis";
  }
  return "custom";
}

function inferVariableValueType(
  dataset: DatasetView,
  variable: string,
  role: VariableProfileRole,
  levels: LevelProfile[],
): VariableValueType {
  if (role === "treatment" || role === "visit" || role === "population" || levels.length > 0) {
    return "categorical";
  }
  if (dataset.rows.some((row) => typeof row[variable] === "boolean")) {
    return "boolean";
  }
  if (isNumericVariable(dataset, variable)) {
    return "continuous";
  }
  return "unknown";
}

function isNumericVariable(dataset: DatasetView, variable: string): boolean {
  return dataset.rows.some((row) => {
    const value = row[variable];
    return typeof value === "number" && Number.isFinite(value);
  });
}

export function numericColumn(dataset: DatasetView, variable: string) {
  return dataset.rows
    .map((row) => row[variable])
    .filter((value): value is number => typeof value === "number" && Number.isFinite(value));
}

export function numericColumnByGroup(dataset: DatasetView, variable: string, groupVariable: string) {
  const groups = new Map<string, number[]>();

  for (const row of dataset.rows) {
    const value = row[variable];
    const group = row[groupVariable];
    if (typeof value !== "number" || !Number.isFinite(value) || group == null) {
      continue;
    }

    const key = String(group);
    groups.set(key, [...(groups.get(key) ?? []), value]);
  }

  return groups;
}

export function pairedNumericColumns(dataset: DatasetView, before: string, after: string) {
  const pairs = dataset.rows
    .map((row) => ({ before: row[before], after: row[after] }))
    .filter(
      (row): row is { before: number; after: number } =>
        typeof row.before === "number" &&
        Number.isFinite(row.before) &&
        typeof row.after === "number" &&
        Number.isFinite(row.after),
    );

  return {
    before: pairs.map((row) => row.before),
    after: pairs.map((row) => row.after),
  };
}
