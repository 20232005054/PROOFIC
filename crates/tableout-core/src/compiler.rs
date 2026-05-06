use serde::{Deserialize, Serialize};

use crate::{
    canonical::{
        AnalysisVariableRef, AnalysisVariableRole, CanonicalListingSpec, CanonicalSourceRef,
        CanonicalTableProjection, CanonicalTableProvenance, CanonicalTableSemantic, CellSlotSpec,
        ComparisonFamily, ComparisonUnitRef, DatasetScopeRef, DecisionDirection,
        DecisionRuleFamily, DecisionRuleRef, DecisionSidedness, FilterOperator, FilterPredicateRef,
        GroupingDimensionRef, GroupingRole, ListingColumnSpec, ListingSortDirection,
        ListingSortSpec, MethodRef, MetricBundleSpec, MetricSlotSpec, PatternSourceKind,
        PopulationScopeRef, ProjectionAxisKind, ProjectionAxisMember, ProjectionAxisSpec,
        ProjectionPatternRef, ProjectionRowHeaderLayout, ResultAtomDimensionSelector,
        ResultAtomSelector, SemanticPatternRef, SemanticUnitRef, TableGrammarKind,
    },
    metric_format::{ci_level_from_metric_key, ci_metric_key_for_level, metric_format_spec},
    plugins,
    profile::{DatasetProfile, LevelPathProfile, VariableProfileRole, VariableValueType},
    registry::{projection_pattern_by_key, semantic_pattern_by_key},
    CanonicalTable, TableDslDocument,
};
use report_shared::{
    ComparisonContract, ComparisonStratifierContract, CovariateAtSource, ExecutionFilter,
    ExecutionFilterOperator, ExecutionNode, ExecutionPlan, ExecutionResultContract,
    LsMeanAtContract, LsMeanCovariateAtContract, LsMeanCovariateAtStrategy, LsMeanRequestContract,
    MissingPairStrategy, MmrmDesignContract, ModelCodingContract, ModelDesignContract,
    ModelLevelContract, ModelPredictorContract, ModelPredictorKind, ModelReferenceSource,
    ModelTermContract, ModelTermFactorContract, ModelTermRole, PairedDifferenceDirection,
    PairedValueMode, PairedWithinSubjectContract, ResponseVisitPolicyContract,
    ResponseVisitPolicyMode, SafetyOverviewRuleContract,
};
use report_shared::{Diagnostic, SourceSpan};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableCompileRequest {
    pub block_id: String,
    pub source: String,
    #[serde(default)]
    pub dataset_profiles: Vec<DatasetProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableCompileResponse {
    pub document: TableDslDocument,
    pub canonical: CanonicalTable,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn compile_table_block(request: TableCompileRequest) -> TableCompileResponse {
    let document = TableDslDocument::from_source(&request.block_id, &request.source);
    let diagnostics = validate_document(&document, &request.dataset_profiles);
    let required_plugins = infer_required_plugins(&document);
    let semantic = build_semantic(&document, &request.dataset_profiles);
    let projection = build_projection(&document, &required_plugins, &request.dataset_profiles);
    let listing = build_listing_spec(&document, &request.dataset_profiles);
    let execution_plan = build_execution_plan(
        &required_plugins,
        &projection,
        &semantic.filters,
        &document,
        &request.dataset_profiles,
    );

    let canonical = CanonicalTable {
        table_id: request.block_id,
        version: "tableout.canonical.v1".to_string(),
        semantic_pattern: document.pattern.clone(),
        dataset: document.dataset.clone(),
        population: document.population.clone(),
        semantic,
        projection,
        listing,
        provenance: build_provenance(&document),
        execution_plan,
    };

    TableCompileResponse {
        document,
        canonical,
        diagnostics,
    }
}

fn build_execution_plan(
    required_plugins: &[String],
    projection: &CanonicalTableProjection,
    filters: &[FilterPredicateRef],
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> ExecutionPlan {
    let base_plan = plugins::execution_plan_for_methods(required_plugins);
    let mut nodes = Vec::new();

    for base_node in base_plan.nodes {
        let matching_slots = projection
            .cell_slots
            .iter()
            .filter(|slot| {
                slot.expected_result
                    .method_key
                    .as_deref()
                    .is_none_or(|method_key| method_key == base_node.method_key)
            })
            .collect::<Vec<_>>();

        if matching_slots.is_empty() {
            nodes.push(base_node);
            continue;
        }

        let disambiguate_semantic_unit = dedupe(
            matching_slots
                .iter()
                .map(|slot| slot.expected_result.semantic_unit_id.clone())
                .collect(),
        )
        .len()
            > 1;

        let slot_groups = if base_node.method_key == "survival.rmst_contrast" {
            group_slots_by_comparison_id(&matching_slots)
        } else if is_model_fit_method(&base_node.method_key)
            && !model_fit_uses_comparison_contract(document, &base_node.method_key)
        {
            group_slots_by_semantic_unit(&matching_slots)
        } else {
            group_slots_by_result_dimensions(&matching_slots)
        };

        for (group_index, slot_group) in slot_groups.into_iter().enumerate() {
            let first_slot = slot_group[0];
            let dimensions = if base_node.method_key == "survival.rmst_contrast" {
                comparison_id_dimensions_for_slot(first_slot)
            } else if is_model_fit_method(&base_node.method_key)
                && !model_fit_uses_comparison_contract(document, &base_node.method_key)
            {
                Vec::new()
            } else {
                first_slot
                    .expected_result
                    .dimensions
                    .iter()
                    .map(|dimension| report_shared::ResultAtomDimension {
                        key: dimension.key.clone(),
                        value: dimension.value.clone(),
                    })
                    .collect::<Vec<_>>()
            };
            let metrics = dedupe(
                slot_group
                    .iter()
                    .map(|slot| slot.expected_result.metric_key.clone())
                    .filter(|metric| !is_decision_derived_metric(metric))
                    .collect(),
            );
            let node_id = execution_node_id(
                &base_node,
                disambiguate_semantic_unit
                    .then_some(first_slot.expected_result.semantic_unit_id.as_str()),
                &dimensions,
                group_index,
            );
            nodes.push(ExecutionNode {
                node_id,
                method_key: base_node.method_key.clone(),
                scope: base_node.scope,
                loading: base_node.loading.clone(),
                input_roles: base_node.input_roles.clone(),
                output_fields: base_node.output_fields.clone(),
                result_contract: Some(ExecutionResultContract {
                    semantic_unit_id: first_slot.expected_result.semantic_unit_id.clone(),
                    metrics,
                    ci_level: decision_ci_level(document),
                    comparison: if is_model_fit_method(&base_node.method_key)
                        && !model_fit_uses_comparison_contract(document, &base_node.method_key)
                    {
                        None
                    } else {
                        comparison_contract_for_slot(document, dataset_profiles, first_slot)
                    },
                    paired: paired_contract_for_dimensions(document, &dimensions),
                    binary_success_values: binary_success_values_for_document(document),
                    binary_effect: binary_effect_for_document(document, &base_node.method_key),
                    binary_ci_method: binary_ci_method_for_document(document),
                    binary_test_method: binary_test_method_for_document(document),
                    binary_group_ci_method: binary_group_ci_method_for_document(document),
                    binary_strata: binary_strata_for_document(document),
                    binary_standardization: binary_standardization_for_document(document),
                    dimensions,
                    filters: execution_filters_for_result_contract(
                        document,
                        filters,
                        &base_node.method_key,
                        dataset_profiles,
                    ),
                    safety_overview_rules: safety_overview_rules_for_document(document),
                    model_design: if is_model_fit_method(&base_node.method_key) {
                        model_design_for_document(document, dataset_profiles, &base_node.method_key)
                    } else {
                        None
                    },
                    mmrm_design: if base_node.method_key == "mmrm.fit" {
                        mmrm_design_for_document(document, dataset_profiles)
                    } else {
                        None
                    },
                    lsmeans: lsmeans_for_document(
                        document,
                        dataset_profiles,
                        &base_node.method_key,
                    ),
                }),
            });
        }
    }

    ExecutionPlan { nodes }
}

fn is_decision_derived_metric(metric_key: &str) -> bool {
    matches!(
        metric_key,
        "margin" | "margin_lower" | "margin_upper" | "decision"
    )
}

fn decision_ci_level(document: &TableDslDocument) -> Option<String> {
    if let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.decision_rule.is_some())
    {
        return decision_ci_level_for_statement(statement);
    }
    document
        .statements
        .iter()
        .flat_map(|statement| statement.report_items.iter())
        .find_map(|metric| ci_level_from_metric_key(metric))
        .map(format_ci_level)
}

fn binary_statement(document: &TableDslDocument) -> Option<&crate::dsl::TableStatement> {
    document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)
}

fn binary_success_values_for_document(document: &TableDslDocument) -> Vec<String> {
    binary_statement(document)
        .map(|statement| statement.success_values.clone())
        .unwrap_or_default()
}

fn binary_effect_for_document(document: &TableDslDocument, method_key: &str) -> Option<String> {
    binary_statement(document)
        .and_then(|statement| statement.binary_effect.clone())
        .or_else(|| match method_key {
            "binary.risk_difference" => Some("risk_difference".to_string()),
            "binary.risk_ratio" => Some("risk_ratio".to_string()),
            "binary.odds_ratio" | "logistic.fit" => Some("odds_ratio".to_string()),
            _ => None,
        })
}

fn binary_ci_method_for_document(document: &TableDslDocument) -> Option<String> {
    binary_statement(document).and_then(|statement| statement.binary_ci_method.clone())
}

fn binary_test_method_for_document(document: &TableDslDocument) -> Option<String> {
    binary_statement(document).and_then(|statement| statement.binary_test_method.clone())
}

fn binary_group_ci_method_for_document(document: &TableDslDocument) -> Option<String> {
    binary_statement(document).and_then(|statement| statement.binary_group_ci_method.clone())
}

fn binary_strata_for_document(document: &TableDslDocument) -> Vec<String> {
    binary_statement(document)
        .map(|statement| statement.strata.clone())
        .unwrap_or_default()
}

fn binary_standardization_for_document(document: &TableDslDocument) -> Option<String> {
    binary_statement(document).and_then(|statement| statement.binary_standardization.clone())
}

fn model_fit_uses_comparison_contract(document: &TableDslDocument, method_key: &str) -> bool {
    method_key == "logistic.fit"
        && document.statements.iter().any(|statement| {
            statement.kind == crate::dsl::TableStatementKind::Contrast
                && statement.compare.is_some()
        })
}

fn comparison_contract_for_slot(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    slot: &CellSlotSpec,
) -> Option<ComparisonContract> {
    let comparison_id = slot
        .expected_result
        .dimensions
        .iter()
        .find(|dimension| dimension.key == "comparison_id")
        .map(|dimension| dimension.value.clone())?;
    let parsed = parse_comparison_member_id(&comparison_id)?;
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)?;
    let family = statement
        .compare
        .clone()
        .unwrap_or_else(|| "reference_vs_comparator".to_string());
    let family_size = comparison_family_size_hint(document, statement, dataset_profiles, &family);
    Some(ComparisonContract {
        comparison_id,
        family,
        group_variable: parsed.group_variable,
        reference: parsed.reference,
        comparator: parsed.comparator,
        stratifiers: parsed
            .stratifiers
            .into_iter()
            .map(|(variable, value)| ComparisonStratifierContract { variable, value })
            .collect(),
        family_size,
    })
}

fn paired_contract_for_document(
    document: &TableDslDocument,
) -> Option<PairedWithinSubjectContract> {
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.pair.is_some())?;
    let pair = statement.pair.as_ref()?;
    let subject_variable = statement.subject.clone()?;
    match pair.mode {
        crate::dsl::TablePairMode::Wide => Some(PairedWithinSubjectContract {
            subject_variable,
            value_mode: PairedValueMode::Wide,
            before_variable: pair.before.clone(),
            after_variable: pair.after.clone(),
            value_variable: None,
            within_variable: None,
            reference: None,
            comparator: None,
            difference_direction: PairedDifferenceDirection::AfterMinusBefore,
            missing_pair_strategy: MissingPairStrategy::CompletePairs,
        }),
        crate::dsl::TablePairMode::Long => Some(PairedWithinSubjectContract {
            subject_variable,
            value_mode: PairedValueMode::Long,
            before_variable: None,
            after_variable: None,
            value_variable: statement
                .target
                .as_deref()
                .and_then(|target| parse_target_variables(target).into_iter().next()),
            within_variable: pair.within_variable.clone(),
            reference: pair.reference.clone(),
            comparator: pair.comparator.clone(),
            difference_direction: PairedDifferenceDirection::AfterMinusBefore,
            missing_pair_strategy: MissingPairStrategy::CompletePairs,
        }),
    }
}

fn paired_contract_for_dimensions(
    document: &TableDslDocument,
    dimensions: &[report_shared::ResultAtomDimension],
) -> Option<PairedWithinSubjectContract> {
    let mut contract = paired_contract_for_document(document)?;
    if contract.value_mode == PairedValueMode::Long {
        if let Some(comparator) = dimensions
            .iter()
            .find(|dimension| dimension.key == "paired_comparison")
            .map(|dimension| dimension.value.clone())
        {
            contract.comparator = Some(comparator);
        }
    }
    Some(contract)
}

fn comparison_family_size_hint(
    document: &TableDslDocument,
    statement: &crate::dsl::TableStatement,
    dataset_profiles: &[DatasetProfile],
    family: &str,
) -> Option<usize> {
    let members = if document.pattern.as_deref() == Some("model_lsmean_contrast_table") {
        model_lsmean_contrast_axis_members(document, dataset_profiles)
    } else {
        comparison_axis_members(document, statement, family, dataset_profiles)
    };
    let count = members
        .iter()
        .filter(|member| parse_comparison_member_id(&member.member_id).is_some())
        .count();
    (count > 0).then_some(count)
}

fn execution_filters_for_result_contract(
    document: &TableDslDocument,
    filters: &[FilterPredicateRef],
    method_key: &str,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ExecutionFilter> {
    let estimand_only_filter = estimand_only_filter_variable(document, method_key);
    let mut execution_filters = filters
        .iter()
        .filter(|filter| {
            estimand_only_filter
                .as_deref()
                .is_none_or(|variable| filter.variable != variable)
        })
        .map(|filter| ExecutionFilter {
            variable: filter.variable.clone(),
            operator: match filter.operator {
                FilterOperator::Eq => ExecutionFilterOperator::Eq,
                FilterOperator::Ne => ExecutionFilterOperator::Ne,
            },
            value: filter.value.clone(),
        })
        .collect::<Vec<_>>();

    for (visit, baseline) in
        response_visit_exclusion_filters(document, dataset_profiles, method_key)
    {
        if !execution_filters
            .iter()
            .any(|filter| filter.variable == visit && filter.value == baseline)
        {
            execution_filters.push(ExecutionFilter {
                variable: visit,
                operator: ExecutionFilterOperator::Ne,
                value: baseline,
            });
        }
    }

    execution_filters
}

fn estimand_only_filter_variable(document: &TableDslDocument, method_key: &str) -> Option<String> {
    if document.pattern.as_deref() != Some("model_lsmean_contrast_table")
        || method_key != "mmrm.fit"
    {
        return None;
    }
    document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)
        .and_then(|statement| {
            statement
                .repeated
                .as_deref()
                .and_then(parse_repeated_visit)
                .or_else(|| statement.by.get(1).cloned())
        })
}

fn response_visit_exclusion_filters(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Vec<(String, String)> {
    if method_key != "mmrm.fit" {
        return Vec::new();
    }
    let Some(policy) = mmrm_response_visit_policy(document, dataset_profiles) else {
        return Vec::new();
    };
    match policy.mode {
        ResponseVisitPolicyMode::PostBaseline => policy
            .levels
            .into_iter()
            .map(|level| (policy.visit.clone(), level))
            .collect(),
        ResponseVisitPolicyMode::Exclude => policy
            .levels
            .into_iter()
            .map(|level| (policy.visit.clone(), level))
            .collect(),
        ResponseVisitPolicyMode::Include => Vec::new(),
    }
}

#[derive(Debug, Clone)]
struct ResolvedResponseVisitPolicy {
    visit: String,
    mode: ResponseVisitPolicyMode,
    levels: Vec<String>,
}

fn mmrm_response_visit_policy(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<ResolvedResponseVisitPolicy> {
    let statement = document.statements.iter().find(|statement| {
        matches!(
            statement.kind,
            crate::dsl::TableStatementKind::Contrast | crate::dsl::TableStatementKind::Model
        )
    })?;
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let visit = statement
        .repeated
        .as_deref()
        .and_then(parse_repeated_visit)
        .or_else(|| statement.by.get(1).cloned())
        .or_else(|| {
            statement
                .target
                .as_deref()
                .and_then(|formula| visit_variable_for_formula(formula, profile))
        })?;
    let policy = response_visit_policy_for_statement(statement, profile, &visit);
    Some(policy)
}

fn response_visit_policy_for_statement(
    statement: &crate::dsl::TableStatement,
    profile: Option<&DatasetProfile>,
    visit: &str,
) -> ResolvedResponseVisitPolicy {
    if let Some(spec) = &statement.response_visits {
        return ResolvedResponseVisitPolicy {
            visit: visit.to_string(),
            mode: match spec.mode {
                crate::dsl::TableResponseVisitMode::PostBaseline => {
                    ResponseVisitPolicyMode::PostBaseline
                }
                crate::dsl::TableResponseVisitMode::Exclude => ResponseVisitPolicyMode::Exclude,
                crate::dsl::TableResponseVisitMode::Include => ResponseVisitPolicyMode::Include,
            },
            levels: if spec.mode == crate::dsl::TableResponseVisitMode::PostBaseline {
                baseline_level_for_visit(profile, visit)
                    .into_iter()
                    .collect()
            } else {
                spec.levels.clone()
            },
        };
    }

    ResolvedResponseVisitPolicy {
        visit: visit.to_string(),
        mode: ResponseVisitPolicyMode::PostBaseline,
        levels: baseline_level_for_visit(profile, visit)
            .into_iter()
            .collect(),
    }
}

fn baseline_level_for_visit(profile: Option<&DatasetProfile>, visit: &str) -> Option<String> {
    let visit_variable = profile.and_then(|profile| profile.variable(visit))?;
    baseline_level(visit_variable).map(|level| level.value.clone())
}

fn is_model_fit_method(method_key: &str) -> bool {
    matches!(
        method_key,
        "lm.fit" | "logistic.fit" | "cox_ph.fit" | "rmst.regression.fit" | "mmrm.fit"
    )
}

fn group_slots_by_result_dimensions<'a>(slots: &[&'a CellSlotSpec]) -> Vec<Vec<&'a CellSlotSpec>> {
    let mut groups: Vec<Vec<&CellSlotSpec>> = Vec::new();

    for slot in slots {
        if let Some(group) = groups.iter_mut().find(|group| {
            group.first().is_some_and(|first| {
                first.expected_result.semantic_unit_id == slot.expected_result.semantic_unit_id
                    && first.expected_result.dimensions == slot.expected_result.dimensions
            })
        }) {
            group.push(slot);
        } else {
            groups.push(vec![*slot]);
        }
    }

    groups
}

fn group_slots_by_comparison_id<'a>(slots: &[&'a CellSlotSpec]) -> Vec<Vec<&'a CellSlotSpec>> {
    let mut groups: Vec<Vec<&CellSlotSpec>> = Vec::new();

    for slot in slots {
        let comparison_id = comparison_id_for_slot(slot);
        if let Some(group) = groups.iter_mut().find(|group| {
            group.first().is_some_and(|first| {
                first.expected_result.semantic_unit_id == slot.expected_result.semantic_unit_id
                    && comparison_id_for_slot(first) == comparison_id
            })
        }) {
            group.push(slot);
        } else {
            groups.push(vec![*slot]);
        }
    }

    groups
}

fn comparison_id_for_slot(slot: &CellSlotSpec) -> Option<&str> {
    slot.expected_result
        .dimensions
        .iter()
        .find(|dimension| dimension.key == "comparison_id")
        .map(|dimension| dimension.value.as_str())
}

fn comparison_id_dimensions_for_slot(
    slot: &CellSlotSpec,
) -> Vec<report_shared::ResultAtomDimension> {
    comparison_id_for_slot(slot)
        .map(|value| {
            vec![report_shared::ResultAtomDimension {
                key: "comparison_id".to_string(),
                value: value.to_string(),
            }]
        })
        .unwrap_or_default()
}

fn group_slots_by_semantic_unit<'a>(slots: &[&'a CellSlotSpec]) -> Vec<Vec<&'a CellSlotSpec>> {
    let mut groups: Vec<Vec<&CellSlotSpec>> = Vec::new();

    for slot in slots {
        if let Some(group) = groups.iter_mut().find(|group| {
            group.first().is_some_and(|first| {
                first.expected_result.semantic_unit_id == slot.expected_result.semantic_unit_id
            })
        }) {
            group.push(slot);
        } else {
            groups.push(vec![*slot]);
        }
    }

    groups
}

