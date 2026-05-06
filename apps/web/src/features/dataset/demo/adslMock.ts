export type DemoDataset = {
  datasetName: string;
  csv: string;
  rowCount: number;
  columnCount: number;
};

const headers = [
  "STUDYID",
  "USUBJID",
  "SUBJID",
  "SITEID",
  "COUNTRY",
  "REGION",
  "TRT01A",
  "TRT01P",
  "ARM",
  "RANDSTR",
  "SAFFL",
  "ITTFL",
  "EFFFL",
  "PPSFL",
  "SCRNFL",
  "COMPLFL",
  "AGE",
  "AGEGR1",
  "SEX",
  "RACE",
  "ETHNIC",
  "WEIGHTBL",
  "HEIGHTBL",
  "BMIBL",
  "SBPBL",
  "DBPBL",
  "PULSEBL",
  "EGFRBL",
  "ALTBL",
  "ASTBL",
  "ALPBL",
  "BILBL",
  "HBA1CBL",
  "DIABDUR",
  "SMOKSTAT",
  "ALCOHOL",
  "AVISIT",
  "AVISITN",
  "BASEDT",
  "RANDDT",
  "EOSDT",
  "EOSSTT",
  "DISCONFL",
  "DCSREAS",
  "ANL01FL",
  "ANL02FL",
  "ORRFL",
  "DCRFL",
  "BOR",
] as const;

const countries = ["China", "Japan", "Korea", "USA", "Germany", "France"];
const regions = ["APAC", "APAC", "APAC", "NA", "EU", "EU"];
const treatments = ["Placebo", "Low Dose", "High Dose"];
const races = ["Asian", "White", "Black", "Other"];
const ethnicities = ["Not Hispanic or Latino", "Hispanic or Latino"];
const smoking = ["Never", "Former", "Current"];
const alcohol = ["None", "Occasional", "Regular"];
const discontinuationReasons = ["", "", "", "AE", "Withdrawal", "Lost to Follow-up"];

function pad(value: number, size: number) {
  return value.toString().padStart(size, "0");
}

function pick<T>(items: readonly T[], index: number): T {
  return items[index % items.length];
}

function numeric(base: number, offset: number, precision = 1) {
  return (base + offset).toFixed(precision);
}

export function createAdslMockDemo(rowCount = 320): DemoDataset {
  const rows = [headers.join(",")];

  for (let index = 0; index < rowCount; index += 1) {
    const subject = index + 1;
    const site = 100 + (index % 18);
    const country = pick(countries, index);
    const region = regions[countries.indexOf(country)];
    const treatment = pick(treatments, index);
    const age = 28 + (index % 43);
    const weight = 52 + (index % 35) + (index % 3) * 0.4;
    const height = 152 + (index % 26);
    const bmi = weight / ((height / 100) * (height / 100));
    const treatmentIndex = treatments.indexOf(treatment);
    const responseScore = (index * 7 + treatmentIndex * 11) % 100;
    const orrThreshold = treatment === "High Dose" ? 46 : treatment === "Low Dose" ? 34 : 24;
    const dcrThreshold = treatment === "High Dose" ? 74 : treatment === "Low Dose" ? 64 : 52;
    const isObjectiveResponder = responseScore < orrThreshold;
    const isDiseaseControl = responseScore < dcrThreshold;
    const bestOverallResponse = isObjectiveResponder
      ? responseScore % 3 === 0
        ? "CR"
        : "PR"
      : isDiseaseControl
        ? "SD"
        : "PD";

    const row = [
      "TOY-001",
      `TOY-001-${pad(subject, 4)}`,
      pad(subject, 4),
      `SITE-${site}`,
      country,
      region,
      treatment,
      treatment,
      treatment,
      `S${(index % 4) + 1}`,
      index % 17 === 0 ? "N" : "Y",
      "Y",
      index % 11 === 0 ? "N" : "Y",
      index % 13 === 0 ? "N" : "Y",
      index % 29 === 0 ? "Y" : "N",
      index % 9 === 0 ? "N" : "Y",
      age.toString(),
      age < 40 ? "<40" : age < 55 ? "40-54" : "55+",
      index % 2 === 0 ? "Male" : "Female",
      pick(races, index),
      pick(ethnicities, index),
      numeric(weight, 0, 1),
      numeric(height, 0, 1),
      bmi.toFixed(1),
      numeric(118, (index % 15) - 7, 0),
      numeric(74, (index % 9) - 4, 0),
      numeric(68, (index % 18) - 9, 0),
      numeric(92, (index % 30) - 10, 1),
      numeric(22, (index % 13) - 4, 1),
      numeric(24, (index % 15) - 5, 1),
      numeric(78, (index % 16) - 6, 1),
      numeric(12, (index % 7) - 2, 1),
      numeric(7.4, ((index % 14) - 6) * 0.15, 1),
      numeric(6, index % 15, 0),
      pick(smoking, index),
      pick(alcohol, index),
      index % 5 === 0 ? "Week 12" : "Baseline",
      index % 5 === 0 ? "12" : "0",
      `2024-01-${pad((index % 28) + 1, 2)}`,
      `2024-02-${pad((index % 28) + 1, 2)}`,
      `2024-06-${pad((index % 28) + 1, 2)}`,
      index % 7 === 0 ? "DISCONTINUED" : "COMPLETED",
      index % 7 === 0 ? "Y" : "N",
      pick(discontinuationReasons, index),
      index % 3 === 0 ? "N" : "Y",
      index % 4 === 0 ? "N" : "Y",
      isObjectiveResponder ? "Y" : "N",
      isDiseaseControl ? "Y" : "N",
      bestOverallResponse,
    ];

    rows.push(row.join(","));
  }

  return {
    datasetName: "ADSL",
    csv: rows.join("\n"),
    rowCount,
    columnCount: headers.length,
  };
}
