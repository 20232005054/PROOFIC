import type { DatasetView } from "./datasetView";
import { createDatasetRegistry } from "./datasetRegistry";

const ADEFF_SUBJECTS_PER_ARM = 60;

export const demoDatasets: Record<string, DatasetView> = {
  ADSL: {
    name: "ADSL",
    rows: buildAdslRows(),
  },
  ADEFF: {
    name: "ADEFF",
    rows: buildAdeffRows(),
  },
  ADAE: {
    name: "ADAE",
    rows: buildAdaeRows(),
  },
  ADCM: {
    name: "ADCM",
    rows: buildAdcmRows(),
  },
  ADDV: {
    name: "ADDV",
    rows: buildAddvRows(),
  },
  ADLB: {
    name: "ADLB",
    rows: buildAdlbRows(),
  },
  ADINFER: {
    name: "ADINFER",
    rows: buildAdinferRows(),
  },
  ADINFEROR: {
    name: "ADINFEROR",
    rows: buildAdinferOrRows(),
  },
  ADTUMOR: {
    name: "ADTUMOR",
    rows: buildAdtumorRows(),
  },
  ADSWIM: {
    name: "ADSWIM",
    rows: buildAdswimRows(),
  },
  ADTTE: {
    name: "ADTTE",
    rows: buildAdtteRows(),
  },
  ADPK: {
    name: "ADPK",
    rows: buildAdpkRows(),
  },
  ADPKBE: {
    name: "ADPKBE",
    rows: buildAdpkbeRows(),
  },
  ADEXRESP: {
    name: "ADEXRESP",
    rows: buildAdexrespRows(),
  },
  ADMETHOD: {
    name: "ADMETHOD",
    rows: buildAdmethodRows(),
  },
};

export function createDemoDatasetRegistry() {
  return createDatasetRegistry(demoDatasets);
}

function buildAdtumorRows(): DatasetView["rows"] {
  const subjects = tumorSubjects();
  const days = [0, 42, 84, 126, 168];
  const profileRows = subjects.flatMap((subject, subjectIndex) =>
    days.map((day, dayIndex) => {
      const fraction = dayIndex / (days.length - 1);
      const drift = ((subjectIndex % 4) - 1.5) * 2;
      const pchg = day === 0 ? 0 : round1(subject.pchg * fraction + drift * Math.sin(fraction * Math.PI));
      const responseCategory = tumorVisitResponseCategory(subject.bor, fraction, pchg);
      return {
        STUDYID: "DEMO-ONC-001",
        USUBJID: subject.id,
        TRT01A: subject.trt,
        EFFFL: "Y",
        REGION: oncologyRegion(subjectIndex),
        BSEV: oncologyBaselineSeverity(subjectIndex),
        PARAMCD: "TLPCHG",
        PARAM: "Percent change from baseline in target lesion sum",
        ADY: day,
        AVISIT: day === 0 ? "Baseline" : `Day ${day}`,
        AVISITN: dayIndex,
        PCHG: pchg,
        BOR: subject.bor,
        RESPCAT: responseCategory,
      };
    }),
  );
  const bestRows = subjects.map((subject, subjectIndex) => ({
    STUDYID: "DEMO-ONC-001",
    USUBJID: subject.id,
    TRT01A: subject.trt,
    EFFFL: "Y",
    REGION: oncologyRegion(subjectIndex),
    BSEV: oncologyBaselineSeverity(subjectIndex),
    PARAMCD: "BPC",
    PARAM: "Best percent change from baseline in target lesions",
    ADY: null,
    AVISIT: "Best overall",
    AVISITN: 999,
    PCHG: subject.pchg,
    BOR: subject.bor,
    RESPCAT: subject.bor,
  }));
  return [...profileRows, ...bestRows];
}

function tumorVisitResponseCategory(bor: string, fraction: number, pchg: number) {
  if (fraction === 0) {
    return "NE";
  }
  if (bor === "CR" && fraction >= 0.75) {
    return "CR";
  }
  if ((bor === "CR" || bor === "PR") && (fraction >= 0.5 || pchg <= -30)) {
    return "PR";
  }
  if (bor === "PD" && (fraction >= 0.75 || pchg >= 20)) {
    return "PD";
  }
  return "SD";
}

function buildAdswimRows(): DatasetView["rows"] {
  const subjects = tumorSubjects();
  return subjects.flatMap((subject, subjectIndex) => {
    const duration = 96 + (subjects.length - subjectIndex) * 18 + (subjectIndex % 3) * 12;
    const responseDay = subject.bor === "CR" ? 84 : subject.bor === "PR" ? 70 : subject.bor === "SD" ? 112 : null;
    const progressionDay = subject.bor === "PD" ? Math.max(56, duration - 18) : subjectIndex % 5 === 0 ? duration - 10 : null;
    const deathDay = subjectIndex === 15 ? duration : null;
    const ongoing = progressionDay == null && deathDay == null && subjectIndex % 2 === 0;
    const base = {
      STUDYID: "DEMO-ONC-001",
      USUBJID: subject.id,
      TRT01A: subject.trt,
      EFFFL: "Y",
      REGION: oncologyRegion(subjectIndex),
      BSEV: oncologyBaselineSeverity(subjectIndex),
      BOR: subject.bor,
    };
    return [
      {
        ...base,
        ASTDY: 1,
        AENDY: duration,
        EVENT: "Treatment",
        ONGOING: ongoing ? "Y" : "N",
      },
      ...(responseDay == null
        ? []
        : [
            {
              ...base,
              ASTDY: null,
              AENDY: responseDay,
              EVENT: "Response",
              ONGOING: "N",
            },
          ]),
      ...(progressionDay == null
        ? []
        : [
            {
              ...base,
              ASTDY: null,
              AENDY: progressionDay,
              EVENT: "Progression",
              ONGOING: "N",
            },
          ]),
      ...(deathDay == null
        ? []
        : [
            {
              ...base,
              ASTDY: null,
              AENDY: deathDay,
              EVENT: "Death",
              ONGOING: "N",
            },
          ]),
    ];
  });
}

