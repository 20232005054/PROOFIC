export type VariableCatalogEntry = {
  name: string;
  label: string;
  technical_type?: string | null;
  analysis_type?: string | null;
  semantic_role?: string | null;
};

export type VariableSemanticHint = {
  role: string;
  confidence: number;
  rationale: string;
};

export type ValueFrequency = {
  value: string;
  count: number;
};

export type VariablePreview = {
  non_missing_count: number;
  missing_count: number;
  unique_count: number;
  sample_values: string[];
  top_values: ValueFrequency[];
  positive_value_candidates: string[];
  preferred_positive_value?: string | null;
};

export type DatasetProfile = {
  dataset_name: string;
  row_count: number;
  column_count: number;
  missing_cell_count: number;
  key_candidates: string[];
  dataset_class_guess?: string | null;
};

export type DatasetSemanticProfile = {
  dataset_name: string;
  grain: string;
  dataset_class?: string | null;
  subject_id_variable?: string | null;
  treatment_variable?: string | null;
  visit_variable?: string | null;
  population_variables: string[];
};

export type CategoryLevelProfile = {
  value: string;
  label: string;
  order: number;
};

export type ContrastLevelCandidate = {
  value: string;
  label: string;
  provenance: "retained" | "recovered" | "catalog";
  provenance_source?: "dsl" | "normalized_intent" | "control_heuristic" | "domain_catalog" | null;
  provenance_detail?: string | null;
  recommended_control: boolean;
};

export type VariableDomainProfile = {
  domain_kind: "categorical" | "ordinal" | "binary" | "flag";
  levels: CategoryLevelProfile[];
  source: "profiled_data" | "metadata_codelist" | "merged";
};

export type ObservedLevelEvidence = {
  value: string;
  count: number;
};

export type MetadataLevelEvidence = {
  value: string;
  label: string;
  order: number;
};

export type DomainEvidence = {
  observed_levels: ObservedLevelEvidence[];
  metadata_levels: MetadataLevelEvidence[];
  notes: string[];
  preferred_positive_value?: string | null;
};

export type ProjectDatasetSemantics = {
  treatment_variable?: string | null;
  visit_variable?: string | null;
  population_variables?: string[] | null;
};

export type ProjectVariableMetadata = {
  levels: MetadataLevelEvidence[];
  preferred_positive_value?: string | null;
};

export type ProjectMetadata = {
  dataset_semantics?: ProjectDatasetSemantics | null;
  variable_metadata: Record<string, ProjectVariableMetadata>;
};

export type ProfilePayload = {
  dataset_profile: DatasetProfile;
  variable_catalog: VariableCatalogEntry[];
  dataset_semantic_profile: DatasetSemanticProfile;
  variable_semantic_hints: Record<string, VariableSemanticHint[]>;
  variable_previews: Record<string, VariablePreview>;
  variable_domains: Record<string, VariableDomainProfile>;
  domain_evidence: Record<string, DomainEvidence>;
};

export type DatasetSemanticProfileOverride = {
  grain?: string | null;
  dataset_class?: string | null;
  subject_id_variable?: string | null;
  treatment_variable?: string | null;
  visit_variable?: string | null;
  population_variables?: string[] | null;
};

export type VariableProfileOverride = {
  label?: string | null;
  technical_type?: string | null;
  analysis_type?: string | null;
  semantic_role?: string | null;
  semantic_hints?: VariableSemanticHint[] | null;
};

export type ProfileOverrides = {
  dataset_semantic_profile?: DatasetSemanticProfileOverride | null;
  variable_overrides: Record<string, VariableProfileOverride>;
};

export type ProfileNotice = {
  level: "Error" | "Warning" | "Hint";
  code: string;
  message: string;
  target?: string | null;
};

export type StoredProfile = {
  profile_name: string;
  dataset_name: string;
  raw_data_ref?: string | null;
  file_path?: string | null;
  profiling_version: string;
  notices: ProfileNotice[];
  inferred_profile: ProfilePayload;
  overrides: ProfileOverrides;
  resolved_profile: ProfilePayload;
};

export type ProfileDatasetCommand = {
  dataset_name: string;
  raw_data_ref?: string | null;
  file_path?: string | null;
  csv_text?: string | null;
  project_metadata?: ProjectMetadata | null;
};