fn execution_node_id(
    base_node: &ExecutionNode,
    semantic_unit_id: Option<&str>,
    dimensions: &[report_shared::ResultAtomDimension],
    group_index: usize,
) -> String {
    let semantic_suffix = semantic_unit_id
        .map(semantic_unit_id_part)
        .unwrap_or_default();
    let suffix = dimensions
        .iter()
        .map(|dimension| id_part(&dimension.value))
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>()
        .join(":");

    let suffix = [semantic_suffix.as_str(), suffix.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(":");

    if suffix.is_empty() {
        if group_index == 0 {
            base_node.node_id.clone()
        } else {
            format!("{}:{group_index}", base_node.node_id)
        }
    } else {
        format!("{}:{suffix}", base_node.node_id)
    }
}

fn semantic_unit_id_part(semantic_unit_id: &str) -> String {
    semantic_unit_id
        .split(":target:")
        .nth(1)
        .and_then(|value| value.split(':').next())
        .map(id_part)
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
}

fn build_semantic(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> CanonicalTableSemantic {
    let pattern_spec = document
        .pattern
        .as_deref()
        .and_then(semantic_pattern_by_key);

    CanonicalTableSemantic {
        grammar_kind: document
            .statements
            .first()
            .map(|statement| grammar_kind(statement.kind)),
        semantic_pattern: document.pattern.as_ref().map(|pattern| SemanticPatternRef {
            key: pattern.clone(),
            label: pattern_spec.as_ref().map(|spec| spec.label.clone()),
            source: PatternSourceKind::ExplicitDsl,
        }),
        title: document.title.clone(),
        dataset_scope: document
            .dataset
            .as_ref()
            .map(|dataset_name| DatasetScopeRef {
                dataset_name: dataset_name.clone(),
            }),
        population_scope: document
            .population
            .as_ref()
            .map(|variable| PopulationScopeRef {
                variable: variable.clone(),
            }),
        semantic_units: build_semantic_units(document),
        analysis_variables: document
            .statements
            .iter()
            .enumerate()
            .flat_map(|(index, statement)| analysis_variables_for_statement(index, statement))
            .collect(),
        grouping_dimensions: document
            .statements
            .iter()
            .enumerate()
            .flat_map(|(index, statement)| {
                statement
                    .by
                    .iter()
                    .map(move |variable| GroupingDimensionRef {
                        variable: variable.clone(),
                        role: grouping_role(variable),
                        source_statement_index: index,
                    })
            })
            .collect(),
        filters: document
            .filters
            .iter()
            .map(|filter| FilterPredicateRef {
                variable: filter.variable.clone(),
                operator: match filter.operator {
                    crate::dsl::TableFilterOperator::Eq => FilterOperator::Eq,
                    crate::dsl::TableFilterOperator::Ne => FilterOperator::Ne,
                },
                value: filter.value.clone(),
            })
            .collect(),
        comparison_units: build_comparison_units(document, dataset_profiles),
        decision_rules: build_decision_rules(document),
        methods: document
            .statements
            .iter()
            .enumerate()
            .filter_map(|(index, statement)| {
                statement.method.as_ref().map(|method| MethodRef {
                    method_key: plugins::resolve_method_key(method)
                        .unwrap_or_else(|| method.clone()),
                    source_statement_index: index,
                })
            })
            .collect(),
        report_items: document
            .statements
            .iter()
            .flat_map(|statement| report_items_for_statement(document, statement))
            .collect(),
    }
}

fn build_projection(
    document: &TableDslDocument,
    required_plugins: &[String],
    dataset_profiles: &[DatasetProfile],
) -> CanonicalTableProjection {
    let pattern_spec = document
        .pattern
        .as_deref()
        .and_then(semantic_pattern_by_key);
    let projection_pattern_key = document.layout.clone().or_else(|| {
        pattern_spec
            .as_ref()
            .map(|spec| spec.default_projection_pattern.clone())
    });
    let projection_pattern = projection_pattern_key
        .as_deref()
        .and_then(projection_pattern_by_key);
    let report_items = dedupe(
        document
            .statements
            .iter()
            .flat_map(|statement| report_items_for_statement(document, statement))
            .collect(),
    );
    let row_dimensions = dedupe(
        document
            .statements
            .iter()
            .flat_map(|statement| statement.by.clone())
            .collect(),
    );
    let projection_items = normalize_ci_projection_items(
        document,
        projection_items_for_document(document, report_items),
    );
    let metrics: Vec<MetricSlotSpec> = projection_items
        .iter()
        .map(|item| MetricSlotSpec {
            metric_key: item.clone(),
            label: label_from_key(item),
            required: true,
        })
        .collect();
    let semantic_units = build_semantic_units(document);
    let (row_axes, row_paths, column_axes, column_paths) = build_projection_axes(
        document,
        &row_dimensions,
        &semantic_units,
        projection_pattern_key.as_deref(),
        dataset_profiles,
    );

    CanonicalTableProjection {
        projection_pattern: projection_pattern_key.map(|key| ProjectionPatternRef {
            key,
            source: if document.layout.is_some() {
                PatternSourceKind::ExplicitDsl
            } else {
                PatternSourceKind::Default
            },
        }),
        row_header_layout: document.row_header_layout.map(|layout| match layout {
            crate::dsl::TableRowHeaderLayout::Inline => ProjectionRowHeaderLayout::Inline,
            crate::dsl::TableRowHeaderLayout::Cascade => ProjectionRowHeaderLayout::Cascade,
        }),
        row_axes,
        column_axes,
        metric_bundles: if metrics.is_empty() {
            Vec::new()
        } else {
            vec![MetricBundleSpec {
                bundle_id: "primary".to_string(),
                label: projection_pattern
                    .map(|pattern| pattern.label)
                    .unwrap_or_else(|| "Primary Results".to_string()),
                metrics: metrics.clone(),
            }]
        },
        cell_slots: build_cell_slots(
            &semantic_units,
            &row_paths,
            &column_paths,
            &metrics,
            required_plugins,
        ),
    }
}

fn build_listing_spec(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<CanonicalListingSpec> {
    if !document
        .statements
        .iter()
        .any(|statement| statement.kind == crate::dsl::TableStatementKind::Listing)
    {
        return None;
    }

    let mut columns = document.listing.columns.clone();
    if columns.is_empty() {
        columns = document
            .statements
            .iter()
            .filter(|statement| statement.kind == crate::dsl::TableStatementKind::Listing)
            .flat_map(|statement| {
                statement
                    .target
                    .as_deref()
                    .map(parse_target_variables)
                    .unwrap_or_default()
            })
            .collect();
    }
    columns = dedupe(columns);

    let mask = dedupe(document.listing.mask.clone());
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    Some(CanonicalListingSpec {
        columns: columns
            .into_iter()
            .map(|column| ListingColumnSpec {
                masked: mask.iter().any(|masked| masked == &column),
                label: listing_column_label(&column, profile),
                key: column,
            })
            .collect(),
        sort: document
            .listing
            .sort
            .iter()
            .map(|sort| {
                let (variable, direction) = sort
                    .strip_prefix('-')
                    .map(|variable| (variable.to_string(), ListingSortDirection::Desc))
                    .unwrap_or_else(|| (sort.to_string(), ListingSortDirection::Asc));
                ListingSortSpec {
                    variable,
                    direction,
                }
            })
            .collect(),
        group: dedupe(document.listing.group.clone()),
        mask,
        limit: document.listing.limit,
    })
}

fn listing_column_label(column: &str, profile: Option<&DatasetProfile>) -> String {
    profile
        .and_then(|profile| profile.variable(column))
        .and_then(|variable| variable.label.clone())
        .filter(|label| !label.trim().is_empty() && label != column)
        .unwrap_or_else(|| common_listing_label(column).unwrap_or_else(|| label_from_key(column)))
}

fn common_listing_label(column: &str) -> Option<String> {
    let label = match column {
        "USUBJID" => "Subject ID",
        "SUBJID" => "Subject",
        "TRT01A" => "Treatment",
        "TRT01P" => "Planned Treatment",
        "SAFFL" => "Safety Population",
        "EFFFL" => "Efficacy Population",
        "ITTFL" => "ITT Population",
        "AGE" => "Age",
        "SEX" => "Sex",
        "RACE" => "Race",
        "REGION" => "Region",
        "SITEID" => "Site",
        "AEBODSYS" => "System Organ Class",
        "AEDECOD" => "Preferred Term",
        "AETERM" => "Reported Term",
        "AESTDTC" => "Start Date",
        "AEENDTC" => "End Date",
        "AESEV" => "Severity",
        "AESER" => "Serious",
        "CMDECOD" => "Medication",
        "CMINDC" => "Indication",
        "CMSTDTC" => "Start Date",
        "CMENDTC" => "End Date",
        "AVISIT" => "Visit",
        "PARAM" => "Test",
        "AVAL" => "Result",
        "AVALU" => "Unit",
        "ANRIND" => "Reference Range",
        "DVDECOD" => "Deviation Category",
        "DVTERM" => "Deviation",
        "DVSTDTC" => "Deviation Date",
        "EOSSTT" => "Disposition Status",
        "EOSDTC" => "Disposition Date",
        "DCSREAS" => "Discontinuation Reason",
        _ => return None,
    };
    Some(label.to_string())
}

fn projection_items_for_document(
    document: &TableDslDocument,
    report_items: Vec<String>,
) -> Vec<String> {
    if document.pattern.as_deref() == Some("time_to_event_contrast") {
        let mut items = report_items;
        let compare_items = document
            .statements
            .iter()
            .flat_map(|statement| statement.compare_items.clone())
            .collect::<Vec<_>>();
        items.extend(if compare_items.is_empty() {
            string_vec(&["method", "statistic", "p_value"])
        } else {
            dedupe(compare_items)
        });
        return dedupe(items);
    }

    if document.pattern.as_deref() == Some("paired_within_descriptive_inference_table") {
        let mut items = report_items;
        if paired_inference_uses_wilcoxon(document) {
            items.retain(|item| ci_level_from_metric_key(item).is_none());
            if !items.iter().any(|item| item == "statistic") {
                items.push("statistic".to_string());
            }
        }
        if !items.iter().any(|item| item == "n") {
            items.push("n".to_string());
        }
        return dedupe(items);
    }

    if document.statements.iter().any(|statement| {
        statement.kind == crate::dsl::TableStatementKind::Contrast
            && matches!(
                statement.compare.as_deref(),
                Some("all_vs_control" | "pairwise" | "reference_vs_comparator")
            )
    }) {
        let mut items = if document
            .statements
            .iter()
            .any(is_binary_descriptive_contrast_statement)
        {
            dedupe(
                [
                    "reference_group",
                    "reference_n",
                    "reference_event_pct",
                    "comparator_group",
                    "comparator_n",
                    "comparator_event_pct",
                ]
                .into_iter()
                .map(str::to_string)
                .chain(report_items)
                .collect(),
            )
        } else {
            dedupe(
                [
                    "reference_group",
                    "reference_n",
                    "reference_value_ci95",
                    "comparator_group",
                    "comparator_n",
                    "comparator_value_ci95",
                ]
                .into_iter()
                .map(str::to_string)
                .chain(report_items)
                .collect(),
            )
        };
        items.extend(decision_report_items(document));
        return dedupe(items);
    }

    if document.pattern.as_deref() == Some("ancova_effect_table") {
        let mut items = report_items;
        items.extend(decision_report_items(document));
        return dedupe(items);
    }

    if document.pattern.as_deref() == Some("baseline_characteristics") {
        let mut items = vec!["summary_value".to_string()];
        if baseline_compare_enabled(document) {
            items.extend(baseline_compare_items(document));
        }
        return dedupe(items);
    }

    report_items
}

fn normalize_ci_projection_items(document: &TableDslDocument, items: Vec<String>) -> Vec<String> {
    let Some(ci_level) = decision_ci_level(document).and_then(|value| value.parse::<f64>().ok())
    else {
        return items;
    };
    let desired = ci_metric_key_for_level(ci_level);
    if items.iter().any(|item| item == &desired) {
        return items;
    }
    items
        .into_iter()
        .map(|item| {
            if item == "ci95" {
                desired.clone()
            } else {
                item
            }
        })
        .collect()
}

fn baseline_compare_items(document: &TableDslDocument) -> Vec<String> {
    let items = document
        .statements
        .iter()
        .flat_map(|statement| statement.compare_items.clone())
        .collect::<Vec<_>>();
    if items.is_empty() {
        string_vec(&["p_value", "method", "statistic"])
    } else {
        dedupe(items)
    }
}

fn is_binary_descriptive_contrast_statement(statement: &crate::dsl::TableStatement) -> bool {
    statement.kind == crate::dsl::TableStatementKind::Contrast
        && matches!(
            statement.method.as_deref(),
            Some(
                "logistic.fit"
                    | "binary.risk_difference"
                    | "binary.risk_ratio"
                    | "binary.odds_ratio"
                    | "binary.fisher_exact"
                    | "binary.chi_square"
                    | "binary.chi_square_yates"
            )
        )
}

fn decision_report_items(document: &TableDslDocument) -> Vec<String> {
    let Some(rule) = document
        .statements
        .iter()
        .find_map(|statement| statement.decision_rule.as_ref())
    else {
        return Vec::new();
    };

    match rule.family {
        crate::dsl::TableDecisionFamily::Superiority => {
            if rule.margin.is_some() {
                string_vec(&["margin", "decision"])
            } else {
                string_vec(&["decision"])
            }
        }
        crate::dsl::TableDecisionFamily::NonInferiority => string_vec(&["margin", "decision"]),
        crate::dsl::TableDecisionFamily::Equivalence => {
            string_vec(&["margin_lower", "margin_upper", "decision"])
        }
    }
}

fn time_to_event_compare_items(document: &TableDslDocument) -> Vec<String> {
    let items = document
        .statements
        .iter()
        .flat_map(|statement| statement.compare_items.clone())
        .collect::<Vec<_>>();
    if items.is_empty() {
        string_vec(&["method", "statistic", "p_value"])
    } else {
        dedupe(items)
    }
}

fn baseline_row_variable_name(member_id: &str) -> Option<&str> {
    let mut parts = member_id.splitn(3, ':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some("baseline_row"), Some(variable), Some(_)) => Some(variable),
        _ => None,
    }
}

fn baseline_compare_enabled(document: &TableDslDocument) -> bool {
    !document.statements.iter().any(|statement| {
        matches!(
            statement.compare.as_deref(),
            Some("none" | "off" | "false" | "no")
        )
    })
}

fn build_cell_slots(
    semantic_units: &[SemanticUnitRef],
    row_paths: &[Vec<String>],
    column_paths: &[Vec<String>],
    metrics: &[MetricSlotSpec],
    required_plugins: &[String],
) -> Vec<CellSlotSpec> {
    let survival_contrast_method = survival_contrast_method(required_plugins);
    let method_key = if survival_contrast_method.is_some()
        && required_plugins
            .iter()
            .any(|plugin| plugin == "survival.km")
    {
        Some("survival.km".to_string())
    } else {
        required_plugins.first().cloned()
    };
    let is_time_to_event_contrast = required_plugins
        .iter()
        .any(|plugin| plugin == "survival.km")
        && survival_contrast_method.is_some();
    let paired_inference_method = required_plugins
        .iter()
        .find(|plugin| matches!(plugin.as_str(), "ttest.paired" | "wilcoxon.signed_rank"))
        .cloned();
    let row_paths = if row_paths.is_empty() {
        vec![Vec::new()]
    } else {
        row_paths.to_vec()
    };
    let column_paths = if column_paths.is_empty() {
        vec![Vec::new()]
    } else {
        column_paths.to_vec()
    };
    let mut slots = Vec::new();

    for semantic_unit in semantic_units {
        for row_path in &row_paths {
            if let Some(row_semantic_unit_id) = semantic_unit_id_for_row_path(row_path) {
                if row_semantic_unit_id != semantic_unit.semantic_unit_id {
                    continue;
                }
            }
            for column_path in &column_paths {
                for metric in metrics {
                    if is_time_to_event_contrast {
                        if let Some(comparison) = comparison_for_row_path(row_path) {
                            if let Some(group_value) = group_value_for_column_path(column_path) {
                                if group_value != comparison.comparator
                                    && group_value != comparison.reference
                                {
                                    continue;
                                }
                            }
                            if comparison_arm_for_column_path(column_path).is_some()
                                && is_survival_compare_metric(&metric.metric_key)
                            {
                                continue;
                            }
                        }
                        let compare_metric = survival_compare_metric_for_column(column_path);
                        let is_compare_column = compare_metric.is_some();
                        if is_compare_column && !is_survival_compare_metric(&metric.metric_key) {
                            continue;
                        }
                        if let Some(compare_metric) = compare_metric {
                            if compare_metric != metric.metric_key {
                                continue;
                            }
                        }
                        if !is_compare_column && is_survival_compare_metric(&metric.metric_key) {
                            continue;
                        }
                    }
                    if is_baseline_row_path(row_path) {
                        let compare_metric = baseline_compare_metric_for_column(column_path);
                        let is_compare_column = compare_metric.is_some();
                        if is_compare_column && !is_baseline_compare_metric(&metric.metric_key) {
                            continue;
                        }
                        if let Some(compare_metric) = compare_metric {
                            if compare_metric != metric.metric_key {
                                continue;
                            }
                        }
                        if !is_compare_column && metric.metric_key != "summary_value" {
                            continue;
                        }
                    }
                    if let Some(measure) = paired_summary_measure_for_column(column_path) {
                        let keep_metric = if is_paired_audit_measure(measure) {
                            metric.metric_key == "n"
                        } else {
                            is_paired_summary_descriptive_metric(&metric.metric_key)
                        };
                        if !keep_metric {
                            continue;
                        }
                    }
                    if let Some(inference_metric) = paired_inference_metric_for_column(column_path)
                    {
                        if metric.metric_key != inference_metric {
                            continue;
                        }
                    }
                    let mut full_column_path = column_path.clone();
                    full_column_path.push("metrics:primary".to_string());
                    full_column_path.push(metric.metric_key.clone());
                    let row_suffix = slot_id_path_suffix(row_path);
                    let column_suffix = column_path.join("/");
                    let slot_id = [
                        semantic_unit.semantic_unit_id.as_str(),
                        &row_suffix,
                        &column_suffix,
                        &metric.metric_key,
                    ]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(":");
                    slots.push(CellSlotSpec {
                        slot_id,
                        row_path: row_path.clone(),
                        column_path: full_column_path,
                        metric_key: metric.metric_key.clone(),
                        expected_result: ResultAtomSelector {
                            semantic_unit_id: semantic_unit.semantic_unit_id.clone(),
                            metric_key: metric.metric_key.clone(),
                            method_key: method_key_for_metric(
                                row_path,
                                column_path,
                                &metric.metric_key,
                                method_key.as_deref(),
                                survival_contrast_method.as_deref(),
                                paired_inference_method.as_deref(),
                            ),
                            dimensions: if let Some(dimensions) =
                                result_dimensions_for_comparison_arm(row_path, column_path)
                            {
                                dimensions
                            } else if (metric.metric_key == "p_value"
                                && is_baseline_row_path(row_path))
                                || survival_compare_metric_for_column(column_path).is_some()
                            {
                                result_dimensions_for_paths(row_path, &[])
                            } else {
                                result_dimensions_for_paths(row_path, column_path)
                            },
                        },
                    });
                }
            }
        }
    }

    slots
}

fn paired_summary_measure_for_column(column_path: &[String]) -> Option<&str> {
    column_path
        .iter()
        .find_map(|member| member.strip_prefix("paired_measure:"))
}

fn is_paired_audit_measure(measure: &str) -> bool {
    matches!(measure, "n_before" | "n_after" | "n_pairs" | "n_incomplete")
}

fn paired_inference_metric_for_column(column_path: &[String]) -> Option<&str> {
    column_path
        .iter()
        .find_map(|member| member.strip_prefix("paired_inference:"))
}

fn is_paired_summary_descriptive_metric(metric_key: &str) -> bool {
    !matches!(metric_key, "n" | "n_pct")
        && matches!(
            metric_key,
            "mean"
                | "sd"
                | "mean_sd"
                | "se"
                | "median"
                | "q1"
                | "q3"
                | "median_q1q3"
                | "min_max"
                | "whisker_low"
                | "whisker_high"
                | "min"
                | "max"
        )
}

fn method_key_for_metric(
    row_path: &[String],
    column_path: &[String],
    metric_key: &str,
    fallback: Option<&str>,
    survival_contrast_method: Option<&str>,
    paired_inference_method: Option<&str>,
) -> Option<String> {
    if is_baseline_row_path(row_path) {
        return match metric_key {
            "summary_value" => Some("summary.baseline".to_string()),
            "p_value" | "effect_size" | "method" | "statistic" => {
                Some("summary.compare".to_string())
            }
            _ => fallback.map(str::to_string),
        };
    }

    if survival_compare_metric_for_column(column_path).is_some() {
        return survival_contrast_method.map(str::to_string);
    }

    if paired_summary_measure_for_column(column_path).is_some() {
        return Some("summary.mean".to_string());
    }

    if paired_inference_metric_for_column(column_path).is_some() {
        return paired_inference_method
            .map(str::to_string)
            .or_else(|| paired_inference_method_key(fallback))
            .or_else(|| Some("ttest.paired".to_string()));
    }

    if survival_contrast_method == Some("survival.rmst_contrast")
        && is_survival_rmst_descriptive_metric(metric_key)
    {
        return Some("survival.rmst_contrast".to_string());
    }

    fallback.map(str::to_string)
}

fn paired_inference_method_key(fallback: Option<&str>) -> Option<String> {
    match fallback {
        Some("ttest.paired" | "wilcoxon.signed_rank") => fallback.map(str::to_string),
        _ => None,
    }
}

fn survival_contrast_method(required_plugins: &[String]) -> Option<String> {
    required_plugins
        .iter()
        .find(|plugin| plugin.as_str() == "survival.rmst_contrast")
        .or_else(|| {
            required_plugins
                .iter()
                .find(|plugin| plugin.as_str() == "survival.logrank")
        })
        .cloned()
}

fn is_baseline_compare_metric(metric_key: &str) -> bool {
    matches!(
        metric_key,
        "p_value" | "effect_size" | "method" | "statistic"
    )
}

fn baseline_compare_metric_for_column(column_path: &[String]) -> Option<&str> {
    column_path
        .iter()
        .find_map(|member| member.strip_prefix("baseline_compare:"))
}

fn survival_compare_metric_for_column(column_path: &[String]) -> Option<&str> {
    column_path
        .iter()
        .find_map(|member| member.strip_prefix("survival_compare:"))
}

fn is_survival_compare_metric(metric_key: &str) -> bool {
    matches!(
        metric_key,
        "method"
            | "statistic"
            | "p_value"
            | "df"
            | "rmst_difference"
            | "rmst_difference_ci95"
            | "se"
            | "z_value"
            | "tau"
    )
}

fn is_survival_rmst_descriptive_metric(metric_key: &str) -> bool {
    matches!(metric_key, "rmst" | "rmst_ci95" | "rmtl" | "rmtl_ci95")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedComparisonId {
    group_variable: String,
    comparator: String,
    reference: String,
    stratifiers: Vec<(String, String)>,
}

fn comparison_for_row_path(row_path: &[String]) -> Option<ParsedComparisonId> {
    row_path
        .iter()
        .find_map(|member| parse_comparison_member_id(member))
}

fn parse_comparison_member_id(member_id: &str) -> Option<ParsedComparisonId> {
    let rest = member_id.strip_prefix("comparison:")?;
    let mut parts = rest.split(':');
    let group_variable = parts.next()?;
    let pair = parts.next()?;
    let (comparator, reference) = pair.split_once("_vs_")?;
    let extra = parts.collect::<Vec<_>>();
    let stratifiers = extra
        .chunks(2)
        .filter_map(|chunk| match chunk {
            [variable, value] => Some(((*variable).to_string(), value.replace('_', " "))),
            _ => None,
        })
        .collect();
    Some(ParsedComparisonId {
        group_variable: group_variable.to_string(),
        comparator: comparator.replace('_', " "),
        reference: reference.replace('_', " "),
        stratifiers,
    })
}

fn group_value_for_column_path(column_path: &[String]) -> Option<String> {
    column_path.iter().find_map(|member| {
        let rest = member.strip_prefix("group:")?;
        let (_, value) = rest.split_once(':')?;
        Some(value.to_string())
    })
}

fn comparison_arm_for_column_path(column_path: &[String]) -> Option<&str> {
    column_path
        .iter()
        .find_map(|member| member.strip_prefix("comparison_arm:"))
}

fn is_baseline_row_path(row_path: &[String]) -> bool {
    row_path
        .iter()
        .any(|member| member.starts_with("baseline_row:"))
}

fn result_dimensions_for_comparison_arm(
    row_path: &[String],
    column_path: &[String],
) -> Option<Vec<ResultAtomDimensionSelector>> {
    let comparison = comparison_for_row_path(row_path)?;
    let arm = comparison_arm_for_column_path(column_path)?;
    let group_value = match arm {
        "reference" => comparison.reference,
        "comparator" => comparison.comparator,
        _ => return None,
    };
    let mut dimensions = result_dimensions_for_paths(row_path, &[]);
    dimensions.push(ResultAtomDimensionSelector {
        key: comparison.group_variable,
        value: group_value,
    });
    Some(dimensions)
}

fn result_dimensions_for_paths(
    row_path: &[String],
    column_path: &[String],
) -> Vec<ResultAtomDimensionSelector> {
    row_path
        .iter()
        .chain(column_path.iter())
        .filter_map(|member_id| {
            if let Some(term) = member_id.strip_prefix("model_term:") {
                return Some(ResultAtomDimensionSelector {
                    key: "model_term".to_string(),
                    value: term.to_string(),
                });
            }
            if let Some(lsmean) = member_id.strip_prefix("lsmean:") {
                return Some(ResultAtomDimensionSelector {
                    key: "lsmean".to_string(),
                    value: lsmean.to_string(),
                });
            }

            if member_id.starts_with("comparison:") {
                return Some(ResultAtomDimensionSelector {
                    key: "comparison_id".to_string(),
                    value: member_id.clone(),
                });
            }
            if let Some(comparison) = member_id.strip_prefix("paired_comparison:") {
                return Some(ResultAtomDimensionSelector {
                    key: "paired_comparison".to_string(),
                    value: comparison.to_string(),
                });
            }
            if let Some(measure) = member_id.strip_prefix("paired_measure:") {
                return Some(ResultAtomDimensionSelector {
                    key: "paired_measure".to_string(),
                    value: measure.to_string(),
                });
            }

            let mut parts = member_id.splitn(3, ':');
            match (parts.next(), parts.next(), parts.next()) {
                (Some("group"), Some(variable), Some(value)) => Some(ResultAtomDimensionSelector {
                    key: variable.to_string(),
                    value: value.to_string(),
                }),
                (Some("safety_overview"), Some(item), None) => Some(ResultAtomDimensionSelector {
                    key: "safety_overview_item".to_string(),
                    value: item.to_string(),
                }),
                (Some("baseline_row"), Some(variable), Some(rest)) => {
                    if rest == "variable"
                        && row_path.iter().any(|member| {
                            member.starts_with(&format!("baseline_row:{variable}:"))
                                && !member.ends_with(":variable")
                        })
                    {
                        return None;
                    }
                    Some(ResultAtomDimensionSelector {
                        key: "baseline_row_id".to_string(),
                        value: format!("{variable}:{rest}"),
                    })
                }
                _ => None,
            }
        })
        .collect()
}

fn semantic_unit_id_for_row_path(row_path: &[String]) -> Option<String> {
    row_path
        .iter()
        .find_map(|member_id| member_id.strip_prefix("semantic_unit:").map(str::to_string))
}

fn slot_id_path_suffix(path: &[String]) -> String {
    path.iter()
        .filter(|member_id| !member_id.starts_with("semantic_unit:"))
        .cloned()
        .collect::<Vec<_>>()
        .join("/")
}

fn build_provenance(document: &TableDslDocument) -> CanonicalTableProvenance {
    CanonicalTableProvenance {
        source_refs: document
            .statements
            .iter()
            .enumerate()
            .map(|(index, statement)| CanonicalSourceRef {
                source_kind: "table_statement".to_string(),
                source_id: format!("statement:{index}"),
                line: statement.span.line,
            })
            .collect(),
    }
}

fn build_paired_within_summary_axes(
    document: &TableDslDocument,
    row_dimensions: &[String],
    dataset_profiles: &[DatasetProfile],
) -> (
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
) {
    let row_axes = row_dimensions
        .iter()
        .map(|dimension| ProjectionAxisSpec {
            axis: ProjectionAxisKind::Row,
            role: grouping_role_label(dimension),
            source_dimension: Some(dimension.clone()),
            members: grouping_axis_members(document, dimension, dataset_profiles),
        })
        .collect::<Vec<_>>();
    let row_member_ids = row_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    let paired_members = paired_summary_axis_members(document);
    let column_axes = vec![ProjectionAxisSpec {
        axis: ProjectionAxisKind::Column,
        role: "paired_measure".to_string(),
        source_dimension: None,
        members: paired_members,
    }];
    let column_member_ids = column_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    (
        row_axes,
        cartesian_row_paths(&row_member_ids),
        column_axes,
        cartesian_row_paths(&column_member_ids),
    )
}

fn build_paired_within_descriptive_inference_axes(
    document: &TableDslDocument,
    row_dimensions: &[String],
    dataset_profiles: &[DatasetProfile],
) -> (
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
) {
    let mut row_axes = row_dimensions
        .iter()
        .map(|dimension| ProjectionAxisSpec {
            axis: ProjectionAxisKind::Row,
            role: grouping_role_label(dimension),
            source_dimension: Some(dimension.clone()),
            members: grouping_axis_members(document, dimension, dataset_profiles),
        })
        .collect::<Vec<_>>();
    let mut row_member_ids = row_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    if let Some(comparison_members) = paired_comparison_axis_members(document, dataset_profiles) {
        row_member_ids.push(
            comparison_members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>(),
        );
        row_axes.push(ProjectionAxisSpec {
            axis: ProjectionAxisKind::Row,
            role: "paired_comparison".to_string(),
            source_dimension: None,
            members: comparison_members,
        });
    }
    let row_paths = cartesian_row_paths(&row_member_ids);
    let mut members = paired_summary_axis_members(document);
    let inference_metrics = paired_inference_report_items(document);
    let offset = members.len();
    members.extend(
        inference_metrics
            .into_iter()
            .enumerate()
            .map(|(index, metric)| ProjectionAxisMember {
                member_id: format!("paired_inference:{metric}"),
                label: paired_inference_label_for_document(document, &metric),
                value: Some(metric),
                order: offset + index,
            }),
    );
    let column_axes = vec![ProjectionAxisSpec {
        axis: ProjectionAxisKind::Column,
        role: "paired_measure_or_inference".to_string(),
        source_dimension: None,
        members,
    }];
    let column_member_ids = column_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    (
        row_axes,
        row_paths,
        column_axes,
        cartesian_row_paths(&column_member_ids),
    )
}

fn paired_comparison_axis_members(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<Vec<ProjectionAxisMember>> {
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.pair.is_some())?;
    let pair = statement.pair.as_ref()?;
    if pair.mode != crate::dsl::TablePairMode::Long {
        return None;
    }
    let reference = pair.reference.as_deref()?;
    let comparator = pair.comparator.as_deref()?;
    let within_variable = pair.within_variable.as_deref()?;
    let comparators = if comparator == "post_baseline" {
        paired_post_baseline_comparators(
            document,
            statement,
            dataset_profiles,
            within_variable,
            reference,
        )
    } else {
        vec![comparator.to_string()]
    };
    if comparators.len() <= 1 && comparator != "post_baseline" {
        return None;
    }
    Some(
        comparators
            .into_iter()
            .enumerate()
            .map(|(order, comparator)| ProjectionAxisMember {
                member_id: format!("paired_comparison:{comparator}"),
                label: format!("{reference} vs {comparator}"),
                value: Some(comparator),
                order,
            })
            .collect(),
    )
}

fn paired_post_baseline_comparators(
    document: &TableDslDocument,
    statement: &crate::dsl::TableStatement,
    dataset_profiles: &[DatasetProfile],
    within_variable: &str,
    reference: &str,
) -> Vec<String> {
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let levels = profile
        .and_then(|profile| profile.variable(within_variable))
        .map(|variable| {
            variable
                .levels
                .iter()
                .filter(|level| level.value != reference)
                .map(|level| level.value.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if !levels.is_empty() {
        return levels;
    }
    statement
        .response_visits
        .as_ref()
        .map(|spec| spec.levels.clone())
        .unwrap_or_default()
        .into_iter()
        .filter(|level| level != reference)
        .collect()
}

fn paired_summary_axis_members(document: &TableDslDocument) -> Vec<ProjectionAxisMember> {
    let pair = document
        .statements
        .iter()
        .find_map(|statement| statement.pair.as_ref());
    let (before_label, after_label) = pair
        .map(|pair| match pair.mode {
            crate::dsl::TablePairMode::Wide => (
                pair.before.as_deref().unwrap_or("Before").to_string(),
                pair.after.as_deref().unwrap_or("After").to_string(),
            ),
            crate::dsl::TablePairMode::Long => (
                pair.reference.as_deref().unwrap_or("Reference").to_string(),
                match pair.comparator.as_deref() {
                    Some("post_baseline") => "Post-baseline".to_string(),
                    Some(comparator) => comparator.to_string(),
                    None => "Comparator".to_string(),
                },
            ),
        })
        .unwrap_or_else(|| ("Before".to_string(), "After".to_string()));

    [
        ("before", before_label),
        ("after", after_label),
        ("change", "Change".to_string()),
        ("n_before", "N before".to_string()),
        ("n_after", "N after".to_string()),
        ("n_pairs", "N pairs".to_string()),
        ("n_incomplete", "N incomplete".to_string()),
    ]
    .into_iter()
    .enumerate()
    .map(|(order, (key, label))| ProjectionAxisMember {
        member_id: format!("paired_measure:{key}"),
        label,
        value: Some(key.to_string()),
        order,
    })
    .collect()
}

fn paired_inference_report_items(document: &TableDslDocument) -> Vec<String> {
    let report_items = dedupe(
        document
            .statements
            .iter()
            .flat_map(|statement| report_items_for_statement(document, statement))
            .collect(),
    );
    let items = report_items
        .into_iter()
        .filter(|item| is_paired_inference_metric(item))
        .collect::<Vec<_>>();
    if items.is_empty() {
        string_vec(&["estimate", "ci95", "p_value"])
    } else {
        items
    }
}

fn paired_inference_uses_wilcoxon(document: &TableDslDocument) -> bool {
    document.statements.iter().any(|statement| {
        statement
            .method
            .as_deref()
            .and_then(plugins::resolve_method_key)
            .as_deref()
            == Some("wilcoxon.signed_rank")
    })
}

fn is_paired_inference_metric(metric_key: &str) -> bool {
    ci_level_from_metric_key(metric_key).is_some()
        || matches!(
            metric_key,
            "estimate" | "p_value" | "se" | "df" | "t_value" | "statistic"
        )
}

fn paired_inference_label_for_document(document: &TableDslDocument, metric_key: &str) -> String {
    if metric_key == "estimate" {
        if paired_inference_uses_wilcoxon(document) {
            "Median Change".to_string()
        } else {
            "Mean Change".to_string()
        }
    } else if metric_key == "statistic" && paired_inference_uses_wilcoxon(document) {
        "Signed-Rank W".to_string()
    } else {
        metric_format_spec(metric_key).label
    }
}

fn build_projection_axes(
    document: &TableDslDocument,
    row_dimensions: &[String],
    semantic_units: &[SemanticUnitRef],
    projection_pattern_key: Option<&str>,
    dataset_profiles: &[DatasetProfile],
) -> (
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
) {
    if projection_pattern_key == Some("paired_within_summary_layout")
        || projection_pattern_key == Some("paired_within_summary_table")
    {
        return build_paired_within_summary_axes(document, row_dimensions, dataset_profiles);
    }
    if projection_pattern_key == Some("paired_within_descriptive_inference_layout")
        || projection_pattern_key == Some("paired_within_descriptive_inference_table")
    {
        return build_paired_within_descriptive_inference_axes(
            document,
            row_dimensions,
            dataset_profiles,
        );
    }

    if projection_pattern_key == Some("baseline_standard_layout") {
        let profile = document
            .dataset
            .as_deref()
            .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
        let row_members = baseline_row_axis_members(semantic_units, profile);
        let row_paths = row_members
            .iter()
            .map(|member| {
                let mut path = Vec::new();
                if let Some(value) = &member.value {
                    if let Some((semantic_unit_id, _)) = value.split_once('|') {
                        path.push(format!("semantic_unit:{semantic_unit_id}"));
                    }
                }
                if let Some(variable_name) = baseline_row_variable_name(&member.member_id) {
                    if !member.member_id.ends_with(":variable") {
                        path.push(format!("baseline_row:{variable_name}:variable"));
                    }
                }
                path.push(member.member_id.clone());
                path
            })
            .collect::<Vec<_>>();
        let group_dimension = row_dimensions.first().cloned();
        let column_axes = group_dimension
            .as_ref()
            .map(|dimension| {
                let mut members = grouping_axis_members(document, dimension, dataset_profiles);
                let total_order = members.len();
                members.push(ProjectionAxisMember {
                    member_id: format!("group:{dimension}:Overall"),
                    label: "Overall".to_string(),
                    value: Some("Overall".to_string()),
                    order: total_order,
                });
                if baseline_compare_enabled(document) {
                    for (index, metric_key) in
                        baseline_compare_items(document).into_iter().enumerate()
                    {
                        members.push(ProjectionAxisMember {
                            member_id: format!("baseline_compare:{metric_key}"),
                            label: "Compare".to_string(),
                            value: Some(metric_key),
                            order: total_order + index + 1,
                        });
                    }
                }
                vec![ProjectionAxisSpec {
                    axis: ProjectionAxisKind::Column,
                    role: grouping_role_label(dimension),
                    source_dimension: Some(dimension.clone()),
                    members,
                }]
            })
            .unwrap_or_default();
        let column_member_ids = column_axes
            .iter()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "baseline_row".to_string(),
                source_dimension: None,
                members: row_members,
            }],
            row_paths,
            column_axes,
            cartesian_row_paths(&column_member_ids),
        );
    }

    if projection_pattern_key == Some("visit_rows_group_columns") {
        let row_members = semantic_units
            .iter()
            .enumerate()
            .map(|(order, unit)| ProjectionAxisMember {
                member_id: format!("semantic_unit:{}", unit.semantic_unit_id),
                label: unit.label.clone(),
                value: unit.analysis_variable.clone(),
                order,
            })
            .collect::<Vec<_>>();
        let mut row_axes = vec![ProjectionAxisSpec {
            axis: ProjectionAxisKind::Row,
            role: "analysis_variable".to_string(),
            source_dimension: None,
            members: row_members.clone(),
        }];
        let mut row_member_ids = vec![row_members
            .iter()
            .map(|member| member.member_id.clone())
            .collect::<Vec<_>>()];
        if let Some(visit_dimension) = &document.visit {
            let visit_members = grouping_axis_members(document, visit_dimension, dataset_profiles);
            row_member_ids.push(
                visit_members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>(),
            );
            row_axes.push(ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "visit".to_string(),
                source_dimension: Some(visit_dimension.clone()),
                members: visit_members,
            });
        }
        let group_dimension = row_dimensions.first().cloned();
        let mut column_axes = Vec::new();
        if let Some(group_dimension) = &group_dimension {
            column_axes.push(ProjectionAxisSpec {
                axis: ProjectionAxisKind::Column,
                role: grouping_role_label(group_dimension),
                source_dimension: Some(group_dimension.clone()),
                members: grouping_axis_members(document, group_dimension, dataset_profiles),
            });
        }
        let column_member_ids = column_axes
            .iter()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return (
            row_axes,
            cartesian_row_paths(&row_member_ids),
            column_axes,
            cartesian_row_paths(&column_member_ids),
        );
    }

    if projection_pattern_key == Some("time_to_event_summary_layout") {
        let row_members = semantic_units
            .iter()
            .enumerate()
            .map(|(order, unit)| ProjectionAxisMember {
                member_id: format!("semantic_unit:{}", unit.semantic_unit_id),
                label: unit.label.clone(),
                value: unit.analysis_variable.clone(),
                order,
            })
            .collect::<Vec<_>>();
        let row_paths = row_members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect::<Vec<_>>();
        let group_dimension = row_dimensions.first().cloned();
        let column_axes = group_dimension
            .as_ref()
            .map(|dimension| {
                vec![ProjectionAxisSpec {
                    axis: ProjectionAxisKind::Column,
                    role: grouping_role_label(dimension),
                    source_dimension: Some(dimension.clone()),
                    members: grouping_axis_members(document, dimension, dataset_profiles),
                }]
            })
            .unwrap_or_default();
        let column_member_ids = column_axes
            .iter()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "analysis_variable".to_string(),
                source_dimension: None,
                members: row_members,
            }],
            row_paths,
            column_axes,
            cartesian_row_paths(&column_member_ids),
        );
    }

    if projection_pattern_key == Some("time_to_event_contrast_layout") {
        let statement = document
            .statements
            .iter()
            .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast);
        let compare = statement
            .and_then(|statement| statement.compare.as_deref())
            .unwrap_or("overall");
        let source_dimension = statement.and_then(|statement| statement.by.first().cloned());
        let (row_axes, row_paths) = if compare == "overall" {
            let row_members = semantic_units
                .iter()
                .enumerate()
                .map(|(order, unit)| ProjectionAxisMember {
                    member_id: format!("semantic_unit:{}", unit.semantic_unit_id),
                    label: unit.label.clone(),
                    value: unit.analysis_variable.clone(),
                    order,
                })
                .collect::<Vec<_>>();
            let row_paths = row_members
                .iter()
                .map(|member| vec![member.member_id.clone()])
                .collect::<Vec<_>>();
            (
                vec![ProjectionAxisSpec {
                    axis: ProjectionAxisKind::Row,
                    role: "analysis_variable".to_string(),
                    source_dimension: None,
                    members: row_members,
                }],
                row_paths,
            )
        } else {
            let members = statement
                .map(|statement| {
                    comparison_axis_members(document, statement, compare, dataset_profiles)
                })
                .unwrap_or_default();
            let semantic_prefix = semantic_units
                .first()
                .map(|unit| format!("semantic_unit:{}", unit.semantic_unit_id));
            let row_paths = members
                .iter()
                .map(|member| {
                    semantic_prefix
                        .iter()
                        .cloned()
                        .chain(std::iter::once(member.member_id.clone()))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            (
                vec![ProjectionAxisSpec {
                    axis: ProjectionAxisKind::Row,
                    role: "comparison".to_string(),
                    source_dimension,
                    members,
                }],
                row_paths,
            )
        };
        let group_dimension = row_dimensions.first().cloned();
        let mut column_axes = if compare == "overall" {
            group_dimension
                .as_ref()
                .map(|dimension| {
                    let mut members = grouping_axis_members(document, dimension, dataset_profiles);
                    let compare_order = members.len();
                    for (index, metric_key) in time_to_event_compare_items(document)
                        .into_iter()
                        .enumerate()
                    {
                        members.push(ProjectionAxisMember {
                            member_id: format!("survival_compare:{metric_key}"),
                            label: "Compare".to_string(),
                            value: Some(metric_key),
                            order: compare_order + index,
                        });
                    }
                    vec![ProjectionAxisSpec {
                        axis: ProjectionAxisKind::Column,
                        role: grouping_role_label(dimension),
                        source_dimension: Some(dimension.clone()),
                        members,
                    }]
                })
                .unwrap_or_default()
        } else {
            group_dimension
                .as_ref()
                .map(|dimension| {
                    let mut members = vec![
                        ProjectionAxisMember {
                            member_id: "comparison_arm:reference".to_string(),
                            label: "Reference".to_string(),
                            value: Some("reference".to_string()),
                            order: 0,
                        },
                        ProjectionAxisMember {
                            member_id: "comparison_arm:comparator".to_string(),
                            label: "Comparator".to_string(),
                            value: Some("comparator".to_string()),
                            order: 1,
                        },
                    ];
                    for (index, metric_key) in time_to_event_compare_items(document)
                        .into_iter()
                        .enumerate()
                    {
                        members.push(ProjectionAxisMember {
                            member_id: format!("survival_compare:{metric_key}"),
                            label: "Compare".to_string(),
                            value: Some(metric_key),
                            order: 2 + index,
                        });
                    }
                    vec![ProjectionAxisSpec {
                        axis: ProjectionAxisKind::Column,
                        role: "comparison_arm".to_string(),
                        source_dimension: Some(dimension.clone()),
                        members,
                    }]
                })
                .unwrap_or_default()
        };
        if column_axes.is_empty() {
            column_axes.push(ProjectionAxisSpec {
                axis: ProjectionAxisKind::Column,
                role: "compare".to_string(),
                source_dimension: None,
                members: time_to_event_compare_items(document)
                    .into_iter()
                    .enumerate()
                    .map(|(order, metric_key)| ProjectionAxisMember {
                        member_id: format!("survival_compare:{metric_key}"),
                        label: "Compare".to_string(),
                        value: Some(metric_key),
                        order,
                    })
                    .collect(),
            });
        }
        let column_member_ids = column_axes
            .iter()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return (
            row_axes,
            row_paths,
            column_axes,
            cartesian_row_paths(&column_member_ids),
        );
    }

    if matches!(
        projection_pattern_key,
        Some("group_plus_total_columns" | "sectioned_category_rows" | "safety_overview_layout")
    ) {
        return build_category_rows_group_columns_axes(
            document,
            row_dimensions,
            projection_pattern_key,
            dataset_profiles,
        );
    }

    if matches!(
        projection_pattern_key,
        Some("nested_category_rows" | "soc_pt_rows_group_columns")
    ) {
        let treatment_dimension = row_dimensions
            .iter()
            .find(|dimension| grouping_role(dimension) == GroupingRole::Treatment)
            .cloned()
            .or_else(|| row_dimensions.first().cloned());
        let row_dimensions = row_dimensions
            .iter()
            .filter(|dimension| Some(*dimension) != treatment_dimension.as_ref())
            .cloned()
            .collect::<Vec<_>>();
        let row_axes = row_dimensions
            .iter()
            .map(|dimension| ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: soc_pt_axis_role(dimension),
                source_dimension: Some(dimension.clone()),
                members: grouping_axis_members(document, dimension, dataset_profiles),
            })
            .collect::<Vec<_>>();
        let row_paths =
            hierarchical_level_paths_for_dimensions(document, &row_dimensions, dataset_profiles)
                .unwrap_or_else(|| {
                    let row_member_ids = row_axes
                        .iter()
                        .map(|axis| {
                            axis.members
                                .iter()
                                .map(|member| member.member_id.clone())
                                .collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>();
                    cartesian_row_paths(&row_member_ids)
                });
        let column_axes = treatment_dimension
            .as_ref()
            .map(|dimension| {
                vec![ProjectionAxisSpec {
                    axis: ProjectionAxisKind::Column,
                    role: grouping_role_label(dimension),
                    source_dimension: Some(dimension.clone()),
                    members: grouping_axis_members(document, dimension, dataset_profiles),
                }]
            })
            .unwrap_or_default();
        let column_member_ids = column_axes
            .iter()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        return (
            row_axes,
            row_paths,
            column_axes,
            cartesian_row_paths(&column_member_ids),
        );
    }

    if projection_pattern_key == Some("model_effect_layout") {
        let profile = document
            .dataset
            .as_deref()
            .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
        let statement = document
            .statements
            .iter()
            .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model);
        let members = statement
            .and_then(|statement| statement.target.as_deref())
            .map(|formula| model_effect_axis_members(formula, profile))
            .filter(|members| !members.is_empty())
            .unwrap_or_default();
        let row_paths = members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect::<Vec<_>>();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "model_term".to_string(),
                source_dimension: None,
                members,
            }],
            row_paths,
            Vec::new(),
            Vec::new(),
        );
    }

    if matches!(
        projection_pattern_key,
        Some("model_coefficient_layout" | "model_diagnostics_layout")
    ) {
        let profile = document
            .dataset
            .as_deref()
            .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
        let statement = document
            .statements
            .iter()
            .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model);
        let include_intercept = statement
            .and_then(|statement| statement.method.as_deref())
            .is_none_or(|method| method != "cox_ph.fit");
        let mut members = statement
            .and_then(|statement| {
                statement.target.as_deref().map(|formula| {
                    model_term_axis_members_for_statement(
                        formula,
                        profile,
                        include_intercept,
                        statement,
                    )
                })
            })
            .filter(|members| !members.is_empty())
            .unwrap_or_else(|| {
                vec![ProjectionAxisMember {
                    member_id: "model_term:Intercept".to_string(),
                    label: "Intercept".to_string(),
                    value: Some("Intercept".to_string()),
                    order: 0,
                }]
            });
        if projection_pattern_key == Some("model_diagnostics_layout")
            && !members
                .iter()
                .any(|member| member.member_id == "model_term:Global")
        {
            let order = members.len();
            members.push(ProjectionAxisMember {
                member_id: "model_term:Global".to_string(),
                label: "Global".to_string(),
                value: Some("Global".to_string()),
                order,
            });
        }
        let row_paths = members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect::<Vec<_>>();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "model_term".to_string(),
                source_dimension: None,
                members,
            }],
            row_paths,
            Vec::new(),
            Vec::new(),
        );
    }

    if projection_pattern_key == Some("model_lsmean_layout") {
        let members = lsmean_axis_members(document, dataset_profiles);
        let row_paths = members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect::<Vec<_>>();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "lsmean".to_string(),
                source_dimension: None,
                members,
            }],
            row_paths,
            Vec::new(),
            Vec::new(),
        );
    }

    if document.pattern.as_deref() == Some("model_lsmean_contrast_table") {
        let statement = document
            .statements
            .iter()
            .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast);
        let source_dimension = statement.and_then(|statement| statement.by.first().cloned());
        let members = model_lsmean_contrast_axis_members(document, dataset_profiles);
        let row_paths = members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "comparison".to_string(),
                source_dimension,
                members,
            }],
            row_paths,
            Vec::new(),
            Vec::new(),
        );
    }

    if matches!(
        document.pattern.as_deref(),
        Some("paired_within_wide_table" | "paired_within_long_table")
    ) && row_dimensions.is_empty()
    {
        let row_axes = analysis_variable_row_axis(document);
        let row_paths = row_axes
            .first()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| vec![member.member_id.clone()])
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        return (row_axes, row_paths, Vec::new(), Vec::new());
    }

    if let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.compare.is_some())
    {
        let compare = statement.compare.as_deref().unwrap_or("comparison");
        let source_dimension = statement.by.first().cloned();
        let members = comparison_axis_members(document, statement, compare, dataset_profiles);
        let row_paths = members
            .iter()
            .map(|member| vec![member.member_id.clone()])
            .collect();
        return (
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: "comparison".to_string(),
                source_dimension,
                members,
            }],
            row_paths,
            Vec::new(),
            Vec::new(),
        );
    }

    (
        row_dimensions
            .iter()
            .map(|dimension| ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: grouping_role_label(dimension),
                source_dimension: Some(dimension.clone()),
                members: grouping_axis_members(document, dimension, dataset_profiles),
            })
            .collect(),
        grouping_row_paths(document, row_dimensions, dataset_profiles),
        Vec::new(),
        Vec::new(),
    )
}

