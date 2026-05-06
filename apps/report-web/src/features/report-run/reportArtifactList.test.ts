import { describe, expect, it, vi } from "vitest";
import { createDemoDatasetRegistry } from "../data-workspace/demoDatasets";
import type { PluginExecutionOutcome } from "../plugin-loader/executors/loadPluginExecutor";
import type { CompileReportResponse } from "../../shared/contracts/report";
import { buildReportArtifactList, type ReportArtifactSection } from "./reportArtifactList";

vi.mock("../wasm-loader/engines/tableoutEngine", () => ({
  loadTableOutEngine: async () => ({
    bind_table_json: (requestJson: string) => JSON.stringify(bindTableForTest(JSON.parse(requestJson))),
  }),
}));

vi.mock("../wasm-loader/engines/figureoutEngine", () => ({
  loadFigureOutEngine: async () => ({
    bind_figure_json: (requestJson: string) => JSON.stringify(bindFigureForTest(JSON.parse(requestJson))),
  }),
}));

const source = `# Week 12 Efficacy Snapshot

Intro paragraph.

\`\`\`{tableout #tbl-week12}
contrast CHG by TRT01A
  use ADEFF
  method ttest.independent
  report estimate, ci95, p_value
end
\`\`\`

Between artifacts.

\`\`\`{figureout #fig-profile}
figure CHG by AVISIT
  use ADEFF
  series TRT01A
  layer line
end
\`\`\`
`;

