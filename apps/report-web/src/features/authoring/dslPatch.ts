import type { FigurePatternRegistrySpec, TablePatternRegistrySpec } from "../../shared/contracts/report";
import type { LiveReportBlock } from "../fabric-workspace/liveBlockIndex";

export function replaceLiveBlockSource(
  reportSource: string,
  block: LiveReportBlock,
  nextBlockSource: string,
) {
  return `${reportSource.slice(0, block.content_start)}${nextBlockSource.trim()}${reportSource.slice(
    block.content_end,
  )}`;
}

export function appendTableBlock(
  reportSource: string,
  pattern: TablePatternRegistrySpec,
  blockId: string,
  dataset: string,
) {
  const target = defaultTableTarget(pattern);
  const group =
    pattern.grammar_kind !== "listing" && pattern.validation_rules.requires_group_axis
      ? defaultTableGroup(pattern)
      : "";
  const head =
    group.length > 0
      ? `${pattern.grammar_kind} ${target} by ${group}`
      : `${pattern.grammar_kind} ${target}`;
  const lines = [
    "",
    `\`\`\`{tableout #${blockId}}`,
    head,
    `  pattern ${pattern.key}`,
    `  use ${dataset}`,
    ...defaultTableCommands(pattern),
    "end",
    "```",
  ];

  return `${reportSource.trimEnd()}\n${lines.join("\n")}\n`;
}

export function appendFigureBlock(
  reportSource: string,
  pattern: FigurePatternRegistrySpec,
  blockId: string,
  dataset: string,
) {
  const lines = [
    "",
    `\`\`\`{figureout #${blockId}}`,
    "figure AVAL by AVISIT",
    `  pattern ${pattern.key}`,
    `  use ${dataset}`,
    ...(pattern.validation_rules.requires_series ? ["  series TRT01A"] : []),
    ...(pattern.default_stat ? [`  stat ${pattern.default_stat}`] : []),
    ...pattern.default_layers.map((layer) => `  layer ${layer}`),
    "end",
    "```",
  ];

  return `${reportSource.trimEnd()}\n${lines.join("\n")}\n`;
}

export function updateTableBlockSource(
  blockSource: string,
  options: {
    grammarKind: TablePatternRegistrySpec["grammar_kind"];
    target: string;
    by: string;
    pattern: string;
    dataset: string;
    layout: string;
    method: string;
    reportItems: string;
    survivalStrata?: string;
    logrankWeight?: string;
    tau?: string;
    listingColumns: string;
    listingSort: string;
    listingGroup: string;
    listingMask: string;
  },
) {
  if (options.grammarKind === "listing") {
    const columns = options.listingColumns.trim() || options.target.trim();
    let next = replaceFirstLine(blockSource, tableHeadLine(options.grammarKind, columns, ""));
    next = upsertCommand(next, "pattern", options.pattern);
    next = upsertCommand(next, "use", options.dataset);
    next = upsertCommand(next, "layout", options.layout);
    next = upsertCommand(next, "columns", columns);
    next = upsertCommand(next, "sort", options.listingSort);
    next = upsertCommand(next, "group", options.listingGroup);
    next = upsertCommand(next, "mask", options.listingMask);
    next = upsertCommand(next, "method", "");
    next = upsertCommand(next, "report", "");
    return next;
  }

  let next = replaceFirstLine(blockSource, tableHeadLine(options.grammarKind, options.target, options.by));
  next = upsertCommand(next, "pattern", options.pattern);
  next = upsertCommand(next, "use", options.dataset);
  next = upsertCommand(next, "method", options.method);
  next = upsertCommand(next, "report", options.reportItems);
  next = upsertCommand(next, "strata", options.survivalStrata ?? "");
  next = upsertCommand(next, "weight", options.logrankWeight ?? "");
  next = upsertCommand(next, "tau", options.tau ?? "");
  next = upsertCommand(next, "layout", "");
  next = upsertCommand(next, "columns", "");
  next = upsertCommand(next, "sort", "");
  next = upsertCommand(next, "group", "");
  next = upsertCommand(next, "mask", "");
  return next;
}

export function updateFigureBlockSource(
  blockSource: string,
  options: {
    y: string;
    x: string;
    pattern: string;
    dataset: string;
    series: string;
    stat: string;
    layers: string;
  },
) {
  let next = replaceFirstLine(blockSource, `figure ${options.y} by ${options.x}`);
  next = upsertCommand(next, "pattern", options.pattern);
  next = upsertCommand(next, "use", options.dataset);
  next = upsertCommand(next, "series", options.series);
  next = upsertCommand(next, "stat", options.stat);
  next = replaceLayerLines(next, options.layers);
  return next;
}

function replaceFirstLine(blockSource: string, nextLine: string) {
  const lines = blockSource.trim().split("\n");
  lines[0] = nextLine;
  return lines.join("\n");
}

function upsertCommand(blockSource: string, command: string, value: string) {
  const trimmedValue = value.trim();
  const lines = blockSource.trim().split("\n");
  const commandIndex = lines.findIndex((line) => {
    const trimmed = line.trim();
    return trimmed === command || trimmed.startsWith(`${command} `);
  });

  if (!trimmedValue) {
    if (commandIndex >= 0) {
      lines.splice(commandIndex, 1);
    }
    return lines.join("\n");
  }

  const nextLine = `  ${command} ${trimmedValue}`;
  if (commandIndex >= 0) {
    lines[commandIndex] = nextLine;
  } else {
    lines.splice(findEndIndex(lines), 0, nextLine);
  }

  return lines.join("\n");
}