fn build_category_rows_group_columns_axes(
    document: &TableDslDocument,
    row_dimensions: &[String],
    projection_pattern_key: Option<&str>,
    dataset_profiles: &[DatasetProfile],
) -> (
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
) {
    let treatment_dimension = row_dimensions
        .iter()
        .find(|dimension| grouping_role(dimension) == GroupingRole::Treatment)
        .cloned()
        .or_else(|| row_dimensions.first().cloned());
    if projection_pattern_key == Some("safety_overview_layout") {
        return build_safety_overview_axes(treatment_dimension, document, dataset_profiles);
    }
    let row_dimensions = row_dimensions
        .iter()
        .filter(|dimension| Some(*dimension) != treatment_dimension.as_ref())
        .cloned()
        .collect::<Vec<_>>();
    let row_axes = if row_dimensions.is_empty() {
        analysis_variable_row_axis(document)
    } else {
        row_dimensions
            .iter()
            .map(|dimension| ProjectionAxisSpec {
                axis: ProjectionAxisKind::Row,
                role: category_axis_role(dimension),
                source_dimension: Some(dimension.clone()),
                members: grouping_axis_members(document, dimension, dataset_profiles),
            })
            .collect()
    };
    let row_paths = if row_dimensions.is_empty() {
        row_axes
            .first()
            .map(|axis| {
                axis.members
                    .iter()
                    .map(|member| vec![member.member_id.clone()])
                    .collect()
            })
            .unwrap_or_default()
    } else {
        hierarchical_level_paths_for_dimensions(document, &row_dimensions, dataset_profiles)
            .unwrap_or_else(|| {
                let row_member_ids = row_axes
                    .iter()
                    .map(|axis| {
                        axis.members
                            .iter()
                            .map(|member| member.member_id.clone())
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>();
                cartesian_row_paths(&row_member_ids)
            })
    };
    let column_axes = treatment_dimension
        .as_ref()
        .map(|dimension| {
            let mut members = grouping_axis_members(document, dimension, dataset_profiles);
            if projection_pattern_key == Some("group_plus_total_columns") {
                members.push(ProjectionAxisMember {
                    member_id: format!("group:{dimension}:Overall"),
                    label: "Total".to_string(),
                    value: Some("Overall".to_string()),
                    order: members.len(),
                });
            }
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Column,
                role: grouping_role_label(dimension),
                source_dimension: Some(dimension.clone()),
                members,
            }]
        })
        .unwrap_or_default();
    let column_member_ids = column_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    (
        row_axes,
        row_paths,
        column_axes,
        cartesian_row_paths(&column_member_ids),
    )
}

