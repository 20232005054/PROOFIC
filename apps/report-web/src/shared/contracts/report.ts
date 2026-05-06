export type DiagnosticSeverity = "info" | "warning" | "error";

export type SourceSpan = {
  start: number;
  end: number;
  line: number;
  column: number;
};

export type Diagnostic = {
  severity: DiagnosticSeverity;
  code: string;
  message: string;
  span?: SourceSpan | null;
};

export type CompileReportRequest = {
  source: string;
  dataset_profiles?: DatasetProfile[];
};

export type DatasetProfile = {
  dataset_name: string;
  variables: VariableProfile[];
  level_paths?: LevelPathProfile[];
};

export type VariableProfile = {
  name: string;
  label?: string | null;
  value_type?: VariableValueType;
  role?: VariableProfileRole | null;
  levels: LevelProfile[];
};

export type VariableValueType = "continuous" | "categorical" | "ordinal" | "boolean" | "unknown";

export type VariableProfileRole = "treatment" | "visit" | "subject" | "population" | "analysis" | "custom";

export type LevelProfile = {
  value: string;
  label: string;
  order: number;
};

export type LevelPathProfile = {
  variables: string[];
  members: LevelPathMemberProfile[];
  order: number;
};

export type LevelPathMemberProfile = {
  variable: string;
  value: string;
  label: string;
};

export type ReportDatasetSnapshotV1 = {
  contract_version: "report_dataset_snapshot.v1";
  datasets: ReportDatasetSnapshotEntryV1[];
  profiles: DatasetProfile[];
};

export type ReportDatasetSnapshotEntryV1 = {
  dataset_name: string;
  row_count: number;
  variable_count: number;
};

export type ReportBlock = {
  block_id: string;
  engine: "table_out" | "figure_out" | "unknown";
  info: string;
  source: string;
  span: SourceSpan;
  generated_id: boolean;
};

export type ArtifactAnchorKind = "block" | "cell" | "mark";

export type ArtifactAnchor = {
  anchor_id: string;
  kind: ArtifactAnchorKind;
  artifact_id: string;
  block_id: string;
  label: string;
  source_span?: SourceSpan | null;
  path: string[];
};

export type ArtifactAnchorIndexV1 = {
  contract_version: "artifact_anchor_index.v1";
  anchors: ArtifactAnchor[];
};

export type ArtifactDisplayNoteV1 = {
  note_id: string;
  severity: DiagnosticSeverity;
  code: string;
  text: string;
};

export type ReportProvenanceV1 = {
  contract_version: "report_provenance.v1";
  // 先保留 provenance 入口。具体 cell/mark/source 追踪结构等 table/figure 合同稳定后再填充。
  entries: unknown[];
};

export type ReportReviewStateV1 = {
  contract_version: "report_review_state.v1";
  // 先保留批注状态入口。thread/resolve/rebase 合同等 anchor 稳定后再展开。
  threads: unknown[];
};

export type ExecutionPlan = {
  nodes: ExecutionNode[];
};

export type ExecutionNode = {
  node_id: string;
  method_key: string;
  scope: "table" | "figure" | "report";
  loading: {
    runtime_kind: "manifest_only" | "builtin" | "wasm_package" | "native_sidecar" | "server_worker";
    preferred_location: "browser_wasm" | "local_native" | "server_worker";
    package?: string;
    export_name?: string;
  };
  input_roles: string[];
  output_fields: string[];
  result_contract?: ExecutionResultContract | null;
};

export type ExecutionResultContract = {
  semantic_unit_id: string;
  metrics: string[];
  ci_level?: string | null;
  comparison?: ComparisonContract | null;
  paired?: PairedWithinSubjectContract | null;
  binary_success_values?: string[];
  binary_effect?: string | null;
  binary_ci_method?: string | null;
  binary_test_method?: string | null;
  binary_group_ci_method?: string | null;
  binary_strata?: string[];
  binary_standardization?: string | null;
  dimensions: ResultAtomDimension[];
  filters?: ExecutionFilter[];
  safety_overview_rules?: SafetyOverviewRuleContract[];
  model_design?: ModelDesignContract | null;
  mmrm_design?: MmrmDesignContract | null;
  lsmeans?: LsMeanRequestContract[];
};

export type ComparisonContract = {
  comparison_id: string;
  family: string;
  group_variable: string;
  reference: string;
  comparator: string;
  stratifiers?: Array<{
    variable: string;
    value: string;
  }>;
  family_size?: number | null;
};