function tumorSubjects() {
  return [
    tumorSubject("ONC01", "Drug A", -72, "CR"),
    tumorSubject("ONC02", "Drug A", -55, "PR"),
    tumorSubject("ONC03", "Drug A", -43, "PR"),
    tumorSubject("ONC04", "Drug A", -31, "PR"),
    tumorSubject("ONC05", "Drug A", -18, "SD"),
    tumorSubject("ONC06", "Drug A", -8, "SD"),
    tumorSubject("ONC07", "Drug A", 6, "SD"),
    tumorSubject("ONC08", "Drug A", 24, "PD"),
    tumorSubject("ONC09", "Drug B", -64, "PR"),
    tumorSubject("ONC10", "Drug B", -38, "PR"),
    tumorSubject("ONC11", "Drug B", -29, "SD"),
    tumorSubject("ONC12", "Drug B", -14, "SD"),
    tumorSubject("ONC13", "Drug B", -2, "SD"),
    tumorSubject("ONC14", "Drug B", 11, "SD"),
    tumorSubject("ONC15", "Drug B", 22, "PD"),
    tumorSubject("ONC16", "Drug B", 36, "PD"),
  ];
}

function tumorSubject(id: string, trt: string, pchg: number, bor: string) {
  return { id, trt, pchg, bor };
}

function oncologyRegion(index: number) {
  return ["North America", "Europe", "Asia", "Europe"][index % 4];
}

function oncologyBaselineSeverity(index: number) {
  return index % 3 === 0 ? "High" : index % 3 === 1 ? "Medium" : "Low";
}

function buildAdeffRows(): DatasetView["rows"] {
  const visits = [
    { avisit: "Baseline", avisitn: 0 },
    { avisit: "Week 4", avisitn: 4 },
    { avisit: "Week 8", avisitn: 8 },
    { avisit: "Week 12", avisitn: 12 },
    { avisit: "Week 16", avisitn: 16 },
  ];
  const subjects = buildAdeffSubjects();

  return subjects.flatMap((subject) =>
    visits.map((visit) => {
      const chg =
        visit.avisitn === 0
          ? 0
          : changeFromBaseline(subject.trt, visit.avisitn) +
            subject.offset +
            visitNoise(subject.subjectIndex, visit.avisitn, subject.treatmentIndex);
      const aval = round1(subject.base + chg);
      const orr = responseFlag(subject.id);
      return {
        STUDYID: "DEMO-001",
        USUBJID: subject.id,
        TRT01A: subject.trt,
        TRT01P: subject.trt,
        EFFFL: "Y",
        ITTFL: "Y",
        SEX: subject.sex,
        AGE: subject.age,
        REGION: subject.region,
        PARAMCD: "FEV1",
        PARAM: "Forced expiratory volume in 1 second",
        AVISIT: visit.avisit,
        AVISITN: visit.avisitn,
        BASE: subject.base,
        AVAL: aval,
        CHG: round1(chg),
        PCHG: round1((chg / subject.base) * 100),
        RESP: orr,
        ORR: orr,
        DCR: diseaseControlFlag(subject.id),
      };
    }),
  );
}

function buildAdeffSubjects() {
  return [
    ...buildAdeffTreatmentSubjects("P", "Placebo", 0),
    ...buildAdeffTreatmentSubjects("A", "Drug A", 1),
    ...buildAdeffTreatmentSubjects("B", "Drug B", 2),
  ];
}

function buildAdeffTreatmentSubjects(prefix: string, trt: string, treatmentIndex: number) {
  // ADEFF demo 需要支撑 AR(1) MMRM + LSMean contrast。样本量和个体差异不能太小，
  // 否则演示会被优化器收敛 warning 淹没，影响 DSL/执行链路调试。
  return Array.from({ length: ADEFF_SUBJECTS_PER_ARM }, (_, index) => {
    const subjectNumber = index + 1;
    const base =
      9 +
      ((index * 7 + treatmentIndex * 3) % 8) +
      treatmentIndex * 0.2 +
      ((((index + 1) * (treatmentIndex + 3)) % 17) - 8) * 0.04;
    const offset =
      ((index % 11) - 5) * 0.12 +
      treatmentIndex * 0.04 +
      (((index * 5 + treatmentIndex) % 13) - 6) * 0.025;
    const sex = index % 2 === 0 ? "Female" : "Male";
    const age = 42 + ((index * 5 + treatmentIndex * 4) % 25);
    const region = ["North America", "Europe", "Asia"][index % 3];
    return subject(
      `${prefix}${String(subjectNumber).padStart(2, "0")}`,
      trt,
      round1(base),
      round1(offset),
      sex,
      age,
      region,
      index,
      treatmentIndex,
    );
  });
}

function subject(
  id: string,
  trt: string,
  base: number,
  offset: number,
  sex: string,
  age: number,
  region: string,
  subjectIndex = 0,
  treatmentIndex = 0,
) {
  return { id, trt, base, offset, sex, age, region, subjectIndex, treatmentIndex };
}

