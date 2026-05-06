import { describe, expect, it } from "vitest";

import { buildExecutionRequestFromDataset } from "./buildExecutionRequest";
import { createDatasetRegistry } from "./datasetRegistry";
import { createDemoDatasetRegistry } from "./demoDatasets";
import type { CompiledBlock, ExecutionNode } from "../../shared/contracts/report";

describe("buildExecutionRequestFromDataset", () => {
  it("applies figure population and filters to summary requests", () => {
    const registry = createDemoDatasetRegistry();
    const node = figureSummaryNode();
    const result = buildExecutionRequestFromDataset(node, boxJitterFigureBlock(), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as {
      observations: Array<{ value: number; dimensions: Array<{ key: string; value: string }> }>;
    };
    const drugAValues = request.observations
      .filter((observation) =>
        observation.dimensions.some((dimension) => dimension.key === "TRT01A" && dimension.value === "Drug A"),
      )
      .map((observation) => observation.value);

    expect(request.observations).toHaveLength(180);
    expect(drugAValues).toHaveLength(60);
    expect(Math.min(...drugAValues)).toBeLessThan(-5);
    expect(mean(drugAValues)).toBeLessThan(-4);
  });

  it("builds adjusted group mean requests for estimate CI figures", () => {
    const registry = createDemoDatasetRegistry();
    const node = figureModelNode();
    const result = buildExecutionRequestFromDataset(node, adjustedMeanFigureBlock(), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as {
      observations: Array<{ response: number | null; predictors: Array<number | null> }>;
      result_contract: {
        metrics: string[];
        lsmeans: Array<{
          lsmean_id: string;
          dimensions: Array<{ key: string; value: string }>;
          at: Array<{ variable: string; value: string }>;
          covariate_at: Array<{ variable: string; strategy: string; value?: string | null; source?: string | null }>;
          design_row: number[];
          provenance_refs?: string[];
          design_row_provenance?: {
            provenance_id: string;
            row_kind: string;
            terms: string[];
          };
        }>;
      };
    };

    expect(request.observations).toHaveLength(180);
    expect(request.result_contract.metrics).toEqual(["estimate", "ci95"]);
    expect(request.result_contract.lsmeans.map((request) => request.lsmean_id)).toEqual([
      "TRT01A=Placebo",
      "TRT01A=Drug A",
      "TRT01A=Drug B",
    ]);
    expect(request.result_contract.lsmeans[1].dimensions).toEqual([{ key: "TRT01A", value: "Drug A" }]);
    expect(request.result_contract.lsmeans[1].at).toEqual([{ variable: "TRT01A", value: "Drug A" }]);
    expect(request.result_contract.lsmeans[1].covariate_at).toEqual([
      { variable: "BASE", strategy: "mean", value: expect.any(String), source: "execution_resolved" },
    ]);
    expect(request.result_contract.lsmeans[1].provenance_refs).toEqual(["design_row:TRT01A=Drug A"]);
    expect(request.result_contract.lsmeans[1].design_row_provenance?.row_kind).toBe("lsmean");
    expect(request.result_contract.lsmeans[1].design_row_provenance?.terms).toEqual(["BASE", "TRT01A=Drug A", "TRT01A=Drug B"]);
    expect(request.result_contract.lsmeans[1].design_row[0]).toBe(1);
    const meanBase =
      request.observations
        .map((observation) => observation.predictors[0])
        .filter((value): value is number => value != null)
        .reduce((sum, value) => sum + value, 0) / request.observations.length;
    expect(request.result_contract.lsmeans[1].design_row[1]).toBeCloseTo(meanBase);
    expect(request.result_contract.lsmeans[1].design_row.slice(2)).toEqual([1, 0]);
  });

  it("uses paired contract dimensions and filters for wide paired t-test requests", () => {
    const registry = createDemoDatasetRegistry();
    const node = pairedNode("Drug A");
    const result = buildExecutionRequestFromDataset(node, pairedBlock(node), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as { before: number[]; after: number[] };
    expect(request.before).toHaveLength(60);
    expect(request.after).toHaveLength(60);
    expect(request.before.every((value) => value > 8)).toBe(true);
    expect(mean(request.after)).toBeLessThan(mean(request.before));
  });

  it("pivots long-format paired contract by subject and within level", () => {
    const registry = createDemoDatasetRegistry();
    const node = pairedLongNode("Drug A");
    const result = buildExecutionRequestFromDataset(node, pairedBlock(node), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as { before: number[]; after: number[] };
    expect(request.before).toHaveLength(60);
    expect(request.after).toHaveLength(60);
    expect(request.before.every((value) => value > 8)).toBe(true);
    expect(mean(request.after)).toBeLessThan(mean(request.before));
  });

  it("builds paired summary observations for complete-pair change rows", () => {
    const registry = createDemoDatasetRegistry();
    const node = pairedSummaryNode("Drug A", "change");
    const result = buildExecutionRequestFromDataset(node, pairedBlock(node), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as {
      observations: Array<{ value: number; dimensions: Array<{ key: string; value: string }> }>;
    };
    expect(request.observations).toHaveLength(60);
    expect(mean(request.observations.map((observation) => observation.value))).toBeLessThan(-4);
    expect(request.observations[0].dimensions).toEqual([
      { key: "TRT01A", value: "Drug A" },
      { key: "paired_measure", value: "change" },
    ]);
  });

  it("builds paired audit observations from subject-level completeness", () => {
    const registry = createDatasetRegistry({
      ADEFF: {
        name: "ADEFF",
        rows: [
          { USUBJID: "S1", TRT01A: "Drug A", AVISIT: "Baseline", AVAL: 10 },
          { USUBJID: "S1", TRT01A: "Drug A", AVISIT: "Week 12", AVAL: 7 },
          { USUBJID: "S2", TRT01A: "Drug A", AVISIT: "Baseline", AVAL: 11 },
          { USUBJID: "S3", TRT01A: "Drug A", AVISIT: "Week 12", AVAL: 8 },
          { USUBJID: "S4", TRT01A: "Drug A", AVISIT: "Baseline", AVAL: null },
        ],
      },
    });
    const expectedCounts = {
      n_before: 2,
      n_after: 2,
      n_pairs: 1,
      n_incomplete: 2,
    };

    for (const [measure, expectedCount] of Object.entries(expectedCounts)) {
      const node = pairedSummaryNode("Drug A", measure);
      const result = buildExecutionRequestFromDataset(node, pairedBlock(node), registry);

      expect(result.status).toBe("ready");
      if (result.status !== "ready") {
        return;
      }

      const request = result.request as {
        observations: Array<{ value: number; dimensions: Array<{ key: string; value: string }> }>;
      };
      expect(request.observations).toHaveLength(expectedCount);
      expect(request.observations.every((observation) => observation.value === 1)).toBe(true);
      expect(request.observations[0]?.dimensions).toEqual([
        { key: "TRT01A", value: "Drug A" },
        { key: "paired_measure", value: measure },
      ]);
    }
  });

  it("builds paired summary observations for N pairs columns", () => {
    const registry = createDemoDatasetRegistry();
    const node = pairedSummaryNode("Drug A", "n_pairs");
    const result = buildExecutionRequestFromDataset(node, pairedBlock(node), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as {
      observations: Array<{ value: number; dimensions: Array<{ key: string; value: string }> }>;
    };
    expect(request.observations).toHaveLength(60);
    expect(request.observations[0].dimensions).toEqual([
      { key: "TRT01A", value: "Drug A" },
      { key: "paired_measure", value: "n_pairs" },
    ]);
  });

  it("uses explicit binary success values instead of hard-coded response labels", () => {
    const registry = createDemoDatasetRegistry();
    const node = binaryBorNode();
    const result = buildExecutionRequestFromDataset(node, binaryBorBlock(node), registry);

    expect(result.status).toBe("ready");
    if (result.status !== "ready") {
      return;
    }

    const request = result.request as {
      reference_success: number;
      reference_total: number;
      comparator_success: number;
      comparator_total: number;
      effect?: string;
      ci_method?: string;
      test_method?: string;
      group_ci_method?: string;
      strata?: Array<{
        stratum_id: string;
        levels: Array<{ variable: string; value: string }>;
        reference_total: number;
        comparator_total: number;
      }>;
    };
    expect(request.reference_success).toBe(2);
    expect(request.reference_total).toBe(8);
    expect(request.comparator_success).toBe(4);
    expect(request.comparator_total).toBe(8);
    expect(request.effect).toBe("risk_difference");
    expect(request.ci_method).toBe("newcombe");
    expect(request.test_method).toBe("fisher");
    expect(request.group_ci_method).toBe("Wilson");
    expect(request.strata?.length).toBeGreaterThan(1);
    expect(request.strata?.[0].levels.map((level) => level.variable)).toEqual(["REGION", "BSEV"]);
  });
});

function mean(values: number[]) {
  return values.reduce((sum, value) => sum + value, 0) / values.length;
}

function pairedNode(treatment: string): ExecutionNode {
  return {
    node_id: `statement_0_target_AVAL_ttest_paired_TRT01A_${treatment.replace(/\s+/g, "_")}`,
    method_key: "ttest.paired",
    scope: "table",
    loading: {
      runtime_kind: "wasm_package",
      preferred_location: "browser_wasm",
      package: "stats-hypothesis-tests",
      export_name: "execute_method_json",
    },
    input_roles: ["analysis_dataset"],
    output_fields: ["estimate", "ci90", "p_value"],
    result_contract: {
      semantic_unit_id: "statement:0:target:AVAL",
      metrics: ["estimate", "ci90", "p_value"],
      ci_level: "0.900000",
      paired: {
        subject_variable: "USUBJID",
        value_mode: "wide",
        before_variable: "BASE",
        after_variable: "AVAL",
        difference_direction: "after_minus_before",
        missing_pair_strategy: "complete_pairs",
      },
      dimensions: [{ key: "TRT01A", value: treatment }],
      filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
    },
  };
}

function pairedLongNode(treatment: string): ExecutionNode {
  return {
    ...pairedNode(treatment),
    node_id: `statement_0_target_AVAL_ttest_paired_long_TRT01A_${treatment.replace(/\s+/g, "_")}`,
    result_contract: {
      semantic_unit_id: "statement:0:target:AVAL",
      metrics: ["estimate", "ci95", "p_value"],
      ci_level: "0.950000",
      paired: {
        subject_variable: "USUBJID",
        value_mode: "long",
        value_variable: "AVAL",
        within_variable: "AVISIT",
        reference: "Baseline",
        comparator: "Week 12",
        difference_direction: "after_minus_before",
        missing_pair_strategy: "complete_pairs",
      },
      dimensions: [{ key: "TRT01A", value: treatment }],
      filters: [],
    },
  };
}

function pairedSummaryNode(treatment: string, measure: string): ExecutionNode {
  return {
    ...pairedLongNode(treatment),
    node_id: `statement_0_target_AVAL_summary_mean_TRT01A_${treatment.replace(/\s+/g, "_")}_${measure}`,
    method_key: "summary.mean",
    loading: {
      runtime_kind: "wasm_package",
      preferred_location: "browser_wasm",
      package: "stats-summary",
      export_name: "execute_method_json",
    },
    output_fields: ["n", "mean_sd"],
    result_contract: {
      semantic_unit_id: "statement:0:target:AVAL",
      metrics: ["n", "mean_sd"],
      paired: {
        subject_variable: "USUBJID",
        value_mode: "long",
        value_variable: "AVAL",
        within_variable: "AVISIT",
        reference: "Baseline",
        comparator: "Week 12",
        difference_direction: "after_minus_before",
        missing_pair_strategy: "complete_pairs",
      },
      dimensions: [
        { key: "TRT01A", value: treatment },
        { key: "paired_measure", value: measure },
      ],
      filters: [],
    },
  };
}

function pairedBlock(node: ExecutionNode): CompiledBlock {
  return {
    kind: "table",
    block: {
      block_id: "tbl-paired-week12-wide",
      engine: "table_out",
      info: "{tableout #tbl-paired-week12-wide}",
      source: "",
      span: { start: 0, end: 0, line: 1, column: 1 },
      generated_id: false,
    },
    result: {
      canonical: {
        table_id: "tbl-paired-week12-wide",
        version: "canonical_table.v1",
        dataset: "ADEFF",
        population: "EFFFL",
        semantic: {
          grammar_kind: "contrast",
          semantic_units: [
            {
              semantic_unit_id: "statement:0:target:AVAL",
              label: "AVAL",
              analysis_variable: "AVAL",
              source_statement_index: 0,
            },
          ],
          analysis_variables: [{ name: "AVAL", role: "analysis", source_statement_index: 0 }],
          grouping_dimensions: [{ variable: "TRT01A", role: "treatment", source_statement_index: 0 }],
          filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
          comparison_units: [],
        },
        projection: {
          row_axes: [],
          column_axes: [],
          metric_bundles: [],
          cell_slots: [],
        },
        execution_plan: {
          nodes: [node],
        },
        provenance: {
          source_refs: [],
        },
      },
      document: {
        block_id: "tbl-paired-week12-wide",
        source: "",
        pattern: "paired_within_wide_table",
        dataset: "ADEFF",
        population: "EFFFL",
        filters: [],
        safety_overview_rules: [],
        visit: null,
        event: null,
        layout: null,
        row_header_layout: null,
        listing: { columns: [], sort: [], group: [], mask: [], limit: null },
        title: "Week 12 Paired Change from Baseline",
        statements: [],
        diagnostics: [],
      },
      diagnostics: [],
    },
  } as unknown as CompiledBlock;
}

function binaryBorNode(): ExecutionNode {
  return {
    node_id: "statement_0_target_BOR_binary_risk_difference_TRT01A_Drug_A_vs_Drug_B",
    method_key: "binary.risk_difference",
    scope: "table",
    loading: {
      runtime_kind: "wasm_package",
      preferred_location: "browser_wasm",
      package: "stats-hypothesis-tests",
      export_name: "execute_method_json",
    },
    input_roles: ["analysis_dataset"],
    output_fields: ["estimate", "ci95", "p_value"],
    result_contract: {
      semantic_unit_id: "statement:0:target:BOR",
      metrics: ["estimate", "ci95", "p_value"],
      comparison: {
        comparison_id: "comparison:TRT01A:Drug_A_vs_Drug_B",
        family: "all_vs_control",
        group_variable: "TRT01A",
        reference: "Drug B",
        comparator: "Drug A",
      },
      binary_success_values: ["CR", "PR"],
      binary_effect: "risk_difference",
      binary_ci_method: "newcombe",
      binary_test_method: "fisher",
      binary_group_ci_method: "Wilson",
      binary_strata: ["REGION", "BSEV"],
      dimensions: [
        {
          key: "comparison_id",
          value: "comparison:TRT01A:Drug_A_vs_Drug_B",
        },
      ],
      filters: [{ variable: "AVISIT", operator: "eq", value: "Best overall" }],
    },
  };
}

function binaryBorBlock(node: ExecutionNode): CompiledBlock {
  return {
    kind: "table",
    block: {
      block_id: "tbl-binary-bor",
      engine: "table_out",
      info: "{tableout #tbl-binary-bor}",
      source: "",
      span: { start: 0, end: 0, line: 1, column: 1 },
      generated_id: false,
    },
    result: {
      canonical: {
        table_id: "tbl-binary-bor",
        version: "canonical_table.v1",
        dataset: "ADTUMOR",
        population: "EFFFL",
        semantic: {
          grammar_kind: "contrast",
          semantic_units: [
            {
              semantic_unit_id: "statement:0:target:BOR",
              label: "BOR",
              analysis_variable: "BOR",
              source_statement_index: 0,
            },
          ],
          analysis_variables: [{ name: "BOR", role: "analysis", source_statement_index: 0 }],
          grouping_dimensions: [{ variable: "TRT01A", role: "treatment", source_statement_index: 0 }],
          filters: [{ variable: "AVISIT", operator: "eq", value: "Best overall" }],
          comparison_units: [],
        },
        projection: {
          row_axes: [],
          column_axes: [],
          metric_bundles: [],
          cell_slots: [],
        },
        execution_plan: {
          nodes: [node],
        },
        provenance: {
          source_refs: [],
        },
      },
      document: {
        block_id: "tbl-binary-bor",
        source: "",
        pattern: "all_vs_control_contrast",
        dataset: "ADTUMOR",
        population: "EFFFL",
        filters: [],
        safety_overview_rules: [],
        visit: null,
        event: null,
        layout: null,
        row_header_layout: null,
        listing: { columns: [], sort: [], group: [], mask: [], limit: null },
        title: "BOR responder contrast",
        statements: [],
        diagnostics: [],
      },
      diagnostics: [],
    },
  } as unknown as CompiledBlock;
}

function figureSummaryNode(): ExecutionNode {
  return {
    node_id: "fig_box_jitter_summary",
    method_key: "summary.median_q1q3",
    scope: "figure",
    loading: {
      runtime_kind: "wasm_package",
      preferred_location: "browser_wasm",
      package: "stats-summary",
      export_name: "execute_method_json",
    },
    input_roles: ["analysis_dataset"],
    output_fields: ["n", "median", "q1", "q3", "min", "max"],
  };
}

function figureModelNode(): ExecutionNode {
  return {
    node_id: "fig_adjusted_mean_lm",
    method_key: "lm.fit",
    scope: "figure",
    loading: {
      runtime_kind: "wasm_package",
      preferred_location: "browser_wasm",
      package: "stats-linear-models",
      export_name: "execute_method_json",
    },
    input_roles: ["analysis_dataset"],
    output_fields: ["estimate", "ci95"],
  };
}

function boxJitterFigureBlock(): CompiledBlock {
  return {
    kind: "figure",
    block: {
      block_id: "fig-box-jitter-chg",
      engine: "figure_out",
      info: "{figureout #fig-box-jitter-chg}",
      source: "",
      span: { start: 0, end: 0, line: 1, column: 1 },
      generated_id: false,
    },
    result: {
      canonical: {
        figure_id: "fig-box-jitter-chg",
        version: "canonical_figure.v1",
        dataset: "ADEFF",
        population: "EFFFL",
        render_spec: {
          title: "Week 12 Change Distribution with Jittered Subjects",
          pattern: "box_jitter_plot",
          x: "TRT01A",
          y: "CHG",
          series: null,
          color: "TRT01A",
          shape: null,
          size: null,
          alpha: null,
          jitter: null,
          sort: null,
          facet: [],
          filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
          layers: [],
        },
        execution_plan: {
          nodes: [figureSummaryNode()],
        },
      },
      document: {
        block_id: "fig-box-jitter-chg",
        source: "",
        pattern: "box_jitter_plot",
        dataset: "ADEFF",
        population: "EFFFL",
        filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
        title: "Week 12 Change Distribution with Jittered Subjects",
        diagnostics: [],
      },
      diagnostics: [],
    },
  } as unknown as CompiledBlock;
}

function adjustedMeanFigureBlock(): CompiledBlock {
  return {
    kind: "figure",
    block: {
      block_id: "fig-adjusted-mean-ci-dot",
      engine: "figure_out",
      info: "{figureout #fig-adjusted-mean-ci-dot}",
      source: "",
      span: { start: 0, end: 0, line: 1, column: 1 },
      generated_id: false,
    },
    result: {
      canonical: {
        figure_id: "fig-adjusted-mean-ci-dot",
        version: "canonical_figure.v1",
        dataset: "ADEFF",
        population: "EFFFL",
        render_spec: {
          title: "Adjusted Week 12 Mean Change with 95% CI",
          pattern: "estimate_ci_plot",
          x: "TRT01A",
          y: "estimate",
          series: null,
          color: "TRT01A",
          shape: null,
          size: null,
          alpha: null,
          jitter: null,
          sort: null,
          facet: [],
          filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
          layers: [{ geom: "point" }, { geom: "errorbar", stat: "ci95" }],
          model_formula: "CHG ~ BASE + TRT01A",
          stat: "adjusted_mean_ci",
        },
        execution_plan: {
          nodes: [figureModelNode()],
        },
      },
      document: {
        block_id: "fig-adjusted-mean-ci-dot",
        source: "",
        pattern: "estimate_ci_plot",
        dataset: "ADEFF",
        population: "EFFFL",
        filters: [{ variable: "AVISIT", operator: "eq", value: "Week 12" }],
        title: "Adjusted Week 12 Mean Change with 95% CI",
        diagnostics: [],
      },
      diagnostics: [],
    },
  } as unknown as CompiledBlock;
}