describe("buildReportArtifactList", () => {
  it("creates a stable section artifact snapshot independent of DOM rendering", async () => {
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      pluginOutcomes(),
      createDemoDatasetRegistry(),
    );

    expect(list.sections.map(summarizeSection)).toMatchInlineSnapshot(`
      [
        {
          "artifacts": [
            {
              "has_preview": undefined,
              "id": "text",
              "kind": "text",
              "text": "Intro paragraph.",
            },
            {
              "has_preview": true,
              "id": "tbl-week12",
              "kind": "table",
              "text": undefined,
            },
            {
              "has_preview": undefined,
              "id": "text",
              "kind": "text",
              "text": "Between artifacts.",
            },
            {
              "has_preview": true,
              "id": "fig-profile",
              "kind": "figure",
              "text": undefined,
            },
          ],
          "children": [],
          "heading": "Week 12 Efficacy Snapshot",
          "level": 1,
          "ordinal": "1",
          "section_id": "section-1-week-12-efficacy-snapshot",
        },
      ]
    `);
  });

  it("keeps parent headings even when only child sections contain content", async () => {
    const nestedSource = `# Parent

## Child

Child paragraph.
`;

    const list = await buildReportArtifactList(
      nestedSource,
      { diagnostics: [], blocks: [] },
      [],
      createDemoDatasetRegistry(),
    );

    expect(list.sections.map(summarizeSection)).toMatchInlineSnapshot(`
      [
        {
          "artifacts": [],
          "children": [
            {
              "artifacts": [
                {
                  "has_preview": undefined,
                  "id": "text",
                  "kind": "text",
                  "text": "Child paragraph.",
                },
              ],
              "children": [],
              "heading": "Child",
              "level": 2,
              "ordinal": "1.1",
              "section_id": "section-3-child",
            },
          ],
          "heading": "Parent",
          "level": 1,
          "ordinal": "1",
          "section_id": "section-1-parent",
        },
      ]
    `);
  });

  it("binds separate comparison execution bundles into one table artifact", async () => {
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      pluginOutcomes(),
      createDemoDatasetRegistry(),
    );
    const table = list.sections[0].artifacts.find((artifact) => artifact.kind === "table");

    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") {
      return;
    }

    expect(table.table).toMatchObject({
      contract_version: "bound_table.v1",
      row_header_label: "Comparison",
      column_header_layers: [
        [
          "Reference",
          "Reference",
          "Reference",
          "Comparator",
          "Comparator",
          "Comparator",
          "Contrast",
          "Contrast",
          "Contrast",
        ],
        [
          "Group",
          "N",
          "LSMean (95% CI)",
          "Group",
          "N",
          "LSMean (95% CI)",
          "Estimate",
          "95% CI",
          "P Value",
        ],
      ],
      body_rows: [
        {
          row_headers: ["Low Dose vs Placebo"],
          values: [
            { metric_key: "reference_group", status: "bound", text: "Placebo" },
            { metric_key: "reference_n", status: "bound", text: "40" },
            { metric_key: "reference_value_ci95", status: "bound", text: "10.000 [8.500, 11.500]" },
            { metric_key: "comparator_group", status: "bound", text: "Low Dose" },
            { metric_key: "comparator_n", status: "bound", text: "42" },
            { metric_key: "comparator_value_ci95", status: "bound", text: "8.000 [6.600, 9.400]" },
            { metric_key: "estimate", status: "bound", text: "-2.000" },
            { metric_key: "ci95", status: "bound", text: "[-3.200, -0.800]" },
            { metric_key: "p_value", status: "bound", text: "0.0123" },
          ],
        },
        {
          row_headers: ["High Dose vs Placebo"],
          values: [
            { metric_key: "reference_group", status: "bound", text: "Placebo" },
            { metric_key: "reference_n", status: "bound", text: "40" },
            { metric_key: "reference_value_ci95", status: "bound", text: "10.000 [8.500, 11.500]" },
            { metric_key: "comparator_group", status: "bound", text: "High Dose" },
            { metric_key: "comparator_n", status: "bound", text: "41" },
            { metric_key: "comparator_value_ci95", status: "bound", text: "6.000 [4.700, 7.300]" },
            { metric_key: "estimate", status: "bound", text: "-4.000" },
            { metric_key: "ci95", status: "bound", text: "[-5.200, -2.800]" },
            { metric_key: "p_value", status: "bound", text: "<0.0001" },
          ],
        },
      ],
    });
  });

  it("keeps execution diagnostics as artifact display notes", async () => {
    const outcomes = pluginOutcomes();
    outcomes[0] = {
      ...outcomes[0],
      bundle: outcomes[0].bundle
        ? {
            ...outcomes[0].bundle,
            diagnostics: [
              {
                severity: "warning",
                code: "stats.model.quasi_separation",
                message: "Model estimate is unstable because the fitted groups are sparse.",
              },
            ],
          }
        : undefined,
    };
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      outcomes,
      createDemoDatasetRegistry(),
    );
    const table = list.sections[0].artifacts.find((artifact) => artifact.kind === "table");

    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") {
      return;
    }

    expect(table.notes).toEqual([
      {
        note_id: "tbl-week12:note:0:stats.model.quasi_separation",
        severity: "warning",
        code: "stats.model.quasi_separation",
        text: "Model estimate is unstable because the fitted groups are sparse.",
      },
    ]);
  });

  it("keeps linear model audit atoms as artifact display notes", async () => {
    const outcomes = pluginOutcomes();
    outcomes[0] = {
      ...outcomes[0],
      node: {
        ...outcomes[0].node,
        method_key: "lm.fit",
      },
      bundle: outcomes[0].bundle
        ? {
            ...outcomes[0].bundle,
            plugin_key: "lm.fit",
            atoms: [
              ...outcomes[0].bundle.atoms,
              {
                atom_id: "statement:0:target:CHG:model_audit_note",
                semantic_unit_id: "statement:0:target:CHG",
                metric_key: "model_audit_note",
                result_family: "model_estimate",
                value: "lm.fit used complete n=18/20, missing=2, p=3, df=15, rank=3; terms: TRT01A=Drug A, BASE.",
                components: [],
                dimensions: [],
              },
            ],
          }
        : undefined,
    };
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      outcomes,
      createDemoDatasetRegistry(),
    );
    const table = list.sections[0].artifacts.find((artifact) => artifact.kind === "table");

    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") {
      return;
    }

    expect(table.notes).toContainEqual({
      note_id: "tbl-week12:note:0:stats.linear_model.audit_summary",
      severity: "info",
      code: "stats.linear_model.audit_summary",
      text: "lm.fit used complete n=18/20, missing=2, p=3, df=15, rank=3; terms: TRT01A=Drug A, BASE.",
    });
  });

  it("summarizes survival preflight info diagnostics as one artifact display note", async () => {
    const outcomes = pluginOutcomes();
    outcomes[0] = {
      ...outcomes[0],
      bundle: outcomes[0].bundle
        ? {
            ...outcomes[0].bundle,
            diagnostics: [
              {
                severity: "info",
                code: "stats.survival.logrank_preflight",
                message: "Log-rank preflight: total observations=24, complete observations=24, excluded observations=0.",
              },
              {
                severity: "info",
                code: "stats.survival.logrank_group_counts",
                message:
                  "Log-rank group counts: stratum=overall, group=TRT01A=Placebo, n=8, events=5, censored=3.",
              },
              {
                severity: "info",
                code: "stats.survival.logrank_group_counts",
                message:
                  "Log-rank group counts: stratum=overall, group=TRT01A=Drug A, n=8, events=3, censored=5.",
              },
            ],
          }
        : undefined,
    };
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      outcomes,
      createDemoDatasetRegistry(),
    );
    const table = list.sections[0].artifacts.find((artifact) => artifact.kind === "table");

    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") {
      return;
    }

    expect(table.notes).toContainEqual({
      note_id: "tbl-week12:note:0:stats.survival.logrank_preflight_summary",
      severity: "info",
      code: "stats.survival.logrank_preflight_summary",
      text:
        "Log-rank used 24/24 complete observations (0 excluded). Group counts: Placebo n=8, events=5, censored=3; Drug A n=8, events=3, censored=5.",
    });
  });

  it("deduplicates RMST tau diagnostics into table display notes", async () => {
    const outcomes = pluginOutcomes();
    const rmstDiagnostics = [
      {
        severity: "info" as const,
        code: "stats.survival.rmst_tau_note",
        message:
          "RMST tau selection: tau=24 Month; strategy=explicit tau from DSL; use this for a prespecified clinical time point. RMST difference = comparator - reference.",
      },
      {
        severity: "warning" as const,
        code: "stats.survival.rmst_tau_exceeds_followup",
        message:
          "RMST tau=24 exceeds the minimum group maximum event/follow-up time (14.0000); estimates require extrapolating the last KM step for at least one group.",
      },
    ];
    outcomes[0] = {
      ...outcomes[0],
      node: {
        ...outcomes[0].node,
        method_key: "survival.rmst_contrast",
      },
      bundle: outcomes[0].bundle
        ? {
            ...outcomes[0].bundle,
            plugin_key: "survival.rmst_contrast",
            diagnostics: [...rmstDiagnostics, ...rmstDiagnostics],
          }
        : undefined,
    };
    const response = compileResponse();
    const block = response.blocks.find((block) => block.kind === "table");
    if (block?.kind === "table") {
      block.result.canonical.execution_plan.nodes[0].method_key = "survival.rmst_contrast";
    }
    const list = await buildReportArtifactList(source, response, outcomes, createDemoDatasetRegistry());
    const table = list.sections[0].artifacts.find((artifact) => artifact.kind === "table");

    expect(table?.kind).toBe("table");
    if (table?.kind !== "table") {
      return;
    }

    expect(table.notes.filter((note) => note.code === "stats.survival.rmst_tau_note")).toHaveLength(1);
    expect(table.notes.filter((note) => note.code === "stats.survival.rmst_tau_exceeds_followup")).toHaveLength(1);
  });

  it("binds summary result atoms into figure mean and ci points", async () => {
    const list = await buildReportArtifactList(
      source,
      compileResponse(),
      pluginOutcomes(),
      createDemoDatasetRegistry(),
    );
    const figure = list.sections[0].artifacts.find((artifact) => artifact.kind === "figure");

    expect(figure?.kind).toBe("figure");
    if (figure?.kind !== "figure") {
      return;
    }

    expect(figure.figure?.series).toMatchObject([
      {
        key: "Drug",
        points: [
          {
            x: { kind: "category", value: "Week 1" },
            y: { kind: "number", value: 2 },
            interval: { axis: "y", low: 1, high: 3 },
            atom_id: "summary:AVISIT=Week 1:TRT01A=Drug:mean",
            result_ref: { semantic_unit_id: "summary", metric_key: "mean" },
          },
          {
            x: { kind: "category", value: "Week 2" },
            y: { kind: "number", value: 4 },
            interval: { axis: "y", low: 2.5, high: 5.5 },
            atom_id: "summary:AVISIT=Week 2:TRT01A=Drug:mean",
            result_ref: { semantic_unit_id: "summary", metric_key: "mean" },
          },
        ],
      },
      {
        key: "Placebo",
        points: [
          {
            x: { kind: "category", value: "Week 1" },
            y: { kind: "number", value: 1 },
            interval: { axis: "y", low: 0.5, high: 1.5 },
            atom_id: "summary:AVISIT=Week 1:TRT01A=Placebo:mean",
            result_ref: { semantic_unit_id: "summary", metric_key: "mean" },
          },
        ],
      },
    ]);
    expect(figure.figure?.diagnostics).not.toContain(
      "Figure preview is using dataset fallback; no summary ResultAtomBundle is bound yet.",
    );
  });

  it("binds demo ADINFER rows into forest inference atoms", async () => {
    const forestSource = `# Forest

\`\`\`{figureout #fig-forest-week12}
figure estimate by comparison_id
  pattern forest_plot_from_table
  use ADINFER
  title "Treatment Effect Forest Plot"
  stat inference_ci
  layer point
  layer errorbar ci95
end
\`\`\`
`;
    const list = await buildReportArtifactList(
      forestSource,
      forestCompileResponse(forestSource),
      forestPluginOutcomes(),
      createDemoDatasetRegistry(),
    );
    const figure = list.sections[0].artifacts.find((artifact) => artifact.kind === "figure");

    expect(figure?.kind).toBe("figure");
    if (figure?.kind !== "figure") {
      return;
    }

    expect(figure.figure?.layer_plan.forest_layer).toBe(true);
    expect(figure.figure?.series[0].points[0]).toMatchObject({
      x: { kind: "number", value: -3.72 },
      y: { kind: "category", value: "Overall: Drug A vs Placebo" },
      interval: { axis: "x", low: -4.94, high: -2.5 },
    });
    expect(figure.figure?.diagnostics).toEqual([]);
  });
});