export type PairedWithinSubjectContract = {
  subject_variable: string;
  value_mode: "wide" | "long";
  before_variable?: string | null;
  after_variable?: string | null;
  value_variable?: string | null;
  within_variable?: string | null;
  reference?: string | null;
  comparator?: string | null;
  difference_direction: "after_minus_before";
  missing_pair_strategy: "complete_pairs";
};

export type SafetyOverviewRuleContract = {
  item: string;
  variable: string;
  operator: "eq" | "ne";
  value: string;
};

export type ModelDesignContract = {
  contract_version?: "model_design.v1" | string;
  response: string;
  intercept: boolean;
  coding?: ModelCodingContract;
  predictors: ModelPredictorContract[];
  term_order?: string[];
};

export type ModelCodingContract = {
  scheme: "treatment";
  intercept: boolean;
  reference_source: ModelReferenceSource;
};

export type ModelReferenceSource = "profile_order" | "observed_order" | "explicit" | "none";

export type LsMeanRequestContract = {
  lsmean_id: string;
  label: string;
  dimensions?: ResultAtomDimension[];
  at?: Array<{
    variable: string;
    value: string;
  }>;
  reference_at?: Array<{
    variable: string;
    value: string;
  }>;
  output_prefix?: "reference" | "comparator" | string | null;
  group_label?: string | null;
  sample_size?: number | null;
  covariate_at?: LsMeanCovariateAtContract[];
  design_row?: number[];
  provenance_refs?: string[];
  design_row_provenance?: DesignRowProvenanceContract | null;
};

export type LsMeanCovariateAtStrategy = "mean" | "reference" | "observed_marginal" | "value";

export type LsMeanCovariateAtContract = {
  variable: string;
  strategy: LsMeanCovariateAtStrategy;
  value?: string | null;
  source?: "dsl" | "model_default" | "execution_resolved" | null;
};

export type DesignRowProvenanceContract = {
  provenance_id: string;
  row_kind: "lsmean" | "contrast" | "marginal_standardization";
  terms?: string[];
  at?: Array<{
    variable: string;
    value: string;
  }>;
  reference_at?: Array<{
    variable: string;
    value: string;
  }>;
  covariate_at?: LsMeanCovariateAtContract[];
};

export type MmrmDesignContract = {
  contract_version?: "model_design.v1" | string;
  response: string;
  subject: string;
  visit: string;
  terms: string[];
  fixed_effects: ModelPredictorContract[];
  coding?: ModelCodingContract;
  term_order?: string[];
  response_visit_policy?: ResponseVisitPolicyContract | null;
  covariance?: string | null;
  reml?: boolean | null;
};

export type ResponseVisitPolicyContract = {
  mode: "post_baseline" | "exclude" | "include";
  levels: string[];
};

export type ModelPredictorContract = {
  variable: string;
  label?: string | null;
  kind: "continuous" | "categorical";
  reference_level?: string | null;
  reference_level_label?: string | null;
  reference_source?: ModelReferenceSource | null;
  levels: string[];
  level_metadata?: ModelLevelContract[];
  terms: ModelTermContract[];
};

export type ModelLevelContract = {
  value: string;
  label: string;
  order: number;
  is_reference?: boolean;
};

export type ModelTermContract = {
  term: string;
  variable: string;
  level?: string | null;
  role?: "intercept" | "main_effect" | "interaction";
  source_variables?: string[];
  factors?: ModelTermFactorContract[];
};

export type ModelTermFactorContract = {
  variable: string;
  level?: string | null;
  kind: "continuous" | "categorical";
};

export type ExecutionFilter = {
  variable: string;
  operator: "eq" | "ne";
  value: string;
};

export type ResultAtomDimension = {
  key: string;
  value: string;
};

export type TableDslDocument = {
  block_id: string;
  source: string;
  pattern?: string;
  dataset?: string;
  source_result_id?: string | null;
  population?: string;
  filters?: ExecutionFilter[];
  safety_overview_rules?: SafetyOverviewRuleContract[];
  visit?: string;
  event?: string;
  layout?: string;
  listing?: {
    columns: string[];
    sort: string[];
    group: string[];
    mask: string[];
    limit?: number | null;
  };
  title?: string;
  statements: Array<{
    kind: "summary" | "contrast" | "listing" | "model";
    target?: string;
    by: string[];
    compare?: string | null;
    reference?: string | null;
    method?: string;
    method_span?: SourceSpan | null;
    subject?: string | null;
    repeated?: string | null;
    report_items: string[];
    compare_items: string[];
    raw_lines: string[];
    closed: boolean;
    span: SourceSpan;
  }>;
  diagnostics: Diagnostic[];
};