fn build_safety_overview_axes(
    treatment_dimension: Option<String>,
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> (
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
    Vec<ProjectionAxisSpec>,
    Vec<Vec<String>>,
) {
    let row_members = [
        ("any_teae", "Any treatment-emergent adverse event"),
        ("serious", "Any serious adverse event"),
        ("severe", "Any severe adverse event"),
        ("related", "Any related adverse event"),
    ]
    .iter()
    .enumerate()
    .map(|(order, (key, label))| ProjectionAxisMember {
        member_id: format!("safety_overview:{key}"),
        label: (*label).to_string(),
        value: Some((*key).to_string()),
        order,
    })
    .collect::<Vec<_>>();
    let row_paths = row_members
        .iter()
        .map(|member| vec![member.member_id.clone()])
        .collect::<Vec<_>>();
    let row_axes = vec![ProjectionAxisSpec {
        axis: ProjectionAxisKind::Row,
        role: "safety_overview_item".to_string(),
        source_dimension: None,
        members: row_members,
    }];

    let column_axes = treatment_dimension
        .as_ref()
        .map(|dimension| {
            vec![ProjectionAxisSpec {
                axis: ProjectionAxisKind::Column,
                role: grouping_role_label(dimension),
                source_dimension: Some(dimension.clone()),
                members: grouping_axis_members(document, dimension, dataset_profiles),
            }]
        })
        .unwrap_or_default();
    let column_member_ids = column_axes
        .iter()
        .map(|axis| {
            axis.members
                .iter()
                .map(|member| member.member_id.clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    (
        row_axes,
        row_paths,
        column_axes,
        cartesian_row_paths(&column_member_ids),
    )
}

fn analysis_variable_row_axis(document: &TableDslDocument) -> Vec<ProjectionAxisSpec> {
    let members = build_semantic_units(document)
        .iter()
        .enumerate()
        .map(|(order, unit)| ProjectionAxisMember {
            member_id: format!("semantic_unit:{}", unit.semantic_unit_id),
            label: unit.label.clone(),
            value: unit.analysis_variable.clone(),
            order,
        })
        .collect::<Vec<_>>();

    if members.is_empty() {
        Vec::new()
    } else {
        vec![ProjectionAxisSpec {
            axis: ProjectionAxisKind::Row,
            role: "analysis_variable".to_string(),
            source_dimension: None,
            members,
        }]
    }
}

fn hierarchical_level_paths_for_dimensions(
    document: &TableDslDocument,
    row_dimensions: &[String],
    dataset_profiles: &[DatasetProfile],
) -> Option<Vec<Vec<String>>> {
    let dataset_name = document.dataset.as_deref()?;
    let profile = dataset_profile(dataset_profiles, dataset_name)?;
    matching_level_paths(&profile.level_paths, row_dimensions).map(|paths| {
        let mut expanded_paths = Vec::new();
        for path in paths {
            for prefix_len in 1..=path.members.len() {
                let row_path = path
                    .members
                    .iter()
                    .take(prefix_len)
                    .map(|member| format!("group:{}:{}", member.variable, member.value))
                    .collect::<Vec<_>>();
                if !expanded_paths.contains(&row_path) {
                    expanded_paths.push(row_path);
                }
            }
        }
        expanded_paths
    })
}

fn matching_level_paths<'a>(
    paths: &'a [LevelPathProfile],
    row_dimensions: &[String],
) -> Option<Vec<&'a LevelPathProfile>> {
    let mut matches = paths
        .iter()
        .filter(|path| path.variables == row_dimensions)
        .collect::<Vec<_>>();
    if matches.is_empty() {
        None
    } else {
        matches.sort_by_key(|path| path.order);
        Some(matches)
    }
}

fn grouping_axis_members(
    document: &TableDslDocument,
    dimension: &str,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ProjectionAxisMember> {
    let members = level_members_for_dimension(document, dimension, dataset_profiles);
    if !members.is_empty() {
        return members;
    }

    vec![ProjectionAxisMember {
        member_id: format!("axis:{dimension}"),
        label: dimension.to_string(),
        value: None,
        order: 0,
    }]
}

fn grouping_row_paths(
    document: &TableDslDocument,
    row_dimensions: &[String],
    dataset_profiles: &[DatasetProfile],
) -> Vec<Vec<String>> {
    if row_dimensions.is_empty() {
        return Vec::new();
    }

    let axis_member_ids = row_dimensions
        .iter()
        .map(|dimension| {
            grouping_axis_members(document, dimension, dataset_profiles)
                .into_iter()
                .map(|member| member.member_id)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    cartesian_row_paths(&axis_member_ids)
}

fn cartesian_row_paths(axis_member_ids: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut paths = vec![Vec::new()];
    for members in axis_member_ids {
        if members.is_empty() {
            continue;
        }

        let mut next_paths = Vec::new();
        for path in &paths {
            for member in members {
                let mut next_path = path.clone();
                next_path.push(member.clone());
                next_paths.push(next_path);
            }
        }
        paths = next_paths;
    }
    paths
}

fn level_members_for_dimension(
    document: &TableDslDocument,
    dimension: &str,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ProjectionAxisMember> {
    document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset))
        .and_then(|profile| profile.variable(dimension))
        .map(|variable| {
            variable
                .levels
                .iter()
                .map(|level| ProjectionAxisMember {
                    member_id: format!("group:{}:{}", dimension, level.value),
                    label: level.label.clone(),
                    value: Some(level.value.clone()),
                    order: level.order,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn comparison_axis_members(
    document: &TableDslDocument,
    statement: &crate::dsl::TableStatement,
    compare: &str,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ProjectionAxisMember> {
    if compare == "all_vs_control" {
        if let (Some(group_variable), Some(reference)) =
            (statement.by.first(), statement.reference.as_deref())
        {
            if let Some(variable) = document
                .dataset
                .as_deref()
                .and_then(|dataset| dataset_profile(dataset_profiles, dataset))
                .and_then(|profile| profile.variable(group_variable))
            {
                let mut members = variable
                    .levels
                    .iter()
                    .filter(|level| level.value != reference)
                    .enumerate()
                    .map(|(order, level)| {
                        let member_id =
                            comparison_member_id(group_variable, &level.value, reference);
                        ProjectionAxisMember {
                            member_id,
                            label: format!("{} vs {}", level.label, reference),
                            value: Some(level.value.clone()),
                            order,
                        }
                    })
                    .collect::<Vec<_>>();
                if !members.is_empty() {
                    members.sort_by_key(|member| member.order);
                    return members;
                }
            }
        }
    }

    if compare == "reference_vs_comparator" {
        if let (Some(group_variable), Some(reference)) =
            (statement.by.first(), statement.reference.as_deref())
        {
            let members = statement
                .comparators
                .iter()
                .enumerate()
                .map(|(order, comparator)| ProjectionAxisMember {
                    member_id: comparison_member_id(group_variable, comparator, reference),
                    label: format!("{comparator} vs {reference}"),
                    value: Some(comparator.clone()),
                    order,
                })
                .collect::<Vec<_>>();
            if !members.is_empty() {
                return members;
            }
        }
    }

    if compare == "pairwise" {
        if let Some(group_variable) = statement.by.first() {
            if let Some(variable) = document
                .dataset
                .as_deref()
                .and_then(|dataset| dataset_profile(dataset_profiles, dataset))
                .and_then(|profile| profile.variable(group_variable))
            {
                let mut members = Vec::new();
                for left_index in 0..variable.levels.len() {
                    for right_index in (left_index + 1)..variable.levels.len() {
                        let left = &variable.levels[left_index];
                        let right = &variable.levels[right_index];
                        members.push(ProjectionAxisMember {
                            member_id: comparison_member_id(
                                group_variable,
                                &right.value,
                                &left.value,
                            ),
                            label: format!("{} vs {}", right.label, left.label),
                            value: Some(format!("{}|{}", right.value, left.value)),
                            order: members.len(),
                        });
                    }
                }
                if !members.is_empty() {
                    return members;
                }
            }
        }
    }

    vec![ProjectionAxisMember {
        member_id: format!("comparison:{compare}"),
        label: comparison_axis_label(compare),
        value: None,
        order: 0,
    }]
}

fn model_lsmean_contrast_axis_members(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ProjectionAxisMember> {
    let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)
    else {
        return Vec::new();
    };
    let Some(treatment) = statement.by.first() else {
        return Vec::new();
    };
    let visit = statement
        .repeated
        .as_deref()
        .and_then(parse_repeated_visit)
        .or_else(|| statement.by.get(1).cloned());
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let Some(treatment_variable) = profile.and_then(|profile| profile.variable(treatment)) else {
        return Vec::new();
    };
    let visit_levels = selected_visit_levels(document, profile, visit.as_deref());
    let comparison_pairs = model_lsmean_comparison_pairs(statement, treatment_variable);

    let mut members = Vec::new();
    for pair in comparison_pairs {
        for visit_level in &visit_levels {
            members.push(ProjectionAxisMember {
                member_id: lsmean_contrast_comparison_member_id_optional_visit(
                    treatment,
                    &pair.comparator_value,
                    &pair.reference_value,
                    visit.as_deref(),
                    visit_level.map(|level| level.value.as_str()),
                ),
                label: lsmean_contrast_label(
                    &pair.comparator_label,
                    &pair.reference_label,
                    visit_level.map(|level| level.label.as_str()),
                ),
                value: Some(match visit_level {
                    Some(visit_level) => {
                        format!(
                            "{}|{}|{}",
                            pair.comparator_value, pair.reference_value, visit_level.value
                        )
                    }
                    None => format!("{}|{}", pair.comparator_value, pair.reference_value),
                }),
                order: members.len(),
            });
        }
    }
    members
}

fn selected_visit_levels<'a>(
    document: &TableDslDocument,
    profile: Option<&'a DatasetProfile>,
    visit: Option<&str>,
) -> Vec<Option<&'a crate::profile::LevelProfile>> {
    let Some(visit) = visit else {
        return vec![None];
    };
    let Some(visit_variable) = profile.and_then(|profile| profile.variable(visit)) else {
        return vec![None];
    };
    let policy = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)
        .map(|statement| response_visit_policy_for_statement(statement, profile, visit));
    filtered_levels_for_variable(document, visit_variable)
        .into_iter()
        .filter(|level| {
            policy
                .as_ref()
                .is_none_or(|policy| response_visit_level_allowed(level, policy))
        })
        .map(Some)
        .collect()
}

fn baseline_level<'a>(
    variable: &'a crate::profile::VariableProfile,
) -> Option<&'a crate::profile::LevelProfile> {
    variable
        .levels
        .iter()
        .find(|level| is_baseline_level(level))
}

fn is_baseline_level(level: &crate::profile::LevelProfile) -> bool {
    level.value.eq_ignore_ascii_case("baseline") || level.label.eq_ignore_ascii_case("baseline")
}

fn response_visit_level_allowed(
    level: &crate::profile::LevelProfile,
    policy: &ResolvedResponseVisitPolicy,
) -> bool {
    match policy.mode {
        ResponseVisitPolicyMode::PostBaseline => !policy
            .levels
            .iter()
            .any(|excluded| level_matches_value(level, excluded)),
        ResponseVisitPolicyMode::Exclude => !policy
            .levels
            .iter()
            .any(|excluded| level_matches_value(level, excluded)),
        ResponseVisitPolicyMode::Include => true,
    }
}

fn level_matches_value(level: &crate::profile::LevelProfile, value: &str) -> bool {
    level.value == value || level.label == value
}

#[derive(Debug, Clone)]
struct ModelLsMeanComparisonPair {
    comparator_value: String,
    comparator_label: String,
    reference_value: String,
    reference_label: String,
}

fn model_lsmean_comparison_pairs(
    statement: &crate::dsl::TableStatement,
    treatment_variable: &crate::profile::VariableProfile,
) -> Vec<ModelLsMeanComparisonPair> {
    if statement.compare.as_deref() == Some("pairwise") {
        let mut pairs = Vec::new();
        for left_index in 0..treatment_variable.levels.len() {
            for right_index in (left_index + 1)..treatment_variable.levels.len() {
                let reference = &treatment_variable.levels[left_index];
                let comparator = &treatment_variable.levels[right_index];
                pairs.push(ModelLsMeanComparisonPair {
                    comparator_value: comparator.value.clone(),
                    comparator_label: comparator.label.clone(),
                    reference_value: reference.value.clone(),
                    reference_label: reference.label.clone(),
                });
            }
        }
        return pairs;
    }

    let Some(reference_level) = statement
        .reference
        .as_deref()
        .and_then(|reference| {
            treatment_variable
                .levels
                .iter()
                .find(|level| level.value == reference)
        })
        .or_else(|| treatment_variable.levels.first())
    else {
        return Vec::new();
    };

    let comparator_levels =
        comparator_levels_for_statement(statement, treatment_variable, reference_level);
    treatment_variable
        .levels
        .iter()
        .filter(|level| comparator_levels.iter().any(|value| value == &level.value))
        .map(|comparator_level| ModelLsMeanComparisonPair {
            comparator_value: comparator_level.value.clone(),
            comparator_label: comparator_level.label.clone(),
            reference_value: reference_level.value.clone(),
            reference_label: reference_level.label.clone(),
        })
        .collect()
}

fn lsmean_contrast_label(comparator: &str, reference: &str, visit_label: Option<&str>) -> String {
    match visit_label {
        Some(visit_label) => format!("{comparator} vs {reference} @ {visit_label}"),
        None => format!("{comparator} vs {reference}"),
    }
}

fn lsmean_contrast_comparison_member_id_optional_visit(
    treatment: &str,
    comparator: &str,
    reference: &str,
    visit: Option<&str>,
    visit_value: Option<&str>,
) -> String {
    match (visit, visit_value) {
        (Some(visit), Some(visit_value)) => lsmean_contrast_comparison_member_id(
            treatment,
            comparator,
            reference,
            visit,
            visit_value,
        ),
        _ => comparison_member_id(treatment, comparator, reference),
    }
}

fn lsmean_contrast_comparison_member_id(
    treatment: &str,
    comparator: &str,
    reference: &str,
    visit: &str,
    visit_value: &str,
) -> String {
    format!(
        "comparison:{treatment}:{}_vs_{}:{visit}:{}",
        id_part(comparator),
        id_part(reference),
        id_part(visit_value)
    )
}

fn dataset_profile<'a>(
    dataset_profiles: &'a [DatasetProfile],
    dataset_name: &str,
) -> Option<&'a DatasetProfile> {
    dataset_profiles
        .iter()
        .find(|profile| profile.dataset_name == dataset_name)
}

fn comparison_member_id(group_variable: &str, comparator: &str, reference: &str) -> String {
    format!(
        "comparison:{group_variable}:{}_vs_{}",
        id_part(comparator),
        id_part(reference)
    )
}

fn id_part(value: &str) -> String {
    value
        .split_whitespace()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

fn grammar_kind(kind: crate::dsl::TableStatementKind) -> TableGrammarKind {
    match kind {
        crate::dsl::TableStatementKind::Summary => TableGrammarKind::Summary,
        crate::dsl::TableStatementKind::Contrast => TableGrammarKind::Contrast,
        crate::dsl::TableStatementKind::Listing => TableGrammarKind::Listing,
        crate::dsl::TableStatementKind::Model => TableGrammarKind::Model,
    }
}

fn analysis_variables_for_statement(
    index: usize,
    statement: &crate::dsl::TableStatement,
) -> Vec<AnalysisVariableRef> {
    let role = match statement.kind {
        crate::dsl::TableStatementKind::Model => AnalysisVariableRole::Formula,
        crate::dsl::TableStatementKind::Listing => AnalysisVariableRole::ListingColumn,
        crate::dsl::TableStatementKind::Summary | crate::dsl::TableStatementKind::Contrast => {
            AnalysisVariableRole::Analysis
        }
    };

    statement
        .target
        .as_deref()
        .map(parse_target_variables)
        .unwrap_or_default()
        .into_iter()
        .map(|name| AnalysisVariableRef {
            name,
            role,
            source_statement_index: index,
        })
        .collect()
}

fn build_comparison_units(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ComparisonUnitRef> {
    document
        .statements
        .iter()
        .enumerate()
        .filter_map(|(index, statement)| {
            statement.compare.as_ref().map(|family| {
                let members = if document.pattern.as_deref() == Some("model_lsmean_contrast_table")
                {
                    model_lsmean_contrast_axis_members(document, dataset_profiles)
                } else {
                    comparison_axis_members(document, statement, family, dataset_profiles)
                };
                let comparison_ids = members
                    .iter()
                    .map(|member| member.member_id.clone())
                    .filter(|member_id| parse_comparison_member_id(member_id).is_some())
                    .collect::<Vec<_>>();
                ComparisonUnitRef {
                    comparison_unit_id: format!("statement:{index}:comparison:{family}"),
                    family: comparison_family(family),
                    group_variable: statement.by.first().cloned(),
                    reference: statement.reference.clone(),
                    family_size: (!comparison_ids.is_empty()).then_some(comparison_ids.len()),
                    comparison_ids,
                    source_statement_index: index,
                }
            })
        })
        .collect()
}

fn build_decision_rules(document: &TableDslDocument) -> Vec<DecisionRuleRef> {
    document
        .statements
        .iter()
        .enumerate()
        .filter_map(|(index, statement)| {
            let rule = statement.decision_rule.as_ref()?;
            Some(DecisionRuleRef {
                rule_id: format!(
                    "statement:{index}:decision:{}",
                    decision_family_key(rule.family)
                ),
                family: decision_family(rule.family),
                direction: rule.direction.map(decision_direction),
                alpha: statement.alpha.clone(),
                sidedness: statement.sidedness.map(decision_sidedness),
                ci_level: decision_ci_level_for_statement(statement),
                margin: rule.margin.clone(),
                margin_lower: rule.margin_lower.clone(),
                margin_upper: rule.margin_upper.clone(),
                source_statement_index: index,
            })
        })
        .collect()
}

fn decision_ci_level_for_statement(statement: &crate::dsl::TableStatement) -> Option<String> {
    let rule = statement.decision_rule.as_ref()?;
    let alpha = statement
        .alpha
        .as_deref()
        .and_then(|value| value.parse::<f64>().ok())
        .unwrap_or(match rule.family {
            crate::dsl::TableDecisionFamily::Superiority => 0.05,
            crate::dsl::TableDecisionFamily::NonInferiority
            | crate::dsl::TableDecisionFamily::Equivalence => 0.025,
        });
    let sidedness = statement.sidedness.unwrap_or(match rule.family {
        crate::dsl::TableDecisionFamily::Superiority => {
            crate::dsl::TableDecisionSidedness::TwoSided
        }
        crate::dsl::TableDecisionFamily::NonInferiority
        | crate::dsl::TableDecisionFamily::Equivalence => {
            crate::dsl::TableDecisionSidedness::OneSided
        }
    });
    let ci_level = match sidedness {
        crate::dsl::TableDecisionSidedness::OneSided => 1.0 - 2.0 * alpha,
        crate::dsl::TableDecisionSidedness::TwoSided => 1.0 - alpha,
    };
    if ci_level.is_finite() && ci_level > 0.0 && ci_level < 1.0 {
        Some(format_ci_level(ci_level))
    } else {
        None
    }
}

fn format_ci_level(level: f64) -> String {
    format!("{level:.6}")
}

fn decision_family(value: crate::dsl::TableDecisionFamily) -> DecisionRuleFamily {
    match value {
        crate::dsl::TableDecisionFamily::Superiority => DecisionRuleFamily::Superiority,
        crate::dsl::TableDecisionFamily::NonInferiority => DecisionRuleFamily::NonInferiority,
        crate::dsl::TableDecisionFamily::Equivalence => DecisionRuleFamily::Equivalence,
    }
}

fn decision_family_key(value: crate::dsl::TableDecisionFamily) -> &'static str {
    match value {
        crate::dsl::TableDecisionFamily::Superiority => "superiority",
        crate::dsl::TableDecisionFamily::NonInferiority => "non_inferiority",
        crate::dsl::TableDecisionFamily::Equivalence => "equivalence",
    }
}

fn decision_direction(value: crate::dsl::TableDecisionDirection) -> DecisionDirection {
    match value {
        crate::dsl::TableDecisionDirection::HigherBetter => DecisionDirection::HigherBetter,
        crate::dsl::TableDecisionDirection::LowerBetter => DecisionDirection::LowerBetter,
    }
}

fn decision_sidedness(value: crate::dsl::TableDecisionSidedness) -> DecisionSidedness {
    match value {
        crate::dsl::TableDecisionSidedness::OneSided => DecisionSidedness::OneSided,
        crate::dsl::TableDecisionSidedness::TwoSided => DecisionSidedness::TwoSided,
    }
}

fn comparison_family(value: &str) -> ComparisonFamily {
    match value {
        "pairwise" => ComparisonFamily::Pairwise,
        "all_vs_control" => ComparisonFamily::AllVsControl,
        "reference_vs_comparator" => ComparisonFamily::ReferenceVsComparator,
        "trend" => ComparisonFamily::Trend,
        _ => ComparisonFamily::Custom,
    }
}

fn comparison_axis_label(value: &str) -> String {
    match value {
        "pairwise" => "Pairwise comparisons".to_string(),
        "all_vs_control" => "All vs control comparisons".to_string(),
        "reference_vs_comparator" => "Reference vs comparator comparisons".to_string(),
        "trend" => "Trend comparisons".to_string(),
        _ => "Comparisons".to_string(),
    }
}

fn parse_target_variables(target: &str) -> Vec<String> {
    if target.contains('~') {
        return target
            .split_once('~')
            .map(|(response, _)| response.trim().to_string())
            .filter(|response| !response.is_empty())
            .into_iter()
            .collect();
    }

    target
        .split(['+', ','])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect()
}

fn model_term_axis_members_for_statement(
    formula: &str,
    dataset_profile: Option<&DatasetProfile>,
    include_intercept: bool,
    statement: &crate::dsl::TableStatement,
) -> Vec<ProjectionAxisMember> {
    let terms = if statement.method.as_deref() == Some("mmrm.fit") || statement.repeated.is_some() {
        let visit = statement
            .repeated
            .as_deref()
            .and_then(parse_repeated_visit)
            .or_else(|| visit_variable_for_formula(formula, dataset_profile));
        let response_visit_policy = visit
            .as_deref()
            .map(|visit| response_visit_policy_for_statement(statement, dataset_profile, visit));
        model_terms_for_formula_with_response_visit_policy(
            formula,
            dataset_profile,
            response_visit_policy.as_ref(),
        )
    } else {
        model_terms_for_formula(formula, dataset_profile)
    };
    model_term_axis_members_from_terms(terms, include_intercept)
}

fn model_term_axis_members_from_terms(
    terms: Vec<String>,
    include_intercept: bool,
) -> Vec<ProjectionAxisMember> {
    std::iter::empty()
        .chain(include_intercept.then_some("Intercept"))
        .chain(terms.iter().map(String::as_str))
        .enumerate()
        .map(|(order, term)| ProjectionAxisMember {
            member_id: format!("model_term:{term}"),
            label: term.to_string(),
            value: Some(term.to_string()),
            order,
        })
        .collect()
}

fn model_terms_for_formula(formula: &str, dataset_profile: Option<&DatasetProfile>) -> Vec<String> {
    model_terms_for_formula_with_response_visit_policy(formula, dataset_profile, None)
}

fn model_terms_for_formula_with_response_visit_policy(
    formula: &str,
    dataset_profile: Option<&DatasetProfile>,
    response_visit_policy: Option<&ResolvedResponseVisitPolicy>,
) -> Vec<String> {
    let mut terms = Vec::new();
    for raw_term in formula
        .split_once('~')
        .map(|(_, rhs)| rhs)
        .unwrap_or_default()
        .split('+')
        .map(str::trim)
        .filter(|term| !term.is_empty())
    {
        if raw_term.contains('*') {
            let parts = raw_term
                .split('*')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() == 2 {
                push_unique_string_terms(
                    &mut terms,
                    model_terms_for_predictor_with_response_visit_policy(
                        parts[0],
                        dataset_profile,
                        response_visit_policy,
                    ),
                );
                push_unique_string_terms(
                    &mut terms,
                    model_terms_for_predictor_with_response_visit_policy(
                        parts[1],
                        dataset_profile,
                        response_visit_policy,
                    ),
                );
                push_unique_string_terms(
                    &mut terms,
                    model_interaction_terms_with_response_visit_policy(
                        parts[0],
                        parts[1],
                        dataset_profile,
                        response_visit_policy,
                    ),
                );
            }
        } else if raw_term.contains(':') {
            let parts = raw_term
                .split(':')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() == 2 {
                push_unique_string_terms(
                    &mut terms,
                    model_interaction_terms_with_response_visit_policy(
                        parts[0],
                        parts[1],
                        dataset_profile,
                        response_visit_policy,
                    ),
                );
            }
        } else {
            push_unique_string_terms(
                &mut terms,
                model_terms_for_predictor_with_response_visit_policy(
                    raw_term,
                    dataset_profile,
                    response_visit_policy,
                ),
            );
        }
    }
    terms
}

fn model_interaction_terms_with_response_visit_policy(
    first: &str,
    second: &str,
    dataset_profile: Option<&DatasetProfile>,
    response_visit_policy: Option<&ResolvedResponseVisitPolicy>,
) -> Vec<String> {
    model_terms_for_predictor_with_response_visit_policy(
        first,
        dataset_profile,
        response_visit_policy,
    )
    .into_iter()
    .flat_map(|left| {
        model_terms_for_predictor_with_response_visit_policy(
            second,
            dataset_profile,
            response_visit_policy,
        )
        .into_iter()
        .map(move |right| format!("{left}:{right}"))
    })
    .collect()
}

fn push_unique_string_terms(target: &mut Vec<String>, terms: Vec<String>) {
    for term in terms {
        if !target.iter().any(|existing| existing == &term) {
            target.push(term);
        }
    }
}

fn model_effect_axis_members(
    formula: &str,
    dataset_profile: Option<&DatasetProfile>,
) -> Vec<ProjectionAxisMember> {
    let treatment_predictor = formula
        .split_once('~')
        .map(|(_, rhs)| rhs)
        .unwrap_or_default()
        .split('+')
        .map(str::trim)
        .find(|term| {
            let variable = dataset_profile.and_then(|profile| profile.variable(term));
            variable.is_some_and(|variable| {
                variable.role == Some(VariableProfileRole::Treatment)
                    || grouping_role(&variable.name) == GroupingRole::Treatment
            }) || grouping_role(term) == GroupingRole::Treatment
        });

    treatment_predictor
        .map(|predictor| {
            model_terms_for_predictor(predictor, dataset_profile)
                .into_iter()
                .enumerate()
                .map(|(order, term)| ProjectionAxisMember {
                    member_id: format!("model_term:{term}"),
                    label: term,
                    value: None,
                    order,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn baseline_row_axis_members(
    semantic_units: &[SemanticUnitRef],
    dataset_profile: Option<&DatasetProfile>,
) -> Vec<ProjectionAxisMember> {
    let mut members = Vec::new();
    for unit in semantic_units {
        let variable_name = unit.analysis_variable.as_deref().unwrap_or(&unit.label);
        let variable = dataset_profile.and_then(|profile| profile.variable(variable_name));
        members.push(ProjectionAxisMember {
            member_id: format!("baseline_row:{variable_name}:variable"),
            label: unit.label.clone(),
            value: Some(format!(
                "{}|variable|{variable_name}",
                unit.semantic_unit_id
            )),
            order: members.len(),
        });
        let is_categorical = variable.is_some_and(|variable| {
            matches!(
                variable.value_type,
                Some(
                    VariableValueType::Categorical
                        | VariableValueType::Ordinal
                        | VariableValueType::Boolean
                )
            ) || !variable.levels.is_empty()
        });
        if is_categorical {
            if let Some(variable) = variable {
                for level in &variable.levels {
                    members.push(ProjectionAxisMember {
                        member_id: format!("baseline_row:{variable_name}:level:{}", level.value),
                        label: level.label.clone(),
                        value: Some(format!("{}|level|{}", unit.semantic_unit_id, level.value)),
                        order: members.len(),
                    });
                }
            }
        } else {
            for (stat_key, label) in [
                ("n", "N"),
                ("mean_sd", "Mean (SD)"),
                ("median_q1q3", "Median (Q1, Q3)"),
                ("min_max", "Min, Max"),
            ] {
                members.push(ProjectionAxisMember {
                    member_id: format!("baseline_row:{variable_name}:stat:{stat_key}"),
                    label: label.to_string(),
                    value: Some(format!("{}|stat|{stat_key}", unit.semantic_unit_id)),
                    order: members.len(),
                });
            }
        }
    }
    members
}

fn model_terms_for_predictor(
    predictor: &str,
    dataset_profile: Option<&DatasetProfile>,
) -> Vec<String> {
    model_terms_for_predictor_with_response_visit_policy(predictor, dataset_profile, None)
}

fn model_terms_for_predictor_with_response_visit_policy(
    predictor: &str,
    dataset_profile: Option<&DatasetProfile>,
    response_visit_policy: Option<&ResolvedResponseVisitPolicy>,
) -> Vec<String> {
    let Some(variable) = dataset_profile.and_then(|profile| profile.variable(predictor)) else {
        return vec![predictor.to_string()];
    };
    if variable.levels.len() <= 1 {
        return vec![predictor.to_string()];
    }

    // 分类变量使用 treatment coding：第一个 profile level 是 reference，
    // 后续每个 level 生成一个系数项，和 executor 侧 dummy encoding 对齐。
    let levels = variable
        .levels
        .iter()
        .filter(|level| {
            response_visit_policy.is_none_or(|policy| {
                predictor != policy.visit || response_visit_level_allowed(level, policy)
            })
        })
        .collect::<Vec<_>>();
    if levels.len() <= 1 {
        return Vec::new();
    }
    variable
        .levels
        .iter()
        .filter(|level| {
            response_visit_policy.is_none_or(|policy| {
                predictor != policy.visit || response_visit_level_allowed(level, policy)
            })
        })
        .skip(1)
        .map(|level| format!("{predictor}={}", level.value))
        .collect()
}

fn lm_contrast_covariates<const N: usize>(
    statement: &crate::dsl::TableStatement,
    _profile: Option<&DatasetProfile>,
    excluded: [&str; N],
) -> Vec<String> {
    // lm LSMean contrast 的协变量必须来自 DSL `adjust`。不能根据 profile 自动补 BASE，
    // 否则用户看不到的隐式模型会改变 estimand，并可能引入过滤后的常数列共线问题。
    statement
        .adjust
        .iter()
        .filter(|variable| !excluded.iter().any(|name| *name == variable.as_str()))
        .cloned()
        .collect()
}

fn mmrm_contrast_covariates<const N: usize>(
    statement: &crate::dsl::TableStatement,
    excluded: [&str; N],
) -> Vec<String> {
    // MMRM LSMean contrast 的额外协变量同样只能来自 DSL `adjust`。
    // 默认结构只包含 treatment、visit 和 treatment-by-visit interaction。
    statement
        .adjust
        .iter()
        .filter(|variable| !excluded.iter().any(|name| *name == variable.as_str()))
        .cloned()
        .collect()
}

fn model_design_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Option<ModelDesignContract> {
    if document.pattern.as_deref() == Some("model_lsmean_contrast_table") && method_key == "lm.fit"
    {
        return lm_contrast_design_for_document(document, dataset_profiles);
    }
    if method_key == "logistic.fit"
        && document.statements.iter().any(|statement| {
            statement.kind == crate::dsl::TableStatementKind::Contrast
                && statement.compare.is_some()
        })
    {
        return logistic_contrast_design_for_document(document, dataset_profiles);
    }

    let formula = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model)
        .and_then(|statement| statement.target.as_deref())?;
    let (response, predictors) = parse_linear_formula(formula)?;
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));

    let predictor_contracts = model_predictor_contracts_for_formula_terms(&predictors, profile);
    Some(ModelDesignContract {
        contract_version: model_design_contract_version(),
        response,
        intercept: method_key != "cox_ph.fit",
        coding: model_coding_contract(method_key != "cox_ph.fit"),
        term_order: model_term_order(method_key != "cox_ph.fit", &predictor_contracts),
        predictors: predictor_contracts,
    })
}

fn model_predictor_contracts_for_formula_terms(
    predictors: &[String],
    profile: Option<&DatasetProfile>,
) -> Vec<ModelPredictorContract> {
    let mut contracts = Vec::new();
    for raw_term in predictors {
        if raw_term.contains('*') {
            let parts = raw_term
                .split('*')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            for part in &parts {
                contracts.push(model_predictor_contract(part, profile));
            }
            if parts.len() == 2 {
                contracts.push(interaction_predictor_contract(parts[0], parts[1], profile));
            }
        } else if raw_term.contains(':') {
            let parts = raw_term
                .split(':')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() == 2 {
                contracts.push(interaction_predictor_contract(parts[0], parts[1], profile));
            }
        } else {
            contracts.push(model_predictor_contract(raw_term, profile));
        }
    }
    contracts
}

fn interaction_predictor_contract(
    first: &str,
    second: &str,
    profile: Option<&DatasetProfile>,
) -> ModelPredictorContract {
    let terms = model_interaction_terms_with_response_visit_policy(first, second, profile, None)
        .into_iter()
        .map(|term| ModelTermContract {
            variable: term.clone(),
            term: term.clone(),
            level: None,
            role: ModelTermRole::Interaction,
            source_variables: vec![first.to_string(), second.to_string()],
            factors: model_term_factors_for_interaction_term(first, second, &term, profile),
        })
        .collect();
    ModelPredictorContract {
        variable: format!("{first}:{second}"),
        label: None,
        kind: ModelPredictorKind::Continuous,
        reference_level: None,
        reference_level_label: None,
        reference_source: Some(ModelReferenceSource::None),
        levels: Vec::new(),
        level_metadata: Vec::new(),
        terms,
    }
}

fn model_design_contract_version() -> String {
    "model_design.v1".to_string()
}

fn model_coding_contract(intercept: bool) -> ModelCodingContract {
    ModelCodingContract {
        scheme: report_shared::ModelCodingScheme::Treatment,
        intercept,
        reference_source: ModelReferenceSource::ProfileOrder,
    }
}

fn model_term_order(intercept: bool, predictors: &[ModelPredictorContract]) -> Vec<String> {
    let mut terms = if intercept {
        vec!["Intercept".to_string()]
    } else {
        Vec::new()
    };
    for predictor in predictors {
        for term in &predictor.terms {
            if !terms.iter().any(|existing| existing == &term.term) {
                terms.push(term.term.clone());
            }
        }
    }
    terms
}

fn model_term_factors_for_interaction_term(
    first: &str,
    second: &str,
    term: &str,
    profile: Option<&DatasetProfile>,
) -> Vec<ModelTermFactorContract> {
    let parts = term.split(':').collect::<Vec<_>>();
    [first, second]
        .iter()
        .enumerate()
        .map(|(index, variable)| {
            let part = parts.get(index).copied().unwrap_or(variable);
            let level = part
                .split_once('=')
                .map(|(_, level)| level.trim().to_string());
            let kind = profile
                .and_then(|profile| profile.variable(variable))
                .filter(|variable| variable.levels.len() > 1)
                .map(|_| ModelPredictorKind::Categorical)
                .unwrap_or(ModelPredictorKind::Continuous);
            ModelTermFactorContract {
                variable: (*variable).to_string(),
                level,
                kind,
            }
        })
        .collect()
}

fn logistic_contrast_design_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<ModelDesignContract> {
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)?;
    let response = statement.target.clone()?;
    let treatment = statement.by.first()?.clone();
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let predictors = std::iter::once(treatment.clone())
        .chain(
            statement
                .adjust
                .iter()
                .filter(|variable| *variable != &response && *variable != &treatment)
                .cloned(),
        )
        .collect::<Vec<_>>();
    let predictor_contracts = predictors
        .iter()
        .map(|predictor| model_predictor_contract(predictor, profile))
        .collect::<Vec<_>>();
    Some(ModelDesignContract {
        contract_version: model_design_contract_version(),
        response,
        intercept: true,
        coding: model_coding_contract(true),
        term_order: model_term_order(true, &predictor_contracts),
        predictors: predictor_contracts,
    })
}

fn lm_contrast_design_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<ModelDesignContract> {
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)?;
    let response = statement.target.clone()?;
    let treatment = statement.by.first()?.clone();
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let predictors = std::iter::once(treatment.clone())
        .chain(lm_contrast_covariates(
            statement,
            profile,
            [&response, &treatment],
        ))
        .collect::<Vec<_>>();
    let predictor_contracts = predictors
        .iter()
        .map(|predictor| model_predictor_contract(predictor, profile))
        .collect::<Vec<_>>();
    Some(ModelDesignContract {
        contract_version: model_design_contract_version(),
        response,
        intercept: true,
        coding: model_coding_contract(true),
        term_order: model_term_order(true, &predictor_contracts),
        predictors: predictor_contracts,
    })
}

fn safety_overview_rules_for_document(
    document: &TableDslDocument,
) -> Vec<SafetyOverviewRuleContract> {
    if document.pattern.as_deref() != Some("adverse_event_overview") {
        return Vec::new();
    }
    document
        .safety_overview_rules
        .iter()
        .map(|rule| SafetyOverviewRuleContract {
            item: rule.item.clone(),
            variable: rule.variable.clone(),
            operator: match rule.operator {
                crate::dsl::TableFilterOperator::Eq => ExecutionFilterOperator::Eq,
                crate::dsl::TableFilterOperator::Ne => ExecutionFilterOperator::Ne,
            },
            value: rule.value.clone(),
        })
        .collect()
}

fn mmrm_design_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<MmrmDesignContract> {
    if document.pattern.as_deref() == Some("model_lsmean_contrast_table") {
        return mmrm_contrast_design_for_document(document, dataset_profiles);
    }

    let statement = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model)?;
    let formula = statement.target.as_deref()?;
    let (response, _) = parse_linear_formula(formula)?;
    let subject = statement.subject.clone()?;
    let repeated = statement.repeated.clone()?;
    let visit = parse_repeated_visit(&repeated)?;
    let covariance = parse_repeated_covariance(&repeated);
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let terms = mmrm_terms_for_formula(formula);
    let fixed_effect_names = mmrm_fixed_effect_names(&terms, &visit);
    let response_visit_policy = Some(response_visit_policy_contract(
        response_visit_policy_for_statement(statement, profile, &visit),
    ));
    let fixed_effects = fixed_effect_names
        .iter()
        .map(|predictor| model_predictor_contract(predictor, profile))
        .collect::<Vec<_>>();
    Some(MmrmDesignContract {
        contract_version: model_design_contract_version(),
        response,
        subject,
        visit,
        terms,
        term_order: Vec::new(),
        fixed_effects,
        coding: model_coding_contract(true),
        response_visit_policy,
        covariance,
        reml: Some(true),
    })
}

fn mmrm_contrast_design_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Option<MmrmDesignContract> {
    let statement = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)?;
    let response = statement.target.clone()?;
    let treatment = statement.by.first()?.clone();
    let repeated = statement.repeated.clone()?;
    let visit = parse_repeated_visit(&repeated).or_else(|| statement.by.get(1).cloned())?;
    let covariance = parse_repeated_covariance(&repeated);
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let mut terms = vec![
        treatment.clone(),
        visit.clone(),
        format!("{treatment}:{visit}"),
    ];
    terms.extend(mmrm_contrast_covariates(
        statement,
        [&response, &treatment, &visit],
    ));
    let fixed_effect_names = mmrm_fixed_effect_names(&terms, &visit);
    let response_visit_policy = Some(response_visit_policy_contract(
        response_visit_policy_for_statement(statement, profile, &visit),
    ));
    let fixed_effects = fixed_effect_names
        .iter()
        .map(|predictor| model_predictor_contract(predictor, profile))
        .collect::<Vec<_>>();
    Some(MmrmDesignContract {
        contract_version: model_design_contract_version(),
        response,
        subject: statement.subject.clone()?,
        visit,
        terms,
        fixed_effects,
        coding: model_coding_contract(true),
        term_order: Vec::new(),
        response_visit_policy,
        covariance,
        reml: Some(true),
    })
}

fn response_visit_policy_contract(
    policy: ResolvedResponseVisitPolicy,
) -> ResponseVisitPolicyContract {
    ResponseVisitPolicyContract {
        mode: policy.mode,
        levels: policy.levels,
    }
}

fn lsmeans_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Vec<LsMeanRequestContract> {
    let requests = if document.pattern.as_deref() == Some("model_lsmean_contrast_table")
        && matches!(method_key, "lm.fit" | "mmrm.fit")
    {
        model_lsmean_contrast_requests(document, dataset_profiles, method_key)
    } else if document.pattern.as_deref() == Some("ancova_effect_table") && method_key == "lm.fit" {
        ancova_effect_lsmeans_for_document(document, dataset_profiles)
    } else if document.pattern.as_deref() == Some("model_lsmean_table") {
        model_lsmeans_for_document(document, dataset_profiles, method_key)
    } else {
        Vec::new()
    };

    attach_default_lsmean_covariate_at(requests, document, dataset_profiles, method_key)
}

fn model_lsmeans_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Vec<LsMeanRequestContract> {
    let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model)
    else {
        return Vec::new();
    };
    let Some(formula) = statement.target.as_deref() else {
        return Vec::new();
    };
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let treatment = treatment_variable_for_formula(formula, profile);
    let Some(treatment) = treatment.as_deref() else {
        return Vec::new();
    };
    let Some(treatment_variable) = profile.and_then(|profile| profile.variable(treatment)) else {
        return Vec::new();
    };
    if method_key == "mmrm.fit" {
        return mmrm_model_lsmeans_for_statement(
            statement,
            profile,
            formula,
            treatment,
            treatment_variable,
        );
    }

    treatment_variable
        .levels
        .iter()
        .map(|level| LsMeanRequestContract {
            lsmean_id: format!("{treatment}={}", level.value),
            label: level.label.clone(),
            dimensions: vec![report_shared::ResultAtomDimension {
                key: "lsmean".to_string(),
                value: format!("{treatment}={}", level.value),
            }],
            at: vec![LsMeanAtContract {
                variable: treatment.to_string(),
                value: level.value.clone(),
            }],
            reference_at: Vec::new(),
            output_prefix: None,
            group_label: None,
            sample_size: None,
            covariate_at: Vec::new(),
            provenance_refs: Vec::new(),
            design_row_provenance: None,
        })
        .collect()
}

fn mmrm_model_lsmeans_for_statement(
    statement: &crate::dsl::TableStatement,
    profile: Option<&DatasetProfile>,
    formula: &str,
    treatment: &str,
    treatment_variable: &crate::profile::VariableProfile,
) -> Vec<LsMeanRequestContract> {
    let visit = statement
        .repeated
        .as_deref()
        .and_then(parse_repeated_visit)
        .or_else(|| visit_variable_for_formula(formula, profile));
    let Some(visit) = visit else {
        return Vec::new();
    };
    let Some(visit_variable) = profile.and_then(|profile| profile.variable(&visit)) else {
        return Vec::new();
    };
    let response_visit_policy = response_visit_policy_for_statement(statement, profile, &visit);
    treatment_variable
        .levels
        .iter()
        .flat_map(|treatment_level| {
            let visit_name = visit.clone();
            let response_visit_policy = response_visit_policy.clone();
            visit_variable
                .levels
                .iter()
                .filter(move |visit_level| {
                    response_visit_level_allowed(visit_level, &response_visit_policy)
                })
                .map(move |visit_level| {
                    let label = format!("{} / {}", treatment_level.label, visit_level.label);
                    LsMeanRequestContract {
                        lsmean_id: format!(
                            "{}={}:{}={}",
                            treatment, treatment_level.value, visit_name, visit_level.value
                        ),
                        label,
                        dimensions: vec![report_shared::ResultAtomDimension {
                            key: "lsmean".to_string(),
                            value: format!(
                                "{}={}:{}={}",
                                treatment, treatment_level.value, visit_name, visit_level.value
                            ),
                        }],
                        at: vec![
                            LsMeanAtContract {
                                variable: treatment.to_string(),
                                value: treatment_level.value.clone(),
                            },
                            LsMeanAtContract {
                                variable: visit_name.clone(),
                                value: visit_level.value.clone(),
                            },
                        ],
                        reference_at: Vec::new(),
                        output_prefix: None,
                        group_label: None,
                        sample_size: None,
                        covariate_at: Vec::new(),
                        provenance_refs: Vec::new(),
                        design_row_provenance: None,
                    }
                })
        })
        .collect()
}

fn attach_default_lsmean_covariate_at(
    requests: Vec<LsMeanRequestContract>,
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Vec<LsMeanRequestContract> {
    let predictors = if method_key == "mmrm.fit" {
        mmrm_design_for_document(document, dataset_profiles)
            .map(|design| design.fixed_effects)
            .unwrap_or_default()
    } else {
        model_design_for_document(document, dataset_profiles, method_key)
            .map(|design| design.predictors)
            .unwrap_or_default()
    };
    if predictors.is_empty() {
        return requests;
    }
    requests
        .into_iter()
        .map(|mut request| {
            if request.covariate_at.is_empty() {
                request.covariate_at = default_lsmean_covariate_at(&request, &predictors);
            }
            request
        })
        .collect()
}

fn default_lsmean_covariate_at(
    request: &LsMeanRequestContract,
    predictors: &[ModelPredictorContract],
) -> Vec<LsMeanCovariateAtContract> {
    predictors
        .iter()
        .filter(|predictor| !predictor.variable.contains(':'))
        .filter(|predictor| !lsmean_request_sets_variable(request, &predictor.variable))
        .map(|predictor| LsMeanCovariateAtContract {
            variable: predictor.variable.clone(),
            strategy: match predictor.kind {
                ModelPredictorKind::Continuous => LsMeanCovariateAtStrategy::Mean,
                ModelPredictorKind::Categorical => LsMeanCovariateAtStrategy::Reference,
            },
            value: match predictor.kind {
                ModelPredictorKind::Continuous => None,
                ModelPredictorKind::Categorical => predictor
                    .reference_level
                    .clone()
                    .or_else(|| predictor.levels.first().cloned()),
            },
            source: Some(CovariateAtSource::ModelDefault),
        })
        .collect()
}

fn lsmean_request_sets_variable(request: &LsMeanRequestContract, variable: &str) -> bool {
    request
        .at
        .iter()
        .chain(request.reference_at.iter())
        .any(|at| at.variable == variable)
}

fn ancova_effect_lsmeans_for_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Vec<LsMeanRequestContract> {
    let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model)
    else {
        return Vec::new();
    };
    let Some(formula) = statement.target.as_deref() else {
        return Vec::new();
    };
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let Some(treatment) = treatment_variable_for_formula(formula, profile) else {
        return Vec::new();
    };
    let Some(treatment_variable) = profile.and_then(|profile| profile.variable(&treatment)) else {
        return Vec::new();
    };
    let Some(reference_level) = statement
        .reference
        .as_deref()
        .and_then(|reference| {
            treatment_variable
                .levels
                .iter()
                .find(|level| level.value == reference)
        })
        .or_else(|| treatment_variable.levels.first())
    else {
        return Vec::new();
    };

    treatment_variable
        .levels
        .iter()
        .filter(|level| level.value != reference_level.value)
        .flat_map(|comparator_level| {
            let model_term = format!("{treatment}={}", comparator_level.value);
            [
                LsMeanRequestContract {
                    lsmean_id: format!(
                        "{treatment}={}:reference_for:{}",
                        reference_level.value, comparator_level.value
                    ),
                    label: reference_level.label.clone(),
                    dimensions: vec![report_shared::ResultAtomDimension {
                        key: "model_term".to_string(),
                        value: model_term.clone(),
                    }],
                    at: vec![LsMeanAtContract {
                        variable: treatment.clone(),
                        value: reference_level.value.clone(),
                    }],
                    reference_at: Vec::new(),
                    output_prefix: Some("reference".to_string()),
                    group_label: Some(reference_level.label.clone()),
                    sample_size: None,
                    covariate_at: Vec::new(),
                    provenance_refs: Vec::new(),
                    design_row_provenance: None,
                },
                LsMeanRequestContract {
                    lsmean_id: format!("{treatment}={}:comparator", comparator_level.value),
                    label: comparator_level.label.clone(),
                    dimensions: vec![report_shared::ResultAtomDimension {
                        key: "model_term".to_string(),
                        value: model_term,
                    }],
                    at: vec![LsMeanAtContract {
                        variable: treatment.clone(),
                        value: comparator_level.value.clone(),
                    }],
                    reference_at: Vec::new(),
                    output_prefix: Some("comparator".to_string()),
                    group_label: Some(comparator_level.label.clone()),
                    sample_size: None,
                    covariate_at: Vec::new(),
                    provenance_refs: Vec::new(),
                    design_row_provenance: None,
                },
            ]
        })
        .collect()
}

fn model_lsmean_contrast_requests(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
    method_key: &str,
) -> Vec<LsMeanRequestContract> {
    let Some(statement) = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Contrast)
    else {
        return Vec::new();
    };
    let Some(treatment) = statement.by.first() else {
        return Vec::new();
    };
    let visit = if method_key == "mmrm.fit" {
        statement
            .repeated
            .as_deref()
            .and_then(parse_repeated_visit)
            .or_else(|| statement.by.get(1).cloned())
    } else {
        None
    };
    let visit_for_at = statement
        .repeated
        .as_deref()
        .and_then(parse_repeated_visit)
        .or_else(|| statement.by.get(1).cloned());
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let Some(treatment_variable) = profile.and_then(|profile| profile.variable(treatment)) else {
        return Vec::new();
    };
    let visit_levels = selected_visit_levels(document, profile, visit.as_deref());
    let comparison_pairs = model_lsmean_comparison_pairs(statement, treatment_variable);

    comparison_pairs
        .into_iter()
        .flat_map(|pair| {
            let visit_name = visit_for_at.clone();
            let visit_for_comparison = visit.clone();
            visit_levels.iter().flat_map(move |visit_level| {
                let comparison_id = lsmean_contrast_comparison_member_id_optional_visit(
                    treatment,
                    &pair.comparator_value,
                    &pair.reference_value,
                    visit_for_comparison.as_deref(),
                    visit_level.map(|level| level.value.as_str()),
                );
                let mut reference_at = vec![LsMeanAtContract {
                    variable: treatment.clone(),
                    value: pair.reference_value.clone(),
                }];
                let mut comparator_at = vec![LsMeanAtContract {
                    variable: treatment.clone(),
                    value: pair.comparator_value.clone(),
                }];
                if let (Some(visit_name), Some(visit_level)) = (&visit_name, visit_level) {
                    reference_at.push(LsMeanAtContract {
                        variable: visit_name.clone(),
                        value: visit_level.value.clone(),
                    });
                    comparator_at.push(LsMeanAtContract {
                        variable: visit_name.clone(),
                        value: visit_level.value.clone(),
                    });
                }
                [
                    LsMeanRequestContract {
                        lsmean_id: format!("{}:reference", comparison_id),
                        label: pair.reference_label.clone(),
                        dimensions: vec![report_shared::ResultAtomDimension {
                            key: "comparison_id".to_string(),
                            value: comparison_id.clone(),
                        }],
                        at: reference_at.clone(),
                        reference_at: Vec::new(),
                        output_prefix: Some("reference".to_string()),
                        group_label: Some(pair.reference_label.clone()),
                        sample_size: None,
                        covariate_at: Vec::new(),
                        provenance_refs: Vec::new(),
                        design_row_provenance: None,
                    },
                    LsMeanRequestContract {
                        lsmean_id: format!("{}:comparator", comparison_id),
                        label: pair.comparator_label.clone(),
                        dimensions: vec![report_shared::ResultAtomDimension {
                            key: "comparison_id".to_string(),
                            value: comparison_id.clone(),
                        }],
                        at: comparator_at.clone(),
                        reference_at: Vec::new(),
                        output_prefix: Some("comparator".to_string()),
                        group_label: Some(pair.comparator_label.clone()),
                        sample_size: None,
                        covariate_at: Vec::new(),
                        provenance_refs: Vec::new(),
                        design_row_provenance: None,
                    },
                    LsMeanRequestContract {
                        lsmean_id: comparison_id.clone(),
                        label: lsmean_contrast_label(
                            &pair.comparator_label,
                            &pair.reference_label,
                            visit_level.map(|level| level.label.as_str()),
                        ),
                        dimensions: vec![report_shared::ResultAtomDimension {
                            key: "comparison_id".to_string(),
                            value: comparison_id,
                        }],
                        at: comparator_at,
                        reference_at,
                        output_prefix: Some("contrast".to_string()),
                        group_label: None,
                        sample_size: None,
                        covariate_at: Vec::new(),
                        provenance_refs: Vec::new(),
                        design_row_provenance: None,
                    },
                ]
            })
        })
        .collect()
}