export type ProfileDatasetResult = {
  profile_name: string;
  profile: StoredProfile;
};

export type ProfileSampleRow = {
  row_index: number;
  note?: string | null;
  values: Record<string, string>;
};

export type ProfileVariableReviewItem = {
  name: string;
  label: string;
  technical_type?: string | null;
  analysis_type?: string | null;
  semantic_role?: string | null;
  semantic_hints: VariableSemanticHint[];
};

export type ProfileReviewPacket = {
  dataset_name: string;
  profile_name: string;
  user_goal?: string | null;
  dataset_summary: DatasetProfile;
  dataset_semantic_summary: DatasetSemanticProfile;
  focus_variables: ProfileVariableReviewItem[];
  domain_focus: DomainFocusItem[];
  sample_rows: ProfileSampleRow[];
  notices: ProfileNotice[];
};

export type DomainFocusItem = {
  variable: string;
  role: string;
  domain: VariableDomainProfile;
  evidence: DomainEvidence;
};

export type DatasetFieldSuggestion = {
  field: string;
  value?: string | null;
  values?: string[] | null;
  reason?: string | null;
};

export type VariableFieldSuggestion = {
  variable: string;
  field: string;
  value?: string | null;
  values?: string[] | null;
  reason?: string | null;
};

export type ProfileSuggestionBatch = {
  dataset_changes: DatasetFieldSuggestion[];
  variable_changes: VariableFieldSuggestion[];
};

export type ProfileOverridePatch = {
  dataset_semantic_profile?: DatasetSemanticProfileOverride | null;
  variable_overrides: Record<string, VariableProfileOverride>;
};

export type CompileDslRequest = {
  source: string;
  dataset_name: string;
  dataset_semantic_profile?: DatasetSemanticProfile | null;
  variable_catalog: VariableCatalogEntry[];
  variable_domains: Record<string, VariableDomainProfile>;
};

export type CompileDslResponse = {
  document?: unknown | null;
  authoring: CompileDslAuthoringSnapshot;
  normalized_summaries: unknown[];
  normalized_contrasts: NormalizedContrastIntentSnapshot[];
  summary_contracts?: CompiledSummaryContractSnapshot[];
  contrast_contracts?: CompiledContrastContractSnapshot[];
  diagnostics: Array<{
    severity?: string;
    message: string;
    span?: { start: number; end: number };
  }>;
};

export type AuthoringBlockKind = "summary" | "contrast";

export type AuthoringBindingSnapshot = {
  dataset_name?: string | null;
  group_by?: string | null;
  population_variable?: string | null;
  visit_variable?: string | null;
  visit_value?: string | null;
  visit_mode?: "filter" | "axis" | null;
  where_clauses: string[];
};

export type SummaryAuthoringSnapshotPayload = {
  block_index: number;
  binding: AuthoringBindingSnapshot;
  variables: string[];
  ordinal_variables: string[];
  compare_result_columns: string[];
  continuous_compare_policy: string;
  categorical_compare_policy: string;
  normality_rule: string;
  normality_alpha: string;
  expected_count_threshold: string;
  sparse_cell_ratio_threshold: string;
  small_sample_total_threshold: string;
  p_value_digits: string;
  p_value_floor: string;
  p_value_style: string;
  method_name?: string | null;
  continuous_stats: string[];
  categorical_stats: string[];
  binary_stats: string[];
  compare_enabled: boolean;
  compare_method_name?: string | null;
  adjust_variables: string[];
  report_items: string[];
};

export type ContrastAuthoringSnapshotPayload = {
  block_index: number;
  binding: AuthoringBindingSnapshot;
  endpoint_variable?: string | null;
  analysis_variable?: string | null;
  response_variable?: string | null;
  method_name?: string | null;
  subject_variable?: string | null;
  success_level?: string | null;
  compare_strategy?: string | null;
  reference_level?: string | null;
  comparator_levels: string[];
  effect_type?: string | null;
  paired_variable?: string | null;
  paired_strategy?: string | null;
  paired_reference_level?: string | null;
  paired_comparator_levels: string[];
  decision_family?: string | null;
  decision_direction?: string | null;
  decision_margin?: string | null;
  decision_margin_lower?: string | null;
  decision_margin_upper?: string | null;
  alpha?: string | null;
  sidedness?: string | null;
  adjust_variables: string[];
  report_items: string[];
};