function changeFromBaseline(treatment: string, visitNumber: number) {
  if (visitNumber === 0) {
    return 0;
  }

  const profiles: Record<string, Record<number, number>> = {
    Placebo: { 4: -0.6, 8: -1.1, 12: -1.4, 16: -1.2 },
    "Drug A": { 4: -1.8, 8: -3.6, 12: -5.1, 16: -5.7 },
    "Drug B": { 4: -1.2, 8: -2.4, 12: -3.4, 16: -4.0 },
  };

  return profiles[treatment]?.[visitNumber] ?? 0;
}

function visitNoise(subjectIndex: number, visitNumber: number, treatmentIndex = 0) {
  const wave = ((subjectIndex * 11 + visitNumber * 5 + treatmentIndex * 3) % 31) - 15;
  const drift = (((subjectIndex + 3) * visitNumber + treatmentIndex * 7) % 19) - 9;
  const pulse = (((subjectIndex + 5) * 13 + visitNumber) % 23) - 11;
  return round1(wave * 0.045 + drift * 0.035 + pulse * 0.025);
}

function responseFlag(subjectId: string) {
  const subjectNumber = subjectNumberFromId(subjectId);
  if (subjectId.startsWith("A")) {
    return subjectNumber % 5 !== 0 ? 1 : 0;
  }
  if (subjectId.startsWith("B")) {
    return subjectNumber % 3 === 0 || subjectNumber % 4 === 0 ? 1 : 0;
  }
  return subjectNumber % 6 === 0 ? 1 : 0;
}

function diseaseControlFlag(subjectId: string) {
  const subjectNumber = subjectNumberFromId(subjectId);
  if (subjectId.startsWith("A")) {
    return subjectNumber % 8 !== 0 ? 1 : 0;
  }
  if (subjectId.startsWith("B")) {
    return subjectNumber % 5 !== 0 ? 1 : 0;
  }
  return subjectNumber % 2 === 0 || subjectNumber % 5 === 0 ? 1 : 0;
}

function subjectNumberFromId(subjectId: string) {
  return Number(subjectId.slice(1)) || 0;
}

function round1(value: number) {
  return Math.round(value * 10) / 10;
}

function buildAdslRows(): DatasetView["rows"] {
  const subjects = [
    subject("P01", "Placebo", 10, 0.0, "Female", 46, "North America"),
    subject("P02", "Placebo", 12, -0.2, "Male", 52, "North America"),
    subject("P03", "Placebo", 13, 0.3, "Female", 58, "Europe"),
    subject("P04", "Placebo", 11, -0.1, "Male", 49, "Europe"),
    subject("P05", "Placebo", 14, 0.2, "Female", 61, "Asia"),
    subject("P06", "Placebo", 9, -0.3, "Male", 55, "Asia"),
    subject("A01", "Drug A", 10, -0.1, "Female", 44, "North America"),
    subject("A02", "Drug A", 12, -0.4, "Male", 51, "North America"),
    subject("A03", "Drug A", 14, 0.1, "Female", 57, "Europe"),
    subject("A04", "Drug A", 9, -0.2, "Male", 48, "Europe"),
    subject("A05", "Drug A", 13, 0.2, "Female", 60, "Asia"),
    subject("A06", "Drug A", 11, -0.3, "Male", 54, "Asia"),
    subject("B01", "Drug B", 10, 0.2, "Female", 45, "North America"),
    subject("B02", "Drug B", 12, -0.1, "Male", 50, "North America"),
    subject("B03", "Drug B", 13, 0.4, "Female", 56, "Europe"),
    subject("B04", "Drug B", 11, 0.0, "Male", 47, "Europe"),
    subject("B05", "Drug B", 15, -0.2, "Female", 62, "Asia"),
    subject("B06", "Drug B", 9, 0.1, "Male", 53, "Asia"),
  ];
  const races = ["White", "Black or African American", "Asian"];
  const discontinued = new Set(["P06", "A03", "B04"]);

  return subjects.map((subject, index) => ({
    STUDYID: "DEMO-001",
    USUBJID: subject.id,
    SUBJID: subject.id,
    TRT01A: subject.trt,
    TRT01P: subject.trt,
    SAFFL: "Y",
    EFFFL: "Y",
    ITTFL: "Y",
    SEX: subject.sex,
    AGE: subject.age,
    RACE: races[index % races.length],
    REGION: subject.region,
    SITEID: siteForSubject(subject.id),
    RANDDTC: isoStudyDate(1 + (index % 5)),
    TRTSDTC: isoStudyDate(3 + (index % 5)),
    EOSSTT: discontinued.has(subject.id) ? "DISCONTINUED" : "COMPLETED",
    EOSDTC: isoStudyDate(discontinued.has(subject.id) ? 78 + index : 112 + index),
    DCSREAS: discontinued.has(subject.id) ? discontinuationReason(subject.id) : "",
  }));
}

function buildAdmethodRows(): DatasetView["rows"] {
  const subjects = buildAdslRows().slice(0, 18);
  return subjects.map((subject, index) => {
    const trueValue = 92 + index * 2.4 + (index % 5) * 1.6;
    const methodA = round1(trueValue + methodError(index, 0));
    const methodB = round1(trueValue + 1.8 + methodError(index, 1) + (trueValue - 110) * 0.025);
    return {
      STUDYID: "DEMO-DX-001",
      USUBJID: subject.USUBJID,
      SUBJID: subject.SUBJID,
      TRT01A: subject.TRT01A,
      EFFFL: "Y",
      PARAMCD: "BIOMK",
      PARAM: "Diagnostic biomarker concentration",
      METHOD_A: methodA,
      METHOD_B: methodB,
      METHOD_A_LABEL: "Central laboratory",
      METHOD_B_LABEL: "Point-of-care device",
      UNIT: "ng/mL",
    };
  });
}