fn filtered_levels_for_variable<'a>(
    document: &TableDslDocument,
    variable: &'a crate::profile::VariableProfile,
) -> Vec<&'a crate::profile::LevelProfile> {
    let allowed = document.filters.iter().find_map(|filter| {
        if filter.variable == variable.name
            && matches!(filter.operator, crate::dsl::TableFilterOperator::Eq)
        {
            Some(filter.value.as_str())
        } else {
            None
        }
    });
    variable
        .levels
        .iter()
        .filter(|level| allowed.is_none_or(|value| level.value == value))
        .collect()
}

fn comparator_levels_for_statement(
    statement: &crate::dsl::TableStatement,
    treatment_variable: &crate::profile::VariableProfile,
    reference_level: &crate::profile::LevelProfile,
) -> Vec<String> {
    if !statement.comparators.is_empty() {
        return statement.comparators.clone();
    }
    treatment_variable
        .levels
        .iter()
        .filter(|level| level.value != reference_level.value)
        .map(|level| level.value.clone())
        .collect()
}

fn lsmean_axis_members(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Vec<ProjectionAxisMember> {
    let method_key = document
        .statements
        .iter()
        .find(|statement| statement.kind == crate::dsl::TableStatementKind::Model)
        .and_then(|statement| statement.method.as_deref())
        .unwrap_or("lm.fit");
    lsmeans_for_document(document, dataset_profiles, method_key)
        .into_iter()
        .enumerate()
        .map(|(order, lsmean)| ProjectionAxisMember {
            member_id: format!("lsmean:{}", lsmean.lsmean_id),
            label: lsmean.label,
            value: Some(lsmean.lsmean_id),
            order,
        })
        .collect()
}

fn treatment_variable_for_formula(
    formula: &str,
    dataset_profile: Option<&DatasetProfile>,
) -> Option<String> {
    mmrm_terms_for_formula(formula)
        .into_iter()
        .find_map(|term| {
            term.split(':').map(str::trim).find_map(|variable| {
                let profile_variable =
                    dataset_profile.and_then(|profile| profile.variable(variable));
                (profile_variable.is_some_and(|variable| {
                    variable.role == Some(VariableProfileRole::Treatment)
                        || grouping_role(&variable.name) == GroupingRole::Treatment
                }) || grouping_role(variable) == GroupingRole::Treatment)
                    .then(|| variable.to_string())
            })
        })
}

fn visit_variable_for_formula(
    formula: &str,
    dataset_profile: Option<&DatasetProfile>,
) -> Option<String> {
    mmrm_terms_for_formula(formula)
        .into_iter()
        .find_map(|term| {
            term.split(':').map(str::trim).find_map(|variable| {
                let profile_variable =
                    dataset_profile.and_then(|profile| profile.variable(variable));
                profile_variable
                    .is_some_and(|variable| variable.role == Some(VariableProfileRole::Visit))
                    .then(|| variable.to_string())
            })
        })
}

fn parse_repeated_visit(repeated: &str) -> Option<String> {
    repeated
        .split_whitespace()
        .next()
        .filter(|visit| !visit.is_empty())
        .map(str::to_string)
}

fn parse_repeated_covariance(repeated: &str) -> Option<String> {
    repeated.split_whitespace().find_map(|part| {
        part.strip_prefix("covariance=")
            .or_else(|| part.strip_prefix("cov="))
            .map(str::to_string)
    })
}

fn mmrm_terms_for_formula(formula: &str) -> Vec<String> {
    let mut terms = Vec::new();
    for raw_term in formula
        .split_once('~')
        .map(|(_, rhs)| rhs)
        .unwrap_or_default()
        .split('+')
        .map(str::trim)
        .filter(|term| !term.is_empty())
    {
        if raw_term.contains('*') {
            let parts = raw_term
                .split('*')
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>();
            if parts.len() == 2 {
                push_unique_str(&mut terms, parts[0]);
                push_unique_str(&mut terms, parts[1]);
                push_unique_str(&mut terms, &format!("{}:{}", parts[0], parts[1]));
            }
        } else {
            push_unique_str(&mut terms, raw_term);
        }
    }
    terms
}

fn mmrm_fixed_effect_names(terms: &[String], visit: &str) -> Vec<String> {
    let mut names = Vec::new();
    for term in terms {
        for variable in term
            .split(':')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            if variable != visit {
                push_unique_str(&mut names, variable);
            }
        }
    }
    names
}

fn push_unique_str(target: &mut Vec<String>, value: &str) {
    if !target.iter().any(|existing| existing == value) {
        target.push(value.to_string());
    }
}

fn parse_linear_formula(formula: &str) -> Option<(String, Vec<String>)> {
    let (response, rhs) = formula.split_once('~')?;
    let response = response.trim();
    let predictors = rhs
        .split('+')
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    if response.is_empty() || predictors.is_empty() {
        return None;
    }

    Some((response.to_string(), predictors))
}

fn model_predictor_contract(
    predictor: &str,
    dataset_profile: Option<&DatasetProfile>,
) -> ModelPredictorContract {
    let variable = dataset_profile.and_then(|profile| profile.variable(predictor));
    let Some(variable) = variable.filter(|variable| variable.levels.len() > 1) else {
        return ModelPredictorContract {
            variable: predictor.to_string(),
            label: variable.and_then(|variable| variable.label.clone()),
            kind: ModelPredictorKind::Continuous,
            reference_level: None,
            reference_level_label: None,
            reference_source: Some(ModelReferenceSource::None),
            levels: Vec::new(),
            level_metadata: Vec::new(),
            terms: vec![ModelTermContract {
                term: predictor.to_string(),
                variable: predictor.to_string(),
                level: None,
                role: ModelTermRole::MainEffect,
                source_variables: vec![predictor.to_string()],
                factors: vec![ModelTermFactorContract {
                    variable: predictor.to_string(),
                    level: None,
                    kind: ModelPredictorKind::Continuous,
                }],
            }],
        };
    };

    let levels = variable
        .levels
        .iter()
        .map(|level| level.value.clone())
        .collect::<Vec<_>>();
    let reference_level = levels.first().cloned();
    let reference_level_label = variable.levels.first().map(|level| level.label.clone());
    let level_metadata = variable
        .levels
        .iter()
        .enumerate()
        .map(|(index, level)| ModelLevelContract {
            value: level.value.clone(),
            label: level.label.clone(),
            order: level.order,
            is_reference: index == 0,
        })
        .collect::<Vec<_>>();
    let terms = variable
        .levels
        .iter()
        .skip(1)
        .map(|level| ModelTermContract {
            term: format!("{predictor}={}", level.value),
            variable: predictor.to_string(),
            level: Some(level.value.clone()),
            role: ModelTermRole::MainEffect,
            source_variables: vec![predictor.to_string()],
            factors: vec![ModelTermFactorContract {
                variable: predictor.to_string(),
                level: Some(level.value.clone()),
                kind: ModelPredictorKind::Categorical,
            }],
        })
        .collect();

    ModelPredictorContract {
        variable: predictor.to_string(),
        label: variable.label.clone(),
        kind: ModelPredictorKind::Categorical,
        reference_level,
        reference_level_label,
        reference_source: Some(ModelReferenceSource::ProfileOrder),
        levels,
        level_metadata,
        terms,
    }
}

fn grouping_role(variable: &str) -> GroupingRole {
    let upper = variable.to_ascii_uppercase();
    if upper.contains("TRT") || upper.contains("ARM") {
        GroupingRole::Treatment
    } else if upper.contains("VISIT") {
        GroupingRole::Visit
    } else if variable.is_empty() {
        GroupingRole::Custom
    } else {
        GroupingRole::Group
    }
}

fn grouping_role_label(variable: &str) -> String {
    match grouping_role(variable) {
        GroupingRole::Treatment => "treatment".to_string(),
        GroupingRole::Visit => "visit".to_string(),
        GroupingRole::Group => "group".to_string(),
        GroupingRole::Custom => "custom".to_string(),
    }
}

fn soc_pt_axis_role(variable: &str) -> String {
    let upper = variable.to_ascii_uppercase();
    if upper.contains("BODSYS") || upper == "SOC" {
        "system_organ_class".to_string()
    } else if upper.contains("DECOD") || upper.contains("PT") {
        "preferred_term".to_string()
    } else {
        grouping_role_label(variable)
    }
}

fn category_axis_role(variable: &str) -> String {
    let upper = variable.to_ascii_uppercase();
    if upper.contains("REAS") || upper.contains("DECOD") || upper.contains("TERM") {
        "category".to_string()
    } else if upper.contains("STT") || upper.contains("FL") {
        "section".to_string()
    } else {
        grouping_role_label(variable)
    }
}

fn report_items_for_statement(
    document: &TableDslDocument,
    statement: &crate::dsl::TableStatement,
) -> Vec<String> {
    if !statement.report_items.is_empty() {
        return statement.report_items.clone();
    }

    if document.pattern.as_deref() == Some("model_coefficient_table") {
        return model_report_items_for_method(statement.method.as_deref());
    }

    if matches!(
        document.pattern.as_deref(),
        Some("model_diagnostics_table" | "cox_ph_diagnostics")
    ) {
        return model_diagnostics_report_items_for_method(statement.method.as_deref());
    }

    document
        .pattern
        .as_deref()
        .and_then(semantic_pattern_by_key)
        .map(|spec| spec.default_report_items)
        .unwrap_or_default()
}

fn model_report_items_for_method(method: Option<&str>) -> Vec<String> {
    match method {
        Some("logistic.fit") => string_vec(&["odds_ratio", "odds_ratio_ci95", "p_value"]),
        Some("cox_ph.fit") => string_vec(&[
            "beta",
            "se",
            "z_value",
            "hazard_ratio",
            "hazard_ratio_ci95",
            "p_value",
        ]),
        Some("rmst.regression.fit") => {
            string_vec(&["estimate", "se", "ci95", "z_value", "p_value"])
        }
        Some("lm.fit") => string_vec(&["estimate", "se", "ci95", "t_value", "p_value"]),
        _ => string_vec(&["estimate", "se", "ci95", "p_value"]),
    }
}

fn model_diagnostics_report_items_for_method(method: Option<&str>) -> Vec<String> {
    match method {
        Some("cox_ph.fit") => string_vec(&["ph_status", "ph_p_value", "ph_global_p_value"]),
        _ => string_vec(&["diagnostic_status", "p_value"]),
    }
}

fn string_vec(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn build_semantic_units(document: &TableDslDocument) -> Vec<SemanticUnitRef> {
    let units: Vec<SemanticUnitRef> = document
        .statements
        .iter()
        .enumerate()
        .flat_map(|(index, statement)| {
            let variables = statement
                .target
                .as_deref()
                .map(parse_target_variables)
                .unwrap_or_default();
            if variables.is_empty() {
                vec![SemanticUnitRef {
                    semantic_unit_id: semantic_unit_id_for_statement(index, statement),
                    label: semantic_unit_label_for_statement(index, statement),
                    analysis_variable: None,
                    source_statement_index: Some(index),
                }]
            } else {
                variables
                    .into_iter()
                    .map(|variable| SemanticUnitRef {
                        semantic_unit_id: semantic_unit_id_for_variable(
                            index, &variable, statement,
                        ),
                        label: semantic_unit_label_for_variable(&variable, statement),
                        analysis_variable: Some(variable),
                        source_statement_index: Some(index),
                    })
                    .collect()
            }
        })
        .collect();

    if units.is_empty() {
        vec![SemanticUnitRef {
            semantic_unit_id: "table".to_string(),
            label: "Table".to_string(),
            analysis_variable: None,
            source_statement_index: None,
        }]
    } else {
        units
    }
}

fn semantic_unit_id_for_variable(
    index: usize,
    variable: &str,
    statement: &crate::dsl::TableStatement,
) -> String {
    if let Some(compare) = &statement.compare {
        return format!("statement:{index}:target:{variable}:comparison:{compare}");
    }

    format!("statement:{index}:target:{variable}")
}

fn semantic_unit_label_for_variable(
    variable: &str,
    _statement: &crate::dsl::TableStatement,
) -> String {
    variable.to_string()
}

fn semantic_unit_id_for_statement(index: usize, statement: &crate::dsl::TableStatement) -> String {
    statement
        .compare
        .as_ref()
        .map(|compare| format!("statement:{index}:comparison:{compare}"))
        .unwrap_or_else(|| format!("statement:{index}"))
}

fn semantic_unit_label_for_statement(
    index: usize,
    statement: &crate::dsl::TableStatement,
) -> String {
    statement
        .compare
        .as_ref()
        .map(|compare| format!("Statement {index} {compare} comparisons"))
        .unwrap_or_else(|| format!("Statement {index}"))
}

fn dedupe(values: Vec<String>) -> Vec<String> {
    let mut unique = Vec::new();
    for value in values {
        if !unique.contains(&value) {
            unique.push(value);
        }
    }
    unique
}

fn label_from_key(key: &str) -> String {
    if ci_level_from_metric_key(key).is_some() {
        return metric_format_spec(key).label;
    }
    match key {
        "margin" => "Margin".to_string(),
        "margin_lower" => "Margin Lower".to_string(),
        "margin_upper" => "Margin Upper".to_string(),
        "decision" => "Decision".to_string(),
        "p_value" => "P Value".to_string(),
        "reference_group" => "Group".to_string(),
        "reference_n" => "N".to_string(),
        "reference_event_pct" => "Event (%)".to_string(),
        "reference_value_ci95" => "LSMean (95% CI)".to_string(),
        "comparator_group" => "Group".to_string(),
        "comparator_n" => "N".to_string(),
        "comparator_event_pct" => "Event (%)".to_string(),
        "comparator_value_ci95" => "LSMean (95% CI)".to_string(),
        "event_n" => "Events".to_string(),
        "censor_n" => "Censored".to_string(),
        "followup_total" => "Total Follow-up".to_string(),
        "followup_mean" => "Mean Follow-up".to_string(),
        "followup_median" => "Median Follow-up".to_string(),
        "median_survival" => "Median Survival".to_string(),
        "median_survival_ci95" => "Median Survival 95% CI".to_string(),
        "hazard_ratio" => "Hazard Ratio".to_string(),
        "hazard_ratio_ci95" => "HR 95% CI".to_string(),
        "rmst" => "RMST".to_string(),
        "rmst_ci95" => "RMST 95% CI".to_string(),
        "rmtl" => "RMTL".to_string(),
        "rmtl_ci95" => "RMTL 95% CI".to_string(),
        "rmst_difference" => "RMST Difference".to_string(),
        "rmst_difference_ci95" => "RMST Difference 95% CI".to_string(),
        "wald_chi_square" => "Wald Chi-square".to_string(),
        "wald_p_value" => "Wald P Value".to_string(),
        "r_squared" => "R-squared".to_string(),
        "adj_r_squared" => "Adjusted R-squared".to_string(),
        "tau" => "Tau".to_string(),
        "ph_test" => "PH Test".to_string(),
        "ph_status" => "PH Status".to_string(),
        "ph_p_value" => "PH P Value".to_string(),
        "ph_global_p_value" => "PH Global P Value".to_string(),
        "ph_global_status" => "PH Status".to_string(),
        _ => key
            .split('_')
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn validate_document(
    document: &TableDslDocument,
    dataset_profiles: &[DatasetProfile],
) -> Vec<Diagnostic> {
    let mut diagnostics = document.diagnostics.clone();
    let anchor_span = document_anchor_span(document);

    if document.pattern.is_none() {
        diagnostics.push(
            Diagnostic::warning(
                "tableout.pattern.missing",
                "TableOut block 缺少 pattern，后续只能按 generic table 处理。",
            )
            .with_span(anchor_span),
        );
    }
    if document.dataset.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.dataset.missing",
                "TableOut block 缺少 use 数据集声明。",
            )
            .with_span(anchor_span),
        );
    }
    if document.statements.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.statement.missing",
                "TableOut block 没有 summary / contrast / listing / model 语句。",
            )
            .with_span(anchor_span),
        );
    }
    for statement in &document.statements {
        if statement.compare.as_deref() == Some("pairwise") && statement.reference.is_some() {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.compare.reference_conflict",
                    "TableOut compare pairwise 表示全部两两比较，不能同时声明 reference；如果需要对照组比较，请使用 compare all_vs_control reference ...。",
                )
                .with_span(statement.span),
            );
        }
        if statement.compare.as_deref() == Some("all_vs_control") && statement.reference.is_none() {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.compare.reference_missing",
                    "TableOut compare all_vs_control 需要声明 reference 对照组。",
                )
                .with_span(statement.span),
            );
        }
        if document.pattern.as_deref() == Some("all_vs_control_contrast")
            && statement.compare.as_deref() != Some("all_vs_control")
        {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.compare.mismatch",
                    "TableOut pattern `all_vs_control_contrast` 需要 `compare all_vs_control reference ...`。",
                )
                .with_span(statement.span),
            );
        }
        if document.pattern.as_deref() == Some("pairwise_contrast")
            && statement.compare.as_deref() != Some("pairwise")
        {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.compare.mismatch",
                    "TableOut pattern `pairwise_contrast` 需要 `compare pairwise`。",
                )
                .with_span(statement.span),
            );
        }
        if let Some(method) = &statement.method {
            if plugins::resolve_method_key(method).is_none() {
                let diagnostic = Diagnostic::warning(
                    "tableout.method.unknown",
                    format!("TableOut method `{method}` 暂无已注册统计 executor。"),
                );
                diagnostics.push(match statement.method_span {
                    Some(span) => diagnostic.with_span(span),
                    None => diagnostic,
                });
            }
        }
        if statement.method.is_none()
            && statement.binary_effect.is_none()
            && statement.binary_test_method.is_none()
            && statement.kind == crate::dsl::TableStatementKind::Contrast
        {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.binary.method_or_effect.missing",
                    "二分类 contrast 需要 `method ...`，或使用 `effect ...` / `test ...` 声明统计方法。",
                )
                .with_span(statement.span),
            );
        }
    }
    diagnostics.extend(validate_pattern(document, anchor_span, dataset_profiles));

    diagnostics
}

fn validate_pattern(
    document: &TableDslDocument,
    anchor_span: SourceSpan,
    dataset_profiles: &[DatasetProfile],
) -> Vec<Diagnostic> {
    let Some(pattern) = document.pattern.as_deref() else {
        return Vec::new();
    };
    let Some(spec) = semantic_pattern_by_key(pattern) else {
        return vec![Diagnostic::warning(
            "tableout.pattern.unknown",
            format!("TableOut pattern `{pattern}` 尚未注册，将按 generic table 处理。"),
        )
        .with_span(anchor_span)];
    };

    let mut diagnostics = Vec::new();
    let matching_statements: Vec<_> = document
        .statements
        .iter()
        .filter(|statement| statement.kind == spec.grammar_kind)
        .collect();

    if matching_statements.is_empty() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.statement_kind_mismatch",
                format!(
                    "TableOut pattern `{}` 只支持 {:?} 主语句。",
                    spec.key, spec.grammar_kind
                ),
            )
            .with_span(anchor_span),
        );
    }

    for statement in &document.statements {
        if statement.kind != spec.grammar_kind {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.statement_kind_mismatch",
                    format!(
                        "TableOut pattern `{}` 不能用于 {:?} 主语句。",
                        spec.key, statement.kind
                    ),
                )
                .with_span(statement.span),
            );
        }

        let target_satisfied_by_listing_columns = statement.kind
            == crate::dsl::TableStatementKind::Listing
            && !document.listing.columns.is_empty();
        if statement.target.is_none() && !target_satisfied_by_listing_columns {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.target.missing",
                    format!("TableOut pattern `{}` 需要分析变量或模型公式。", spec.key),
                )
                .with_span(statement.span),
            );
        }

        if statement.by.is_empty() && spec.validation_rules.requires_group_axis {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.group.missing",
                    format!("TableOut pattern `{}` 需要 by 分组变量。", spec.key),
                )
                .with_span(statement.span),
            );
        }

        if spec.validation_rules.forbids_method && statement.method.is_some() {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.pattern.method.unsupported",
                    format!("TableOut pattern `{}` 不应声明统计 method。", spec.key),
                )
                .with_span(statement.method_span.unwrap_or(statement.span)),
            );
        }

        for command in &spec.validation_rules.required_commands {
            if !statement_has_command(statement, command) {
                diagnostics.push(
                    Diagnostic::error(
                        format!("tableout.pattern.{command}.missing"),
                        format!("TableOut pattern `{}` 需要 `{command}` 语句。", spec.key),
                    )
                    .with_span(statement.span),
                );
            }
        }

        if matches!(
            spec.key.as_str(),
            "model_coefficient_table" | "model_diagnostics_table" | "cox_ph_diagnostics"
        ) && document.event.is_none()
        {
            match statement.method.as_deref() {
                Some("cox_ph.fit") => {
                    diagnostics.push(
                        Diagnostic::error(
                            "tableout.pattern.event.missing",
                            "Cox PH model 需要 `event` 语句指定事件/删失变量。".to_string(),
                        )
                        .with_span(statement.span),
                    );
                }
                Some("rmst.regression.fit") => {
                    diagnostics.push(
                        Diagnostic::error(
                            "tableout.pattern.event.missing",
                            "RMST regression model 需要 `event` 语句指定事件/删失变量。"
                                .to_string(),
                        )
                        .with_span(statement.span),
                    );
                }
                _ => {}
            }
        }

        if spec.key == "decision_contrast" {
            diagnostics.extend(validate_decision_contrast_rule(statement));
        }

        if spec.key == "paired_within_wide_table" {
            diagnostics.extend(validate_paired_within_wide_table(statement));
        }
        if spec.key == "paired_within_long_table" {
            diagnostics.extend(validate_paired_within_long_table(statement));
        }
        if spec.key == "paired_within_summary_table" {
            diagnostics.extend(validate_paired_within_summary_table(statement));
        }
        if spec.key == "paired_within_descriptive_inference_table" {
            diagnostics.extend(validate_paired_within_descriptive_inference_table(
                statement,
            ));
        }

        if spec.key == "adverse_event_overview" {
            diagnostics.extend(validate_safety_overview_rules(
                document,
                statement.span,
                dataset_profiles,
            ));
        }
        if spec.key == "ancova_effect_table" {
            diagnostics.extend(validate_ancova_effect_table(
                document,
                statement,
                dataset_profiles,
            ));
        }

        // 显式 `report` 是列选择，不是完整性声明；pattern 的 default_report_items
        // 只负责省略 report 时的默认视图，不应反向提示用户必须补齐所有默认列。
    }

    diagnostics
}

fn validate_paired_within_wide_table(statement: &crate::dsl::TableStatement) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if !is_supported_paired_inference_method(statement.method.as_deref()) {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.paired_method.unsupported",
                "paired_within_wide_table 第一版只支持 `method ttest.paired` 或 `method wilcoxon.signed_rank`。",
            )
            .with_span(statement.method_span.unwrap_or(statement.span)),
        );
    }
    if statement.pair.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.missing",
                "paired_within_wide_table 需要 `pair BEFORE vs AFTER` 声明宽表配对列。",
            )
            .with_span(statement.span),
        );
    } else if statement
        .pair
        .as_ref()
        .is_some_and(|pair| pair.mode != crate::dsl::TablePairMode::Wide)
    {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.mode_mismatch",
                "paired_within_wide_table 只能使用 `pair BEFORE vs AFTER` 宽表语法。",
            )
            .with_span(statement.span),
        );
    }
    diagnostics
}

fn validate_paired_within_long_table(statement: &crate::dsl::TableStatement) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if !is_supported_paired_inference_method(statement.method.as_deref()) {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.paired_method.unsupported",
                "paired_within_long_table 第一版只支持 `method ttest.paired` 或 `method wilcoxon.signed_rank`。",
            )
            .with_span(statement.method_span.unwrap_or(statement.span)),
        );
    }
    if statement.pair.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.missing",
                "paired_within_long_table 需要 `pair WITHIN reference \"Baseline\" vs \"Week 12\"` 声明长表配对 levels。",
            )
            .with_span(statement.span),
        );
    } else if statement
        .pair
        .as_ref()
        .is_some_and(|pair| pair.mode != crate::dsl::TablePairMode::Long)
    {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.mode_mismatch",
                "paired_within_long_table 只能使用 `pair WITHIN reference \"Baseline\" vs \"Week 12\"` 长表语法。",
            )
            .with_span(statement.span),
        );
    }
    diagnostics
}

fn validate_paired_within_summary_table(statement: &crate::dsl::TableStatement) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if statement.method.as_deref() != Some("summary.mean") {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.paired_summary_method.unsupported",
                "paired_within_summary_table 第一版只支持 `method summary.mean`。",
            )
            .with_span(statement.method_span.unwrap_or(statement.span)),
        );
    }
    if statement.pair.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.missing",
                "paired_within_summary_table 需要 `pair BEFORE vs AFTER` 或 `pair WITHIN reference \"Baseline\" vs \"Week 12\"` 声明配对结构。",
            )
            .with_span(statement.span),
        );
    }
    if statement.subject.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.subject.missing",
                "paired_within_summary_table 需要 `subject` 声明受试者配对 id。",
            )
            .with_span(statement.span),
        );
    }
    diagnostics
}

fn validate_paired_within_descriptive_inference_table(
    statement: &crate::dsl::TableStatement,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if !is_supported_paired_inference_method(statement.method.as_deref()) {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.paired_inference_method.unsupported",
                "paired_within_descriptive_inference_table 第一版只支持 `method ttest.paired` 或 `method wilcoxon.signed_rank`。",
            )
            .with_span(statement.method_span.unwrap_or(statement.span)),
        );
    }
    if statement.pair.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.pair.missing",
                "paired_within_descriptive_inference_table 需要 `pair BEFORE vs AFTER` 或 `pair WITHIN reference \"Baseline\" vs \"Week 12\"` 声明配对结构。",
            )
            .with_span(statement.span),
        );
    }
    if statement.subject.is_none() {
        diagnostics.push(
            Diagnostic::error(
                "tableout.pattern.subject.missing",
                "paired_within_descriptive_inference_table 需要 `subject` 声明受试者配对 id。",
            )
            .with_span(statement.span),
        );
    }
    diagnostics
}

fn is_supported_paired_inference_method(method: Option<&str>) -> bool {
    matches!(
        method,
        Some("ttest.paired" | "wilcoxon.signed_rank" | "wilcoxon" | "signed_rank")
    )
}