function summarizeSection(section: ReportArtifactSection): unknown {
  return {
    section_id: section.section_id,
    heading: section.heading,
    level: section.level,
    ordinal: section.ordinal,
    artifacts: section.artifacts.map((artifact) => ({
      id: artifact.kind === "text" ? "text" : artifact.artifact_id,
      kind: artifact.kind,
      text:
        artifact.kind === "text" ? artifact.blocks.map((block) => block.text).join("\n") : undefined,
      has_preview:
        artifact.kind === "table"
          ? Boolean(artifact.table)
          : artifact.kind === "figure"
            ? Boolean(artifact.figure)
            : undefined,
    })),
    children: section.children.map(summarizeSection),
  };
}

type TableCanonicalForTest = Extract<
  CompileReportResponse["blocks"][number],
  { kind: "table" }
>["result"]["canonical"];

function bindTableForTest(request: {
  canonical: TableCanonicalForTest;
  result_bundles: NonNullable<PluginExecutionOutcome["bundle"]>[];
}) {
  const canonical = request.canonical;
  if (!("projection" in canonical)) {
    return { error: "expected table canonical" };
  }
  const metrics = canonical.projection.metric_bundles.flatMap((bundle) => bundle.metrics);
  const atoms = new Map(
    request.result_bundles.flatMap((bundle: NonNullable<PluginExecutionOutcome["bundle"]>) =>
      bundle.atoms.map((atom) => [
        atomKey(atom.semantic_unit_id, atom.metric_key, atom.dimensions),
        atom,
      ]),
    ),
  );
  const rowLabels = new Map(
    canonical.projection.row_axes.flatMap((axis: TableCanonicalForTest["projection"]["row_axes"][number]) =>
      axis.members.map((member: TableCanonicalForTest["projection"]["row_axes"][number]["members"][number]) => [member.member_id, member.label]),
    ),
  );
  const rows = groupSlotsByRowForTest(canonical.projection.cell_slots);

  return {
    contract_version: "bound_table.v1",
    table_id: canonical.table_id,
    title: canonical.semantic.title ?? canonical.table_id,
    subtitle: `${[canonical.dataset, canonical.population].filter(Boolean).join(" / ")} by TRT01A`,
    row_header_label: "Comparison",
    column_header_layers: [
      metrics.map((metric: TableCanonicalForTest["projection"]["metric_bundles"][number]["metrics"][number]) => metricColumnGroupForTest(metric.metric_key)),
      metrics.map((metric: TableCanonicalForTest["projection"]["metric_bundles"][number]["metrics"][number]) => tableMetricLabels[metric.metric_key] ?? metric.label),
    ],
    body_rows: rows.map(({ rowPath, slots }) => ({
      row_id: rowPath.join("/"),
      row_headers: rowPath.map((memberId) => rowLabels.get(memberId) ?? memberId),
      values: metrics.map((metric: TableCanonicalForTest["projection"]["metric_bundles"][number]["metrics"][number]) => {
        const slot = slots.find((candidate) => candidate.metric_key === metric.metric_key);
        if (!slot) {
          return missingCellForTest(`${rowPath.join("/")}:${metric.metric_key}`, metric.metric_key);
        }
        const atom = atoms.get(
          atomKey(
            slot.expected_result.semantic_unit_id,
            slot.expected_result.metric_key,
            slot.expected_result.dimensions,
          ),
        );
        if (!atom) {
          return missingCellForTest(slot.slot_id, slot.metric_key);
        }
        return {
          slot_id: slot.slot_id,
          metric_key: slot.metric_key,
          text: formatMetricForTest(slot.metric_key, atom),
          status: "bound",
          atom_id: atom.atom_id,
        };
      }),
    })),
  };
}