export type CanonicalTableV1 = {
  table_id: string;
  version: string;
  semantic_pattern?: string;
  dataset?: string;
  population?: string;
  semantic: {
    grammar_kind?: "summary" | "contrast" | "listing" | "model" | null;
    semantic_pattern?: {
      key: string;
      label?: string | null;
      source: "explicit_dsl" | "default";
    } | null;
    title?: string | null;
    dataset_scope?: { dataset_name: string } | null;
    population_scope?: { variable: string } | null;
    semantic_units: Array<{
      semantic_unit_id: string;
      label: string;
      analysis_variable?: string | null;
      source_statement_index?: number | null;
    }>;
    analysis_variables: Array<{
      name: string;
      role: "analysis" | "formula" | "listing_column" | "unknown";
      source_statement_index: number;
    }>;
    grouping_dimensions: Array<{
      variable: string;
      role: "group" | "treatment" | "visit" | "custom";
      source_statement_index: number;
    }>;
    filters?: ExecutionFilter[];
    comparison_units: Array<{
      comparison_unit_id: string;
      family: "pairwise" | "all_vs_control" | "reference_vs_comparator" | "trend" | "custom";
      group_variable?: string | null;
      reference?: string | null;
      source_statement_index: number;
    }>;
    decision_rules?: Array<{
      rule_id: string;
      family: "superiority" | "non_inferiority" | "equivalence";
      direction?: "higher_better" | "lower_better" | null;
      alpha?: string | null;
      sidedness?: "one_sided" | "two_sided" | null;
      margin?: string | null;
      margin_lower?: string | null;
      margin_upper?: string | null;
      source_statement_index: number;
    }>;
    methods: Array<{
      method_key: string;
      source_statement_index: number;
    }>;
    report_items: string[];
  };
  projection: {
    projection_pattern?: {
      key: string;
      source: "explicit_dsl" | "default";
    } | null;
    row_axes: Array<{
      axis: "row" | "column" | "page";
      role: string;
      source_dimension?: string | null;
      members: Array<{
        member_id: string;
        label: string;
        value?: string | null;
        order: number;
      }>;
    }>;
    column_axes: Array<{
      axis: "row" | "column" | "page";
      role: string;
      source_dimension?: string | null;
      members: Array<{
        member_id: string;
        label: string;
        value?: string | null;
        order: number;
      }>;
    }>;
    metric_bundles: Array<{
      bundle_id: string;
      label: string;
      metrics: Array<{
        metric_key: string;
        label: string;
        required: boolean;
      }>;
    }>;
    cell_slots: Array<{
      slot_id: string;
      row_path: string[];
      column_path: string[];
      metric_key: string;
      expected_result: {
        semantic_unit_id: string;
        metric_key: string;
        method_key?: string | null;
        dimensions: Array<{
          key: string;
          value: string;
        }>;
      };
    }>;
  };
  listing?: {
    columns: Array<{
      key: string;
      label: string;
      masked: boolean;
    }>;
    sort: Array<{
      variable: string;
      direction: "asc" | "desc";
    }>;
    group: string[];
    mask: string[];
    limit?: number | null;
  } | null;
  provenance: {
    source_refs: Array<{
      source_kind: string;
      source_id: string;
      line: number;
    }>;
  };
  execution_plan: ExecutionPlan;
};

export type BoundTableV1 = {
  contract_version: "bound_table.v1";
  table_id: string;
  title: string;
  subtitle: string;
  notes?: string[];
  row_header_label: string;
  display?: BoundTableDisplayV1;
  column_header_layers: string[][];
  body_rows: BoundTableBodyRowV1[];
};

export type BoundTableDisplayV1 = {
  table_kind?: "summary" | "listing";
  row_header_layout: "inline" | "cascade";
  cell_alignment: "center";
};

export type BoundTableBodyRowV1 = {
  row_id: string;
  row_depth?: number;
  row_headers: string[];
  values: BoundTableCellV1[];
};

export type BoundTableCellV1 = {
  slot_id: string;
  metric_key: string;
  text: string;
  status: "bound" | "missing";
  masked?: boolean;
  atom_id?: string | null;
};