export type CompileDslAuthoringSnapshot = {
  active_block_kind?: AuthoringBlockKind | null;
  active_block_index?: number | null;
  summary_snapshots: SummaryAuthoringSnapshotPayload[];
  contrast_snapshots: ContrastAuthoringSnapshotPayload[];
};

export type RenderHtmlRequest = {
  compile_request: CompileDslRequest;
  compile_response?: CompileDslResponse | null;
  active_block_index?: number | null;
  dataset_semantic_profile: DatasetSemanticProfile;
  csv_text: string;
  preview_mode?: PreviewMode;
};

export type RenderHtmlResponse = {
  html: string;
  diagnostics: string[];
  layout_graph: TableLayoutGraph;
  provenance_index: ProvenanceIndex;
  preview_mode: PreviewMode;
};

export type PreviewMode = "shell" | "final";

export type TableLayoutGraph = {
  version: string;
  table_id: string;
  axes: AxisForestBundle;
  regions: LayoutRegionMap;
  grid: LayoutCell[];
  footnotes: FootnoteBinding[];
  display_rules: DisplayRuleSnapshot[];
};

export type AxisForestBundle = {
  row: AxisForest;
  column: AxisForest;
  page: AxisForest;
};

export type AxisForest = {
  axis: string;
  root_ids: string[];
  nodes: Record<string, AxisNode>;
  leaf_ids: string[];
  max_depth: number;
};

export type AxisNode = {
  id: string;
  axis: string;
  role: string;
  label: string;
  short_label?: string | null;
  order: number;
  depth: number;
  parent_id?: string | null;
  parent_chain: string[];
  child_ids: string[];
  sibling_key: string;
  lineage_key: string;
  leaf_span: number;
  header_depth_span: number;
  semantics: AxisNodeSemantics;
  render_hints: AxisNodeRenderHints;
  provenance_id: string;
};

export type AxisNodeSemantics = {
  variable?: string | null;
  level?: string | null;
  measure?: string | null;
  statistic?: string | null;
  unit?: string | null;
  cohort_size?: number | null;
  cohort_size_mode: string;
  population_ref?: string | null;
  visit_ref?: string | null;
  semantic_tags: string[];
};

export type AxisNodeRenderHints = {
  css_role: string;
  sticky: boolean;
  emphasize: boolean;
  indentation_level?: number | null;
  suppress_repeat_label: boolean;
};

export type LayoutRegionMap = {
  corner: GridRegion;
  column_header: GridRegion;
  row_header: GridRegion;
  body: GridRegion;
  footer?: GridRegion | null;
};

export type GridRegion = {
  row_start: number;
  row_end: number;
  column_start: number;
  column_end: number;
};

export type LayoutCell = {
  id: string;
  kind: string;
  region: string;
  grid_row: number;
  grid_column: number;
  rowspan: number;
  colspan: number;
  text: string;
  row_axis_path: string[];
  column_axis_path: string[];
  page_axis_path: string[];
  row_leaf_id?: string | null;
  column_leaf_id?: string | null;
  page_leaf_id?: string | null;
  value_ref?: ValueRef | null;
  render_hints: LayoutCellRenderHints;
  provenance_id: string;
};

export type LayoutCellRenderHints = {
  css_class?: string | null;
  text_align: string;
  clickable: boolean;
  emphasize: boolean;
};

export type ValueRef = {
  result_key: string;
  value_kind: string;
  formatter?: string | null;
};

export type FootnoteBinding = {
  id: string;
  marker: string;
  text: string;
  anchor_cell_ids: string[];
  provenance_id: string;
};

export type DisplayRuleSnapshot = {
  id: string;
  rule_kind: string;
  target_ids: string[];
  resolved_value: string;
  source: string;
};

export type DslRef = {
  document_id: string;
  statement_refs: string[];
};

export type DatasetRef = {
  dataset_name: string;
  subset?: string | null;
};

export type FilterRef = {
  source_kind: string;
  expression: string;
  statement_ref: string;
};

export type RuleRefs = {
  summary_kind: string;
  metrics: string[];
  compare?: string | null;
  rule_origin: string[];
};

export type BindingRef = {
  row_path: string[];
  column_path: string[];
  page_path: string[];
};