function groupSlotsByRowForTest<T extends { row_path: string[] }>(slots: T[]) {
  const groups: Array<{ rowPath: string[]; slots: T[] }> = [];
  for (const slot of slots) {
    const group = groups.find((candidate) => candidate.rowPath.join("\0") === slot.row_path.join("\0"));
    if (group) {
      group.slots.push(slot);
    } else {
      groups.push({ rowPath: slot.row_path, slots: [slot] });
    }
  }
  return groups;
}

function atomKey(semanticUnitId: string, metricKey: string, dimensions: Array<{ key: string; value: string }>) {
  return `${semanticUnitId}::${dimensions.map((dimension) => `${dimension.key}=${dimension.value}`).sort().join("|")}::${metricKey}`;
}

function metricColumnGroupForTest(metricKey: string) {
  if (metricKey.startsWith("reference_")) {
    return "Reference";
  }
  if (metricKey.startsWith("comparator_")) {
    return "Comparator";
  }
  return "Contrast";
}

function missingCellForTest(slotId: string, metricKey: string) {
  return {
    slot_id: slotId,
    metric_key: metricKey,
    text: "Not bound",
    status: "missing",
    atom_id: null,
  };
}

function formatMetricForTest(
  metricKey: string,
  atom: NonNullable<PluginExecutionOutcome["bundle"]>["atoms"][number],
) {
  if (metricKey === "p_value" && typeof atom.value === "number") {
    return atom.value > 0 && atom.value < 0.0001 ? "<0.0001" : atom.value.toFixed(4);
  }
  if (metricKey === "ci95") {
    return intervalForTest(atom);
  }
  if (metricKey.endsWith("_value_ci95")) {
    return `${numberForTest(atom.value, 3)} ${intervalForTest(atom)}`;
  }
  if (metricKey.endsWith("_n")) {
    return numberForTest(atom.value, 0);
  }
  if (metricKey === "estimate") {
    return numberForTest(atom.value, 3);
  }
  return String(atom.value ?? "NA");
}

function intervalForTest(atom: NonNullable<PluginExecutionOutcome["bundle"]>["atoms"][number]) {
  const lower = atom.components.find((component) => component.key === "lower")?.value;
  const upper = atom.components.find((component) => component.key === "upper")?.value;
  return `[${numberForTest(lower, 3)}, ${numberForTest(upper, 3)}]`;
}

function numberForTest(value: unknown, digits: number) {
  return typeof value === "number" && Number.isFinite(value) ? value.toFixed(digits) : "NA";
}

type FigureCanonicalForTest = Extract<
  CompileReportResponse["blocks"][number],
  { kind: "figure" }
>["result"]["canonical"];

function bindFigureForTest(request: {
  canonical: FigureCanonicalForTest;
  result_bundles: NonNullable<PluginExecutionOutcome["bundle"]>[];
  dataset_profiles?: Array<{
    dataset_name: string;
    variables: Array<{ name: string; levels: Array<{ value: string; order: number }> }>;
  }>;
  x_order?: string[];
}) {
  const spec = request.canonical.render_spec;
  if (!spec.x || !spec.y) {
    return null;
  }

  if (
    request.canonical.semantic_pattern === "forest_plot_from_table" ||
    request.canonical.semantic_pattern === "forest_plot_from_model" ||
    request.canonical.semantic_pattern === "forest_plot_with_lm" ||
    request.canonical.semantic_pattern === "forest_plot_with_logistic" ||
    spec.stat === "inference_ci"
  ) {
    return bindForestFigureForTest(request);
  }

  const xOrder = figureXOrderForTest(request, spec.x);
  const xScale = figureXScaleForTest(request, spec.x);
  const points = new Map<
    string,
    Map<
      string,
      {
        x: { kind: "category"; value: string } | { kind: "number"; value: number };
        y: { kind: "number"; value: number };
        interval?: { axis: "y"; low: number; high: number };
        atom_id?: string | null;
        result_ref?: {
          semantic_unit_id: string;
          metric_key: string;
          dimensions: Array<{ key: string; value: string }>;
        } | null;
      }
    >
  >();
  for (const atom of request.result_bundles.flatMap((bundle) => bundle.atoms)) {
    if (atom.result_family !== "descriptive") {
      continue;
    }
    const x = atom.dimensions.find((dimension) => dimension.key === spec.x)?.value;
    const series = spec.series
      ? atom.dimensions.find((dimension) => dimension.key === spec.series)?.value
      : "Overall";
    if (!x || !series) {
      continue;
    }
    const byX = points.get(series) ?? new Map();
    const point = byX.get(x) ?? {
      x: coordinateForTest(x, xScale),
      y: { kind: "number" as const, value: Number.NaN },
    };
    if (atom.metric_key === "mean" && typeof atom.value === "number") {
      point.y = { kind: "number", value: atom.value };
      point.atom_id = atom.atom_id;
      point.result_ref = {
        semantic_unit_id: atom.semantic_unit_id,
        metric_key: atom.metric_key,
        dimensions: atom.dimensions,
      };
    }
    if (atom.metric_key === "ci95") {
      const lower = atom.components.find((component) => component.key === "lower")?.value;
      const upper = atom.components.find((component) => component.key === "upper")?.value;
      if (typeof lower === "number" && typeof upper === "number") {
        point.interval = { axis: "y", low: lower, high: upper };
      }
    }
    byX.set(x, point);
    points.set(series, byX);
  }

  const series = [...points.entries()].map(([key, byX]) => ({
    key,
    label: key,
    points: [...byX.values()]
      .filter((point) => Number.isFinite(point.y.value))
      .sort((left, right) => compareFigurePointXForTest(left.x, right.x, xOrder, xScale)),
  }));
  const hasCi = series.some((item) => item.points.some((point) => point.interval != null));
  const geoms = new Set(spec.layers.map((layer) => layer.geom));

  return {
    contract_version: "figure_artifact.v1",
    figure_id: request.canonical.figure_id,
    title: spec.title ?? request.canonical.figure_id,
    subtitle: [request.canonical.dataset, request.canonical.population].filter(Boolean).join(" / "),
    x: { field: spec.x, label: spec.x, scale: xScale, order: xScale === "categorical" ? xOrder : [] },
    y: { field: spec.y, label: spec.y, scale: "linear", order: [] },
    series,
    layers: spec.layers.map((layer) => ({ geom: layer.geom, stat: layer.stat })),
    layer_plan: {
      mean_line: geoms.size === 0 || geoms.has("line"),
      mean_point: geoms.size === 0 || geoms.has("point"),
      ci_band: hasCi && geoms.has("ribbon"),
      ci_whisker: hasCi && (geoms.has("ribbon") || geoms.has("errorbar") || geoms.has("point")),
      forest_layer: false,
    },
    diagnostics: [],
  };
}

