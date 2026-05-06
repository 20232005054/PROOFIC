import { describe, expect, it } from "vitest";
import type { TablePatternRegistrySpec } from "../../shared/contracts/report";
import { appendTableBlock, updateTableBlockSource } from "./dslPatch";

describe("dslPatch", () => {
  it("inserts listing blocks with listing-specific DSL commands", () => {
    const source = appendTableBlock("", listingPattern("adverse_event_listing"), "lst-ae", "ADAE");

    expect(source).toContain("listing USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER");
    expect(source).toContain("  layout subject_event_listing");
    expect(source).toContain("  columns USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER");
    expect(source).toContain("  sort USUBJID+AESTDTC+AEDECOD");
    expect(source).not.toContain("  method ");
    expect(source).not.toContain("  report ");
  });

  it("updates existing blocks as listing blocks without leaving summary commands behind", () => {
    const source = `summary AVAL by TRT01A
  pattern treatment_summary
  use ADEFF
  method ttest.independent
  report n, mean_sd
end`;

    const next = updateTableBlockSource(source, {
      grammarKind: "listing",
      target: "AVAL",
      by: "TRT01A",
      pattern: "conmed_listing",
      dataset: "ADCM",
      layout: "subject_event_listing",
      method: "ttest.independent",
      reportItems: "n, mean_sd",
      listingColumns: "USUBJID+TRT01A+CMDECOD+CMSTDTC",
      listingSort: "USUBJID+CMSTDTC+CMDECOD",
      listingGroup: "TRT01A",
      listingMask: "CMINDC",
    });

    expect(next).toContain("listing USUBJID+TRT01A+CMDECOD+CMSTDTC");
    expect(next).toContain("  pattern conmed_listing");
    expect(next).toContain("  use ADCM");
    expect(next).toContain("  layout subject_event_listing");
    expect(next).toContain("  columns USUBJID+TRT01A+CMDECOD+CMSTDTC");
    expect(next).toContain("  sort USUBJID+CMSTDTC+CMDECOD");
    expect(next).toContain("  group TRT01A");
    expect(next).toContain("  mask CMINDC");
    expect(next).not.toContain("  method ");
    expect(next).not.toContain("  report ");
  });
});

function listingPattern(key: string): TablePatternRegistrySpec {
  return {
    key,
    label: "Listing",
    grammar_kind: "listing",
    clinical_domain: "safety",
    description: "Listing pattern",
    required_slots: [],
    optional_slots: [],
    dataset_expectations: [],
    default_report_items: [],
    default_projection_pattern: "subject_event_listing",
    compatible_projection_patterns: ["subject_event_listing"],
    validation_rules: {
      required_commands: [],
      requires_group_axis: false,
      forbids_method: true,
    },
    dsl_examples: [],
    template_affinity: "listing",
    maturity: "p0",
  };
}