fn validate_decision_contrast_rule(statement: &crate::dsl::TableStatement) -> Vec<Diagnostic> {
    let Some(rule) = statement.decision_rule.as_ref() else {
        return vec![
            Diagnostic::error(
                "tableout.pattern.decision_rule.missing",
                "TableOut pattern `decision_contrast` 需要 superiority / non_inferiority / equivalence 判定规则。",
            )
            .with_span(statement.span),
        ];
    };

    let mut diagnostics = Vec::new();
    match rule.family {
        crate::dsl::TableDecisionFamily::Superiority => {}
        crate::dsl::TableDecisionFamily::NonInferiority => {
            if rule.margin.is_none() {
                diagnostics.push(
                    Diagnostic::error(
                        "tableout.pattern.decision_margin.missing",
                        "non_inferiority 需要声明 margin，例如 `non_inferiority higher_better 5`。",
                    )
                    .with_span(statement.span),
                );
            }
        }
        crate::dsl::TableDecisionFamily::Equivalence => {
            if rule.margin_lower.is_none() || rule.margin_upper.is_none() {
                diagnostics.push(
                    Diagnostic::error(
                        "tableout.pattern.decision_margin.missing",
                        "equivalence 需要声明 margin，例如 `equivalence 5` 或 `equivalence lower 5 upper 5`。",
                    )
                    .with_span(statement.span),
                );
            }
        }
    }

    diagnostics
}

fn validate_safety_overview_rules(
    document: &TableDslDocument,
    span: SourceSpan,
    dataset_profiles: &[DatasetProfile],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let required_items = ["teae", "serious", "severe", "related"];
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    for item in required_items {
        if !document
            .safety_overview_rules
            .iter()
            .any(|rule| rule.item == item)
        {
            diagnostics.push(
                Diagnostic::error(
                    format!("tableout.overview.{item}.missing"),
                    format!(
                        "TableOut pattern `adverse_event_overview` 需要显式声明 `overview {item} ...` 行规则。"
                    ),
                )
                .with_span(span),
            );
        }
    }
    for rule in &document.safety_overview_rules {
        if !required_items.contains(&rule.item.as_str()) {
            diagnostics.push(
                Diagnostic::warning(
                    "tableout.overview.item.unknown",
                    format!(
                        "TableOut overview item `{}` 暂未被 safety_overview_layout 使用。",
                        rule.item
                    ),
                )
                .with_span(span),
            );
        }
        if let Some(profile) = profile {
            if profile.variable(&rule.variable).is_none() {
                diagnostics.push(
                    Diagnostic::error(
                        "tableout.overview.variable.missing",
                        format!(
                            "TableOut overview `{}` 引用了数据集 `{}` 中不存在的变量 `{}`。",
                            rule.item, profile.dataset_name, rule.variable
                        ),
                    )
                    .with_span(span),
                );
            }
        }
    }
    diagnostics
}

fn validate_ancova_effect_table(
    document: &TableDslDocument,
    statement: &crate::dsl::TableStatement,
    dataset_profiles: &[DatasetProfile],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if let Some(method) = statement.method.as_deref() {
        if method != "lm.fit" && method != "ancova" {
            diagnostics.push(
                Diagnostic::error(
                    "tableout.ancova.method.unsupported",
                    "ANCOVA effect table 目前只支持默认 `lm.fit`；可省略 method，或写 `method lm.fit`。",
                )
                .with_span(statement.method_span.unwrap_or(statement.span)),
            );
        }
    }

    let Some(formula) = statement.target.as_deref() else {
        return diagnostics;
    };
    let Some((_, predictors)) = parse_linear_formula(formula) else {
        diagnostics.push(
            Diagnostic::error(
                "tableout.ancova.formula.invalid",
                "ANCOVA effect table 需要 `model RESPONSE ~ TREATMENT + COVARIATE` 公式。",
            )
            .with_span(statement.span),
        );
        return diagnostics;
    };
    let profile = document
        .dataset
        .as_deref()
        .and_then(|dataset| dataset_profile(dataset_profiles, dataset));
    let treatment_count = predictors
        .iter()
        .filter(|predictor| {
            let variable = profile.and_then(|profile| profile.variable(predictor));
            variable.is_some_and(|variable| {
                variable.role == Some(VariableProfileRole::Treatment)
                    || grouping_role(&variable.name) == GroupingRole::Treatment
            }) || grouping_role(predictor) == GroupingRole::Treatment
        })
        .count();
    if treatment_count == 0 {
        diagnostics.push(
            Diagnostic::error(
                "tableout.ancova.treatment.missing",
                "ANCOVA effect table 公式右侧需要包含 treatment 变量，例如 `TRT01A`。",
            )
            .with_span(statement.span),
        );
    }
    if predictors.len().saturating_sub(treatment_count) == 0 {
        diagnostics.push(
            Diagnostic::error(
                "tableout.ancova.covariate.missing",
                "ANCOVA effect table 公式右侧需要至少一个协变量，例如 `BASE`。",
            )
            .with_span(statement.span),
        );
    }

    diagnostics
}

fn statement_has_command(statement: &crate::dsl::TableStatement, command: &str) -> bool {
    if command == "method"
        && (statement.method.is_some()
            || statement.binary_effect.is_some()
            || statement.binary_test_method.is_some())
    {
        return true;
    }
    statement
        .raw_lines
        .iter()
        .any(|line| line == command || line.starts_with(&format!("{command} ")))
}

fn document_anchor_span(document: &TableDslDocument) -> SourceSpan {
    if let Some(statement) = document.statements.first() {
        return statement.span;
    }

    let first_non_empty = document
        .source
        .lines()
        .enumerate()
        .find(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| (index + 1, line.trim().len()));

    match first_non_empty {
        Some((line, len)) => SourceSpan {
            start: 0,
            end: len,
            line,
            column: 1,
        },
        None => SourceSpan::default(),
    }
}

fn infer_required_plugins(document: &TableDslDocument) -> Vec<String> {
    let mut required_plugins = Vec::new();
    if document.pattern.as_deref() == Some("baseline_characteristics") {
        required_plugins.push("summary.baseline".to_string());
        if baseline_compare_enabled(document) {
            required_plugins.push("summary.compare".to_string());
        }
    }
    if document.pattern.as_deref() == Some("paired_within_descriptive_inference_table") {
        required_plugins.push("summary.mean".to_string());
    }
    if let Some(method) = default_execution_method_for_document(document) {
        required_plugins.push(method);
    }
    if document.pattern.as_deref() == Some("time_to_event_contrast") {
        required_plugins.push("survival.km".to_string());
        if !document.statements.iter().any(|statement| {
            statement.method.as_deref().is_some_and(|method| {
                plugins::resolve_method_key(method)
                    .as_deref()
                    .is_some_and(|key| key.starts_with("survival.") && key != "survival.km")
            })
        }) {
            required_plugins.push("survival.logrank".to_string());
        }
    }
    if document
        .statements
        .iter()
        .any(|statement| statement.kind == crate::dsl::TableStatementKind::Listing)
    {
        required_plugins.push("table.listing".to_string());
    }
    for statement in &document.statements {
        if let Some(method) = &statement.method {
            if document.pattern.as_deref() == Some("ancova_effect_table")
                && method.as_str() == "ancova"
            {
                continue;
            }
            required_plugins
                .push(plugins::resolve_method_key(method).unwrap_or_else(|| method.clone()));
        } else if let Some(method) = binary_method_for_statement(statement) {
            required_plugins.push(method);
        }
    }
    required_plugins.sort();
    required_plugins.dedup();
    required_plugins
}

fn binary_method_for_statement(statement: &crate::dsl::TableStatement) -> Option<String> {
    if statement.kind != crate::dsl::TableStatementKind::Contrast {
        return None;
    }
    if let Some(effect) = statement.binary_effect.as_deref() {
        return match normalize_binary_method_token(effect).as_str() {
            "risk_difference" | "difference" | "rd" => Some("binary.risk_difference".to_string()),
            "risk_ratio" | "rr" => Some("binary.risk_ratio".to_string()),
            "odds_ratio" | "or" => Some("binary.odds_ratio".to_string()),
            _ => None,
        };
    }
    statement
        .binary_test_method
        .as_deref()
        .and_then(binary_test_method_key)
}

fn binary_test_method_key(method: &str) -> Option<String> {
    match normalize_binary_method_token(method).as_str() {
        "fisher" | "exact" | "fisher_exact" => Some("binary.fisher_exact".to_string()),
        "chi_square" | "chisq" | "pearson" => Some("binary.chi_square".to_string()),
        "chi_square_yates" | "yates" => Some("binary.chi_square_yates".to_string()),
        _ => None,
    }
}

fn normalize_binary_method_token(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace('-', "_")
}

fn default_execution_method_for_document(document: &TableDslDocument) -> Option<String> {
    if document
        .statements
        .iter()
        .any(|statement| statement.method.is_some())
    {
        if document.pattern.as_deref() == Some("ancova_effect_table")
            && document.statements.iter().any(|statement| {
                statement
                    .method
                    .as_deref()
                    .is_some_and(|method| method == "ancova")
            })
        {
            return Some("lm.fit".to_string());
        }
        return None;
    }

    let policy = document
        .pattern
        .as_deref()
        .and_then(semantic_pattern_by_key)
        .and_then(|spec| spec.default_execution_policy)?;
    plugins::resolve_method_key(&policy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::{
        LevelPathMemberProfile, LevelPathProfile, LevelProfile, VariableProfile,
        VariableProfileRole, VariableValueType,
    };
    use crate::{bind_table, BoundTableCellStatus, BoundTableRowHeaderLayoutV1};
    use report_shared::{
        AtomValue, ResultAtom, ResultAtomBundle, ResultAtomComponent, ResultFamilyKind,
    };

    fn tte_treatment_profile(levels: &[&str]) -> Vec<DatasetProfile> {
        vec![DatasetProfile {
            dataset_name: "ADTTE".to_string(),
            variables: vec![VariableProfile {
                name: "TRT01A".to_string(),
                label: Some("Treatment".to_string()),
                value_type: Some(VariableValueType::Categorical),
                role: Some(VariableProfileRole::Treatment),
                levels: levels
                    .iter()
                    .enumerate()
                    .map(|(order, level)| LevelProfile {
                        value: (*level).to_string(),
                        label: (*level).to_string(),
                        order,
                    })
                    .collect(),
            }],
            level_paths: Vec::new(),
        }]
    }

    #[test]
    fn compiles_minimal_contrast_to_canonical_table() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-week12".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  population EFFFL
  title "Change from Baseline"
  method ancova
  report estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.semantic_pattern.as_deref(),
            Some("change_from_baseline_contrast")
        );
        assert_eq!(response.canonical.version, "tableout.canonical.v1");
        assert_eq!(
            response.canonical.semantic.grammar_kind,
            Some(TableGrammarKind::Contrast)
        );
        assert_eq!(
            response.canonical.semantic.analysis_variables[0].name,
            "CHG"
        );
        assert_eq!(
            response.canonical.semantic.semantic_units[0].semantic_unit_id,
            "statement:0:target:CHG"
        );
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("descriptive_plus_inference_columns")
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .source_dimension
                .as_deref(),
            Some("TRT01A")
        );
        assert_eq!(
            response.canonical.projection.metric_bundles[0]
                .metrics
                .iter()
                .map(|metric| metric.metric_key.as_str())
                .collect::<Vec<_>>(),
            vec!["estimate", "ci95", "p_value"]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 3);
        assert_eq!(
            response.canonical.projection.cell_slots[0]
                .expected_result
                .semantic_unit_id,
            "statement:0:target:CHG"
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "ancova"
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .loading
                .package
                .as_deref(),
            Some("tableout-plugin-regression")
        );
    }

    #[test]
    fn reports_missing_dataset_and_statement() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-bad".to_string(),
            source: "pattern baseline_summary".to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.dataset.missing"));
        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.span.is_some()));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.statement.missing"));
    }

    #[test]
    fn summary_projection_expands_profile_levels_for_summary_executor_binding() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-summary".to_string(),
            source: r#"summary AVAL by TRT01A
  use ADEFF
  method summary.mean_ci
  report n, mean, ci95
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "TRT01A".to_string(),
                    label: Some("Treatment".to_string()),
                    value_type: None,
                    role: Some(VariableProfileRole::Treatment),
                    levels: vec![
                        LevelProfile {
                            value: "Placebo".to_string(),
                            label: "Placebo".to_string(),
                            order: 0,
                        },
                        LevelProfile {
                            value: "Low Dose".to_string(),
                            label: "Low Dose".to_string(),
                            order: 1,
                        },
                    ],
                }],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.member_id.as_str())
                .collect::<Vec<_>>(),
            vec!["group:TRT01A:Placebo", "group:TRT01A:Low Dose"]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 6);
        assert_eq!(
            response.canonical.projection.cell_slots[4]
                .expected_result
                .dimensions,
            vec![ResultAtomDimensionSelector {
                key: "TRT01A".to_string(),
                value: "Low Dose".to_string(),
            }]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 2);
        assert_eq!(
            response.canonical.execution_plan.nodes[1]
                .result_contract
                .as_ref()
                .map(|contract| contract.dimensions[0].value.as_str()),
            Some("Low Dose")
        );
    }

    #[test]
    fn summary_projection_builds_cartesian_row_paths_for_explicit_nested_row_axes() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-nested-summary".to_string(),
            source: r#"summary AVAL by REGION, SEX
  use ADEFF
  method summary.mean_ci
  report n, mean
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "REGION".to_string(),
                        label: Some("Region".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![
                            LevelProfile {
                                value: "North America".to_string(),
                                label: "North America".to_string(),
                                order: 1,
                            },
                            LevelProfile {
                                value: "Europe".to_string(),
                                label: "Europe".to_string(),
                                order: 2,
                            },
                        ],
                    },
                    VariableProfile {
                        name: "SEX".to_string(),
                        label: Some("Sex".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![
                            LevelProfile {
                                value: "Female".to_string(),
                                label: "Female".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Male".to_string(),
                                label: "Male".to_string(),
                                order: 1,
                            },
                        ],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(response.canonical.projection.row_axes.len(), 2);
        assert_eq!(
            response
                .canonical
                .projection
                .cell_slots
                .iter()
                .map(|slot| slot.row_path.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>(),
            vec![
                vec![
                    "group:REGION:Europe".to_string(),
                    "group:SEX:Female".to_string()
                ],
                vec![
                    "group:REGION:Europe".to_string(),
                    "group:SEX:Male".to_string()
                ],
                vec![
                    "group:REGION:North America".to_string(),
                    "group:SEX:Female".to_string()
                ],
                vec![
                    "group:REGION:North America".to_string(),
                    "group:SEX:Male".to_string()
                ],
            ]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 8);
        assert_eq!(
            response.canonical.projection.cell_slots[2]
                .expected_result
                .dimensions,
            vec![
                ResultAtomDimensionSelector {
                    key: "REGION".to_string(),
                    value: "North America".to_string(),
                },
                ResultAtomDimensionSelector {
                    key: "SEX".to_string(),
                    value: "Male".to_string(),
                },
            ]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 4);
    }

    #[test]
    fn time_to_event_summary_uses_km_group_columns() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-tte-summary".to_string(),
            source: r#"summary AVAL by TRT01A
  pattern time_to_event_summary
  use ADTTE
  population SAFFL
  event CNSR
  method survival.km
  report n, event_n, followup_total, followup_mean, followup_median, median_survival, median_survival_ci95
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(response.document.event.as_deref(), Some("CNSR"));
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("time_to_event_summary_layout")
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 14);
        assert!(response
            .canonical
            .projection
            .cell_slots
            .iter()
            .any(|slot| slot.metric_key == "median_survival_ci95"
                && slot.expected_result.method_key.as_deref() == Some("survival.km")));
        assert_eq!(response.canonical.execution_plan.nodes.len(), 2);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "survival.km"
        );
    }

    #[test]
    fn time_to_event_contrast_combines_km_descriptives_and_logrank_compare() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-tte-logrank".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare overall
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("time_to_event_contrast_layout")
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 11);
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "p_value"
                && slot.expected_result.method_key.as_deref() == Some("survival.logrank")
                && slot.expected_result.dimensions.is_empty()
        }));
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "median_survival"
                && slot.expected_result.method_key.as_deref() == Some("survival.km")
                && slot
                    .expected_result
                    .dimensions
                    .iter()
                    .any(|dimension| dimension.key == "TRT01A")
        }));
        assert_eq!(response.canonical.execution_plan.nodes.len(), 3);
        assert_eq!(
            response
                .canonical
                .execution_plan
                .nodes
                .iter()
                .filter(|node| node.method_key == "survival.logrank")
                .count(),
            1
        );
    }

    #[test]
    fn time_to_event_contrast_all_vs_control_builds_comparison_rows() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-tte-control".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare all_vs_control reference "Placebo"
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A", "Drug B"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let row_members = &response.canonical.projection.row_axes[0].members;
        assert_eq!(row_members.len(), 2);
        assert_eq!(row_members[0].label, "Drug A vs Placebo");
        assert_eq!(row_members[1].label, "Drug B vs Placebo");
        assert_eq!(response.canonical.projection.cell_slots.len(), 22);
        assert_eq!(response.canonical.execution_plan.nodes.len(), 6);
        assert_eq!(
            response
                .canonical
                .execution_plan
                .nodes
                .iter()
                .filter(|node| node.method_key == "survival.logrank")
                .count(),
            2
        );
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "p_value"
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "comparison_id"
                        && dimension.value == "comparison:TRT01A:Drug_A_vs_Placebo"
                })
        }));
    }

    #[test]
    fn time_to_event_contrast_rmst_routes_compare_columns_to_rmst_method() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-tte-rmst".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare all_vs_control reference "Placebo"
  method survival.rmst_contrast
  report n, event_n, rmst, rmst_ci95
  compare_columns method, rmst_difference, rmst_difference_ci95, p_value, tau
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A", "Drug B"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .all(|node| node.method_key != "survival.logrank"));
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "survival.km"));
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "survival.rmst_contrast"));
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "rmst_difference"
                && slot.expected_result.method_key.as_deref() == Some("survival.rmst_contrast")
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "comparison_id"
                        && dimension.value == "comparison:TRT01A:Drug_A_vs_Placebo"
                })
        }));
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "rmst"
                && slot.expected_result.method_key.as_deref() == Some("survival.rmst_contrast")
                && slot
                    .expected_result
                    .dimensions
                    .iter()
                    .any(|dimension| dimension.key == "TRT01A")
        }));
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "event_n"
                && slot.expected_result.method_key.as_deref() == Some("survival.km")
        }));

        let semantic_unit_id = response.canonical.semantic.semantic_units[0]
            .semantic_unit_id
            .clone();
        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "survival.rmst_contrast".to_string(),
                atoms: vec![
                    ResultAtom {
                        atom_id: "rmst-drug-a".to_string(),
                        semantic_unit_id: semantic_unit_id.clone(),
                        metric_key: "rmst".to_string(),
                        result_family: ResultFamilyKind::Descriptive,
                        value: AtomValue::Number(8.5),
                        components: Vec::new(),
                        unit: None,
                        dimensions: vec![
                            report_shared::ResultAtomDimension {
                                key: "comparison_id".to_string(),
                                value: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
                            },
                            report_shared::ResultAtomDimension {
                                key: "TRT01A".to_string(),
                                value: "Drug A".to_string(),
                            },
                        ],
                        provenance_refs: Vec::new(),
                    },
                    ResultAtom {
                        atom_id: "rmst-diff-drug-a".to_string(),
                        semantic_unit_id,
                        metric_key: "rmst_difference".to_string(),
                        result_family: ResultFamilyKind::Inference,
                        value: AtomValue::Number(1.7),
                        components: Vec::new(),
                        unit: None,
                        dimensions: vec![report_shared::ResultAtomDimension {
                            key: "comparison_id".to_string(),
                            value: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
                        }],
                        provenance_refs: Vec::new(),
                    },
                ],
                diagnostics: Vec::new(),
            }],
        );

        let first_row_text = bound.body_rows[0]
            .values
            .iter()
            .map(|cell| cell.text.as_str())
            .collect::<Vec<_>>();
        assert!(first_row_text.contains(&"8.500"));
        assert!(first_row_text.contains(&"1.700"));
    }

    #[test]
    fn time_to_event_contrast_pairwise_expands_all_level_pairs() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-tte-pairwise".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern time_to_event_contrast
  use ADTTE
  population SAFFL
  event CNSR
  compare pairwise
  method survival.logrank
  report n, event_n, median_survival, median_survival_ci95
  compare_columns method, statistic, p_value
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A", "Drug B"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let row_labels = response.canonical.projection.row_axes[0]
            .members
            .iter()
            .map(|member| member.label.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            row_labels,
            vec!["Drug A vs Placebo", "Drug B vs Placebo", "Drug B vs Drug A"]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 33);
        assert_eq!(response.canonical.execution_plan.nodes.len(), 9);
        assert_eq!(
            response
                .canonical
                .execution_plan
                .nodes
                .iter()
                .filter(|node| node.method_key == "survival.logrank")
                .count(),
            3
        );
    }

    #[test]
    fn visit_rows_group_columns_builds_visit_rows_and_group_column_headers() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-visit-summary".to_string(),
            source: r#"summary AVAL by TRT01A
  use ADEFF
  visit AVISIT
  layout visit_rows_group_columns
  method summary.mean_ci
  report n, mean
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![
                            LevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Week 4".to_string(),
                                label: "Week 4".to_string(),
                                order: 4,
                            },
                        ],
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            LevelProfile {
                                value: "Placebo".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Drug".to_string(),
                                label: "Drug".to_string(),
                                order: 1,
                            },
                        ],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("visit_rows_group_columns")
        );
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .iter()
                .map(|axis| (axis.role.as_str(), axis.source_dimension.as_deref()))
                .collect::<Vec<_>>(),
            vec![("analysis_variable", None), ("visit", Some("AVISIT"))]
        );
        assert_eq!(
            response
                .canonical
                .projection
                .column_axes
                .iter()
                .map(|axis| (axis.role.as_str(), axis.source_dimension.as_deref()))
                .collect::<Vec<_>>(),
            vec![("treatment", Some("TRT01A"))]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 8);
        assert_eq!(
            response.canonical.projection.cell_slots[4].row_path,
            vec![
                "semantic_unit:statement:0:target:AVAL".to_string(),
                "group:AVISIT:Week 4".to_string(),
            ]
        );
        assert_eq!(
            response.canonical.projection.cell_slots[4]
                .expected_result
                .dimensions,
            vec![
                ResultAtomDimensionSelector {
                    key: "AVISIT".to_string(),
                    value: "Week 4".to_string(),
                },
                ResultAtomDimensionSelector {
                    key: "TRT01A".to_string(),
                    value: "Placebo".to_string(),
                },
            ]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 4);

        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "summary.mean_ci".to_string(),
                atoms: vec![
                    summary_atom("Baseline", "Placebo", "n", AtomValue::Number(10.0)),
                    summary_atom("Baseline", "Placebo", "mean", AtomValue::Number(1.25)),
                ],
                diagnostics: Vec::new(),
            }],
        );
        assert_eq!(
            bound.column_header_layers,
            vec![
                vec!["Placebo", "Placebo", "Drug", "Drug"],
                vec!["N", "Mean", "N", "Mean"],
            ]
        );
        assert_eq!(
            bound.display.row_header_layout,
            BoundTableRowHeaderLayoutV1::Cascade
        );
        assert_eq!(bound.body_rows.len(), 3);
        assert_eq!(bound.body_rows[0].row_headers, vec!["AVAL"]);
        assert_eq!(bound.body_rows[1].row_headers, vec!["AVAL", "Baseline"]);
        assert_eq!(bound.body_rows[2].row_headers, vec!["AVAL", "Week 4"]);
        assert_eq!(
            bound.body_rows[1].values[0].status,
            BoundTableCellStatus::Bound
        );
        assert_eq!(bound.body_rows[1].values[1].text, "1.250");
    }

    #[test]
    fn visit_rows_group_columns_splits_execution_nodes_by_semantic_unit() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-visit-summary".to_string(),
            source: r#"summary AVAL + CHG by TRT01A
  use ADEFF
  visit AVISIT
  layout visit_rows_group_columns
  method summary.mean_ci
  report n, mean
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![
                            LevelProfile {
                                value: "Baseline".to_string(),
                                label: "Baseline".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Week 4".to_string(),
                                label: "Week 4".to_string(),
                                order: 4,
                            },
                        ],
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            LevelProfile {
                                value: "Placebo".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Drug".to_string(),
                                label: "Drug".to_string(),
                                order: 1,
                            },
                        ],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .semantic
                .semantic_units
                .iter()
                .map(|unit| unit.semantic_unit_id.as_str())
                .collect::<Vec<_>>(),
            vec!["statement:0:target:AVAL", "statement:0:target:CHG"]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 16);
        assert_eq!(response.canonical.execution_plan.nodes.len(), 8);
        assert_eq!(
            response
                .canonical
                .execution_plan
                .nodes
                .iter()
                .filter_map(|node| {
                    node.result_contract
                        .as_ref()
                        .map(|contract| contract.semantic_unit_id.as_str())
                })
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["statement:0:target:AVAL", "statement:0:target:CHG"]
        );
    }

    #[test]
    fn row_header_inline_overrides_multilevel_cascade_default() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-visit-summary".to_string(),
            source: r#"summary AVAL by TRT01A
  visit AVISIT
  layout visit_rows_group_columns
  row_header inline
  method summary.mean_ci
  report n, mean
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert_eq!(
            response.canonical.projection.row_header_layout,
            Some(ProjectionRowHeaderLayout::Inline)
        );
        let bound = bind_table(&response.canonical, &[]);
        assert_eq!(
            bound.display.row_header_layout,
            BoundTableRowHeaderLayoutV1::Inline
        );
        assert!(bound
            .body_rows
            .iter()
            .all(|row| !row.row_id.starts_with("section:")));
    }

    #[test]
    fn soc_pt_rows_group_columns_builds_multilevel_rows_and_treatment_columns() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ae-summary".to_string(),
            source: r#"summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADAE".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            LevelProfile {
                                value: "Placebo".to_string(),
                                label: "Placebo".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Drug A".to_string(),
                                label: "Drug A".to_string(),
                                order: 1,
                            },
                        ],
                    },
                    VariableProfile {
                        name: "AEBODSYS".to_string(),
                        label: Some("System Organ Class".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![
                            LevelProfile {
                                value: "Respiratory disorders".to_string(),
                                label: "Respiratory disorders".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Gastrointestinal disorders".to_string(),
                                label: "Gastrointestinal disorders".to_string(),
                                order: 1,
                            },
                        ],
                    },
                    VariableProfile {
                        name: "AEDECOD".to_string(),
                        label: Some("Preferred Term".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![
                            LevelProfile {
                                value: "Cough".to_string(),
                                label: "Cough".to_string(),
                                order: 0,
                            },
                            LevelProfile {
                                value: "Nausea".to_string(),
                                label: "Nausea".to_string(),
                                order: 1,
                            },
                        ],
                    },
                ],
                level_paths: vec![
                    level_path(
                        0,
                        &[("AEBODSYS", "Respiratory disorders"), ("AEDECOD", "Cough")],
                    ),
                    level_path(
                        1,
                        &[
                            ("AEBODSYS", "Gastrointestinal disorders"),
                            ("AEDECOD", "Nausea"),
                        ],
                    ),
                ],
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("nested_category_rows")
        );
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .iter()
                .map(|axis| (axis.role.as_str(), axis.source_dimension.as_deref()))
                .collect::<Vec<_>>(),
            vec![
                ("system_organ_class", Some("AEBODSYS")),
                ("preferred_term", Some("AEDECOD")),
            ]
        );
        assert_eq!(
            response
                .canonical
                .projection
                .column_axes
                .iter()
                .map(|axis| (axis.role.as_str(), axis.source_dimension.as_deref()))
                .collect::<Vec<_>>(),
            vec![("treatment", Some("TRT01A"))]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 8);
        assert_eq!(
            response.canonical.projection.cell_slots[0].row_path,
            vec!["group:AEBODSYS:Respiratory disorders".to_string()]
        );
        assert_eq!(
            response.canonical.projection.cell_slots[2].row_path,
            vec![
                "group:AEBODSYS:Respiratory disorders".to_string(),
                "group:AEDECOD:Cough".to_string(),
            ]
        );
        assert_eq!(
            response.canonical.projection.cell_slots[0].column_path,
            vec![
                "group:TRT01A:Placebo".to_string(),
                "metrics:primary".to_string(),
                "n_pct".to_string(),
            ]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 8);
    }

    #[test]
    fn where_filters_flow_into_canonical_and_execution_contract() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-sae".to_string(),
            source: r#"summary AESEQ by TRT01A, AEBODSYS, AEDECOD
  pattern ae_soc_pt_summary
  use ADAE
  where TRTEMFL = "Y"
  where AESER = "Y"
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADAE".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0)],
                    },
                    VariableProfile {
                        name: "AEBODSYS".to_string(),
                        label: Some("System Organ Class".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Respiratory disorders", 0)],
                    },
                    VariableProfile {
                        name: "AEDECOD".to_string(),
                        label: Some("Preferred Term".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Dyspnea", 0)],
                    },
                ],
                level_paths: vec![level_path(
                    0,
                    &[
                        ("AEBODSYS", "Respiratory disorders"),
                        ("AEDECOD", "Dyspnea"),
                    ],
                )],
            }],
        });

        assert_eq!(
            response
                .canonical
                .semantic
                .filters
                .iter()
                .map(|filter| (filter.variable.as_str(), filter.value.as_str()))
                .collect::<Vec<_>>(),
            vec![("TRTEMFL", "Y"), ("AESER", "Y")]
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("result contract");
        assert_eq!(
            contract
                .filters
                .iter()
                .map(|filter| (filter.variable.as_str(), filter.value.as_str()))
                .collect::<Vec<_>>(),
            vec![("TRTEMFL", "Y"), ("AESER", "Y")]
        );
    }

    #[test]
    fn p0_summary_patterns_compile_without_method_or_report_commands() {
        for (pattern, head, dataset) in [
            (
                "analysis_population_counts",
                "summary SAFFL+ITTFL+EFFFL by TRT01A",
                "ADSL",
            ),
            (
                "disposition_summary",
                "summary USUBJID by TRT01A, EOSSTT / DCSREAS",
                "ADSL",
            ),
            (
                "adverse_event_overview",
                "summary USUBJID by TRT01A\n  overview teae TRTEMFL = \"Y\"\n  overview serious AESER = \"Y\"\n  overview severe AESEV = \"SEVERE\"\n  overview related RELGR1 = \"Y\"",
                "ADAE",
            ),
        ] {
            let response = compile_table_block(TableCompileRequest {
                block_id: format!("tbl-{pattern}"),
                source: format!("{head}\n  pattern {pattern}\n  use {dataset}\nend\n"),
                dataset_profiles: vec![DatasetProfile {
                    dataset_name: dataset.to_string(),
                    variables: vec![
                        VariableProfile {
                            name: "TRT01A".to_string(),
                            label: Some("Treatment".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Treatment),
                            levels: vec![level_profile("Placebo", 0), level_profile("Drug", 1)],
                        },
                        VariableProfile {
                            name: "EOSSTT".to_string(),
                            label: Some("Disposition Status".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Custom),
                            levels: vec![
                                level_profile("COMPLETED", 0),
                                level_profile("DISCONTINUED", 1),
                            ],
                        },
                        VariableProfile {
                            name: "TRTEMFL".to_string(),
                            label: Some("Treatment-emergent flag".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Custom),
                            levels: vec![level_profile("Y", 0), level_profile("N", 1)],
                        },
                        VariableProfile {
                            name: "AESER".to_string(),
                            label: Some("Serious event flag".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Custom),
                            levels: vec![level_profile("Y", 0), level_profile("N", 1)],
                        },
                        VariableProfile {
                            name: "AESEV".to_string(),
                            label: Some("Severity".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Custom),
                            levels: vec![
                                level_profile("MILD", 0),
                                level_profile("MODERATE", 1),
                                level_profile("SEVERE", 2),
                            ],
                        },
                        VariableProfile {
                            name: "RELGR1".to_string(),
                            label: Some("Related event flag".to_string()),
                            value_type: None,
                            role: Some(VariableProfileRole::Custom),
                            levels: vec![level_profile("Y", 0), level_profile("N", 1)],
                        },
                    ],
                    level_paths: Vec::new(),
                }],
            });

            assert!(
                response
                    .diagnostics
                    .iter()
                    .all(|diagnostic| diagnostic.severity
                        != report_shared::DiagnosticSeverity::Error),
                "{pattern} diagnostics: {:?}",
                response.diagnostics
            );
            assert!(response.canonical.semantic.methods.is_empty());
            assert_eq!(
                response
                    .canonical
                    .projection
                    .metric_bundles
                    .iter()
                    .flat_map(|bundle| bundle.metrics.iter())
                    .map(|metric| metric.metric_key.as_str())
                    .collect::<Vec<_>>(),
                vec!["n_pct"]
            );
            assert!(response
                .canonical
                .execution_plan
                .nodes
                .iter()
                .all(|node| node.method_key == "summary.count"));
            if pattern == "analysis_population_counts" {
                assert!(response
                    .canonical
                    .projection
                    .column_axes
                    .iter()
                    .flat_map(|axis| axis.members.iter())
                    .any(|member| member.member_id == "group:TRT01A:Overall"
                        && member.label == "Total"));
                assert!(response
                    .canonical
                    .execution_plan
                    .nodes
                    .iter()
                    .filter_map(|node| node.result_contract.as_ref())
                    .any(|contract| contract.dimensions.iter().any(|dimension| {
                        dimension.key == "TRT01A" && dimension.value == "Overall"
                    })));
            }
        }
    }

    #[test]
    fn model_coefficient_layout_builds_term_rows_and_single_fit_node() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-lm".to_string(),
            source: r#"model CHG ~ BASE + TRT01A
  pattern model_coefficient_table
  use ADEFF
  layout model_coefficient_layout
  method lm.fit
  report estimate, se, ci95, t_value, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            level_profile("Placebo", 0),
                            level_profile("Drug A", 1),
                            level_profile("Drug B", 2),
                        ],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert_eq!(
            response
                .canonical
                .semantic
                .analysis_variables
                .iter()
                .map(|variable| variable.name.as_str())
                .collect::<Vec<_>>(),
            vec!["CHG"]
        );
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .first()
                .map(|axis| axis.role.as_str()),
            Some("model_term")
        );
        assert_eq!(
            response
                .canonical
                .projection
                .cell_slots
                .iter()
                .map(|slot| slot.row_path.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>(),
            vec![
                vec!["model_term:BASE".to_string()],
                vec!["model_term:Intercept".to_string()],
                vec!["model_term:TRT01A=Drug A".to_string()],
                vec!["model_term:TRT01A=Drug B".to_string()],
            ]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "lm.fit"
        );
        let model_design = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .and_then(|contract| contract.model_design.as_ref())
            .expect("lm.fit model design");
        assert_eq!(model_design.response, "CHG");
        assert_eq!(
            model_design
                .predictors
                .iter()
                .flat_map(|predictor| predictor.terms.iter().map(|term| term.term.as_str()))
                .collect::<Vec<_>>(),
            vec!["BASE", "TRT01A=Drug A", "TRT01A=Drug B"]
        );
        assert_eq!(
            model_design.predictors[1].reference_level.as_deref(),
            Some("Placebo")
        );
    }

    #[test]
    fn ancova_effect_table_builds_treatment_effect_rows_and_lm_fit_node() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ancova".to_string(),
            source: r#"model CHG ~ TRT01A + BASE
  pattern ancova_effect_table
  use ADEFF
  population EFFFL
  layout model_effect_layout
  report difference, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            level_profile("Placebo", 0),
                            level_profile("Drug A", 1),
                            level_profile("Drug B", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .first()
                .map(|axis| axis.role.as_str()),
            Some("model_term")
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.member_id.as_str())
                .collect::<Vec<_>>(),
            vec!["model_term:TRT01A=Drug A", "model_term:TRT01A=Drug B"]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "lm.fit"
        );
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "difference"
                && slot.expected_result.method_key.as_deref() == Some("lm.fit")
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "model_term" && dimension.value == "TRT01A=Drug A"
                })
        }));
        let model_design = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .and_then(|contract| contract.model_design.as_ref())
            .expect("lm.fit model design");
        assert_eq!(
            model_design
                .predictors
                .iter()
                .map(|predictor| predictor.variable.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A", "BASE"]
        );
    }

    #[test]
    fn ancova_effect_table_carries_non_inferiority_decision_columns() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ancova-ni".to_string(),
            source: r#"model CHG ~ TRT01A + BASE
  pattern ancova_effect_table
  use ADEFF
  population EFFFL
  layout model_effect_layout
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.metric_bundles[0]
                .metrics
                .iter()
                .map(|metric| metric.metric_key.as_str())
                .collect::<Vec<_>>(),
            vec![
                "reference_group",
                "reference_n",
                "reference_value_ci95",
                "comparator_group",
                "comparator_n",
                "comparator_value_ci95",
                "difference",
                "ci95",
                "p_value",
                "margin",
                "decision",
            ]
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .result_contract
                .as_ref()
                .expect("result contract")
                .ci_level
                .as_deref(),
            Some("0.950000")
        );
        assert_eq!(
            response.canonical.semantic.decision_rules[0]
                .ci_level
                .as_deref(),
            Some("0.950000")
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .result_contract
                .as_ref()
                .expect("result contract")
                .lsmeans
                .iter()
                .map(|request| (
                    request.output_prefix.as_deref(),
                    request.group_label.as_deref(),
                    request
                        .dimensions
                        .first()
                        .map(|dimension| dimension.value.as_str())
                ))
                .collect::<Vec<_>>(),
            vec![
                (Some("reference"), Some("Placebo"), Some("TRT01A=Drug A")),
                (Some("comparator"), Some("Drug A"), Some("TRT01A=Drug A")),
            ]
        );

        let ci95_slot = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .find(|slot| {
                slot.metric_key == "ci95"
                    && slot.expected_result.dimensions.iter().any(|dimension| {
                        dimension.key == "model_term" && dimension.value == "TRT01A=Drug A"
                    })
            })
            .expect("Drug A ci95 slot");

        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "lm.fit".to_string(),
                atoms: vec![ResultAtom {
                    atom_id: "ci95:drug-a".to_string(),
                    semantic_unit_id: ci95_slot.expected_result.semantic_unit_id.clone(),
                    metric_key: "ci95".to_string(),
                    result_family: ResultFamilyKind::ModelEstimate,
                    value: AtomValue::Missing,
                    components: vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(-3.278),
                            label: None,
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(-1.682),
                            label: None,
                        },
                    ],
                    unit: None,
                    dimensions: vec![report_shared::ResultAtomDimension {
                        key: "model_term".to_string(),
                        value: "TRT01A=Drug A".to_string(),
                    }],
                    provenance_refs: Vec::new(),
                }],
                diagnostics: Vec::new(),
            }],
        );

        assert_eq!(bound.notes, vec!["Adjusted for BASE.".to_string()]);
        assert_eq!(
            bound.column_header_layers,
            vec![
                vec![
                    "Reference".to_string(),
                    "Reference".to_string(),
                    "Reference".to_string(),
                    "Comparator".to_string(),
                    "Comparator".to_string(),
                    "Comparator".to_string(),
                    "Contrast".to_string(),
                    "Contrast".to_string(),
                    "Contrast".to_string(),
                    "Contrast".to_string(),
                    "Contrast".to_string(),
                ],
                vec![
                    "Group".to_string(),
                    "N".to_string(),
                    "LSMean (95% CI)".to_string(),
                    "Group".to_string(),
                    "N".to_string(),
                    "LSMean (95% CI)".to_string(),
                    "Estimate".to_string(),
                    "95% CI".to_string(),
                    "P Value".to_string(),
                    "Margin".to_string(),
                    "Decision".to_string(),
                ],
            ]
        );
        assert_eq!(bound.row_header_label, "Comparison");
        let drug_a_row = bound
            .body_rows
            .iter()
            .find(|row| row.row_headers == vec!["TRT01A=Drug A"])
            .expect("Drug A row");
        assert_eq!(drug_a_row.values[9].text, "5");
        assert_eq!(drug_a_row.values[9].status, BoundTableCellStatus::Bound);
        assert_eq!(drug_a_row.values[10].text, "Non-inferiority established");
        assert_eq!(drug_a_row.values[10].status, BoundTableCellStatus::Bound);
    }

    #[test]
    fn mixed_effect_visit_table_builds_mmrm_fit_contract_for_model_rows() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-mmrm".to_string(),
            source: r#"model CHG ~ TRT01A + AVISIT + TRT01A*AVISIT + BASE
  pattern mixed_effect_visit_table
  use ADEFF
  subject USUBJID
  repeated AVISIT within USUBJID covariance=un
  layout model_coefficient_layout
  report estimate, se, df, t_value, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![
                            level_profile("Baseline", 0),
                            level_profile("Week 4", 1),
                            level_profile("Week 8", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "mmrm.fit"
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .loading
                .export_name
                .as_deref(),
            Some("execute_method_json")
        );
        assert!(response.canonical.projection.row_axes[0]
            .members
            .iter()
            .any(|member| member.member_id == "model_term:TRT01A=Drug A:AVISIT=Week 8"));
        assert!(!response.canonical.projection.row_axes[0]
            .members
            .iter()
            .any(|member| member.member_id == "model_term:AVISIT=Week 4"));
        assert!(!response.canonical.projection.row_axes[0]
            .members
            .iter()
            .any(|member| member.member_id == "model_term:TRT01A=Drug A:AVISIT=Week 4"));
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.expected_result.dimensions.iter().any(|dimension| {
                dimension.key == "model_term" && dimension.value == "TRT01A=Drug A:AVISIT=Week 8"
            })
        }));
        assert!(
            !response.canonical.projection.cell_slots.iter().any(|slot| {
                slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "model_term"
                        && dimension.value == "TRT01A=Drug A:AVISIT=Week 4"
                })
            })
        );
        let mmrm_design = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .and_then(|contract| contract.mmrm_design.as_ref())
            .expect("mmrm design");
        assert_eq!(mmrm_design.response, "CHG");
        assert_eq!(mmrm_design.subject, "USUBJID");
        assert_eq!(mmrm_design.visit, "AVISIT");
        assert_eq!(mmrm_design.covariance.as_deref(), Some("un"));
        assert_eq!(
            mmrm_design.terms,
            vec!["TRT01A", "AVISIT", "TRT01A:AVISIT", "BASE"]
        );
        assert_eq!(
            mmrm_design
                .fixed_effects
                .iter()
                .map(|predictor| predictor.variable.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A", "BASE"]
        );
    }

    #[test]
    fn ancova_lsmean_contrast_table_builds_lm_contrast_contract() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ancova-lsmean-contrast".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method lm.fit
  adjust BASE
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "lm.fit"
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("lm result contract");
        assert_eq!(contract.ci_level.as_deref(), Some("0.950000"));
        assert_eq!(
            response.canonical.semantic.comparison_units[0].family_size,
            Some(1)
        );
        assert_eq!(contract.lsmeans.len(), 3);
        assert_eq!(
            contract
                .lsmeans
                .iter()
                .map(|request| request.output_prefix.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("reference"), Some("comparator"), Some("contrast")]
        );
        assert_eq!(
            contract
                .model_design
                .as_ref()
                .expect("model design")
                .predictors
                .iter()
                .map(|predictor| predictor.variable.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A", "BASE"]
        );
        assert!(contract.lsmeans.iter().all(|request| request
            .covariate_at
            .iter()
            .any(|at| at.variable == "BASE" && at.strategy == LsMeanCovariateAtStrategy::Mean)));
        assert!(response
            .canonical
            .projection
            .metric_bundles
            .iter()
            .flat_map(|bundle| bundle.metrics.iter())
            .any(|metric| metric.label == "LSMean (95% CI)"));
    }

    #[test]
    fn ancova_lsmean_contrast_without_adjust_does_not_add_covariates() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ancova-lsmean-contrast".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method lm.fit
  compare reference "Placebo" vs "Drug A"
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![level_profile("Baseline", 0), level_profile("Week 12", 1)],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "AVISITN".to_string(),
                        label: Some("Visit number".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "AVAL".to_string(),
                        label: Some("Analysis value".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "ORR".to_string(),
                        label: Some("Response flag".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        let model_design = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .and_then(|contract| contract.model_design.as_ref())
            .expect("lm result contract model design");

        assert_eq!(
            model_design
                .predictors
                .iter()
                .map(|predictor| predictor.variable.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A"]
        );
    }

    #[test]
    fn mmrm_lsmean_contrast_table_builds_visit_contrasts_and_decision_columns() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-mmrm-lsmean-contrast".to_string(),
            source: r#"contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=un
  adjust BASE
  compare all_vs_control reference "Placebo"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![
                            level_profile("Baseline", 0),
                            level_profile("Week 8", 1),
                            level_profile("Week 12", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "mmrm.fit"
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Drug A vs Placebo @ Week 8", "Drug A vs Placebo @ Week 12"]
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("mmrm result contract");
        assert_eq!(
            response.canonical.semantic.comparison_units[0].comparison_ids,
            vec![
                "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8".to_string(),
                "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_12".to_string(),
            ]
        );
        assert_eq!(
            contract.mmrm_design.as_ref().expect("mmrm design").terms,
            vec!["TRT01A", "AVISIT", "TRT01A:AVISIT", "BASE"]
        );
        assert_eq!(
            contract
                .mmrm_design
                .as_ref()
                .expect("mmrm design")
                .response_visit_policy
                .as_ref()
                .map(|policy| (policy.mode, policy.levels.clone())),
            Some((
                ResponseVisitPolicyMode::PostBaseline,
                vec!["Baseline".to_string()]
            ))
        );
        assert!(contract.filters.iter().any(|filter| {
            filter.variable == "AVISIT"
                && filter.operator == ExecutionFilterOperator::Ne
                && filter.value == "Baseline"
        }));
        assert_eq!(contract.lsmeans.len(), 6);
        assert_eq!(
            contract
                .lsmeans
                .iter()
                .filter(|request| request.output_prefix.as_deref() == Some("contrast"))
                .map(|request| {
                    (
                        request.at.len(),
                        request.reference_at.len(),
                        request.dimensions[0].value.as_str(),
                    )
                })
                .collect::<Vec<_>>(),
            vec![
                (2, 2, "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_8"),
                (2, 2, "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_12"),
            ]
        );

        let week12_ci95_slot = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .find(|slot| {
                slot.metric_key == "ci95"
                    && slot.expected_result.dimensions.iter().any(|dimension| {
                        dimension.key == "comparison_id"
                            && dimension.value
                                == "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_12"
                    })
            })
            .expect("Week 12 ci95 slot");
        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "mmrm.fit".to_string(),
                atoms: vec![ResultAtom {
                    atom_id: "ci95:week12".to_string(),
                    semantic_unit_id: week12_ci95_slot.expected_result.semantic_unit_id.clone(),
                    metric_key: "ci95".to_string(),
                    result_family: ResultFamilyKind::ModelEstimate,
                    value: AtomValue::Missing,
                    components: vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(-3.0),
                            label: None,
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(-1.0),
                            label: None,
                        },
                    ],
                    unit: None,
                    dimensions: vec![report_shared::ResultAtomDimension {
                        key: "comparison_id".to_string(),
                        value: "comparison:TRT01A:Drug_A_vs_Placebo:AVISIT:Week_12".to_string(),
                    }],
                    provenance_refs: Vec::new(),
                }],
                diagnostics: Vec::new(),
            }],
        );
        assert_eq!(
            bound.column_header_layers[0],
            vec![
                "Reference",
                "Reference",
                "Reference",
                "Comparator",
                "Comparator",
                "Comparator",
                "Contrast",
                "Contrast",
                "Contrast",
                "Contrast",
                "Contrast",
            ]
        );
        let week12_row = bound
            .body_rows
            .iter()
            .find(|row| row.row_headers == vec!["Drug A vs Placebo @ Week 12"])
            .expect("Week 12 row");
        assert_eq!(week12_row.values[10].text, "Non-inferiority established");
        assert_eq!(week12_row.values[10].status, BoundTableCellStatus::Bound);
    }

    #[test]
    fn model_lsmean_contrast_table_expands_pairwise_lsmean_requests() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-lsmean-pairwise".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method lm.fit
  compare pairwise
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            level_profile("Placebo", 0),
                            level_profile("Drug A", 1),
                            level_profile("Drug B", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Drug A vs Placebo", "Drug B vs Placebo", "Drug B vs Drug A"]
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("lm result contract");
        assert_eq!(contract.lsmeans.len(), 9);
        assert_eq!(
            contract
                .lsmeans
                .iter()
                .filter(|request| request.output_prefix.as_deref() == Some("contrast"))
                .map(|request| request.dimensions[0].value.as_str())
                .collect::<Vec<_>>(),
            vec![
                "comparison:TRT01A:Drug_A_vs_Placebo",
                "comparison:TRT01A:Drug_B_vs_Placebo",
                "comparison:TRT01A:Drug_B_vs_Drug_A",
            ]
        );
        assert_eq!(
            response.canonical.semantic.comparison_units[0].family_size,
            Some(3)
        );
    }

    #[test]
    fn contrast_report_accepts_ci90_and_parameterized_ci_metric() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-ci-levels".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern pairwise_contrast
  use ADEFF
  population EFFFL
  compare pairwise
  method ttest.independent
  report estimate, ci90, ci=0.8, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "TRT01A".to_string(),
                    label: Some("Treatment".to_string()),
                    value_type: Some(VariableValueType::Categorical),
                    role: Some(VariableProfileRole::Treatment),
                    levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                }],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.metric_bundles[0]
                .metrics
                .iter()
                .map(|metric| (metric.metric_key.as_str(), metric.label.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("reference_group", "Group"),
                ("reference_n", "N"),
                ("reference_value_ci95", "LSMean (95% CI)"),
                ("comparator_group", "Group"),
                ("comparator_n", "N"),
                ("comparator_value_ci95", "LSMean (95% CI)"),
                ("estimate", "Estimate"),
                ("ci90", "90% CI"),
                ("ci=0.8", "80% CI"),
                ("p_value", "P Value"),
            ]
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .result_contract
                .as_ref()
                .and_then(|contract| contract.ci_level.as_deref()),
            Some("0.900000")
        );
    }

    #[test]
    fn logistic_fit_can_drive_adjusted_binary_contrast_rows() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-logistic-contrast".to_string(),
            source: r#"contrast ORR by TRT01A
  pattern all_vs_control_contrast
  use ADEFF
  population EFFFL
  compare all_vs_control reference "Placebo"
  method logistic.fit
  adjust BASE
  report beta, se, z_value, odds_ratio, odds_ratio_ci95, p_value