function figureXScaleForTest(request: Parameters<typeof bindFigureForTest>[0], xField: string): "categorical" | "linear" {
  const variable = request.dataset_profiles
    ?.find((profile) => profile.dataset_name === request.canonical.dataset)
    ?.variables.find((candidate) => candidate.name === xField);
  if (variable) {
    return variable.levels.length > 0 ? "categorical" : "linear";
  }
  return "categorical";
}

function coordinateForTest(value: string, scale: "categorical" | "linear") {
  if (scale === "linear") {
    const parsed = Number(value);
    if (Number.isFinite(parsed)) {
      return { kind: "number" as const, value: parsed };
    }
  }
  return { kind: "category" as const, value };
}

function compareFigurePointXForTest(
  left: { kind: "category"; value: string } | { kind: "number"; value: number },
  right: { kind: "category"; value: string } | { kind: "number"; value: number },
  order: string[],
  scale: "categorical" | "linear",
) {
  if (scale === "linear" && left.kind === "number" && right.kind === "number") {
    return left.value - right.value;
  }
  return compareFigureXForTest(String(left.value), String(right.value), order);
}

function bindForestFigureForTest(request: Parameters<typeof bindFigureForTest>[0]) {
  const spec = request.canonical.render_spec;
  const rowField = spec.x ?? "comparison_id";
  const pointMetric = spec.y ?? "estimate";
  const intervalMetric =
    spec.layers.find((layer) => layer.geom === "errorbar")?.stat ??
    (pointMetric === "odds_ratio" ? "odds_ratio_ci95" : "ci95");
  const points = new Map<
    string,
    {
      x: { kind: "number"; value: number };
      y: { kind: "category"; value: string };
      interval?: { axis: "x"; low: number; high: number };
      atom_id?: string | null;
      result_ref?: {
        semantic_unit_id: string;
        metric_key: string;
        dimensions: Array<{ key: string; value: string }>;
      } | null;
    }
  >();
  for (const atom of request.result_bundles.flatMap((bundle) => bundle.atoms)) {
    if (atom.result_family !== "inference" && atom.result_family !== "model_estimate") {
      continue;
    }
    const rowKey = atom.dimensions.find((dimension) => dimension.key === rowField)?.value;
    if (!rowKey) {
      continue;
    }
    if (atom.result_family === "model_estimate" && rowKey === "Intercept") {
      continue;
    }
    const point = points.get(rowKey) ?? {
      x: { kind: "number" as const, value: Number.NaN },
      y: { kind: "category" as const, value: rowKey },
    };
    if (atom.metric_key === pointMetric && typeof atom.value === "number") {
      point.x = { kind: "number", value: atom.value };
      point.atom_id = atom.atom_id;
      point.result_ref = {
        semantic_unit_id: atom.semantic_unit_id,
        metric_key: atom.metric_key,
        dimensions: atom.dimensions,
      };
    }
    if (atom.metric_key === intervalMetric) {
      const lower = atom.components.find((component) => component.key === "lower")?.value;
      const upper = atom.components.find((component) => component.key === "upper")?.value;
      if (typeof lower === "number" && typeof upper === "number") {
        point.interval = { axis: "x", low: lower, high: upper };
      }
    }
    points.set(rowKey, point);
  }
  const xOrder = figureXOrderForTest(request, rowField);
  const seriesPoints = [...points.values()]
    .filter((point) => Number.isFinite(point.x.value))
    .sort((left, right) => compareFigureXForTest(left.y.value, right.y.value, xOrder));

  return {
    contract_version: "figure_artifact.v1",
    figure_id: request.canonical.figure_id,
    title: spec.title ?? request.canonical.figure_id,
    subtitle: [request.canonical.dataset, request.canonical.population].filter(Boolean).join(" / "),
    x: { field: spec.y, label: spec.y, scale: spec.y === "odds_ratio" ? "log" : "linear", order: [] },
    y: { field: rowField, label: rowField, scale: "categorical", order: xOrder },
    series: [{ key: "Inference", label: "Inference", points: seriesPoints }],
    layers: spec.layers.map((layer) => ({ geom: layer.geom, stat: layer.stat })),
    layer_plan: {
      mean_line: false,
      mean_point: false,
      ci_band: false,
      ci_whisker: false,
      forest_layer: true,
    },
    diagnostics:
      seriesPoints.length > 0
        ? []
        : ["forest plot requires estimate/interval ResultAtomBundle atoms; no compatible result atoms were bound."],
  };
}

function figureXOrderForTest(
  request: Parameters<typeof bindFigureForTest>[0],
  xField: string,
) {
  if (request.x_order && request.x_order.length > 0) {
    return request.x_order;
  }
  const profileOrder = request.dataset_profiles
    ?.find((profile) => profile.dataset_name === request.canonical.dataset)
    ?.variables.find((variable) => variable.name === xField)
    ?.levels.slice()
    .sort((left, right) => left.order - right.order)
    .map((level) => level.value);
  if (profileOrder && profileOrder.length > 0) {
    return profileOrder;
  }
  return [
    ...new Set(
      request.result_bundles.flatMap((bundle) =>
        bundle.atoms.flatMap((atom) =>
          atom.dimensions.filter((dimension) => dimension.key === xField).map((dimension) => dimension.value),
        ),
      ),
    ),
  ].sort();
}

