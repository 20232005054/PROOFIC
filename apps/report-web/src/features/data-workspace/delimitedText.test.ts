import { describe, expect, it } from "vitest";
import { datasetToCsv, parseDelimitedDataset } from "./delimitedText";

describe("delimitedText dataset parsing", () => {
  it("parses CSV values into a DatasetView", () => {
    const result = parseDelimitedDataset(
      'USUBJID,AGE,TRT01A,NOTE\nSUBJ-001,64,Drug A,"quoted, value"\nSUBJ-002,,Placebo,\n',
      "adsl.csv",
    );

    expect(result.dataset).toEqual({
      name: "ADSL",
      rows: [
        {
          USUBJID: "SUBJ-001",
          AGE: 64,
          TRT01A: "Drug A",
          NOTE: "quoted, value",
        },
        {
          USUBJID: "SUBJ-002",
          AGE: null,
          TRT01A: "Placebo",
          NOTE: null,
        },
      ],
    });
  });

  it("exports DatasetView rows as escaped CSV", () => {
    const csv = datasetToCsv({
      name: "ADSL",
      rows: [
        {
          USUBJID: "SUBJ-001",
          NOTE: "quoted, value",
        },
      ],
    });

    expect(csv).toBe('NOTE,USUBJID\n"quoted, value",SUBJ-001');
  });
});