export type CellProvenance = {
  cell_id: string;
  result_key: string;
  dsl_ref: DslRef;
  dataset_ref: DatasetRef;
  filter_refs: FilterRef[];
  variable_refs: string[];
  rule_refs: RuleRefs;
  binding_ref: BindingRef;
  default_resolution_trace: DefaultResolutionStep[];
  execution_nodes: ExecutionNode[];
};

export type StructuralRef = {
  node_id?: string | null;
  parent_id?: string | null;
  parent_chain: string[];
  lineage_key?: string | null;
  row_axis_path: string[];
  column_axis_path: string[];
  page_axis_path: string[];
};

export type LayoutDisplayRuleRef = {
  rule_kind: string;
  target_ids: string[];
  resolved_value: string;
  source: string;
};

export type LayoutNodeProvenance = {
  id: string;
  object_kind: string;
  axis?: string | null;
  role: string;
  dsl_ref: DslRef;
  dataset_ref: DatasetRef;
  filter_refs: FilterRef[];
  structural_ref: StructuralRef;
  display_rules: LayoutDisplayRuleRef[];
  execution_nodes: ExecutionNode[];
};

export type ProvenanceIndex = {
  cells: Record<string, CellProvenance>;
  value_cells: Record<string, CellProvenance>;
  layout_nodes: Record<string, LayoutNodeProvenance>;
};

export type DefaultResolutionStep = {
  field: string;
  resolved_value: string;
  origin: string;
  reason: string;
  source: string;
};

export type ExecutionNode = {
  node_id: string;
  stage: string;
  label: string;
  engine: string;
  detail: string;
};

export type RawDatasetRecord = {
  datasetContextId: string;
  datasetId: string;
  datasetName: string;
  versionNumber: number;
  rawDataRef: string;
  profileName: string;
  fileName: string;
  csvText: string;
  importedAt: string;
};

export type DatasetContextSummary = {
  datasetContextId: string;
  datasetId: string;
  datasetName: string;
  versionNumber: number;
  fileName?: string | null;
  rawDataRef: string;
  profileName?: string | null;
  rowCount?: number | null;
  columnCount?: number | null;
  datasetClass?: string | null;
  importedAt: string;
  profileReady: boolean;
};

export type DslMutation = {
  lineNumber: number;
  lineText: string;
  reason: string;
};

export type ApplyAuthoringMutationRequest = {
  source: string;
  block_index?: number | null;
  action: AuthoringMutationAction;
};

export type AuthoringCompileContext = {
  dataset_name: string;
  dataset_semantic_profile?: DatasetSemanticProfile | null;
  variable_catalog: VariableCatalogEntry[];
  variable_domains: Record<string, VariableDomainProfile>;
};

export type ApplyAuthoringMutationCompileRequest = {
  source: string;
  block_index?: number | null;
  action: AuthoringMutationAction;
  compile_context: AuthoringCompileContext;
};

export type AuthoringMutationAction =
  | {
      kind: "apply_population_selection";
      variable_name: string;
      selected_value: string;
    }
  | {
      kind: "apply_visit_selection";
      variable_name: string;
      selected_value: string;
    }
  | {
      kind: "apply_visit_axis";
      variable_name: string;
    }
  | {
      kind: "remove_visit_axis";
    }
  | {
      kind: "add_variable_to_summary";
      variable_name: string;
    }
  | {
      kind: "set_summary_variables";
      variable_names: string[];
    }
  | {
      kind: "set_summary_ordinal_variables";
      variable_names: string[];
    }
  | {
      kind: "set_summary_stats";
      variable_kind: "continuous" | "categorical" | "binary";
      metric_names: string[];
    }
  | {
      kind: "set_summary_group_by";
      variable_name: string;
    }
  | {
      kind: "write_where_filter";
      variable_name: string;
      value: string;
    }
  | {
      kind: "set_summary_method";
      method_name: string;
    }
  | {
      kind: "set_summary_compare";
      enabled: boolean;
      method_name: string;
    }
  | {
      kind: "set_summary_compare_result_columns";
      column_names: string[];
    }
  | {
      kind: "set_summary_compare_policy";
      variable_kind: "continuous" | "categorical";
      policy_name: string;
    }
  | {
      kind: "set_summary_compare_setting";
      setting_name: string;
      setting_value: string;
    }
  | {
      kind: "set_summary_report_items";
      report_items: string[];
    }
  | {
      kind: "set_summary_adjust_variables";
      variable_names: string[];
    }
  | {
      kind: "set_contrast_response_variable";
      variable_name: string;
    }
  | {
      kind: "set_contrast_group_by";
      variable_name: string;
    }
  | {
      kind: "set_contrast_subject_variable";
      variable_name: string;
    }
  | {
      kind: "set_contrast_success_level";
      success_level: string;
    }
  | {
      kind: "set_contrast_compare_strategy";
      strategy: string;
      reference_level?: string | null;
    }
  | {
      kind: "set_contrast_compare_reference";
      reference_level: string;
      comparator_levels: string[];
    }
  | {
      kind: "set_contrast_effect_type";
      effect_type: string;
    }
  | {
      kind: "set_contrast_decision";
      family: string;
      direction?: string | null;
      margin?: string | null;
      margin_lower?: string | null;
      margin_upper?: string | null;
    }
  | {
      kind: "set_contrast_alpha";
      alpha: string;
    }
  | {
      kind: "set_contrast_sidedness";
      sidedness: string;
    }
  | {
      kind: "set_contrast_paired_variable";
      variable_name: string;
    }
  | {
      kind: "set_contrast_paired_strategy";
      strategy: string;
      reference_level?: string | null;
    }
  | {
      kind: "set_contrast_paired_reference";
      reference_level: string;
      comparator_levels: string[];
    }
  | {
      kind: "remove_contrast_paired";
    };