function compareFigureXForTest(left: string, right: string, order: string[]) {
  const leftIndex = order.indexOf(left);
  const rightIndex = order.indexOf(right);
  if (leftIndex >= 0 && rightIndex >= 0) {
    return leftIndex - rightIndex;
  }
  if (leftIndex >= 0) {
    return -1;
  }
  if (rightIndex >= 0) {
    return 1;
  }
  return left.localeCompare(right);
}

const tableMetricKeys = [
  "reference_group",
  "reference_n",
  "reference_value_ci95",
  "comparator_group",
  "comparator_n",
  "comparator_value_ci95",
  "estimate",
  "ci95",
  "p_value",
];

const tableMetricLabels: Record<string, string> = {
  reference_group: "Group",
  reference_n: "N",
  reference_value_ci95: "LSMean (95% CI)",
  comparator_group: "Group",
  comparator_n: "N",
  comparator_value_ci95: "LSMean (95% CI)",
  estimate: "Estimate",
  ci95: "95% CI",
  p_value: "P Value",
};

function tableMetrics() {
  return tableMetricKeys.map((metricKey) => ({
    metric_key: metricKey,
    label: tableMetricLabels[metricKey],
    required: true,
  }));
}

function tableCellSlots() {
  return [
    ...tableCellSlotsForComparison("comparison:TRT01A:Low_Dose_vs_Placebo"),
    ...tableCellSlotsForComparison("comparison:TRT01A:High_Dose_vs_Placebo"),
  ];
}

function tableCellSlotsForComparison(comparisonId: string) {
  return tableMetricKeys.map((metricKey) => ({
    slot_id: `statement:0:target:CHG:comparison:all_vs_control:${comparisonId}:${metricKey}`,
    row_path: [comparisonId],
    column_path: ["metrics:primary", metricKey],
    metric_key: metricKey,
    expected_result: {
      semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
      metric_key: metricKey,
      method_key: "ttest.independent",
      dimensions: [{ key: "comparison_id", value: comparisonId }],
    },
  }));
}

function compileResponse(): CompileReportResponse {
  const tableStart = source.indexOf("```{tableout");
  const figureStart = source.indexOf("```{figureout");

  return {
    diagnostics: [],
    blocks: [
      {
        kind: "table",
        block: {
          block_id: "tbl-week12",
          engine: "table_out",
          info: "{tableout #tbl-week12}",
          source: "contrast CHG by TRT01A",
          generated_id: false,
          span: { start: tableStart, end: tableStart + 1, line: 5, column: 1 },
        },
        result: {
          canonical: {
            table_id: "tbl-week12",
            version: "tableout.canonical.v1",
            dataset: "ADEFF",
            population: "EFFFL",
            semantic: {
              grammar_kind: "contrast",
              semantic_pattern: null,
              title: "Change from Baseline at Week 12",
              dataset_scope: { dataset_name: "ADEFF" },
              population_scope: { variable: "EFFFL" },
              semantic_units: [
                {
                  semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
                  label: "CHG",
                  analysis_variable: "CHG",
                  source_statement_index: 0,
                },
              ],
              analysis_variables: [{ name: "CHG", role: "analysis", source_statement_index: 0 }],
              grouping_dimensions: [{ variable: "TRT01A", role: "treatment", source_statement_index: 0 }],
              comparison_units: [
                {
                  comparison_unit_id: "statement:0:comparison:all_vs_control",
                  family: "all_vs_control",
                  group_variable: "TRT01A",
                  reference: "Placebo",
                  source_statement_index: 0,
                },
              ],
              methods: [{ method_key: "ttest.independent", source_statement_index: 0 }],
              report_items: ["estimate", "ci95", "p_value"],
            },
            projection: {
              projection_pattern: { key: "descriptive_plus_inference_columns", source: "default" },
              row_axes: [
                {
                  axis: "row",
                  role: "comparison",
                  source_dimension: "TRT01A",
                  members: [
                    {
                      member_id: "comparison:TRT01A:Low_Dose_vs_Placebo",
                      label: "Low Dose vs Placebo",
                      value: "Low Dose",
                      order: 0,
                    },
                    {
                      member_id: "comparison:TRT01A:High_Dose_vs_Placebo",
                      label: "High Dose vs Placebo",
                      value: "High Dose",
                      order: 1,
                    },
                  ],
                },
              ],
              column_axes: [],
              metric_bundles: [
                {
                  bundle_id: "primary",
                  label: "Primary Results",
                  metrics: tableMetrics(),
                },
              ],
              cell_slots: tableCellSlots(),
            },
            provenance: {
              source_refs: [{ source_kind: "table_statement", source_id: "statement:0", line: 1 }],
            },
            execution_plan: {
              nodes: [
                {
                  node_id: "table:ttest.independent:comparison:TRT01A:Low_Dose_vs_Placebo",
                  method_key: "ttest.independent",
                  scope: "table",
                  loading: {
                    runtime_kind: "wasm_package",
                    preferred_location: "browser_wasm",
                    package: "stats-hypothesis-tests",
                    export_name: "execute_method_json",
                  },
                  input_roles: [],
                  output_fields: [],
                  result_contract: {
                    semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
                    metrics: tableMetricKeys,
                    dimensions: [
                      {
                        key: "comparison_id",
                        value: "comparison:TRT01A:Low_Dose_vs_Placebo",
                      },
                    ],
                  },
                },
                {
                  node_id: "table:ttest.independent:comparison:TRT01A:High_Dose_vs_Placebo",
                  method_key: "ttest.independent",
                  scope: "table",
                  loading: {
                    runtime_kind: "wasm_package",
                    preferred_location: "browser_wasm",
                    package: "stats-hypothesis-tests",
                    export_name: "execute_method_json",
                  },
                  input_roles: [],
                  output_fields: [],
                  result_contract: {
                    semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
                    metrics: tableMetricKeys,
                    dimensions: [
                      {
                        key: "comparison_id",
                        value: "comparison:TRT01A:High_Dose_vs_Placebo",
                      },
                    ],
                  },
                },
              ],
            },
          },
          document: {
            block_id: "tbl-week12",
            source: "",
            statements: [],
            diagnostics: [],
          },
          diagnostics: [],
        },
      },
      {
        kind: "figure",
        block: {
          block_id: "fig-profile",
          engine: "figure_out",
          info: "{figureout #fig-profile}",
          source: "figure CHG by AVISIT",
          generated_id: false,
          span: { start: figureStart, end: figureStart + 1, line: 14, column: 1 },
        },
        result: {
          canonical: {
            figure_id: "fig-profile",
            dataset: "ADEFF",
            population: "EFFFL",
            render_spec: {
              title: "Mean Change Over Time",
              stat: "mean_ci",
              x: "AVISIT",
              y: "CHG",
              series: "TRT01A",
              color: "TRT01A",
              facet: [],
              layers: [{ geom: "ribbon", stat: "ci95" }, { geom: "line" }, { geom: "point" }],
            },
            required_plugins: ["summary.mean_ci"],
            execution_plan: {
              nodes: [
                {
                  node_id: "figure:summary.mean_ci",
                  method_key: "summary.mean_ci",
                  scope: "figure",
                  loading: {
                    runtime_kind: "wasm_package",
                    preferred_location: "browser_wasm",
                    package: "stats-summary",
                    export_name: "execute_method_json",
                  },
                  input_roles: [],
                  output_fields: [],
                },
              ],
            },
          },
          document: {
            block_id: "fig-profile",
            source: "",
            mapping: { facet: [] },
            layers: [],
            has_figure: true,
            closed: true,
            diagnostics: [],
          },
          diagnostics: [],
        },
      },
    ],
  };
}