function replaceLayerLines(blockSource: string, layers: string) {
  const layerLines = layers
    .split(",")
    .map((layer) => layer.trim())
    .filter(Boolean)
    .map((layer) => `  layer ${layer}`);
  const lines = blockSource
    .trim()
    .split("\n")
    .filter((line) => !line.trim().startsWith("layer "));
  lines.splice(findEndIndex(lines), 0, ...layerLines);
  return lines.join("\n");
}

function findEndIndex(lines: string[]) {
  const endIndex = lines.findIndex((line) => line.trim() === "end");
  return endIndex >= 0 ? endIndex : lines.length;
}

function tableHeadLine(
  grammarKind: TablePatternRegistrySpec["grammar_kind"],
  target: string,
  by: string,
) {
  return by.trim().length > 0
    ? `${grammarKind} ${target.trim()} by ${by.trim()}`
    : `${grammarKind} ${target.trim()}`;
}

function defaultTableTarget(pattern: TablePatternRegistrySpec) {
  switch (pattern.key) {
    case "analysis_population_counts":
      return "SAFFL+ITTFL+EFFFL";
    case "disposition_summary":
      return "USUBJID";
    case "adverse_event_overview":
      return "USUBJID";
    case "ae_soc_pt_summary":
    case "adverse_event_summary":
      return "AESEQ";
    case "ancova_effect_table":
      return "CHG ~ TRT01A + BASE";
    case "mixed_effect_visit_table":
      return "CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE";
  }

  switch (pattern.grammar_kind) {
    case "listing":
      return defaultListingColumns(pattern);
    case "model":
      if (pattern.key === "ancova_effect_table") {
        return "CHG ~ TRT01A + BASE";
      }
      if (pattern.key === "mixed_effect_visit_table") {
        return "CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE";
      }
      return "CHG ~ TRT01A + AVISIT + BASE";
    default:
      return "AVAL";
  }
}

function defaultTableCommands(pattern: TablePatternRegistrySpec) {
  if (pattern.grammar_kind === "listing") {
    return [
      `  layout ${pattern.default_projection_pattern}`,
      `  columns ${defaultListingColumns(pattern)}`,
      ...optionalCommand("sort", defaultListingSort(pattern)),
      ...optionalCommand("group", defaultListingGroup(pattern)),
    ];
  }

  return [
    ...pattern.validation_rules.required_commands.map(defaultTableCommand),
    ...defaultTableReportLine(pattern),
  ];
}

function defaultTableGroup(pattern: TablePatternRegistrySpec) {
  switch (pattern.key) {
    case "ae_soc_pt_summary":
    case "adverse_event_summary":
      return "TRT01A, AEBODSYS, AEDECOD";
    case "disposition_summary":
      return "TRT01A, EOSSTT / DCSREAS";
    case "adverse_event_overview":
      return "TRT01A";
    default:
      return "TRT01A";
  }
}

export function defaultListingColumns(pattern: TablePatternRegistrySpec) {
  switch (pattern.key) {
    case "adverse_event_listing":
      return "USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER";
    case "conmed_listing":
      return "USUBJID+TRT01A+CMDECOD+CMINDC+CMSTDTC+CMENDTC";
    case "lab_abnormal_listing":
      return "USUBJID+TRT01A+AVISIT+PARAM+AVAL+AVALU+ANRIND";
    case "protocol_deviation_listing":
      return "USUBJID+TRT01A+DVDECOD+DVTERM+DVSTDTC";
    case "disposition_listing":
      return "USUBJID+TRT01A+EOSSTT+EOSDTC+DCSREAS";
    case "subject_listing":
    default:
      return "USUBJID+TRT01A+AGE+SEX+RACE";
  }
}

export function defaultListingSort(pattern: TablePatternRegistrySpec) {
  switch (pattern.key) {
    case "adverse_event_listing":
      return "USUBJID+AESTDTC+AEDECOD";
    case "conmed_listing":
      return "USUBJID+CMSTDTC+CMDECOD";
    case "lab_abnormal_listing":
      return "USUBJID+AVISIT+PARAM";
    case "protocol_deviation_listing":
      return "USUBJID+DVSTDTC+DVDECOD";
    case "disposition_listing":
      return "USUBJID+EOSDTC";
    case "subject_listing":
    default:
      return "USUBJID";
  }
}

export function defaultListingGroup(pattern: TablePatternRegistrySpec) {
  return pattern.key === "subject_listing" || pattern.key === "disposition_listing" ? "TRT01A" : "";
}

function optionalCommand(command: string, value: string) {
  return value.trim().length > 0 ? [`  ${command} ${value.trim()}`] : [];
}

function defaultTableCommand(command: string) {
  switch (command) {
    case "method":
      return "  method ttest.independent";
    case "stats":
      return "  stats continuous=mean_sd";
    case "visit":
      return "  visit AVISIT";
    case "subject":
      return "  subject USUBJID";
    case "repeated":
      return "  repeated AVISIT within USUBJID covariance=ar1";
    case "overview":
      return [
        '  overview teae TRTEMFL = "Y"',
        '  overview serious AESER = "Y"',
        '  overview severe AESEV = "SEVERE"',
        '  overview related RELGR1 = "Y"',
      ].join("\n");
    default:
      return `  ${command} TODO`;
  }
}

function defaultTableReportLine(pattern: TablePatternRegistrySpec) {
  if (pattern.grammar_kind === "summary" && pattern.validation_rules.forbids_method) {
    return [];
  }

  return pattern.default_report_items.length > 0
    ? [`  report ${pattern.default_report_items.join(", ")}`]
    : [];
}