function methodError(index: number, methodIndex: number) {
  const pattern = [-2.4, -1.1, 0.6, 1.5, 2.2, -0.7, 0.9, -1.8, 1.2];
  return pattern[(index * 2 + methodIndex * 3) % pattern.length];
}

function siteForSubject(subjectId: string) {
  const numeric = Number(subjectId.slice(1));
  const sites = ["101", "201", "301"];
  return sites[(Number.isFinite(numeric) ? numeric - 1 : 0) % sites.length];
}

function discontinuationReason(subjectId: string) {
  return {
    P06: "Withdrawal by subject",
    A03: "Adverse event",
    B04: "Lost to follow-up",
  }[subjectId] ?? "";
}

function buildAdpkRows(): DatasetView["rows"] {
  const times = [0, 0.5, 1, 2, 4, 8, 12, 24];
  const subjects = [
    pkSubject("P01", "Placebo", 0.72, 0.02, "Female"),
    pkSubject("P02", "Placebo", 0.68, -0.01, "Male"),
    pkSubject("P03", "Placebo", 0.75, 0.01, "Female"),
    pkSubject("P04", "Placebo", 0.7, -0.02, "Male"),
    pkSubject("A01", "Drug A", 1.0, 0.04, "Female"),
    pkSubject("A02", "Drug A", 0.94, -0.03, "Male"),
    pkSubject("A03", "Drug A", 1.08, 0.02, "Female"),
    pkSubject("A04", "Drug A", 0.98, -0.01, "Male"),
    pkSubject("B01", "Drug B", 1.45, 0.05, "Female"),
    pkSubject("B02", "Drug B", 1.35, -0.04, "Male"),
    pkSubject("B03", "Drug B", 1.52, 0.03, "Female"),
    pkSubject("B04", "Drug B", 1.4, -0.02, "Male"),
  ];

  return subjects.flatMap((subject) =>
    times.map((time) => {
      const concentration =
        time === 0 ? 0 : pkConcentration(subject.trt, time) * subject.exposureScale + subject.offset;
      return {
        STUDYID: "DEMO-001",
        USUBJID: subject.id,
        TRT01A: subject.trt,
        TRT01P: subject.trt,
        PKFL: "Y",
        SEX: subject.sex,
        PARAMCD: "CONC",
        PARAM: "Plasma concentration",
        ANALYTE: "Demo compound",
        TIME: time,
        TPT: time === 0 ? "Pre-dose" : `${time} h`,
        TPTNUM: time,
        AVAL: round2(Math.max(0, concentration)),
        AVALU: "ng/mL",
      };
    }),
  );
}

function buildAdexrespRows(): DatasetView["rows"] {
  const trueE0 = -0.4;
  const trueEmax = -5.8;
  const trueEc50 = 45;
  const records = [
    exposureSubject("ER01", "Placebo", 0, 4, "Biomarker Low", 0.35),
    exposureSubject("ER02", "Placebo", 0, 7, "Biomarker High", -0.15),
    exposureSubject("ER03", "Placebo", 0, 11, "Biomarker Low", 0.1),
    exposureSubject("ER04", "Placebo", 0, 16, "Biomarker High", -0.25),
    exposureSubject("ER05", "Placebo", 0, 22, "Biomarker Low", 0.05),
    exposureSubject("ER06", "Placebo", 0, 29, "Biomarker High", -0.3),
    exposureSubject("ER07", "Placebo", 0, 36, "Biomarker Low", 0.2),
    exposureSubject("ER08", "Placebo", 0, 44, "Biomarker High", -0.05),
    exposureSubject("ER09", "Low Dose", 50, 18, "Biomarker Low", -0.2),
    exposureSubject("ER10", "Low Dose", 50, 25, "Biomarker High", 0.1),
    exposureSubject("ER11", "Low Dose", 50, 34, "Biomarker Low", -0.35),
    exposureSubject("ER12", "Low Dose", 50, 42, "Biomarker High", 0.15),
    exposureSubject("ER13", "Low Dose", 50, 51, "Biomarker Low", -0.1),
    exposureSubject("ER14", "Low Dose", 50, 60, "Biomarker High", 0.25),
    exposureSubject("ER15", "Low Dose", 50, 70, "Biomarker Low", -0.25),
    exposureSubject("ER16", "Low Dose", 50, 82, "Biomarker High", 0.05),
    exposureSubject("ER17", "High Dose", 100, 58, "Biomarker Low", -0.1),
    exposureSubject("ER18", "High Dose", 100, 70, "Biomarker High", -0.35),
    exposureSubject("ER19", "High Dose", 100, 84, "Biomarker Low", 0.2),
    exposureSubject("ER20", "High Dose", 100, 98, "Biomarker High", -0.25),
    exposureSubject("ER21", "High Dose", 100, 112, "Biomarker Low", 0.1),
    exposureSubject("ER22", "High Dose", 100, 128, "Biomarker High", -0.15),
    exposureSubject("ER23", "High Dose", 100, 146, "Biomarker Low", 0.25),
    exposureSubject("ER24", "High Dose", 100, 164, "Biomarker High", -0.05),
  ];

  return records.map((record, index) => {
    const meanChange = trueE0 + (trueEmax * record.exposure) / (trueEc50 + record.exposure);
    const biomarkerShift = record.biomarkerGroup === "Biomarker High" ? -0.45 : 0.25;
    return {
      STUDYID: "DEMO-ER-001",
      USUBJID: record.subject,
      TRT01A: record.doseGroup,
      TRT01P: record.doseGroup,
      EFFFL: "Y",
      PARAMCD: "ERCHG",
      PARAM: "Exposure-response change from baseline endpoint",
      DOSE: record.dose,
      DOSEU: "mg",
      DOSEGRP: record.doseGroup,
      BMRKGRP: record.biomarkerGroup,
      EXPOSURE: record.exposure,
      AUC: record.exposure,
      CMAX: round2(record.exposure / 8),
      CHG: round1(meanChange + biomarkerShift + record.offset + ((index % 3) - 1) * 0.18),
      TRUE_E0: trueE0,
      TRUE_EMAX: trueEmax,
      TRUE_EC50: trueEc50,
      EMAX_MODEL: "E0 + EMAX * EXPOSURE / (EC50 + EXPOSURE)",
    };
  });
}