function forestCompileResponse(sourceText: string): CompileReportResponse {
  const figureStart = sourceText.indexOf("```{figureout");

  return {
    diagnostics: [],
    blocks: [
      {
        kind: "figure",
        block: {
          block_id: "fig-forest-week12",
          engine: "figure_out",
          info: "{figureout #fig-forest-week12}",
          source: "figure estimate by comparison_id",
          generated_id: false,
          span: { start: figureStart, end: figureStart + 1, line: 3, column: 1 },
        },
        result: {
          canonical: {
            figure_id: "fig-forest-week12",
            semantic_pattern: "forest_plot_from_table",
            dataset: "ADINFER",
            population: undefined,
            render_spec: {
              title: "Treatment Effect Forest Plot",
              stat: "inference_ci",
              x: "comparison_id",
              y: "estimate",
              facet: [],
              layers: [{ geom: "point" }, { geom: "errorbar", stat: "ci95" }],
            },
            required_plugins: ["figure.inference_dataset"],
            execution_plan: {
              nodes: [
                {
                  node_id: "figure:figure.inference_dataset",
                  method_key: "figure.inference_dataset",
                  scope: "figure",
                  loading: {
                    runtime_kind: "builtin",
                    preferred_location: "browser_wasm",
                    export_name: "execute_method_json",
                  },
                  input_roles: [],
                  output_fields: [],
                },
              ],
            },
          },
          document: {
            block_id: "fig-forest-week12",
            source: "",
            mapping: { facet: [] },
            layers: [],
            has_figure: true,
            closed: true,
            diagnostics: [],
          },
          diagnostics: [],
        },
      },
    ],
  };
}

function forestPluginOutcomes(): PluginExecutionOutcome[] {
  return [
    {
      block_id: "fig-forest-week12",
      node: {
        node_id: "figure:figure.inference_dataset",
        method_key: "figure.inference_dataset",
        scope: "figure",
        loading: {
          runtime_kind: "builtin",
          preferred_location: "browser_wasm",
          export_name: "execute_method_json",
        },
        input_roles: [],
        output_fields: [],
      },
      status: "executed",
      bundle: {
        plugin_key: "figure.inference_dataset",
        diagnostics: [],
        atoms: [
          {
            atom_id: "fig-forest-week12:overall-a:estimate",
            semantic_unit_id: "fig-forest-week12:inference_dataset",
            metric_key: "estimate",
            result_family: "inference",
            value: -3.72,
            components: [],
            dimensions: [{ key: "comparison_id", value: "Overall: Drug A vs Placebo" }],
          },
          {
            atom_id: "fig-forest-week12:overall-a:ci95",
            semantic_unit_id: "fig-forest-week12:inference_dataset",
            metric_key: "ci95",
            result_family: "inference",
            value: null,
            components: [
              { key: "lower", value: -4.94 },
              { key: "upper", value: -2.5 },
            ],
            dimensions: [{ key: "comparison_id", value: "Overall: Drug A vs Placebo" }],
          },
        ],
      },
    },
  ];
}

