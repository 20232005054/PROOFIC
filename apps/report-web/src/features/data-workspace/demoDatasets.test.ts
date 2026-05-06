import { describe, expect, it } from "vitest";
import { demoDatasets } from "./demoDatasets";
import { profileDataset } from "./datasetView";

describe("demoDatasets", () => {
  it("keeps ADSL useful for subject and disposition listings", () => {
    const adsl = demoDatasets.ADSL;
    const columns = new Set(adsl.rows.flatMap((row) => Object.keys(row)));
    const dispositions = new Set(adsl.rows.map((row) => row.EOSSTT));

    expect(adsl.rows.length).toBeGreaterThanOrEqual(18);
    expect(dispositions).toEqual(new Set(["COMPLETED", "DISCONTINUED"]));
    for (const column of [
      "USUBJID",
      "TRT01A",
      "SAFFL",
      "AGE",
      "SEX",
      "RACE",
      "REGION",
      "SITEID",
      "EOSSTT",
      "EOSDTC",
      "DCSREAS",
    ]) {
      expect(columns.has(column)).toBe(true);
    }
  });

  it("keeps ADEFF useful for longitudinal figure testing", () => {
    const adeff = demoDatasets.ADEFF;
    const visits = new Set(adeff.rows.map((row) => row.AVISIT));
    const treatments = new Set(adeff.rows.map((row) => row.TRT01A));
    const columns = new Set(adeff.rows.flatMap((row) => Object.keys(row)));

    expect(adeff.rows.length).toBeGreaterThanOrEqual(80);
    expect(visits).toEqual(new Set(["Baseline", "Week 4", "Week 8", "Week 12", "Week 16"]));
    expect(treatments).toEqual(new Set(["Placebo", "Drug A", "Drug B"]));
    for (const column of ["USUBJID", "TRT01A", "EFFFL", "AVISIT", "AVISITN", "PARAMCD", "AVAL", "CHG", "PCHG", "RESP", "ORR", "DCR"]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(new Set(adeff.rows.map((row) => row.RESP))).toEqual(new Set([0, 1]));
    expect(new Set(adeff.rows.map((row) => row.ORR))).toEqual(new Set([0, 1]));
    expect(new Set(adeff.rows.map((row) => row.DCR))).toEqual(new Set([0, 1]));
    expect(
      adeff.rows
        .filter((row) => row.AVISIT === "Baseline")
        .every((row) => row.AVAL === row.BASE && row.CHG === 0 && row.PCHG === 0),
    ).toBe(true);
  });

  it("orders AVISIT levels by AVISITN in dataset profile", () => {
    const profile = profileDataset(demoDatasets.ADEFF);
    const avisit = profile.variables.find((variable) => variable.name === "AVISIT");

    expect(avisit?.levels.map((level) => level.value)).toEqual([
      "Baseline",
      "Week 4",
      "Week 8",
      "Week 12",
      "Week 16",
    ]);
  });

  it("keeps ADTTE useful for survival model execution", () => {
    const adtte = demoDatasets.ADTTE;
    const columns = new Set(adtte.rows.flatMap((row) => Object.keys(row)));
    const treatments = new Set(adtte.rows.map((row) => row.TRT01A));
    const treatmentSitePairs = new Set(adtte.rows.map((row) => `${row.TRT01A}:${row.SITEID}`));

    expect(adtte.rows.length).toBeGreaterThanOrEqual(24);
    expect(treatments).toEqual(new Set(["Placebo", "Drug A", "Drug B"]));
    for (const column of ["USUBJID", "TRT01A", "SAFFL", "AGE", "REGION", "SITEID", "AVAL", "CNSR"]) {
      expect(columns.has(column)).toBe(true);
    }
    for (const treatment of treatments) {
      const sites = new Set(
        adtte.rows.filter((row) => row.TRT01A === treatment).map((row) => row.SITEID),
      );
      const regions = new Set(
        adtte.rows.filter((row) => row.TRT01A === treatment).map((row) => row.REGION),
      );
      expect(sites.size).toBeGreaterThanOrEqual(3);
      expect(regions.size).toBeGreaterThanOrEqual(3);
    }
    expect(treatmentSitePairs.size).toBe(9);
  });

  it("adds clinical variable labels to dataset profiles", () => {
    const profile = profileDataset(demoDatasets.ADAE);
    const labels = new Map(profile.variables.map((variable) => [variable.name, variable.label]));

    expect(labels.get("USUBJID")).toBe("Subject ID");
    expect(labels.get("AEDECOD")).toBe("Preferred Term");
    expect(labels.get("AESTDTC")).toBe("Start Date");
  });

  it("keeps ADSWIM as a swimmer-ready subject timeline table", () => {
    const adswim = demoDatasets.ADSWIM;
    const columns = new Set(adswim.rows.flatMap((row) => Object.keys(row)));
    const events = new Set(adswim.rows.map((row) => row.EVENT));

    expect(adswim.rows.length).toBeGreaterThanOrEqual(20);
    for (const column of ["USUBJID", "TRT01A", "EFFFL", "ASTDY", "AENDY", "EVENT", "BOR", "ONGOING"]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(events).toContain("Treatment");
    expect(events).toContain("Response");
  });

  it("keeps ADTUMOR useful for visit-wise categorical response figures", () => {
    const adtumor = demoDatasets.ADTUMOR;
    const columns = new Set(adtumor.rows.flatMap((row) => Object.keys(row)));
    const profileRows = adtumor.rows.filter((row) => row.PARAMCD === "TLPCHG");

    for (const column of ["USUBJID", "TRT01A", "EFFFL", "AVISIT", "AVISITN", "PARAMCD", "PCHG", "BOR", "RESPCAT"]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(new Set(profileRows.map((row) => row.AVISIT))).toEqual(
      new Set(["Baseline", "Day 42", "Day 84", "Day 126", "Day 168"]),
    );
    expect(new Set(profileRows.map((row) => row.RESPCAT))).toEqual(new Set(["NE", "SD", "PR", "PD", "CR"]));
  });

  it("keeps ADAE close to common safety summary inputs", () => {
    const adae = demoDatasets.ADAE;
    const columns = new Set(adae.rows.flatMap((row) => Object.keys(row)));
    const seriousEvents = adae.rows.filter((row) => row.AESER === "Y");
    const severeEvents = adae.rows.filter((row) => row.AESEV === "SEVERE");
    const profile = profileDataset(adae);

    for (const column of [
      "USUBJID",
      "TRT01A",
      "SAFFL",
      "TRTEMFL",
      "AEBODSYS",
      "AEDECOD",
      "AETERM",
      "AESEV",
      "AESEVN",
      "AETOXGR",
      "AESER",
      "RELGR1",
      "AESTDTC",
      "AEENDTC",
      "ASTDY",
    ]) {
      expect(columns.has(column)).toBe(true);
    }

    expect(seriousEvents.length).toBeGreaterThanOrEqual(3);
    expect(severeEvents.length).toBeGreaterThanOrEqual(3);
    expect(profile.level_paths?.map((path) => path.members.map((member) => member.value))).toContainEqual([
      "Respiratory disorders",
      "Cough",
    ]);
  });

  it("keeps ADCM useful for concomitant medication listings", () => {
    const adcm = demoDatasets.ADCM;
    const columns = new Set(adcm.rows.flatMap((row) => Object.keys(row)));

    expect(adcm.rows.length).toBeGreaterThanOrEqual(8);
    for (const column of ["USUBJID", "TRT01A", "SAFFL", "CMDECOD", "CMINDC", "CMSTDTC", "CMENDTC"]) {
      expect(columns.has(column)).toBe(true);
    }
  });

  it("keeps ADLB useful for abnormal lab listings", () => {
    const adlb = demoDatasets.ADLB;
    const columns = new Set(adlb.rows.flatMap((row) => Object.keys(row)));
    const abnormalRows = adlb.rows.filter((row) => row.ANRIND !== "NORMAL");

    expect(abnormalRows.length).toBeGreaterThanOrEqual(4);
    for (const column of ["USUBJID", "TRT01A", "SAFFL", "AVISIT", "AVISITN", "PARAM", "AVAL", "AVALU", "ANRIND"]) {
      expect(columns.has(column)).toBe(true);
    }
  });

  it("keeps ADDV useful for protocol deviation listings", () => {
    const addv = demoDatasets.ADDV;
    const columns = new Set(addv.rows.flatMap((row) => Object.keys(row)));

    expect(addv.rows.length).toBeGreaterThanOrEqual(6);
    for (const column of ["USUBJID", "TRT01A", "SAFFL", "DVDECOD", "DVTERM", "DVSTDTC"]) {
      expect(columns.has(column)).toBe(true);
    }
  });

  it("keeps ADINFER useful for forest plot fixture binding", () => {
    const adinfer = demoDatasets.ADINFER;
    const columns = new Set(adinfer.rows.flatMap((row) => Object.keys(row)));
    const profile = profileDataset(adinfer);
    const comparison = profile.variables.find((variable) => variable.name === "comparison_id");

    for (const column of ["comparison_id", "comparison_idN", "estimate", "ci_low", "ci_high", "subgroup"]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(adinfer.rows.length).toBeGreaterThanOrEqual(4);
    expect(comparison?.levels[0]?.value).toBe("Overall: Drug A vs Placebo");
  });

  it("keeps ADINFEROR useful for subgroup odds ratio forest plots", () => {
    const adinfer = demoDatasets.ADINFEROR;
    const columns = new Set(adinfer.rows.flatMap((row) => Object.keys(row)));
    const profile = profileDataset(adinfer);
    const comparison = profile.variables.find((variable) => variable.name === "comparison_id");

    for (const column of [
      "comparison_id",
      "comparison_idN",
      "odds_ratio",
      "odds_ratio_ci_low",
      "odds_ratio_ci_high",
      "p_value",
      "p_interaction",
      "subgroup",
      "subgroup_var",
      "subgroup_level",
      "n",
    ]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(adinfer.rows.length).toBeGreaterThanOrEqual(8);
    expect(comparison?.levels[0]?.value).toBe("Overall: Drug A vs Placebo");
  });

  it("keeps ADPK useful for numeric x concentration-time figures", () => {
    const adpk = demoDatasets.ADPK;
    const columns = new Set(adpk.rows.flatMap((row) => Object.keys(row)));
    const treatments = new Set(adpk.rows.map((row) => row.TRT01A));
    const times = new Set(adpk.rows.map((row) => row.TIME));
    const profile = profileDataset(adpk);
    const time = profile.variables.find((variable) => variable.name === "TIME");

    expect(adpk.rows.length).toBeGreaterThanOrEqual(90);
    expect(treatments).toEqual(new Set(["Placebo", "Drug A", "Drug B"]));
    expect(times).toEqual(new Set([0, 0.5, 1, 2, 4, 8, 12, 24]));
    for (const column of ["USUBJID", "TRT01A", "PKFL", "TIME", "TPT", "TPTNUM", "AVAL", "AVALU"]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(time?.role).toBe("analysis");
    expect(time?.levels).toEqual([]);
  });

  it("keeps ADPKBE useful for crossover subject-period PK profiles", () => {
    const adpkbe = demoDatasets.ADPKBE;
    const columns = new Set(adpkbe.rows.flatMap((row) => Object.keys(row)));
    const treatments = new Set(adpkbe.rows.map((row) => row.TRT01A));
    const periods = new Set(adpkbe.rows.map((row) => row.PERIOD));
    const profile = profileDataset(adpkbe);
    const time = profile.variables.find((variable) => variable.name === "TIME");
    const sequence = profile.variables.find((variable) => variable.name === "TRTSEQ");

    expect(adpkbe.rows.length).toBeGreaterThanOrEqual(170);
    expect(treatments).toEqual(new Set(["Test", "Reference"]));
    expect(periods).toEqual(new Set([1, 2]));
    for (const column of [
      "USUBJID",
      "TRTSEQ",
      "PERIOD",
      "TRT01A",
      "FORMULATION",
      "PKFL",
      "TIME",
      "AVAL",
      "AVALU",
    ]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(time?.role).toBe("analysis");
    expect(sequence?.levels.map((level) => level.value)).toEqual(["TR", "RT"]);
  });

  it("keeps ADEXRESP useful for exposure-response and future Emax demos", () => {
    const adexresp = demoDatasets.ADEXRESP;
    const columns = new Set(adexresp.rows.flatMap((row) => Object.keys(row)));
    const doses = new Set(adexresp.rows.map((row) => row.DOSEGRP));
    const biomarkerGroups = new Set(adexresp.rows.map((row) => row.BMRKGRP));
    const profile = profileDataset(adexresp);
    const exposure = profile.variables.find((variable) => variable.name === "EXPOSURE");

    expect(adexresp.rows.length).toBeGreaterThanOrEqual(20);
    expect(doses).toEqual(new Set(["Placebo", "Low Dose", "High Dose"]));
    expect(biomarkerGroups).toEqual(new Set(["Biomarker Low", "Biomarker High"]));
    for (const column of [
      "USUBJID",
      "DOSE",
      "DOSEGRP",
      "BMRKGRP",
      "EXPOSURE",
      "AUC",
      "CMAX",
      "CHG",
      "TRUE_E0",
      "TRUE_EMAX",
      "TRUE_EC50",
      "EMAX_MODEL",
    ]) {
      expect(columns.has(column)).toBe(true);
    }
    expect(exposure?.role).toBe("analysis");
  });
});