export type FigureArtifactV1 = {
  contract_version: "figure_artifact.v1";
  figure_id: string;
  title: string;
  subtitle: string;
  x: FigureAxisV1;
  y: FigureAxisV1;
  series: FigureSeriesV1[];
  layers: FigureLayerV1[];
  layer_plan: FigureLayerRenderPlan;
  guides?: FigureGuideV1[];
  reference_lines?: FigureReferenceLineV1[];
  facets?: FigureFacetV1[];
  panels?: FigurePanelV1[];
  diagnostics: string[];
};

export type FigureGuideV1 = {
  aesthetic: "size" | "alpha" | string;
  title: string;
  entries: FigureGuideEntryV1[];
};

export type FigureGuideEntryV1 = {
  label: string;
  size?: number | null;
  alpha?: number | null;
};

export type FigureAxisV1 = {
  field: string;
  label: string;
  scale: "categorical" | "linear" | "log";
  order: string[];
};

export type FigureFacetV1 = {
  key: string;
  label: string;
  dimensions: ResultAtomDimension[];
};

export type FigureSeriesV1 = {
  key: string;
  label: string;
  style_key?: string | null;
  style_label?: string | null;
  points: FigurePointV1[];
};

export type FigurePointV1 = {
  x: FigureCoordinateValueV1;
  y: FigureCoordinateValueV1;
  value?: number | null;
  interval?: FigureIntervalV1 | null;
  atom_id?: string | null;
  result_ref?: FigurePointResultRefV1 | null;
  box?: FigureBoxSummaryV1;
};

export type FigureCoordinateValueV1 =
  | { kind: "category"; value: string }
  | { kind: "number"; value: number };

export type FigureIntervalV1 = {
  axis: "x" | "y";
  low: number;
  high: number;
};

export type FigurePointResultRefV1 = {
  semantic_unit_id: string;
  metric_key: string;
  dimensions: ResultAtomDimension[];
};

export type FigureBoxSummaryV1 = {
  median: number;
  q1: number;
  q3: number;
  whisker_low?: number | null;
  whisker_high?: number | null;
  outliers?: number[];
};

export type FigureLayerV1 = {
  geom: string;
  stat?: string;
  x?: string | null;
  y?: string | null;
};

export type FigureReferenceLineV1 = {
  axis: "x" | "y";
  value: number;
  label?: string | null;
};

export type FigureLayerRenderPlan = {
  mean_line: boolean;
  mean_point: boolean;
  ci_band: boolean;
  ci_whisker: boolean;
  box?: boolean;
  bar_layer?: boolean;
  grouped_bar_layer?: boolean;
  stacked_bar_layer?: boolean;
  swimmer_layer?: boolean;
  forest_layer?: boolean;
  step_layer?: boolean;
  censor_layer?: boolean;
  heatmap_layer?: boolean;
  text_layer?: boolean;
};

export type FigurePanelV1 = {
  panel_id: string;
  kind: string;
  title: string;
  region?: "left_table" | "right_table" | "bottom_table" | "top_table" | "plot" | null;
  placement?: "left" | "right" | "bottom" | "top" | null;
  columns: FigurePanelColumnV1[];
  rows: FigurePanelRowV1[];
};

export type FigurePanelColumnV1 = {
  key: string;
  label: string;
};

export type FigurePanelRowV1 = {
  key: string;
  label: string;
  row_kind?: "section" | "data" | string | null;
  indent_level?: number | null;
  cells: FigurePanelCellV1[];
};

export type FigurePanelCellV1 = {
  column_key: string;
  text: string;
  atom_id?: string | null;
  result_ref?: FigurePointResultRefV1 | null;
};

export type FigureDslDocument = {
  block_id: string;
  source: string;
  pattern?: string;
  dataset?: string;
  source_result_id?: string | null;
  population?: string;
  title?: string;
  stat?: string;
  method?: string | null;
  model_formula?: string | null;
  term?: string | null;
  overall?: "include" | "exclude" | null;
  sort?: {
    field: string;
    direction: "ascending" | "descending";
  } | null;
  filters?: ExecutionFilter[];
  panels?: Array<{
    kind: string;
    times: string[];
    columns: string[];
  }>;
  mapping: {
    x?: string;
    y?: string;
    series?: string;
    color?: string;
    response?: string;
    reference?: string;
    comparator?: string;
    start?: string;
    linetype?: string;
    shape?: string;
    size?: string;
    alpha?: string;
    jitter?: string;
    event?: string;
    facet: string[];
  };
  layers: Array<{
    geom: string;
    stat?: string;
    mapping: {
      x?: string;
      y?: string;
              series?: string;
              color?: string;
              response?: string;
              reference?: string;
              comparator?: string;
              start?: string;
              linetype?: string;
      shape?: string;
      size?: string;
      alpha?: string;
      jitter?: string;
      event?: string;
      facet: string[];
    };
    raw: string;
    span: SourceSpan;
  }>;
  has_figure: boolean;
  closed: boolean;
  diagnostics: Diagnostic[];
  figure_span?: SourceSpan | null;
};