export type ApplyAuthoringMutationResponse = {
  next_source: string;
  line_index: number;
  line_text: string;
};

export type ApplyAuthoringMutationCompileResponse = {
  mutation: ApplyAuthoringMutationResponse;
  compile_response: CompileDslResponse;
};

export type DslBindingSnapshot = {
  datasetName: string | null;
  groupBy: string | null;
  populationVariable: string | null;
  visitVariable: string | null;
  visitValue: string | null;
  visitMode: "filter" | "axis" | null;
  whereClauses: string[];
};

export type DslAlgorithmSnapshot = {
  methodName: string | null;
  compareEnabled: boolean;
  compareMethodName: string | null;
  compareResultColumns: string[];
  continuousComparePolicy: string | null;
  categoricalComparePolicy: string | null;
  normalityRule: string | null;
  normalityAlpha: string | null;
  expectedCountThreshold: string | null;
  sparseCellRatioThreshold: string | null;
  smallSampleTotalThreshold: string | null;
  pValueDigits: string | null;
  pValueFloor: string | null;
  pValueStyle: string | null;
  continuousStats: string[];
  categoricalStats: string[];
  binaryStats: string[];
  ordinalVariables: string[];
  subjectVariable: string | null;
  successLevel: string | null;
  compareStrategy: string | null;
  referenceLevel: string | null;
  comparatorLevels: string[];
  effectType: string | null;
  pairedVariable: string | null;
  pairedStrategy: string | null;
  pairedReferenceLevel: string | null;
  pairedComparatorLevels: string[];
  decisionFamily: string | null;
  decisionDirection: string | null;
  decisionMargin: string | null;
  decisionMarginLower: string | null;
  decisionMarginUpper: string | null;
  alpha: string | null;
  sidedness: string | null;
  adjustVariables: string[];
  reportItems: string[];
};

// 这两个类型先作为显式边界声明，帮助后续把过渡态 DslAlgorithmSnapshot
// 进一步拆成 summary / contrast 各自的 store，而不再让字段语义继续混装。
export type SummaryAuthoringSnapshot = Pick<
  DslAlgorithmSnapshot,
  | "methodName"
  | "compareEnabled"
  | "compareMethodName"
  | "compareResultColumns"
  | "continuousComparePolicy"
  | "categoricalComparePolicy"
  | "normalityRule"
  | "normalityAlpha"
  | "expectedCountThreshold"
  | "sparseCellRatioThreshold"
  | "smallSampleTotalThreshold"
  | "pValueDigits"
  | "pValueFloor"
  | "pValueStyle"
  | "continuousStats"
  | "categoricalStats"
  | "binaryStats"
  | "ordinalVariables"
  | "adjustVariables"
  | "reportItems"
> & {
  analysisVariables?: string[];
  groupVariable?: string | null;
};