function exposureSubject(
  subject: string,
  doseGroup: string,
  dose: number,
  exposure: number,
  biomarkerGroup: string,
  offset: number,
) {
  return { subject, doseGroup, dose, exposure, biomarkerGroup, offset };
}

function buildAdtteRows(): DatasetView["rows"] {
  const subjects = [
    tteSubject("P01", "Placebo", 3.2, 0, "Y"),
    tteSubject("P02", "Placebo", 5.5, 0, "Y"),
    tteSubject("P03", "Placebo", 7.0, 1, "Y"),
    tteSubject("P04", "Placebo", 8.4, 0, "Y"),
    tteSubject("P05", "Placebo", 10.0, 1, "Y"),
    tteSubject("P06", "Placebo", 11.5, 0, "Y"),
    tteSubject("P07", "Placebo", 13.2, 1, "Y"),
    tteSubject("P08", "Placebo", 14.0, 0, "Y"),
    tteSubject("A01", "Drug A", 6.8, 0, "Y"),
    tteSubject("A02", "Drug A", 9.5, 1, "Y"),
    tteSubject("A03", "Drug A", 11.0, 0, "Y"),
    tteSubject("A04", "Drug A", 12.2, 1, "Y"),
    tteSubject("A05", "Drug A", 14.5, 1, "Y"),
    tteSubject("A06", "Drug A", 16.0, 0, "Y"),
    tteSubject("A07", "Drug A", 18.0, 1, "Y"),
    tteSubject("A08", "Drug A", 20.0, 1, "Y"),
    tteSubject("B01", "Drug B", 5.2, 0, "Y"),
    tteSubject("B02", "Drug B", 8.0, 0, "Y"),
    tteSubject("B03", "Drug B", 10.5, 1, "Y"),
    tteSubject("B04", "Drug B", 12.8, 0, "Y"),
    tteSubject("B05", "Drug B", 14.0, 1, "Y"),
    tteSubject("B06", "Drug B", 15.5, 0, "Y"),
    tteSubject("B07", "Drug B", 17.0, 1, "Y"),
    tteSubject("B08", "Drug B", 19.0, 1, "Y"),
  ];

  return subjects.map((subject) => ({
    STUDYID: "DEMO-001",
    USUBJID: subject.id,
    TRT01A: subject.trt,
    TRT01P: subject.trt,
    SAFFL: subject.saffl,
    AGE: tteAge(subject.id),
    REGION: tteRegion(subject.id),
    SITEID: siteForSubject(subject.id),
    PARAMCD: "PFS",
    PARAM: "Progression-free survival",
    AVAL: subject.time,
    AVALU: "Month",
    CNSR: subject.cnsr,
    EVNTDESC: subject.cnsr === 0 ? "Event" : "Censored",
  }));
}

function tteSubject(id: string, trt: string, time: number, cnsr: 0 | 1, saffl: "Y" | "N") {
  return { id, trt, time, cnsr, saffl };
}

function tteAge(subjectId: string) {
  const numeric = Number(subjectId.slice(1));
  const base = subjectId.startsWith("P") ? 48 : subjectId.startsWith("A") ? 45 : 47;
  return base + (Number.isFinite(numeric) ? numeric : 0);
}

function tteRegion(subjectId: string) {
  const numeric = Number(subjectId.slice(1));
  const regions = ["North America", "Europe", "Asia", "Europe"];
  return regions[(Number.isFinite(numeric) ? numeric - 1 : 0) % regions.length];
}

function pkSubject(id: string, trt: string, exposureScale: number, offset: number, sex: string) {
  return { id, trt, exposureScale, offset, sex };
}

function pkConcentration(treatment: string, time: number) {
  if (time === 0) {
    return 0;
  }
  const doseScale = treatment === "Drug B" ? 1.35 : treatment === "Drug A" ? 1.0 : 0.55;
  const absorption = 1 - Math.exp(-1.15 * time);
  const elimination = Math.exp(-0.14 * time);
  return 120 * doseScale * absorption * elimination;
}

function round2(value: number) {
  return Math.round(value * 100) / 100;
}