export type CompiledBlock =
  | {
      kind: "table";
      block: ReportBlock;
      result: {
        canonical: CanonicalTableV1;
        document: TableDslDocument;
        diagnostics: Diagnostic[];
      };
    }
  | {
      kind: "figure";
      block: ReportBlock;
      result: {
        canonical: {
          figure_id: string;
          semantic_pattern?: string;
          dataset?: string;
          source_result_id?: string | null;
          population?: string;
          render_spec: {
            title?: string;
            stat?: string;
            method?: string | null;
            model_formula?: string | null;
            term?: string | null;
            x?: string;
            y?: string;
            series?: string;
            color?: string;
            response?: string;
            reference?: string;
            comparator?: string;
            start?: string;
            linetype?: string;
            shape?: string;
            size?: string;
            alpha?: string;
            jitter?: string;
            event?: string;
            overall?: "include" | "exclude" | null;
            sort?: {
              field: string;
              direction: "ascending" | "descending";
            } | null;
            facet: string[];
            filters?: ExecutionFilter[];
            panels?: Array<{
              kind: string;
              times: string[];
              columns: string[];
            }>;
            layers: Array<{
              geom: string;
              stat?: string;
              x?: string;
              y?: string;
              color?: string;
              series?: string;
              linetype?: string;
              shape?: string;
              size?: string;
              alpha?: string;
              jitter?: string;
            }>;
          };
          required_plugins: string[];
          execution_plan: ExecutionPlan;
        };
        document: FigureDslDocument;
        diagnostics: Diagnostic[];
      };
    }
  | {
      kind: "unsupported";
      block: ReportBlock;
    };

export type CompileReportResponse = {
  blocks: CompiledBlock[];
  diagnostics: Diagnostic[];
  error?: string;
};

export type ReportRunArtifactV1<TArtifacts = unknown, TExecutionOutcome = unknown> = {
  contract_version: "report_run.v1";
  report_id: string;
  run_id: string;
  source_snapshot: {
    source: string;
    source_hash: string;
  };
  compile: {
    contract_version: "report_compile.v1";
    compile_response: CompileReportResponse;
    diagnostics: Diagnostic[];
  };
  execution: {
    status: "completed" | "completed_with_warnings" | "failed";
    outcomes: TExecutionOutcome[];
  };
  dataset_snapshot: ReportDatasetSnapshotV1;
  artifacts: TArtifacts;
  diagnostics: Diagnostic[];
  anchors?: ArtifactAnchorIndexV1 | null;
  provenance?: ReportProvenanceV1 | null;
  review_state?: ReportReviewStateV1 | null;
};

export type TablePatternRegistrySpec = {
  key: string;
  label: string;
  grammar_kind: "summary" | "contrast" | "listing" | "model";
  clinical_domain: string;
  description: string;
  required_slots: string[];
  optional_slots: string[];
  dataset_expectations: string[];
  default_projection_pattern: string;
  compatible_projection_patterns: string[];
  default_stat_policy?: string | null;
  default_execution_policy?: string | null;
  default_report_items: string[];
  validation_rules: {
    required_commands: string[];
    requires_group_axis: boolean;
    forbids_method: boolean;
  };
  dsl_examples: string[];
  template_affinity: string;
  maturity: string;
};

export type FigurePatternRegistrySpec = {
  key: string;
  label: string;
  clinical_domain: string;
  description: string;
  required_slots: string[];
  optional_slots: string[];
  dataset_expectations: string[];
  default_stat?: string | null;
  default_layers: string[];
  allowed_layers: string[];
  default_layout: string;
  compatible_layouts: string[];
  validation_rules: {
    requires_series: boolean;
  };
  dsl_examples: string[];
  template_affinity: string;
  maturity: string;
};
