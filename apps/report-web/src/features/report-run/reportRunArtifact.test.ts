import { describe, expect, it } from "vitest";
import type { CompiledBlock } from "../../shared/contracts/report";
import { createDemoDatasetRegistry } from "../data-workspace/demoDatasets";
import type { PluginExecutionOutcome } from "../plugin-loader/executors/loadPluginExecutor";
import { buildReportRunArtifact } from "./reportRunArtifact";

describe("buildReportRunArtifact", () => {
  it("wraps compile and execution output into the Clarion input contract", async () => {
    const reportRun = await buildReportRunArtifact({
      source: "# Empty Report\n",
      compileResponse: { diagnostics: [], blocks: [] },
      executionOutcomes: [],
      datasetRegistry: createDemoDatasetRegistry(),
    });

    expect(reportRun).toMatchObject({
      contract_version: "report_run.v1",
      compile: {
        contract_version: "report_compile.v1",
        compile_response: { diagnostics: [], blocks: [] },
      },
      execution: {
        status: "completed",
        outcomes: [],
      },
      dataset_snapshot: {
        contract_version: "report_dataset_snapshot.v1",
        datasets: expect.arrayContaining([
          expect.objectContaining({
            dataset_name: "ADEFF",
            row_count: 900,
            variable_count: 20,
          }),
          expect.objectContaining({
            dataset_name: "ADPK",
            row_count: 96,
            variable_count: 14,
          }),
        ]),
        profiles: expect.arrayContaining([
          expect.objectContaining({
            dataset_name: "ADEFF",
            variables: expect.arrayContaining([
              expect.objectContaining({
                name: "TRT01A",
                role: "treatment",
                levels: expect.arrayContaining([
                  expect.objectContaining({ value: "Placebo", order: expect.any(Number) }),
                  expect.objectContaining({ value: "Drug A", order: expect.any(Number) }),
                  expect.objectContaining({ value: "Drug B", order: expect.any(Number) }),
                ]),
              }),
              expect.objectContaining({
                name: "AVISIT",
                role: "visit",
                levels: expect.arrayContaining([
                  expect.objectContaining({ value: "Baseline", order: 0 }),
                  expect.objectContaining({ value: "Week 16", order: 16 }),
                ]),
              }),
            ]),
          }),
          expect.objectContaining({
            dataset_name: "ADPK",
            variables: expect.arrayContaining([
              expect.objectContaining({
                name: "TIME",
                role: "analysis",
                levels: [],
              }),
            ]),
          }),
        ]),
      },
      artifacts: {
        sections: [
          {
            heading: "Empty Report",
            artifacts: [],
          },
        ],
      },
      diagnostics: [],
      anchors: null,
      provenance: null,
      review_state: null,
    });
    expect(reportRun.source_snapshot.source_hash).toMatch(/^[0-9a-f]{8}$/);
  });

  it("attaches block spans to execution diagnostics so Clarion can locate them", async () => {
    const source = "# Safety\n\n```tableout id=tbl-mmrm\nmodel AVAL by TRT01A\n```\n";
    const block: CompiledBlock = {
      kind: "unsupported",
      block: {
        block_id: "tbl-mmrm",
        engine: "table_out",
        info: "tableout id=tbl-mmrm",
        source: "model AVAL by TRT01A",
        span: {
          start: 10,
          end: 58,
          line: 3,
          column: 1,
        },
        generated_id: false,
      },
    };
    const outcome: PluginExecutionOutcome = {
      block_id: "tbl-mmrm",
      node: {
        node_id: "tbl-mmrm:mmrm.fit",
        method_key: "mmrm.fit",
        scope: "table",
        loading: {
          runtime_kind: "wasm_package",
          preferred_location: "browser_wasm",
        },
        input_roles: [],
        output_fields: [],
      },
      status: "executed",
      bundle: {
        plugin_key: "mmrm.fit",
        atoms: [],
        diagnostics: [
          {
            severity: "warning",
            code: "stats.mmrm.warning",
            message: "MMRM optimizer stopped before reaching the convergence threshold.",
          },
        ],
      },
    };

    const reportRun = await buildReportRunArtifact({
      source,
      compileResponse: { diagnostics: [], blocks: [block] },
      executionOutcomes: [outcome],
      datasetRegistry: createDemoDatasetRegistry(),
    });

    expect(reportRun.diagnostics).toEqual([
      expect.objectContaining({
        code: "stats.mmrm.warning",
        span: block.block.span,
      }),
    ]);
  });

  it("keeps routine survival info out of the global diagnostics stream", async () => {
    const source = "# Survival\n\n```tableout id=tbl-surv\ncontrast AVAL by TRT01A\n```\n";
    const block: CompiledBlock = {
      kind: "unsupported",
      block: {
        block_id: "tbl-surv",
        engine: "table_out",
        info: "tableout id=tbl-surv",
        source: "contrast AVAL by TRT01A",
        span: {
          start: 12,
          end: 72,
          line: 3,
          column: 1,
        },
        generated_id: false,
      },
    };
    const outcome: PluginExecutionOutcome = {
      block_id: "tbl-surv",
      node: {
        node_id: "tbl-surv:survival.logrank",
        method_key: "survival.logrank",
        scope: "table",
        loading: {
          runtime_kind: "wasm_package",
          preferred_location: "browser_wasm",
        },
        input_roles: [],
        output_fields: [],
      },
      status: "executed",
      bundle: {
        plugin_key: "survival.logrank",
        atoms: [],
        diagnostics: [
          {
            severity: "info",
            code: "stats.survival.logrank_preflight",
            message: "Log-rank preflight: total observations=24, complete observations=24, excluded observations=0.",
          },
          {
            severity: "warning",
            code: "stats.survival.logrank_ineffective_strata",
            message: "Stratified log-rank has 1/3 ineffective strata.",
          },
        ],
      },
    };

    const reportRun = await buildReportRunArtifact({
      source,
      compileResponse: { diagnostics: [], blocks: [block] },
      executionOutcomes: [outcome],
      datasetRegistry: createDemoDatasetRegistry(),
    });

    expect(reportRun.diagnostics.map((diagnostic) => diagnostic.code)).toEqual([
      "stats.survival.logrank_ineffective_strata",
    ]);
  });
});