function buildAdpkbeRows(): DatasetView["rows"] {
  const times = [0, 0.5, 1, 1.5, 2, 3, 4, 6, 8, 12, 24];
  const subjects = [
    beSubject("BE01", "TR", "Female", 0.98),
    beSubject("BE02", "TR", "Male", 1.07),
    beSubject("BE03", "TR", "Female", 0.92),
    beSubject("BE04", "TR", "Male", 1.12),
    beSubject("BE05", "RT", "Female", 1.03),
    beSubject("BE06", "RT", "Male", 0.96),
    beSubject("BE07", "RT", "Female", 1.08),
    beSubject("BE08", "RT", "Male", 0.9),
  ];

  return subjects.flatMap((subject) =>
    [1, 2].flatMap((period) => {
      const treatment = subject.sequence[period - 1] === "T" ? "Test" : "Reference";
      const doseScale = treatment === "Test" ? 1.08 : 1.0;
      return times.map((time) => {
        const concentration =
          time === 0 ? 0 : beConcentration(time) * doseScale * subject.exposureScale + periodCarryover(period);
        return {
          STUDYID: "BE-DEMO-001",
          USUBJID: subject.id,
          PKFL: "Y",
          SEX: subject.sex,
          TRTSEQ: subject.sequence,
          PERIOD: period,
          TRT01A: treatment,
          FORMULATION: treatment,
          PARAMCD: "CONC",
          PARAM: "Plasma concentration",
          ANALYTE: "Demo compound",
          TIME: time,
          TPT: time === 0 ? "Pre-dose" : `${time} h`,
          TPTNUM: time,
          AVAL: round2(Math.max(0, concentration)),
          AVALU: "ng/mL",
        };
      });
    }),
  );
}

function beSubject(id: string, sequence: "TR" | "RT", sex: string, exposureScale: number) {
  return { id, sequence, sex, exposureScale };
}

function beConcentration(time: number) {
  const absorption = 1 - Math.exp(-1.45 * time);
  const elimination = Math.exp(-0.18 * time);
  return 150 * absorption * elimination;
}

function periodCarryover(period: number) {
  return period === 1 ? 0 : 0.4;
}

function buildAdaeRows(): DatasetView["rows"] {
  const events: Array<{
    subject: string;
    treatment: string;
    bodySystem: string;
    term: string;
    reportedTerm: string;
    severity: "MILD" | "MODERATE" | "SEVERE";
    serious: "Y" | "N";
    related: "Y" | "N";
    day: number;
  }> = [
    ae("P01", "Placebo", "Respiratory disorders", "Cough", "Dry cough", "MILD", "N", "N", 12),
    ae("P02", "Placebo", "Respiratory disorders", "Cough", "Productive cough", "MODERATE", "N", "N", 18),
    ae("P03", "Placebo", "Respiratory disorders", "Dyspnea", "Shortness of breath", "MODERATE", "N", "N", 25),
    ae("P04", "Placebo", "Gastrointestinal disorders", "Nausea", "Nausea", "MILD", "N", "N", 9),
    ae("P05", "Placebo", "Gastrointestinal disorders", "Diarrhea", "Loose stools", "MILD", "N", "N", 31),
    ae("P06", "Placebo", "Respiratory disorders", "Cough", "Night cough", "MILD", "N", "N", 37),
    ae("P07", "Placebo", "Gastrointestinal disorders", "Nausea", "Nauseated", "MODERATE", "N", "N", 42),
    ae("P08", "Placebo", "Respiratory disorders", "Dyspnea", "Dyspnea on exertion", "SEVERE", "Y", "N", 48),
    ae("A01", "Drug A", "Respiratory disorders", "Cough", "Dry cough", "MILD", "N", "Y", 7),
    ae("A02", "Drug A", "Respiratory disorders", "Dyspnea", "Dyspnea", "MODERATE", "N", "Y", 19),
    ae("A03", "Drug A", "Respiratory disorders", "Dyspnea", "Worsening dyspnea", "SEVERE", "Y", "Y", 22),
    ae("A04", "Drug A", "Gastrointestinal disorders", "Nausea", "Nausea", "MODERATE", "N", "Y", 14),
    ae("A05", "Drug A", "Gastrointestinal disorders", "Nausea", "Vomiting sensation", "MILD", "N", "Y", 16),
    ae("A06", "Drug A", "Gastrointestinal disorders", "Diarrhea", "Diarrhea", "MODERATE", "N", "Y", 28),
    ae("A07", "Drug A", "Respiratory disorders", "Cough", "Cough", "MILD", "N", "N", 35),
    ae("A08", "Drug A", "Gastrointestinal disorders", "Diarrhea", "Severe diarrhea", "SEVERE", "Y", "Y", 43),
    ae("A09", "Drug A", "Respiratory disorders", "Dyspnea", "Breathlessness", "MODERATE", "N", "Y", 50),
    ae("B01", "Drug B", "Respiratory disorders", "Cough", "Dry cough", "MILD", "N", "Y", 11),
    ae("B02", "Drug B", "Respiratory disorders", "Cough", "Cough", "MODERATE", "N", "Y", 21),
    ae("B03", "Drug B", "Respiratory disorders", "Dyspnea", "Dyspnea", "MODERATE", "N", "N", 24),
    ae("B04", "Drug B", "Gastrointestinal disorders", "Nausea", "Nausea", "MILD", "N", "Y", 10),
    ae("B05", "Drug B", "Gastrointestinal disorders", "Diarrhea", "Diarrhea", "MODERATE", "N", "Y", 27),
    ae("B06", "Drug B", "Gastrointestinal disorders", "Diarrhea", "Watery diarrhea", "SEVERE", "Y", "Y", 34),
    ae("B07", "Drug B", "Respiratory disorders", "Cough", "Night cough", "MILD", "N", "Y", 39),
    ae("B08", "Drug B", "Gastrointestinal disorders", "Nausea", "Nauseated", "MODERATE", "N", "Y", 44),
    ae("B09", "Drug B", "Gastrointestinal disorders", "Diarrhea", "Diarrhea", "MODERATE", "N", "Y", 52),
  ];

  return events.map((event, index) => ({
      STUDYID: "DEMO-001",
      USUBJID: event.subject,
      AESEQ: index + 1,
      TRT01A: event.treatment,
      TRT01P: event.treatment,
      SAFFL: "Y",
      TRTEMFL: "Y",
      AEBODSYS: event.bodySystem,
      AETERM: event.reportedTerm,
      AEDECOD: event.term,
      AESEV: event.severity,
      AESEVN: severityOrder(event.severity),
      AETOXGR: toxicityGrade(event.severity),
      AESER: event.serious,
      RELGR1: event.related,
      ASTDY: event.day,
      AESTDY: event.day,
      AESTDTC: isoStudyDate(event.day),
      AEENDTC: isoStudyDate(event.day + 2),
  }));
}