end"#
                .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            level_profile("Placebo", 0),
                            level_profile("Drug A", 1),
                            level_profile("Drug B", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Drug A vs Placebo", "Drug B vs Placebo"]
        );
        assert_eq!(
            response.canonical.projection.metric_bundles[0]
                .metrics
                .iter()
                .map(|metric| metric.metric_key.as_str())
                .collect::<Vec<_>>(),
            vec![
                "reference_group",
                "reference_n",
                "reference_event_pct",
                "comparator_group",
                "comparator_n",
                "comparator_event_pct",
                "beta",
                "se",
                "z_value",
                "odds_ratio",
                "odds_ratio_ci95",
                "p_value"
            ]
        );
        assert_eq!(response.canonical.execution_plan.nodes.len(), 2);
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .result_contract
                .as_ref()
                .and_then(|contract| contract.comparison.as_ref())
                .map(|comparison| comparison.comparator.as_str()),
            Some("Drug A")
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[1]
                .result_contract
                .as_ref()
                .and_then(|contract| contract.comparison.as_ref())
                .map(|comparison| comparison.comparator.as_str()),
            Some("Drug B")
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("logistic contrast contract");
        assert!(contract.comparison.is_some());
        assert_eq!(
            contract.dimensions,
            vec![report_shared::ResultAtomDimension {
                key: "comparison_id".to_string(),
                value: "comparison:TRT01A:Drug_A_vs_Placebo".to_string(),
            }]
        );
        let design = contract.model_design.as_ref().expect("model design");
        assert_eq!(design.response, "ORR");
        assert_eq!(
            design
                .predictors
                .iter()
                .map(|predictor| predictor.variable.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A", "BASE"]
        );
    }

    #[test]
    fn logistic_fit_can_request_marginal_standardized_risk_difference() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-logistic-rd".to_string(),
            source: r#"contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_difference
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_difference, adjusted_risk_difference_ci95, p_value
end"#
                .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADTUMOR".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Drug B", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "BSEV".to_string(),
                        label: Some("Baseline severity".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Low", 0), level_profile("High", 1)],
                    },
                    VariableProfile {
                        name: "REGION".to_string(),
                        label: Some("Region".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Europe", 0), level_profile("Asia", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.metric_bundles[0]
                .metrics
                .iter()
                .map(|metric| metric.metric_key.as_str())
                .collect::<Vec<_>>(),
            vec![
                "reference_group",
                "reference_n",
                "reference_event_pct",
                "comparator_group",
                "comparator_n",
                "comparator_event_pct",
                "adjusted_reference_rate",
                "adjusted_comparator_rate",
                "adjusted_risk_difference",
                "adjusted_risk_difference_ci95",
                "p_value"
            ]
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("logistic marginal contract");
        assert_eq!(contract.binary_effect.as_deref(), Some("risk_difference"));
        assert_eq!(contract.binary_standardization.as_deref(), Some("marginal"));
        assert_eq!(
            contract.binary_success_values,
            vec!["CR".to_string(), "PR".to_string()]
        );
    }

    #[test]
    fn decision_binding_uses_ratio_scale_for_adjusted_logistic_risk_ratio() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-logistic-rr-ni".to_string(),
            source: r#"contrast BOR by TRT01A
  pattern decision_contrast
  use ADTUMOR
  population EFFFL
  compare all_vs_control reference "Drug B"
  success values "CR", "PR"
  method logistic.fit
  adjust BSEV, REGION
  effect risk_ratio
  standardize marginal
  ci method delta
  report adjusted_reference_rate, adjusted_comparator_rate, adjusted_risk_ratio, adjusted_risk_ratio_ci95, p_value
  non_inferiority higher_better 0.8
  alpha 0.025
  sidedness one_sided
end"#
                .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADTUMOR".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Drug B", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "BSEV".to_string(),
                        label: Some("Baseline severity".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Low", 0), level_profile("High", 1)],
                    },
                    VariableProfile {
                        name: "REGION".to_string(),
                        label: Some("Region".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Europe", 0), level_profile("Asia", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let ci_slot = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .find(|slot| slot.metric_key == "adjusted_risk_ratio_ci95")
            .expect("adjusted RR CI slot");
        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "logistic.fit".to_string(),
                atoms: vec![ResultAtom {
                    atom_id: "adjusted-rr-ci95".to_string(),
                    semantic_unit_id: ci_slot.expected_result.semantic_unit_id.clone(),
                    metric_key: "adjusted_risk_ratio_ci95".to_string(),
                    result_family: ResultFamilyKind::ModelEstimate,
                    value: AtomValue::Missing,
                    components: vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(0.82),
                            label: None,
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(1.44),
                            label: None,
                        },
                    ],
                    unit: None,
                    dimensions: ci_slot
                        .expected_result
                        .dimensions
                        .iter()
                        .map(|dimension| report_shared::ResultAtomDimension {
                            key: dimension.key.clone(),
                            value: dimension.value.clone(),
                        })
                        .collect(),
                    provenance_refs: Vec::new(),
                }],
                diagnostics: Vec::new(),
            }],
        );

        assert_eq!(bound.notes, vec!["Adjusted for BSEV, REGION.".to_string()]);
        let row = bound.body_rows.first().expect("comparison row");
        let decision = row
            .values
            .iter()
            .find(|cell| cell.metric_key == "decision")
            .expect("decision cell");
        assert_eq!(decision.text, "Non-inferiority established");
    }

    #[test]
    fn decision_binding_uses_ratio_scale_for_cox_hazard_ratio() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-cox-hr-ni".to_string(),
            source: r#"model AVAL ~ TRT01A
  pattern model_coefficient_table
  use ADTTE
  event CNSR
  method cox_ph.fit
  report hazard_ratio, hazard_ratio_ci95, margin, decision
  non_inferiority lower_better 1.25
end"#
                .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let ci_slot = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .find(|slot| slot.metric_key == "hazard_ratio_ci95")
            .expect("HR CI slot");
        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "cox_ph.fit".to_string(),
                atoms: vec![ResultAtom {
                    atom_id: "hr-ci95".to_string(),
                    semantic_unit_id: ci_slot.expected_result.semantic_unit_id.clone(),
                    metric_key: "hazard_ratio_ci95".to_string(),
                    result_family: ResultFamilyKind::ModelEstimate,
                    value: AtomValue::Missing,
                    components: vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(0.72),
                            label: None,
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(1.18),
                            label: None,
                        },
                    ],
                    unit: None,
                    dimensions: ci_slot
                        .expected_result
                        .dimensions
                        .iter()
                        .map(|dimension| report_shared::ResultAtomDimension {
                            key: dimension.key.clone(),
                            value: dimension.value.clone(),
                        })
                        .collect(),
                    provenance_refs: Vec::new(),
                }],
                diagnostics: Vec::new(),
            }],
        );

        let row = bound.body_rows.first().expect("coefficient row");
        let decision = row
            .values
            .iter()
            .find(|cell| cell.metric_key == "decision")
            .expect("decision cell");
        assert_eq!(decision.text, "Non-inferiority established");
    }

    #[test]
    fn mmrm_lsmean_contrast_table_can_select_comparator_and_visit() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-mmrm-week12-ni".to_string(),
            source: r#"contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  where AVISIT = "Week 12"
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=un
  compare reference "Placebo" vs "Drug A"
  non_inferiority lower_better 5
  alpha 0.025
  sidedness one_sided
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![
                            level_profile("Placebo", 0),
                            level_profile("Drug A", 1),
                            level_profile("Drug B", 2),
                        ],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![level_profile("Week 8", 0), level_profile("Week 12", 1)],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Drug A vs Placebo @ Week 12"]
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("mmrm result contract");
        assert_eq!(contract.lsmeans.len(), 3);
        assert_eq!(
            contract.mmrm_design.as_ref().expect("mmrm design").terms,
            vec!["TRT01A", "AVISIT", "TRT01A:AVISIT"]
        );
        assert!(contract.lsmeans.iter().all(|request| request
            .at
            .iter()
            .any(|at| at.variable == "AVISIT" && at.value == "Week 12")));
        assert!(
            contract
                .filters
                .iter()
                .all(|filter| filter.variable != "AVISIT"),
            "visit filter must constrain estimand rows, not MMRM fit data"
        );
    }

    #[test]
    fn mmrm_response_visits_include_baseline_overrides_post_baseline_default() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-mmrm-include-baseline".to_string(),
            source: r#"contrast CHG by TRT01A, AVISIT
  pattern model_lsmean_contrast_table
  use ADEFF
  population EFFFL
  method mmrm.fit
  subject USUBJID
  repeated AVISIT within USUBJID covariance=un
  response_visits include "Baseline"
  compare reference "Placebo" vs "Drug A"
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![
                            level_profile("Baseline", 0),
                            level_profile("Week 8", 1),
                            level_profile("Week 12", 2),
                        ],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("mmrm result contract");
        assert!(response.canonical.projection.row_axes[0]
            .members
            .iter()
            .any(|member| member.label == "Drug A vs Placebo @ Baseline"));
        assert!(!contract.filters.iter().any(|filter| {
            filter.variable == "AVISIT"
                && filter.operator == ExecutionFilterOperator::Ne
                && filter.value == "Baseline"
        }));
        assert_eq!(
            contract
                .mmrm_design
                .as_ref()
                .expect("mmrm design")
                .response_visit_policy
                .as_ref()
                .map(|policy| (policy.mode, policy.levels.clone())),
            Some((
                ResponseVisitPolicyMode::Include,
                vec!["Baseline".to_string()]
            ))
        );
    }

    #[test]
    fn model_lsmean_table_builds_lsmean_rows_and_contract() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-lsmean".to_string(),
            source: r#"model CHG ~ TRT01A + BASE
  pattern model_lsmean_table
  use ADEFF
  population EFFFL
  layout model_lsmean_layout
  report lsmean, se, df, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "BASE".to_string(),
                        label: Some("Baseline".to_string()),
                        value_type: None,
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0].role.as_str(),
            "lsmean"
        );
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "lsmean"
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "lsmean" && dimension.value == "TRT01A=Drug A"
                })
        }));
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("result contract");
        assert_eq!(
            contract
                .lsmeans
                .iter()
                .map(|lsmean| lsmean.lsmean_id.as_str())
                .collect::<Vec<_>>(),
            vec!["TRT01A=Placebo", "TRT01A=Drug A"]
        );
        assert!(contract.lsmeans.iter().all(|request| request
            .covariate_at
            .iter()
            .any(|at| at.variable == "BASE" && at.strategy == LsMeanCovariateAtStrategy::Mean)));
    }

    #[test]
    fn cox_model_coefficient_layout_omits_intercept_and_uses_hr_atoms() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-cox".to_string(),
            source: r#"model AVAL ~ TRT01A
  pattern model_coefficient_table
  use ADTTE
  event CNSR
  layout model_coefficient_layout
  method cox_ph.fit
  report beta, se, z_value, hazard_ratio, hazard_ratio_ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A", "Drug B"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let row_labels = response.canonical.projection.row_axes[0]
            .members
            .iter()
            .map(|member| member.label.as_str())
            .collect::<Vec<_>>();
        assert_eq!(row_labels, vec!["TRT01A=Drug A", "TRT01A=Drug B"]);
        assert_eq!(response.canonical.projection.cell_slots.len(), 12);
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "hazard_ratio_ci95"
                && slot.expected_result.method_key.as_deref() == Some("cox_ph.fit")
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "model_term" && dimension.value == "TRT01A=Drug A"
                })
        }));
        let model_design = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .and_then(|contract| contract.model_design.as_ref())
            .expect("cox model design");
        assert!(!model_design.intercept);
        assert_eq!(
            model_design
                .predictors
                .iter()
                .flat_map(|predictor| predictor.terms.iter().map(|term| term.term.as_str()))
                .collect::<Vec<_>>(),
            vec!["TRT01A=Drug A", "TRT01A=Drug B"]
        );
    }

    #[test]
    fn cox_ph_diagnostics_layout_adds_global_row_and_ph_atoms() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-cox-ph-diagnostics".to_string(),
            source: r#"model AVAL ~ TRT01A + AGE
  pattern cox_ph_diagnostics
  use ADTTE
  event CNSR
  layout model_diagnostics_layout
  method cox_ph.fit
  report ph_status, ph_p_value, ph_global_p_value
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A", "Drug B"]),
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let row_labels = response.canonical.projection.row_axes[0]
            .members
            .iter()
            .map(|member| member.label.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            row_labels,
            vec!["TRT01A=Drug A", "TRT01A=Drug B", "AGE", "Global"]
        );
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "ph_global_p_value"
                && slot.expected_result.method_key.as_deref() == Some("cox_ph.fit")
                && slot
                    .expected_result
                    .dimensions
                    .iter()
                    .any(|dimension| dimension.key == "model_term" && dimension.value == "Global")
        }));
    }

    #[test]
    fn rmst_regression_model_coefficient_layout_builds_contract_and_default_atoms() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-rmst-regression".to_string(),
            source: r#"model AVAL ~ TRT01A + AGE
  pattern model_coefficient_table
  use ADTTE
  event CNSR
  layout model_coefficient_layout
  method rmst.regression.fit
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADTTE".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AGE".to_string(),
                        label: Some("Age".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let row_labels = response.canonical.projection.row_axes[0]
            .members
            .iter()
            .map(|member| member.label.as_str())
            .collect::<Vec<_>>();
        assert_eq!(row_labels, vec!["Intercept", "TRT01A=Drug A", "AGE"]);
        assert_eq!(response.canonical.execution_plan.nodes.len(), 1);
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "rmst.regression.fit"
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("rmst regression result contract");
        assert_eq!(
            contract.metrics,
            vec!["estimate", "se", "ci95", "z_value", "p_value"]
        );
        assert!(contract.dimensions.is_empty());
        assert!(response.canonical.projection.cell_slots.iter().any(|slot| {
            slot.metric_key == "ci95"
                && slot.expected_result.method_key.as_deref() == Some("rmst.regression.fit")
                && slot.expected_result.dimensions.iter().any(|dimension| {
                    dimension.key == "model_term" && dimension.value == "TRT01A=Drug A"
                })
        }));
        let model_design = contract.model_design.as_ref().expect("rmst model design");
        assert!(model_design.intercept);
        assert_eq!(model_design.response, "AVAL");
        assert_eq!(
            model_design
                .predictors
                .iter()
                .flat_map(|predictor| predictor.terms.iter().map(|term| term.term.as_str()))
                .collect::<Vec<_>>(),
            vec!["TRT01A=Drug A", "AGE"]
        );
        assert_eq!(
            model_design.predictors[0].reference_level.as_deref(),
            Some("Placebo")
        );
    }

    #[test]
    fn rmst_regression_model_coefficient_requires_event_variable() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-rmst-regression-missing-event".to_string(),
            source: r#"model AVAL ~ TRT01A
  pattern model_coefficient_table
  use ADTTE
  method rmst.regression.fit