function pluginOutcomes(): PluginExecutionOutcome[] {
  return [
    {
      block_id: "tbl-week12",
      node: {
        node_id: "table:ttest.independent:comparison:TRT01A:Low_Dose_vs_Placebo",
        method_key: "ttest.independent",
        scope: "table",
        loading: {
          runtime_kind: "wasm_package",
          preferred_location: "browser_wasm",
          package: "stats-hypothesis-tests",
          export_name: "execute_method_json",
        },
        input_roles: [],
        output_fields: [],
        result_contract: {
          semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
          metrics: tableMetricKeys,
          dimensions: [
            {
              key: "comparison_id",
              value: "comparison:TRT01A:Low_Dose_vs_Placebo",
            },
          ],
        },
      },
      status: "executed",
      bundle: {
        plugin_key: "ttest.independent",
        atoms: tableAtoms("comparison:TRT01A:Low_Dose_vs_Placebo", {
          comparator: "Low Dose",
          comparatorN: 42,
          comparatorMean: 8,
          comparatorLower: 6.6,
          comparatorUpper: 9.4,
          estimate: -2,
          ciLower: -3.2,
          ciUpper: -0.8,
          pValue: 0.0123,
        }),
        diagnostics: [],
      },
    },
    {
      block_id: "tbl-week12",
      node: {
        node_id: "table:ttest.independent:comparison:TRT01A:High_Dose_vs_Placebo",
        method_key: "ttest.independent",
        scope: "table",
        loading: {
          runtime_kind: "wasm_package",
          preferred_location: "browser_wasm",
          package: "stats-hypothesis-tests",
          export_name: "execute_method_json",
        },
        input_roles: [],
        output_fields: [],
        result_contract: {
          semantic_unit_id: "statement:0:target:CHG:comparison:all_vs_control",
          metrics: tableMetricKeys,
          dimensions: [
            {
              key: "comparison_id",
              value: "comparison:TRT01A:High_Dose_vs_Placebo",
            },
          ],
        },
      },
      status: "executed",
      bundle: {
        plugin_key: "ttest.independent",
        atoms: tableAtoms("comparison:TRT01A:High_Dose_vs_Placebo", {
          comparator: "High Dose",
          comparatorN: 41,
          comparatorMean: 6,
          comparatorLower: 4.7,
          comparatorUpper: 7.3,
          estimate: -4,
          ciLower: -5.2,
          ciUpper: -2.8,
          pValue: 0.00003,
        }),
        diagnostics: [],
      },
    },
    {
      block_id: "fig-profile",
      node: {
        node_id: "figure:summary.mean_ci",
        method_key: "summary.mean_ci",
        scope: "figure",
        loading: {
          runtime_kind: "wasm_package",
          preferred_location: "browser_wasm",
          package: "stats-summary",
          export_name: "execute_method_json",
        },
        input_roles: [],
        output_fields: [],
      },
      status: "executed",
      bundle: {
        plugin_key: "summary.mean_ci",
        atoms: [
          meanAtom("Drug", "Week 1", 2),
          ciAtom("Drug", "Week 1", 1, 3),
          meanAtom("Drug", "Week 2", 4),
          ciAtom("Drug", "Week 2", 2.5, 5.5),
          meanAtom("Placebo", "Week 1", 1),
          ciAtom("Placebo", "Week 1", 0.5, 1.5),
        ],
        diagnostics: [],
      },
    },
  ];
}

function tableAtoms(
  comparisonId: string,
  values: {
    comparator: string;
    comparatorN: number;
    comparatorMean: number;
    comparatorLower: number;
    comparatorUpper: number;
    estimate: number;
    ciLower: number;
    ciUpper: number;
    pValue: number;
  },
) {
  const dimensions = [{ key: "comparison_id", value: comparisonId }];
  const semanticUnitId = "statement:0:target:CHG:comparison:all_vs_control";

  return [
    tableAtom(comparisonId, "reference_group", "descriptive", "Placebo", [], dimensions, semanticUnitId),
    tableAtom(comparisonId, "reference_n", "descriptive", 40, [], dimensions, semanticUnitId),
    tableAtom(
      comparisonId,
      "reference_value_ci95",
      "descriptive",
      10,
      intervalComponents(8.5, 11.5),
      dimensions,
      semanticUnitId,
    ),
    tableAtom(comparisonId, "comparator_group", "descriptive", values.comparator, [], dimensions, semanticUnitId),
    tableAtom(comparisonId, "comparator_n", "descriptive", values.comparatorN, [], dimensions, semanticUnitId),
    tableAtom(
      comparisonId,
      "comparator_value_ci95",
      "descriptive",
      values.comparatorMean,
      intervalComponents(values.comparatorLower, values.comparatorUpper),
      dimensions,
      semanticUnitId,
    ),
    tableAtom(comparisonId, "estimate", "inference", values.estimate, [], dimensions, semanticUnitId),
    tableAtom(
      comparisonId,
      "ci95",
      "inference",
      null,
      intervalComponents(values.ciLower, values.ciUpper),
      dimensions,
      semanticUnitId,
    ),
    tableAtom(comparisonId, "p_value", "inference", values.pValue, [], dimensions, semanticUnitId),
  ];
}

function tableAtom(
  comparisonId: string,
  metricKey: string,
  resultFamily: "descriptive" | "inference",
  value: number | string | boolean | null,
  components: Array<{ key: string; value: number; label: string }>,
  dimensions: Array<{ key: string; value: string }>,
  semanticUnitId: string,
) {
  return {
    atom_id: `${semanticUnitId}:comparison_id=${comparisonId}:${metricKey}`,
    semantic_unit_id: semanticUnitId,
    metric_key: metricKey,
    result_family: resultFamily,
    value,
    components,
    dimensions,
  };
}

function intervalComponents(lower: number, upper: number) {
  return [
    { key: "lower", value: lower, label: "Lower" },
    { key: "upper", value: upper, label: "Upper" },
  ];
}

function meanAtom(series: string, x: string, value: number) {
  return {
    atom_id: `summary:AVISIT=${x}:TRT01A=${series}:mean`,
    semantic_unit_id: "summary",
    metric_key: "mean",
    result_family: "descriptive" as const,
    value,
    components: [],
    dimensions: figureDimensions(series, x),
  };
}

function ciAtom(series: string, x: string, lower: number, upper: number) {
  return {
    atom_id: `summary:AVISIT=${x}:TRT01A=${series}:ci95`,
    semantic_unit_id: "summary",
    metric_key: "ci95",
    result_family: "descriptive" as const,
    value: null,
    components: [
      { key: "lower", value: lower, label: "Lower" },
      { key: "upper", value: upper, label: "Upper" },
    ],
    dimensions: figureDimensions(series, x),
  };
}

function figureDimensions(series: string, x: string) {
  return [
    { key: "AVISIT", value: x },
    { key: "TRT01A", value: series },
  ];
}