export type ContrastAuthoringSnapshot = Pick<
  DslAlgorithmSnapshot,
  | "methodName"
  | "subjectVariable"
  | "successLevel"
  | "compareStrategy"
  | "referenceLevel"
  | "comparatorLevels"
  | "effectType"
  | "pairedVariable"
  | "pairedStrategy"
  | "pairedReferenceLevel"
  | "pairedComparatorLevels"
  | "decisionFamily"
  | "decisionDirection"
  | "decisionMargin"
  | "decisionMarginLower"
  | "decisionMarginUpper"
  | "alpha"
  | "sidedness"
  | "adjustVariables"
  | "reportItems"
>;

export type VariableRefSnapshot = {
  value: string;
};

export type ValueWithOriginSnapshot<T> = {
  value: T;
  origin: string;
};

export type NormalizedContrastIntentSnapshot = {
  response_variable: VariableRefSnapshot;
  subject_variable: ValueWithOriginSnapshot<VariableRefSnapshot | null>;
  binary_success_level: ValueWithOriginSnapshot<string | null>;
  contrast_scope: {
    compare_strategy: string;
    visit_axis?: VariableRefSnapshot | null;
    reference?: {
      level_value: string;
    } | null;
    paired_variable?: VariableRefSnapshot | null;
    paired_compare_strategy?: string | null;
    paired_reference?: {
      level_value: string;
    } | null;
    paired_comparators?: Array<{
      level_value: string;
    }>;
    time_ref?: {
      time_variable: VariableRefSnapshot;
      level_value: string;
    } | null;
    time_target?: {
      time_variable: VariableRefSnapshot;
      level_value: string;
    } | null;
  };
  estimand: ValueWithOriginSnapshot<{
    effect_type: string;
  }>;
};

export type CompiledContrastContractSnapshot = {
  block_index: number;
  plugin_binding_hint: {
    method_name: string;
    plugin_key: string;
  };
};

export type CompiledSummaryContractSnapshot = {
  block_index: number;
  intent?: unknown;
  axis_resolution?: unknown;
};

export type PluginBlockKind = "summary" | "model" | "contrast";
export type PluginSelectionMode = "single" | "multiple";
export type PluginValueSourceKind =
  | "analysis_variables"
  | "group_variable"
  | "variable_catalog"
  | "report_catalog"
  | "static_options";
export type PluginParameterValueType = "boolean" | "integer" | "number" | "string" | "enum";
export type PluginInputRole =
  | "method"
  | "response_variable"
  | "analysis_variable"
  | "group_variable"
  | "covariate"
  | "subject_variable"
  | "time_variable"
  | "visit_variable"
  | "population_variable"
  | "filter"
  | "metric"
  | "contrast"
  | "policy"
  | "repeated_measure"
  | "stratification"
  | "custom";
export type PluginFamily =
  | "summary"
  | "group_comparison"
  | "regression"
  | "mixed_effects"
  | "survival"
  | "custom";
export type PluginReportItemKind = "atomic" | "composite";
export type PluginProjectionRenderMode = "single_value_cell" | "composite_text_cell";

export type PluginInputControl = {
  role: PluginInputRole;
  label: string;
  required: boolean;
  selection_mode: PluginSelectionMode;
  value_source: PluginValueSourceKind;
  allowed_variable_kinds: string[];
};

export type PluginParameterControl = {
  key: string;
  label: string;
  value_type: PluginParameterValueType;
  required: boolean;
  options: string[];
  default_value?: string | null;
};

export type PluginReportItemCapability = {
  key: string;
  label: string;
  kind: PluginReportItemKind;
  value_fields: string[];
  render_mode: PluginProjectionRenderMode;
  description: string;
};

export type PluginCapabilityDescriptor = {
  method_name: string;
  plugin_key: string;
  family: PluginFamily;
  supported_block_kinds: PluginBlockKind[];
  input_controls: PluginInputControl[];
  parameter_controls: PluginParameterControl[];
  report_items: PluginReportItemCapability[];
  default_report_items: string[];
};

export type BootstrapStage =
  | "idle"
  | "reading_raw"
  | "checking_profile"
  | "reprofiling"
  | "hydrating"
  | "compiling"
  | "ready"
  | "error";

export type WorkbenchAuthoringMode = "summary" | "contrast";

export type WorkbenchAuthoringBlockEntry = {
  blockIndex: number;
  mode: WorkbenchAuthoringMode;
  title: string;
  subtitle: string;
};