end
"#
            .to_string(),
            dataset_profiles: tte_treatment_profile(&["Placebo", "Drug A"]),
        });

        assert!(response.diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == report_shared::DiagnosticSeverity::Error
                && diagnostic.code == "tableout.pattern.event.missing"
        }));
    }

    #[test]
    fn baseline_standard_layout_builds_value_type_driven_rows_and_group_columns() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-baseline".to_string(),
            source: r#"summary AGE + SEX by TRT01A
  pattern baseline_characteristics
  use ADEFF
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "AGE".to_string(),
                        label: Some("Age".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "SEX".to_string(),
                        label: Some("Sex".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Female", 0), level_profile("Male", 1)],
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(response
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != report_shared::DiagnosticSeverity::Error));
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "summary.baseline"));
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "summary.compare"));
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .first()
                .map(|axis| axis.role.as_str()),
            Some("baseline_row")
        );
        assert!(response
            .canonical
            .projection
            .row_axes
            .first()
            .expect("row axis")
            .members
            .iter()
            .any(|member| member.member_id == "baseline_row:AGE:stat:mean_sd"));
        assert!(response
            .canonical
            .projection
            .row_axes
            .first()
            .expect("row axis")
            .members
            .iter()
            .any(|member| member.member_id == "baseline_row:SEX:level:Female"));
        assert!(response
            .canonical
            .projection
            .column_axes
            .first()
            .expect("column axis")
            .members
            .iter()
            .any(|member| member.member_id == "group:TRT01A:Overall"));
        assert!(response
            .canonical
            .projection
            .column_axes
            .first()
            .expect("column axis")
            .members
            .iter()
            .any(|member| member.member_id == "baseline_compare:p_value"));
        assert!(response
            .canonical
            .projection
            .column_axes
            .first()
            .expect("column axis")
            .members
            .iter()
            .any(|member| member.member_id == "baseline_compare:method"));
        assert!(response
            .canonical
            .projection
            .column_axes
            .first()
            .expect("column axis")
            .members
            .iter()
            .any(|member| member.member_id == "baseline_compare:statistic"));
        assert!(response
            .canonical
            .projection
            .cell_slots
            .iter()
            .any(|slot| slot.column_path
                == vec!["group:TRT01A:Overall", "metrics:primary", "summary_value"]));
        assert!(response
            .canonical
            .projection
            .cell_slots
            .iter()
            .any(|slot| slot.column_path
                == vec!["baseline_compare:p_value", "metrics:primary", "p_value"]
                && slot.expected_result.method_key.as_deref() == Some("summary.compare")));
        let age_n_compare_slots = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .filter(|slot| {
                slot.row_path
                    == vec![
                        "semantic_unit:statement:0:target:AGE".to_string(),
                        "baseline_row:AGE:variable".to_string(),
                        "baseline_row:AGE:stat:n".to_string(),
                    ]
                    && slot
                        .column_path
                        .first()
                        .is_some_and(|member| member.starts_with("baseline_compare:"))
            })
            .map(|slot| (slot.column_path[0].as_str(), slot.metric_key.as_str()))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            age_n_compare_slots,
            [
                ("baseline_compare:method", "method"),
                ("baseline_compare:p_value", "p_value"),
                ("baseline_compare:statistic", "statistic"),
            ]
            .into_iter()
            .collect()
        );
        let contract = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .filter(|node| node.method_key == "summary.baseline")
            .filter_map(|node| node.result_contract.as_ref())
            .find(|contract| {
                contract.dimensions.iter().any(|dimension| {
                    dimension.key == "baseline_row_id" && dimension.value == "AGE:stat:n"
                })
            })
            .expect("baseline result contract");
        let compare_contract = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .filter(|node| node.method_key == "summary.compare")
            .filter_map(|node| node.result_contract.as_ref())
            .find(|contract| {
                contract.dimensions.iter().any(|dimension| {
                    dimension.key == "baseline_row_id" && dimension.value == "AGE:stat:n"
                })
            })
            .expect("compare result contract");
        assert!(
            contract
                .dimensions
                .iter()
                .any(|dimension| dimension.key == "baseline_row_id"
                    && dimension.value == "AGE:stat:n")
        );
        assert_eq!(contract.metrics, vec!["summary_value"]);
        assert_eq!(
            compare_contract.metrics,
            vec!["p_value", "method", "statistic"]
        );
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .filter_map(|node| node.result_contract.as_ref())
            .any(|contract| contract
                .dimensions
                .iter()
                .any(|dimension| { dimension.key == "TRT01A" && dimension.value == "Overall" })));

        let bound = bind_table(&response.canonical, &[]);
        assert_eq!(bound.body_rows[0].row_headers, vec!["AGE"]);
        assert_eq!(bound.body_rows[1].row_headers, vec!["AGE", "N"]);
        assert_eq!(bound.body_rows[1].row_depth, 1);
        assert!(bound.body_rows.iter().all(|row| {
            row.row_headers
                .iter()
                .all(|label| !label.contains("semantic_unit:"))
        }));
    }

    #[test]
    fn baseline_compare_columns_can_restrict_display_metrics() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-baseline-restricted".to_string(),
            source: r#"summary AGE by TRT01A
  pattern baseline_characteristics
  use ADEFF
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
  compare_columns p_value, method
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "AGE".to_string(),
                        label: Some("Age".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        let compare_columns = response
            .canonical
            .projection
            .cell_slots
            .iter()
            .filter(|slot| {
                slot.column_path
                    .first()
                    .is_some_and(|member| member.starts_with("baseline_compare:"))
            })
            .map(|slot| slot.metric_key.as_str())
            .collect::<std::collections::BTreeSet<_>>();

        assert_eq!(compare_columns, ["method", "p_value"].into_iter().collect());
        assert!(!response
            .canonical
            .projection
            .cell_slots
            .iter()
            .any(|slot| slot.metric_key == "statistic"));
    }

    #[test]
    fn baseline_compare_none_disables_compare_projection_and_execution() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-baseline-no-compare".to_string(),
            source: r#"summary AGE by TRT01A
  pattern baseline_characteristics
  use ADEFF
  layout baseline_standard_layout
  stats continuous=mean_sd_median_range categorical=n_pct
  compare none
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "AGE".to_string(),
                        label: Some("Age".to_string()),
                        value_type: Some(VariableValueType::Continuous),
                        role: Some(VariableProfileRole::Analysis),
                        levels: Vec::new(),
                    },
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "summary.baseline"));
        assert!(!response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "summary.compare"));
        assert!(!response
            .canonical
            .projection
            .column_axes
            .iter()
            .flat_map(|axis| axis.members.iter())
            .any(|member| member.member_id.starts_with("baseline_compare:")));
        assert!(!response
            .canonical
            .projection
            .cell_slots
            .iter()
            .any(|slot| slot.metric_key == "p_value"));
    }

    fn level_path(order: usize, members: &[(&str, &str)]) -> LevelPathProfile {
        LevelPathProfile {
            variables: members
                .iter()
                .map(|(variable, _)| (*variable).to_string())
                .collect(),
            members: members
                .iter()
                .map(|(variable, value)| LevelPathMemberProfile {
                    variable: (*variable).to_string(),
                    value: (*value).to_string(),
                    label: (*value).to_string(),
                })
                .collect(),
            order,
        }
    }

    fn level_profile(value: &str, order: usize) -> LevelProfile {
        LevelProfile {
            value: value.to_string(),
            label: value.to_string(),
            order,
        }
    }

    fn summary_atom(
        visit: &str,
        treatment: &str,
        metric_key: &str,
        value: AtomValue,
    ) -> ResultAtom {
        let semantic_unit_id = "statement:0:target:AVAL";
        ResultAtom {
            atom_id: format!("summary:{visit}:{treatment}:{metric_key}"),
            semantic_unit_id: semantic_unit_id.to_string(),
            metric_key: metric_key.to_string(),
            result_family: ResultFamilyKind::Descriptive,
            value,
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                report_shared::ResultAtomDimension {
                    key: "AVISIT".to_string(),
                    value: visit.to_string(),
                },
                report_shared::ResultAtomDimension {
                    key: "TRT01A".to_string(),
                    value: treatment.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }

    #[test]
    fn reports_unclosed_table_statement() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-unclosed".to_string(),
            source: r#"contrast CHG by TRT01A
  use ADEFF
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.statement.unclosed"));
    }

    #[test]
    fn accepts_canonical_method_key() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  method ttest.paired
  report estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response.diagnostics.is_empty());
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "ttest.paired"
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .loading
                .package
                .as_deref(),
            Some("stats-hypothesis-tests")
        );
    }

    #[test]
    fn binary_contrast_dsl_separates_success_effect_ci_and_test() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-binary-bor".to_string(),
            source: r#"contrast BOR by TRT01A
  pattern all_vs_control_contrast
  use ADTUMOR
  population EFFFL
  where AVISIT = "Best overall"
  compare all_vs_control reference "Drug B"
  strata REGION, BSEV
  success values "CR", "PR"
  effect risk_difference
  ci method newcombe
  test fisher
  group_ci method Wilson
  report estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADTUMOR".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Drug B", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Visit),
                        levels: vec![level_profile("Best overall", 0)],
                    },
                    VariableProfile {
                        name: "REGION".to_string(),
                        label: Some("Region".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Europe", 0), level_profile("Asia", 1)],
                    },
                    VariableProfile {
                        name: "BSEV".to_string(),
                        label: Some("Baseline severity".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Custom),
                        levels: vec![level_profile("Low", 0), level_profile("High", 1)],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "binary.risk_difference"
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("binary result contract");
        assert_eq!(
            contract.binary_success_values,
            vec!["CR".to_string(), "PR".to_string()]
        );
        assert_eq!(contract.binary_effect.as_deref(), Some("risk_difference"));
        assert_eq!(contract.binary_ci_method.as_deref(), Some("newcombe"));
        assert_eq!(contract.binary_test_method.as_deref(), Some("fisher"));
        assert_eq!(contract.binary_group_ci_method.as_deref(), Some("Wilson"));
        assert_eq!(
            contract.binary_strata,
            vec!["REGION".to_string(), "BSEV".to_string()]
        );
    }

    #[test]
    fn paired_within_wide_table_builds_paired_contract() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-wide".to_string(),
            source: r#"contrast AVAL
  pattern paired_within_wide_table
  use ADEFF
  subject USUBJID
  pair BASE vs AVAL
  method ttest.paired
  report estimate, ci90, p_value
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.projection.row_axes[0].role.as_str(),
            "analysis_variable"
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "ttest.paired"
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("paired result contract");
        let paired = contract.paired.as_ref().expect("paired contract");
        assert_eq!(paired.subject_variable, "USUBJID");
        assert_eq!(paired.value_mode, PairedValueMode::Wide);
        assert_eq!(paired.before_variable.as_deref(), Some("BASE"));
        assert_eq!(paired.after_variable.as_deref(), Some("AVAL"));
        assert_eq!(contract.ci_level.as_deref(), Some("0.900000"));
        assert_eq!(
            contract.metrics,
            vec![
                "estimate".to_string(),
                "ci90".to_string(),
                "p_value".to_string()
            ]
        );
    }

    #[test]
    fn paired_within_long_table_builds_paired_contract() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-long".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method ttest.paired
  report estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "ttest.paired"
        );
        let contract = response.canonical.execution_plan.nodes[0]
            .result_contract
            .as_ref()
            .expect("paired result contract");
        let paired = contract.paired.as_ref().expect("paired contract");
        assert_eq!(paired.subject_variable, "USUBJID");
        assert_eq!(paired.value_mode, PairedValueMode::Long);
        assert_eq!(paired.value_variable.as_deref(), Some("AVAL"));
        assert_eq!(paired.within_variable.as_deref(), Some("AVISIT"));
        assert_eq!(paired.reference.as_deref(), Some("Baseline"));
        assert_eq!(paired.comparator.as_deref(), Some("Week 12"));
    }

    #[test]
    fn paired_within_long_table_accepts_wilcoxon_signed_rank() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-wilcoxon".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern paired_within_long_table
  use ADEFF
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method wilcoxon.signed_rank
  report estimate, statistic, p_value
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "wilcoxon.signed_rank"
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0]
                .result_contract
                .as_ref()
                .expect("contract")
                .metrics,
            vec!["estimate", "statistic", "p_value"]
        );
    }

    #[test]
    fn paired_within_summary_table_builds_before_after_change_rows() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-summary".to_string(),
            source: r#"summary AVAL by TRT01A
  pattern paired_within_summary_table
  use ADEFF
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method summary.mean
  report n, mean_sd, median_q1q3, min_max
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "TRT01A".to_string(),
                    label: Some("Treatment".to_string()),
                    value_type: Some(VariableValueType::Categorical),
                    role: Some(VariableProfileRole::Treatment),
                    levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                }],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(response.canonical.projection.row_axes[0].role, "treatment");
        assert_eq!(
            response.canonical.projection.column_axes[0].role,
            "paired_measure"
        );
        assert_eq!(
            response.canonical.projection.column_axes[0]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec![
                "Baseline",
                "Week 12",
                "Change",
                "N before",
                "N after",
                "N pairs",
                "N incomplete"
            ]
        );
        assert_eq!(response.canonical.projection.cell_slots.len(), 26);
        let bound = bind_table(&response.canonical, &[]);
        assert_eq!(
            bound.column_header_layers,
            vec![
                vec![
                    "Baseline",
                    "Baseline",
                    "Baseline",
                    "Week 12",
                    "Week 12",
                    "Week 12",
                    "Change",
                    "Change",
                    "Change",
                    "N before",
                    "N after",
                    "N pairs",
                    "N incomplete"
                ],
                vec![
                    "Mean (SD)",
                    "Median (Q1, Q3)",
                    "Min, Max",
                    "Mean (SD)",
                    "Median (Q1, Q3)",
                    "Min, Max",
                    "Mean (SD)",
                    "Median (Q1, Q3)",
                    "Min, Max",
                    "N",
                    "N",
                    "N",
                    "N"
                ],
            ]
        );
        let change_contract = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .filter_map(|node| node.result_contract.as_ref())
            .find(|contract| {
                contract
                    .dimensions
                    .iter()
                    .any(|dimension| dimension.key == "TRT01A" && dimension.value == "Drug A")
                    && contract.dimensions.iter().any(|dimension| {
                        dimension.key == "paired_measure" && dimension.value == "change"
                    })
            })
            .expect("Drug A change summary contract");
        assert_eq!(
            change_contract.metrics,
            vec!["mean_sd", "median_q1q3", "min_max"]
        );
        let n_pairs_contract = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .filter_map(|node| node.result_contract.as_ref())
            .find(|contract| {
                contract
                    .dimensions
                    .iter()
                    .any(|dimension| dimension.key == "TRT01A" && dimension.value == "Drug A")
                    && contract.dimensions.iter().any(|dimension| {
                        dimension.key == "paired_measure" && dimension.value == "n_pairs"
                    })
            })
            .expect("Drug A N pairs contract");
        assert_eq!(n_pairs_contract.metrics, vec!["n"]);
        let audit_measures = ["n_before", "n_after", "n_pairs", "n_incomplete"];
        for measure in audit_measures {
            let contract =
                response
                    .canonical
                    .execution_plan
                    .nodes
                    .iter()
                    .filter_map(|node| node.result_contract.as_ref())
                    .find(|contract| {
                        contract.dimensions.iter().any(|dimension| {
                            dimension.key == "TRT01A" && dimension.value == "Drug A"
                        }) && contract.dimensions.iter().any(|dimension| {
                            dimension.key == "paired_measure" && dimension.value == measure
                        })
                    })
                    .unwrap_or_else(|| panic!("Drug A {measure} audit contract"));
            assert_eq!(contract.metrics, vec!["n"]);
        }
        assert_eq!(
            change_contract
                .paired
                .as_ref()
                .expect("paired contract")
                .value_mode,
            PairedValueMode::Long
        );
    }

    #[test]
    fn paired_within_descriptive_inference_table_routes_summary_and_ttest_slots() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-desc-inf".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  subject USUBJID
  pair AVISIT reference "Baseline" vs "Week 12"
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "TRT01A".to_string(),
                    label: Some("Treatment".to_string()),
                    value_type: Some(VariableValueType::Categorical),
                    role: Some(VariableProfileRole::Treatment),
                    levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                }],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let bound = bind_table(&response.canonical, &[]);
        assert_eq!(
            bound.column_header_layers,
            vec![
                vec![
                    "Baseline",
                    "Week 12",
                    "Change",
                    "N before",
                    "N after",
                    "N pairs",
                    "N incomplete",
                    "Mean Change",
                    "95% CI",
                    "P Value"
                ],
                vec![
                    "Mean (SD)",
                    "Mean (SD)",
                    "Mean (SD)",
                    "N",
                    "N",
                    "N",
                    "N",
                    "Estimate",
                    "95% CI",
                    "P Value"
                ],
            ]
        );
        assert!(response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .any(|node| node.method_key == "summary.mean"));
        let drug_a_ttest = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .find(|node| {
                node.method_key == "ttest.paired"
                    && node.result_contract.as_ref().is_some_and(|contract| {
                        contract.dimensions.iter().any(|dimension| {
                            dimension.key == "TRT01A" && dimension.value == "Drug A"
                        })
                    })
            })
            .expect("Drug A paired t-test node");
        let ttest_contract = drug_a_ttest.result_contract.as_ref().expect("contract");
        assert_eq!(ttest_contract.metrics, vec!["estimate", "ci95", "p_value"]);
        assert!(!ttest_contract
            .dimensions
            .iter()
            .any(|dimension| dimension.key == "paired_measure"));
    }

    #[test]
    fn paired_within_descriptive_inference_table_expands_post_baseline_comparisons() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-multi-timepoint".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern paired_within_descriptive_inference_table
  use ADEFF
  subject USUBJID
  pair AVISIT reference "Baseline" vs post_baseline
  response_visits post_baseline
  method ttest.paired
  report n, mean_sd, estimate, ci95, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![
                    VariableProfile {
                        name: "TRT01A".to_string(),
                        label: Some("Treatment".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: Some(VariableProfileRole::Treatment),
                        levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                    },
                    VariableProfile {
                        name: "AVISIT".to_string(),
                        label: Some("Visit".to_string()),
                        value_type: Some(VariableValueType::Categorical),
                        role: None,
                        levels: vec![
                            level_profile("Baseline", 0),
                            level_profile("Week 4", 1),
                            level_profile("Week 8", 2),
                            level_profile("Week 12", 3),
                        ],
                    },
                ],
                level_paths: Vec::new(),
            }],
        });

        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        assert_eq!(
            response
                .canonical
                .projection
                .row_axes
                .iter()
                .map(|axis| axis.role.as_str())
                .collect::<Vec<_>>(),
            vec!["treatment", "paired_comparison"]
        );
        assert_eq!(
            response.canonical.projection.row_axes[1]
                .members
                .iter()
                .map(|member| member.label.as_str())
                .collect::<Vec<_>>(),
            vec![
                "Baseline vs Week 4",
                "Baseline vs Week 8",
                "Baseline vs Week 12"
            ]
        );
        let drug_a_week8_ttest = response
            .canonical
            .execution_plan
            .nodes
            .iter()
            .find(|node| {
                node.method_key == "ttest.paired"
                    && node.result_contract.as_ref().is_some_and(|contract| {
                        contract.dimensions.iter().any(|dimension| {
                            dimension.key == "TRT01A" && dimension.value == "Drug A"
                        }) && contract.dimensions.iter().any(|dimension| {
                            dimension.key == "paired_comparison" && dimension.value == "Week 8"
                        })
                    })
            })
            .expect("Drug A Week 8 paired t-test node");
        assert_eq!(
            drug_a_week8_ttest
                .result_contract
                .as_ref()
                .and_then(|contract| contract.paired.as_ref())
                .and_then(|paired| paired.comparator.as_deref()),
            Some("Week 8")
        );
    }

    #[test]
    fn paired_within_wide_table_binds_ci90_interval() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-paired-wide-bind".to_string(),
            source: r#"contrast AVAL by TRT01A
  pattern paired_within_wide_table
  use ADEFF
  subject USUBJID
  pair BASE vs AVAL
  method ttest.paired
  report estimate, ci90, p_value
end
"#
            .to_string(),
            dataset_profiles: vec![DatasetProfile {
                dataset_name: "ADEFF".to_string(),
                variables: vec![VariableProfile {
                    name: "TRT01A".to_string(),
                    label: Some("Treatment".to_string()),
                    value_type: Some(VariableValueType::Categorical),
                    role: Some(VariableProfileRole::Treatment),
                    levels: vec![level_profile("Placebo", 0), level_profile("Drug A", 1)],
                }],
                level_paths: Vec::new(),
            }],
        });
        assert!(
            response.diagnostics.is_empty(),
            "unexpected diagnostics: {:?}",
            response.diagnostics
        );
        let placebo_ci90_slot =
            response
                .canonical
                .projection
                .cell_slots
                .iter()
                .find(|slot| {
                    slot.metric_key == "ci90"
                        && slot.expected_result.dimensions.iter().any(|dimension| {
                            dimension.key == "TRT01A" && dimension.value == "Placebo"
                        })
                })
                .expect("Placebo ci90 slot");

        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "ttest.paired".to_string(),
                atoms: vec![ResultAtom {
                    atom_id: "ci90:placebo".to_string(),
                    semantic_unit_id: placebo_ci90_slot.expected_result.semantic_unit_id.clone(),
                    metric_key: "ci90".to_string(),
                    result_family: ResultFamilyKind::Inference,
                    value: AtomValue::Missing,
                    components: vec![
                        ResultAtomComponent {
                            key: "lower".to_string(),
                            value: AtomValue::Number(-2.444),
                            label: None,
                        },
                        ResultAtomComponent {
                            key: "upper".to_string(),
                            value: AtomValue::Number(-1.800),
                            label: None,
                        },
                    ],
                    unit: None,
                    dimensions: vec![report_shared::ResultAtomDimension {
                        key: "TRT01A".to_string(),
                        value: "Placebo".to_string(),
                    }],
                    provenance_refs: Vec::new(),
                }],
                diagnostics: Vec::new(),
            }],
        );

        let placebo_row = bound
            .body_rows
            .iter()
            .find(|row| row.row_headers == vec!["Placebo"])
            .expect("Placebo row");
        let ci90_cell = placebo_row
            .values
            .iter()
            .find(|cell| cell.metric_key == "ci90")
            .expect("ci90 cell");
        assert_eq!(ci90_cell.text, "[-2.444, -1.800]");
        assert_eq!(ci90_cell.status, BoundTableCellStatus::Bound);
    }

    #[test]
    fn reports_unknown_method_without_blocking_canonical_output() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-custom".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  method custom method
  report estimate
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.method.unknown"));
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "custom method"
        );
        assert_eq!(
            response.canonical.execution_plan.nodes[0].loading.package,
            None
        );
    }

    #[test]
    fn rejects_pairwise_reference_and_requires_all_vs_control_reference() {
        let pairwise = compile_table_block(TableCompileRequest {
            block_id: "tbl-bad-pairwise".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  compare pairwise reference "Placebo"
  method ttest.independent
  report estimate
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(pairwise
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.compare.reference_conflict"));

        let all_vs_control = compile_table_block(TableCompileRequest {
            block_id: "tbl-bad-all-vs-control".to_string(),
            source: r#"contrast CHG by TRT01A
  pattern change_from_baseline_contrast
  use ADEFF
  compare all_vs_control
  method ttest.independent
  report estimate
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(all_vs_control
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.compare.reference_missing"));
    }

    #[test]
    fn validates_table_pattern_statement_kind_and_required_slots() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-pattern-bad".to_string(),
            source: r#"contrast AGE by TRT01A
  pattern baseline_characteristics
  use ADSL
  method ancova
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "tableout.pattern.statement_kind_mismatch"
                && diagnostic.span.map(|span| span.line) == Some(1)
        }));
        assert!(response.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "tableout.pattern.method.unsupported"
                && diagnostic.span.map(|span| span.line) == Some(4)
        }));
        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.pattern.stats.missing"));
    }

    #[test]
    fn warns_for_unknown_table_pattern() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "tbl-pattern-unknown".to_string(),
            source: r#"summary AGE by TRT01A
  pattern custom_summary
  use ADSL
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(response
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "tableout.pattern.unknown"));
    }

    #[test]
    fn compiles_and_binds_adverse_event_listing() {
        let response = compile_table_block(TableCompileRequest {
            block_id: "lst-ae".to_string(),
            source: r#"listing USUBJID+TRT01A+AEBODSYS+AEDECOD+AESTDTC+AEENDTC+AESEV+AESER
  pattern adverse_event_listing
  use ADAE
  population SAFFL
  where TRTEMFL == "Y"
  sort USUBJID+AESTDTC+AEDECOD
  group TRT01A
  mask AESEV
  layout subject_event_listing
  title "Adverse Event Listing"
end
"#
            .to_string(),
            dataset_profiles: Vec::new(),
        });

        assert!(
            response.diagnostics.is_empty(),
            "{:?}",
            response.diagnostics
        );
        let listing = response
            .canonical
            .listing
            .as_ref()
            .expect("listing spec should compile");
        assert_eq!(listing.columns.len(), 8);
        assert_eq!(listing.sort[1].variable, "AESTDTC");
        assert!(listing
            .columns
            .iter()
            .any(|column| column.key == "AESEV" && column.masked));
        assert_eq!(
            response.canonical.execution_plan.nodes[0].method_key,
            "table.listing"
        );
        assert_eq!(
            response
                .canonical
                .projection
                .projection_pattern
                .as_ref()
                .map(|pattern| pattern.key.as_str()),
            Some("subject_event_listing")
        );

        let bound = bind_table(
            &response.canonical,
            &[ResultAtomBundle {
                plugin_key: "table.listing".to_string(),
                atoms: vec![
                    listing_atom(
                        "lst-ae:listing:01:USUBJID",
                        "USUBJID",
                        "01",
                        "0",
                        "Drug",
                        "01",
                    ),
                    listing_atom(
                        "lst-ae:listing:01:TRT01A",
                        "TRT01A",
                        "01",
                        "0",
                        "Drug",
                        "Drug",
                    ),
                    listing_atom(
                        "lst-ae:listing:01:AESEV",
                        "AESEV",
                        "01",
                        "0",
                        "Drug",
                        "Masked",
                    ),
                ],
                diagnostics: Vec::new(),
            }],
        );

        assert_eq!(bound.title, "Adverse Event Listing");
        assert_eq!(bound.column_header_layers[0][0], "Subject ID");
        assert_eq!(bound.body_rows.len(), 1);
        assert_eq!(bound.body_rows[0].row_headers, vec!["Drug"]);
        assert_eq!(
            bound.body_rows[0]
                .values
                .iter()
                .find(|cell| cell.metric_key == "AESEV")
                .map(|cell| cell.text.as_str()),
            Some("Masked")
        );
    }

    fn listing_atom(
        atom_id: &str,
        metric_key: &str,
        record_id: &str,
        order: &str,
        group: &str,
        value: &str,
    ) -> ResultAtom {
        ResultAtom {
            atom_id: atom_id.to_string(),
            semantic_unit_id: "lst-ae:listing".to_string(),
            metric_key: metric_key.to_string(),
            result_family: ResultFamilyKind::ListingValue,
            value: AtomValue::Text(value.to_string()),
            components: Vec::new(),
            unit: None,
            dimensions: vec![
                report_shared::ResultAtomDimension {
                    key: "listing_record_id".to_string(),
                    value: record_id.to_string(),
                },
                report_shared::ResultAtomDimension {
                    key: "listing_order".to_string(),
                    value: order.to_string(),
                },
                report_shared::ResultAtomDimension {
                    key: "listing_group:TRT01A".to_string(),
                    value: group.to_string(),
                },
            ],
            provenance_refs: Vec::new(),
        }
    }
}