function ae(
  subject: string,
  treatment: string,
  bodySystem: string,
  term: string,
  reportedTerm: string,
  severity: "MILD" | "MODERATE" | "SEVERE",
  serious: "Y" | "N",
  related: "Y" | "N",
  day: number,
) {
  return { subject, treatment, bodySystem, term, reportedTerm, severity, serious, related, day };
}

function severityOrder(severity: "MILD" | "MODERATE" | "SEVERE") {
  return { MILD: 1, MODERATE: 2, SEVERE: 3 }[severity];
}

function toxicityGrade(severity: "MILD" | "MODERATE" | "SEVERE") {
  return String(severityOrder(severity));
}

function isoStudyDate(studyDay: number) {
  return new Date(Date.UTC(2026, 0, studyDay)).toISOString().slice(0, 10);
}

function buildAdcmRows(): DatasetView["rows"] {
  const records = [
    cm("P01", "Placebo", "PARACETAMOL", "Headache prophylaxis", 6, 14),
    cm("P02", "Placebo", "SALBUTAMOL", "Rescue inhaler", 10, 40),
    cm("P04", "Placebo", "OMEPRAZOLE", "Gastroprotection", 1, 56),
    cm("A01", "Drug A", "PARACETAMOL", "Pain", 8, 10),
    cm("A02", "Drug A", "LORATADINE", "Seasonal allergy", 3, 25),
    cm("A05", "Drug A", "SALBUTAMOL", "Rescue inhaler", 16, 60),
    cm("B01", "Drug B", "IBUPROFEN", "Pain", 12, 18),
    cm("B03", "Drug B", "OMEPRAZOLE", "Gastroprotection", 5, 70),
    cm("B06", "Drug B", "SALBUTAMOL", "Rescue inhaler", 20, 72),
  ];

  return records.map((record, index) => ({
    STUDYID: "DEMO-001",
    USUBJID: record.subject,
    CMSEQ: index + 1,
    TRT01A: record.treatment,
    TRT01P: record.treatment,
    SAFFL: "Y",
    CMDECOD: record.medication,
    CMTRT: record.medication,
    CMINDC: record.indication,
    CMSTDTC: isoStudyDate(record.startDay),
    CMENDTC: isoStudyDate(record.endDay),
  }));
}

function cm(
  subject: string,
  treatment: string,
  medication: string,
  indication: string,
  startDay: number,
  endDay: number,
) {
  return { subject, treatment, medication, indication, startDay, endDay };
}

function buildAdlbRows(): DatasetView["rows"] {
  const subjects = [
    ["P01", "Placebo"],
    ["P03", "Placebo"],
    ["P06", "Placebo"],
    ["A01", "Drug A"],
    ["A03", "Drug A"],
    ["A06", "Drug A"],
    ["B01", "Drug B"],
    ["B04", "Drug B"],
    ["B06", "Drug B"],
  ] as const;
  const tests = [
    { param: "Alanine aminotransferase", paramcd: "ALT", unit: "U/L", base: 28, high: 55 },
    { param: "Aspartate aminotransferase", paramcd: "AST", unit: "U/L", base: 26, high: 50 },
    { param: "Hemoglobin", paramcd: "HGB", unit: "g/L", base: 138, low: 120 },
  ];
  const visits = [
    { avisit: "Baseline", avisitn: 0, day: 1 },
    { avisit: "Week 4", avisitn: 4, day: 29 },
    { avisit: "Week 12", avisitn: 12, day: 85 },
  ];

  return subjects.flatMap(([subject, treatment], subjectIndex) =>
    visits.flatMap((visit) =>
      tests.map((test, testIndex) => {
        const abnormalShift = labAbnormalShift(subjectIndex, visit.avisitn, testIndex);
        const aval = round1(test.base + abnormalShift);
        const anrind = labReferenceIndicator(aval, test.low, test.high);
        const lbtoxgr = labToxicityGrade(subjectIndex, visit.avisitn, testIndex, anrind);
        return {
          STUDYID: "DEMO-001",
          USUBJID: subject,
          TRT01A: treatment,
          TRT01P: treatment,
          SAFFL: "Y",
          PARAMCD: test.paramcd,
          PARAM: test.param,
          AVISIT: visit.avisit,
          AVISITN: visit.avisitn,
          ADT: isoStudyDate(visit.day),
          AVAL: aval,
          AVALU: test.unit,
          ANRIND: anrind,
          LBTOXGR: lbtoxgr,
        };
      }),
    ),
  );
}

function labToxicityGrade(subjectIndex: number, visitNumber: number, testIndex: number, indicator: string) {
  if (visitNumber === 0) {
    return subjectIndex % 4 === 0 ? 1 : 0;
  }
  if (indicator === "NORMAL") {
    return subjectIndex % 7 === 0 && testIndex === 0 ? 1 : 0;
  }
  const pattern = [1, 2, 1, 3, 2, 1, 4, 2, 3];
  return pattern[(subjectIndex + visitNumber + testIndex) % pattern.length];
}

function labAbnormalShift(subjectIndex: number, visitNumber: number, testIndex: number) {
  if (visitNumber === 0) {
    return subjectIndex % 3;
  }
  const pattern = [4, 12, -3, 18, 8, -25, 31, 5, -20];
  return pattern[(subjectIndex + testIndex + visitNumber) % pattern.length];
}

function labReferenceIndicator(value: number, low: number | undefined, high: number | undefined) {
  if (low != null && value < low) {
    return "LOW";
  }
  if (high != null && value > high) {
    return "HIGH";
  }
  return "NORMAL";
}

function buildAddvRows(): DatasetView["rows"] {
  const records = [
    dv("P03", "Placebo", "Missed Visit", "Visit window exceeded", 31),
    dv("P06", "Placebo", "Study Drug", "Dose interruption", 44),
    dv("A02", "Drug A", "Prohibited Medication", "Used prohibited medication", 23),
    dv("A05", "Drug A", "Procedure", "Spirometry not performed", 57),
    dv("B04", "Drug B", "Informed Consent", "Late re-consent", 16),
    dv("B06", "Drug B", "Study Drug", "Incorrect dose taken", 38),
  ];

  return records.map((record, index) => ({
    STUDYID: "DEMO-001",
    USUBJID: record.subject,
    DVSEQ: index + 1,
    TRT01A: record.treatment,
    TRT01P: record.treatment,
    SAFFL: "Y",
    DVTERM: record.term,
    DVDECOD: record.category,
    DVSTDTC: isoStudyDate(record.day),
  }));
}

function dv(subject: string, treatment: string, category: string, term: string, day: number) {
  return { subject, treatment, category, term, day };
}

function buildAdinferRows(): DatasetView["rows"] {
  return [
    inferenceRow(1, "Overall: Drug A vs Placebo", -3.72, -4.94, -2.5, "Overall"),
    inferenceRow(2, "Overall: Drug B vs Placebo", -2.21, -3.34, -1.08, "Overall"),
    inferenceRow(3, "Female: Drug A vs Placebo", -3.95, -5.46, -2.44, "Female"),
    inferenceRow(4, "Male: Drug A vs Placebo", -3.48, -5.02, -1.94, "Male"),
    inferenceRow(5, "Female: Drug B vs Placebo", -2.38, -3.83, -0.93, "Female"),
    inferenceRow(6, "Male: Drug B vs Placebo", -2.04, -3.52, -0.56, "Male"),
  ];
}

function buildAdinferOrRows(): DatasetView["rows"] {
  return [
    inferenceOrRow(1, "Overall: Drug A vs Placebo", 2.78, 1.42, 5.44, 0.0031, null, "Overall", "Overall", 180),
    inferenceOrRow(2, "Overall: Drug B vs Placebo", 1.64, 0.88, 3.06, 0.1218, null, "Overall", "Overall", 180),
    inferenceOrRow(3, "Female: Drug A vs Placebo", 3.35, 1.28, 8.76, 0.0142, 0.4821, "Sex", "Female", 92),
    inferenceOrRow(4, "Female: Drug B vs Placebo", 1.52, 0.61, 3.77, 0.3684, null, "Sex", "Female", 92),
    inferenceOrRow(5, "Male: Drug A vs Placebo", 2.31, 0.92, 5.81, 0.0731, null, "Sex", "Male", 88),
    inferenceOrRow(6, "Male: Drug B vs Placebo", 1.78, 0.74, 4.26, 0.1976, null, "Sex", "Male", 88),
    inferenceOrRow(7, "Age <65: Drug A vs Placebo", 3.92, 1.31, 11.71, 0.0147, 0.2196, "Age group", "Age <65", 112),
    inferenceOrRow(8, "Age <65: Drug B vs Placebo", 2.06, 0.76, 5.58, 0.1543, null, "Age group", "Age <65", 112),
    inferenceOrRow(9, "Age >=65: Drug A vs Placebo", 1.86, 0.62, 5.57, 0.2678, null, "Age group", "Age >=65", 68),
    inferenceOrRow(10, "Age >=65: Drug B vs Placebo", 1.24, 0.42, 3.66, 0.6949, null, "Age group", "Age >=65", 68),
  ];
}

function inferenceRow(
  order: number,
  comparisonId: string,
  estimate: number,
  ciLow: number,
  ciHigh: number,
  subgroup: string,
) {
  return {
    STUDYID: "DEMO-001",
    ANALYSIS: "Week 12 change from baseline",
    comparison_id: comparisonId,
    comparison_idN: order,
    subgroup,
    estimate,
    ci_low: ciLow,
    ci_high: ciHigh,
    metric_family: "inference",
  };
}

function inferenceOrRow(
  order: number,
  comparisonId: string,
  oddsRatio: number,
  ciLow: number,
  ciHigh: number,
  pValue: number,
  pInteraction: number | null,
  subgroupVar: string,
  subgroupLevel: string,
  n: number,
) {
  return {
    STUDYID: "DEMO-001",
    ANALYSIS: "Week 12 response subgroup odds ratio",
    comparison_id: comparisonId,
    comparison_idN: order,
    subgroup: subgroupLevel,
    subgroup_var: subgroupVar,
    subgroup_level: subgroupLevel,
    n,
    odds_ratio: oddsRatio,
    odds_ratio_ci_low: ciLow,
    odds_ratio_ci_high: ciHigh,
    p_value: pValue,
    p_interaction: pInteraction,
    metric_family: "inference",
  };
}
