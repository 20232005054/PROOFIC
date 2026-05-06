use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Cursor;

use csv::ReaderBuilder;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::semantics::controlled_terminology::{infer_metadata_codelist, ProjectMetadata};
use crate::semantics::dataset_semantics::DatasetSemanticProfile;
use crate::semantics::value_domain::{
    CategoryLevelProfile, DomainEvidence, DomainFocusItem, MetadataLevelEvidence,
    ObservedLevelEvidence, ValueDomainKind, ValueDomainSource, VariableDomainProfile,
};
use crate::semantics::variable_catalog::VariableCatalogEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDatasetCommand {
    pub dataset_name: String,
    pub raw_data_ref: Option<String>,
    pub file_path: Option<String>,
    pub csv_text: Option<String>,
    pub project_metadata: Option<ProjectMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileDatasetResult {
    pub profile_name: String,
    pub profile: StoredProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredProfile {
    pub profile_name: String,
    pub dataset_name: String,
    pub raw_data_ref: Option<String>,
    pub file_path: Option<String>,
    pub profiling_version: String,
    pub notices: Vec<ProfileNotice>,
    pub inferred_profile: ProfilePayload,
    pub overrides: ProfileOverrides,
    pub resolved_profile: ProfilePayload,
}

// AI 协作使用 review packet 读取 profile 上下文，再回传最小 patch。
// 这样人工编辑和 AI 编辑都只写 overrides，resolved_profile 仍由系统确定性计算。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileReviewPacket {
    pub dataset_name: String,
    pub profile_name: String,
    pub user_goal: Option<String>,
    pub dataset_summary: DatasetProfile,
    pub dataset_semantic_summary: DatasetSemanticProfile,
    pub focus_variables: Vec<ProfileVariableReviewItem>,
    pub domain_focus: Vec<DomainFocusItem>,
    pub sample_rows: Vec<ProfileSampleRow>,
    pub notices: Vec<ProfileNotice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilePayload {
    pub dataset_profile: DatasetProfile,
    pub variable_catalog: Vec<VariableCatalogEntry>,
    pub dataset_semantic_profile: DatasetSemanticProfile,
    pub variable_semantic_hints: BTreeMap<String, Vec<VariableSemanticHint>>,
    pub variable_previews: BTreeMap<String, VariablePreview>,
    pub variable_domains: BTreeMap<String, VariableDomainProfile>,
    pub domain_evidence: BTreeMap<String, DomainEvidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileVariableReviewItem {
    pub name: String,
    pub label: String,
    pub technical_type: Option<String>,
    pub analysis_type: Option<String>,
    pub semantic_role: Option<String>,
    pub semantic_hints: Vec<VariableSemanticHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileSampleRow {
    pub row_index: usize,
    pub note: Option<String>,
    pub values: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariablePreview {
    pub non_missing_count: usize,
    pub missing_count: usize,
    pub unique_count: usize,
    pub sample_values: Vec<String>,
    pub top_values: Vec<ValueFrequency>,
    pub positive_value_candidates: Vec<String>,
    pub preferred_positive_value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueFrequency {
    pub value: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileOverrides {
    pub dataset_semantic_profile: Option<DatasetSemanticProfileOverride>,
    pub variable_overrides: BTreeMap<String, VariableProfileOverride>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileOverridePatch {
    pub dataset_semantic_profile: Option<DatasetSemanticProfileOverride>,
    pub variable_overrides: BTreeMap<String, VariableProfileOverride>,
}

// 面向 AI 的返回格式可以进一步简化成字段级建议列表，
// 由系统统一转换为 override patch，降低提示词和输出约束复杂度。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfileSuggestionBatch {
    pub dataset_changes: Vec<DatasetFieldSuggestion>,
    pub variable_changes: Vec<VariableFieldSuggestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetFieldSuggestion {
    pub field: String,
    pub value: Option<String>,
    pub values: Option<Vec<String>>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableFieldSuggestion {
    pub variable: String,
    pub field: String,
    pub value: Option<String>,
    pub values: Option<Vec<String>>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DatasetSemanticProfileOverride {
    pub grain: Option<String>,
    pub dataset_class: Option<String>,
    pub subject_id_variable: Option<String>,
    pub treatment_variable: Option<String>,
    pub visit_variable: Option<String>,
    pub population_variables: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VariableProfileOverride {
    pub label: Option<String>,
    pub technical_type: Option<String>,
    pub analysis_type: Option<String>,
    pub semantic_role: Option<String>,
    pub semantic_hints: Option<Vec<VariableSemanticHint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetProfile {
    pub dataset_name: String,
    pub row_count: usize,
    pub column_count: usize,
    pub missing_cell_count: usize,
    pub key_candidates: Vec<String>,
    pub dataset_class_guess: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VariableStatProfile {
    pub dataset_name: String,
    pub name: String,
    pub non_missing_count: usize,
    pub missing_count: usize,
    pub unique_count: usize,
    pub technical_type: TechnicalValueType,
    pub analysis_type: StatisticalVariableType,
    pub sample_values: Vec<String>,
    pub semantic_hints: Vec<VariableSemanticHint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TechnicalValueType {
    IntegerLike,
    DecimalLike,
    StringLike,
    DateLike,
    DateTimeLike,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatisticalVariableType {
    Continuous,
    Categorical,
    Binary,
    Ordinal,
    DateTime,
    IdLike,
    FlagLike,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariableSemanticHint {
    pub role: String,
    pub confidence: u8,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileNotice {
    pub level: ProfileNoticeLevel,
    pub code: String,
    pub message: String,
    pub target: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileNoticeLevel {
    Error,
    Warning,
    Hint,
}

#[derive(Debug, Error)]
pub enum ProfilingError {
    #[error(
        "profiling 需要 `csv_text`；当前版本尚未在 core 侧直接解析 `raw_data_ref` 或 `file_path`。"
    )]
    MissingCsvText,
    #[error("CSV 解析失败: {0}")]
    Csv(#[from] csv::Error),
    #[error("数据集必须至少包含一列表头。")]
    MissingHeaders,
}

// profiling 负责生成可持久化、可复用、可编辑的 profile 对象，而不是一次性临时响应。
pub fn profile_dataset(
    command: &ProfileDatasetCommand,
) -> Result<ProfileDatasetResult, ProfilingError> {
    let csv_text = command
        .csv_text
        .as_ref()
        .ok_or(ProfilingError::MissingCsvText)?;

    let mut reader = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_reader(Cursor::new(csv_text.as_bytes()));

    let headers = reader.headers()?.clone();
    if headers.is_empty() {
        return Err(ProfilingError::MissingHeaders);
    }

    let header_names: Vec<String> = headers
        .iter()
        .map(|value| value.trim().to_string())
        .collect();
    let mut columns: HashMap<String, Vec<String>> = header_names
        .iter()
        .map(|name| (name.clone(), Vec::new()))
        .collect();

    let mut row_count = 0usize;
    let mut missing_cell_count = 0usize;

    for record in reader.records() {
        let record = record?;
        row_count += 1;

        for (index, header) in header_names.iter().enumerate() {
            let value = record.get(index).unwrap_or("").trim().to_string();
            if value.is_empty() {
                missing_cell_count += 1;
            }
            columns.entry(header.clone()).or_default().push(value);
        }
    }

    let mut variable_profiles = Vec::new();
    let mut variable_catalog = Vec::new();
    let mut variable_semantic_hints = BTreeMap::new();
    let mut variable_previews = BTreeMap::new();
    let mut variable_domains = BTreeMap::new();
    let mut domain_evidence = BTreeMap::new();

    for header in &header_names {
        let values = columns.get(header).cloned().unwrap_or_default();
        let non_missing_values: Vec<&str> = values
            .iter()
            .map(String::as_str)
            .filter(|value| !value.is_empty())
            .collect();

        let technical_type = infer_technical_type(&non_missing_values);
        let analysis_type = infer_analysis_type(header, &non_missing_values, technical_type);
        let semantic_hints = infer_semantic_hints(header, analysis_type);
        let top_role = semantic_hints.first().map(|hint| hint.role.clone());
        let unique_values: BTreeSet<&str> = non_missing_values.iter().copied().collect();
        let mut value_counts = BTreeMap::new();
        let mut first_seen_order = BTreeMap::new();
        for value in &non_missing_values {
            *value_counts.entry((*value).to_string()).or_insert(0usize) += 1;
            let next_order = first_seen_order.len();
            first_seen_order
                .entry((*value).to_string())
                .or_insert(next_order);
        }
        let sample_values = unique_values
            .iter()
            .take(5)
            .map(|value| (*value).to_string())
            .collect::<Vec<_>>();
        let mut top_values = value_counts
            .iter()
            .map(|(value, count)| ValueFrequency {
                value: value.clone(),
                count: *count,
            })
            .collect::<Vec<_>>();
        top_values.sort_by(|left, right| {
            right
                .count
                .cmp(&left.count)
                .then_with(|| left.value.cmp(&right.value))
        });
        top_values.truncate(8);

        variable_profiles.push(VariableStatProfile {
            dataset_name: command.dataset_name.clone(),
            name: header.clone(),
            non_missing_count: non_missing_values.len(),
            missing_count: values
                .iter()
                .filter(|value| value.trim().is_empty())
                .count(),
            unique_count: unique_values.len(),
            technical_type,
            analysis_type,
            sample_values: sample_values.clone(),
            semantic_hints: semantic_hints.clone(),
        });

        variable_catalog.push(VariableCatalogEntry {
            name: header.clone(),
            label: header.clone(),
            technical_type: Some(format!("{technical_type:?}")),
            analysis_type: Some(format!("{analysis_type:?}")),
            semantic_role: top_role,
        });

        variable_semantic_hints.insert(header.clone(), semantic_hints);
        // 对 population / flag 类变量，profile 先保存一个“阳性值”候选序列，
        // 后续 helper 可优先使用它，而不是长期把 `Y` 写死在前端。
        let positive_value_candidates = infer_positive_value_candidates(&top_values);
        let preferred_positive_value = positive_value_candidates.first().cloned();

        variable_previews.insert(
            header.clone(),
            VariablePreview {
                non_missing_count: non_missing_values.len(),
                missing_count: values
                    .iter()
                    .filter(|value| value.trim().is_empty())
                    .count(),
                unique_count: unique_values.len(),
                sample_values: sample_values.clone(),
                top_values,
                positive_value_candidates,
                preferred_positive_value: preferred_positive_value.clone(),
            },
        );

        if let Some(domain_kind) = analysis_type_to_value_domain_kind(analysis_type) {
            let observed_levels = value_counts
                .iter()
                .map(|(value, count)| ObservedLevelEvidence {
                    value: value.clone(),
                    count: *count,
                })
                .collect::<Vec<_>>();
            let mut levels = value_counts
                .keys()
                .map(|value| CategoryLevelProfile {
                    value: value.clone(),
                    label: value.clone(),
                    order: *first_seen_order.get(value).unwrap_or(&0),
                })
                .collect::<Vec<_>>();
            levels.sort_by_key(|level| level.order);

            variable_domains.insert(
                header.clone(),
                VariableDomainProfile {
                    domain_kind,
                    levels,
                    source: ValueDomainSource::ProfiledData,
                },
            );

            // 这一版先把 observed evidence 正式落在 profile 中，
            // 后续接 metadata codelist 时继续往同一个 evidence 切片里补，不再把证据塞回 resolved domain。
            domain_evidence.insert(
                header.clone(),
                DomainEvidence {
                    observed_levels,
                    metadata_levels: Vec::<MetadataLevelEvidence>::new(),
                    notes: Vec::new(),
                    preferred_positive_value,
                },
            );
        }
    }

    let key_candidates = variable_profiles
        .iter()
        .filter(|profile| {
            profile.non_missing_count == row_count && profile.unique_count == row_count
        })
        .map(|profile| profile.name.clone())
        .collect();

    let dataset_class_guess = infer_dataset_class(&command.dataset_name);
    let dataset_semantic_profile = infer_dataset_semantic_profile(
        &command.dataset_name,
        dataset_class_guess.clone(),
        &variable_profiles,
    );
    let dataset_semantic_profile = apply_project_dataset_semantics(
        dataset_semantic_profile,
        command.project_metadata.as_ref(),
    );

    let mut inferred_profile = ProfilePayload {
        dataset_profile: DatasetProfile {
            dataset_name: command.dataset_name.clone(),
            row_count,
            column_count: header_names.len(),
            missing_cell_count,
            key_candidates,
            dataset_class_guess,
        },
        variable_catalog,
        dataset_semantic_profile,
        variable_semantic_hints,
        variable_previews,
        variable_domains,
        domain_evidence,
    };

    merge_metadata_domains(&mut inferred_profile, command.project_metadata.as_ref());

    let overrides = ProfileOverrides::default();
    let resolved_profile = apply_profile_overrides(&inferred_profile, &overrides);
    let profile_name = format!("{}.profile", command.dataset_name);
    let mut notices = Vec::new();

    if command.raw_data_ref.is_some() {
        notices.push(ProfileNotice {
            level: ProfileNoticeLevel::Hint,
            code: "profile.uses_raw_data_ref".to_string(),
            message: "当前 profile 基于已解析的 csv_text 执行，raw_data_ref 将用于上层存储与回取。"
                .to_string(),
            target: Some(command.dataset_name.clone()),
        });
    }

    let profile = StoredProfile {
        profile_name: profile_name.clone(),
        dataset_name: command.dataset_name.clone(),
        raw_data_ref: command.raw_data_ref.clone(),
        file_path: command.file_path.clone(),
        profiling_version: "0.1".to_string(),
        notices,
        inferred_profile,
        overrides,
        resolved_profile,
    };

    Ok(ProfileDatasetResult {
        profile_name,
        profile,
    })
}

pub fn build_profile_review_packet(
    profile: &StoredProfile,
    focus_variables: &[String],
    sample_rows: Vec<ProfileSampleRow>,
    user_goal: Option<String>,
) -> ProfileReviewPacket {
    let resolved = &profile.resolved_profile;

    ProfileReviewPacket {
        dataset_name: profile.dataset_name.clone(),
        profile_name: profile.profile_name.clone(),
        user_goal,
        dataset_summary: resolved.dataset_profile.clone(),
        dataset_semantic_summary: resolved.dataset_semantic_profile.clone(),
        focus_variables: select_review_variables(resolved, focus_variables),
        domain_focus: select_domain_focus(resolved, focus_variables),
        sample_rows,
        notices: profile.notices.clone(),
    }
}

pub fn apply_override_patch(
    profile: &StoredProfile,
    patch: &ProfileOverridePatch,
) -> StoredProfile {
    let mut next_profile = profile.clone();
    merge_override_patch(&mut next_profile.overrides, patch);
    next_profile.resolved_profile =
        apply_profile_overrides(&next_profile.inferred_profile, &next_profile.overrides);
    next_profile
}

pub fn suggestions_to_override_patch(suggestions: &ProfileSuggestionBatch) -> ProfileOverridePatch {
    let mut patch = ProfileOverridePatch::default();

    for suggestion in &suggestions.dataset_changes {
        let dataset_override = patch
            .dataset_semantic_profile
            .get_or_insert_with(Default::default);
        match suggestion.field.as_str() {
            "grain" => dataset_override.grain = suggestion.value.clone(),
            "dataset_class" => dataset_override.dataset_class = suggestion.value.clone(),
            "subject_id_variable" => {
                dataset_override.subject_id_variable = suggestion.value.clone()
            }
            "treatment_variable" => dataset_override.treatment_variable = suggestion.value.clone(),
            "visit_variable" => dataset_override.visit_variable = suggestion.value.clone(),
            "population_variables" => {
                dataset_override.population_variables = suggestion.values.clone()
            }
            _ => {}
        }
    }

    for suggestion in &suggestions.variable_changes {
        let variable_override = patch
            .variable_overrides
            .entry(suggestion.variable.clone())
            .or_default();

        match suggestion.field.as_str() {
            "label" => variable_override.label = suggestion.value.clone(),
            "technical_type" => variable_override.technical_type = suggestion.value.clone(),
            "analysis_type" => variable_override.analysis_type = suggestion.value.clone(),
            "semantic_role" => variable_override.semantic_role = suggestion.value.clone(),
            _ => {}
        }
    }

    patch
}

fn apply_profile_overrides(
    inferred_profile: &ProfilePayload,
    overrides: &ProfileOverrides,
) -> ProfilePayload {
    let mut resolved = inferred_profile.clone();

    if let Some(dataset_override) = &overrides.dataset_semantic_profile {
        if let Some(grain) = &dataset_override.grain {
            resolved.dataset_semantic_profile.grain = grain.clone();
        }
        if let Some(dataset_class) = &dataset_override.dataset_class {
            resolved.dataset_semantic_profile.dataset_class = Some(dataset_class.clone());
        }
        if let Some(subject_id_variable) = &dataset_override.subject_id_variable {
            resolved.dataset_semantic_profile.subject_id_variable =
                Some(subject_id_variable.clone());
        }
        if let Some(treatment_variable) = &dataset_override.treatment_variable {
            resolved.dataset_semantic_profile.treatment_variable = Some(treatment_variable.clone());
        }
        if let Some(visit_variable) = &dataset_override.visit_variable {
            resolved.dataset_semantic_profile.visit_variable = Some(visit_variable.clone());
        }
        if let Some(population_variables) = &dataset_override.population_variables {
            resolved.dataset_semantic_profile.population_variables = population_variables.clone();
        }
    }

    for variable in &mut resolved.variable_catalog {
        if let Some(override_value) = overrides.variable_overrides.get(&variable.name) {
            if let Some(label) = &override_value.label {
                variable.label = label.clone();
            }
            if let Some(technical_type) = &override_value.technical_type {
                variable.technical_type = Some(technical_type.clone());
            }
            if let Some(analysis_type) = &override_value.analysis_type {
                variable.analysis_type = Some(analysis_type.clone());
            }
            if let Some(semantic_role) = &override_value.semantic_role {
                variable.semantic_role = Some(semantic_role.clone());
            }
            if let Some(semantic_hints) = &override_value.semantic_hints {
                resolved
                    .variable_semantic_hints
                    .insert(variable.name.clone(), semantic_hints.clone());
            }
        }
    }

    resolved
}

fn select_review_variables(
    resolved_profile: &ProfilePayload,
    focus_variables: &[String],
) -> Vec<ProfileVariableReviewItem> {
    let requested: BTreeSet<&str> = focus_variables.iter().map(String::as_str).collect();

    resolved_profile
        .variable_catalog
        .iter()
        .filter(|variable| requested.is_empty() || requested.contains(variable.name.as_str()))
        .map(|variable| ProfileVariableReviewItem {
            name: variable.name.clone(),
            label: variable.label.clone(),
            technical_type: variable.technical_type.clone(),
            analysis_type: variable.analysis_type.clone(),
            semantic_role: variable.semantic_role.clone(),
            semantic_hints: resolved_profile
                .variable_semantic_hints
                .get(&variable.name)
                .cloned()
                .unwrap_or_default(),
        })
        .collect()
}

// metadata merge 当前先聚焦关键轴：
// treatment / visit / population 的 resolved domain 稳定下来之后，
// shell、compile 和 reconciliation 才能共享同一份更接近业务语义的 members 合同。
fn merge_metadata_domains(
    profile: &mut ProfilePayload,
    project_metadata: Option<&ProjectMetadata>,
) {
    let treatment_variable = profile.dataset_semantic_profile.treatment_variable.clone();
    let visit_variable = profile.dataset_semantic_profile.visit_variable.clone();
    let population_variables = profile
        .dataset_semantic_profile
        .population_variables
        .clone();

    merge_metadata_domain_for_role(
        profile,
        treatment_variable.as_deref(),
        "treatment",
        project_metadata,
    );
    merge_metadata_domain_for_role(
        profile,
        visit_variable.as_deref(),
        "visit",
        project_metadata,
    );
    for variable in population_variables {
        merge_metadata_domain_for_role(
            profile,
            Some(variable.as_str()),
            "population",
            project_metadata,
        );
    }
}

fn merge_metadata_domain_for_role(
    profile: &mut ProfilePayload,
    variable: Option<&str>,
    semantic_role: &str,
    project_metadata: Option<&ProjectMetadata>,
) {
    let Some(variable_name) = variable else {
        return;
    };
    let Some(domain) = profile.variable_domains.get_mut(variable_name) else {
        return;
    };
    let Some(evidence) = profile.domain_evidence.get_mut(variable_name) else {
        return;
    };
    if let Some(project_preferred_positive_value) = project_metadata
        .and_then(|metadata| metadata.variable_metadata.get(variable_name))
        .and_then(|metadata| metadata.preferred_positive_value.as_ref())
    {
        evidence.preferred_positive_value = Some(project_preferred_positive_value.clone());
    }

    let metadata_levels = resolve_metadata_levels(
        project_metadata,
        variable_name,
        semantic_role,
        &evidence.observed_levels,
        evidence.preferred_positive_value.as_deref(),
    );

    if metadata_levels.is_empty() {
        return;
    }

    let observed_by_value = evidence
        .observed_levels
        .iter()
        .map(|level| (level.value.as_str(), level.count))
        .collect::<BTreeMap<_, _>>();
    let observed_order = evidence
        .observed_levels
        .iter()
        .enumerate()
        .map(|(index, level)| (level.value.clone(), index))
        .collect::<BTreeMap<_, _>>();

    let mut merged_levels = metadata_levels
        .iter()
        .map(|level| CategoryLevelProfile {
            value: level.value.clone(),
            label: level.label.clone(),
            order: level.order,
        })
        .collect::<Vec<_>>();

    let metadata_values = metadata_levels
        .iter()
        .map(|level| level.value.as_str())
        .collect::<BTreeSet<_>>();

    for observed in &evidence.observed_levels {
        if metadata_values.contains(observed.value.as_str()) {
            continue;
        }

        merged_levels.push(CategoryLevelProfile {
            value: observed.value.clone(),
            label: observed.value.clone(),
            order: metadata_levels.len()
                + observed_order.get(&observed.value).copied().unwrap_or(0),
        });
    }

    merged_levels.sort_by_key(|level| level.order);

    let metadata_only_count = metadata_levels
        .iter()
        .filter(|level| !observed_by_value.contains_key(level.value.as_str()))
        .count();
    let reordered = metadata_levels.iter().enumerate().any(|(index, level)| {
        observed_order
            .get(&level.value)
            .is_some_and(|observed_index| *observed_index != index)
    });

    domain.levels = merged_levels;
    domain.source = if evidence.observed_levels.is_empty() {
        ValueDomainSource::MetadataCodelist
    } else {
        ValueDomainSource::Merged
    };
    evidence.metadata_levels = metadata_levels;

    if metadata_only_count > 0 {
        evidence.notes.push(format!(
            "保留 {metadata_only_count} 个 metadata-only {semantic_role} levels。"
        ));
    }
    if reordered {
        evidence.notes.push(format!(
            "使用 metadata 顺序覆盖 observed {semantic_role} 顺序。"
        ));
    }
    if has_project_metadata_for_variable(project_metadata, variable_name) {
        evidence
            .notes
            .push("当前 merged domain 来自项目级 metadata 文件。".to_string());
    }
}

fn apply_project_dataset_semantics(
    mut inferred: DatasetSemanticProfile,
    project_metadata: Option<&ProjectMetadata>,
) -> DatasetSemanticProfile {
    let Some(project_metadata) = project_metadata else {
        return inferred;
    };
    let Some(dataset_semantics) = project_metadata.dataset_semantics.as_ref() else {
        return inferred;
    };

    if let Some(variable) = dataset_semantics.treatment_variable.as_ref() {
        inferred.treatment_variable = Some(variable.clone());
    }
    if let Some(variable) = dataset_semantics.visit_variable.as_ref() {
        inferred.visit_variable = Some(variable.clone());
    }
    if let Some(variables) = dataset_semantics.population_variables.as_ref() {
        inferred.population_variables = variables.clone();
    }

    inferred
}

fn resolve_metadata_levels(
    project_metadata: Option<&ProjectMetadata>,
    variable_name: &str,
    semantic_role: &str,
    observed_levels: &[ObservedLevelEvidence],
    preferred_positive_value: Option<&str>,
) -> Vec<MetadataLevelEvidence> {
    if let Some(levels) = project_metadata
        .and_then(|metadata| metadata.variable_metadata.get(variable_name))
        .filter(|metadata| !metadata.levels.is_empty())
        .map(|metadata| metadata.levels.clone())
    {
        return levels;
    }

    infer_metadata_codelist(
        variable_name,
        semantic_role,
        observed_levels,
        preferred_positive_value,
    )
}

fn has_project_metadata_for_variable(
    project_metadata: Option<&ProjectMetadata>,
    variable_name: &str,
) -> bool {
    project_metadata
        .and_then(|metadata| metadata.variable_metadata.get(variable_name))
        .is_some()
}

fn select_domain_focus(
    resolved_profile: &ProfilePayload,
    focus_variables: &[String],
) -> Vec<DomainFocusItem> {
    let mut targets = BTreeSet::new();
    targets.extend(focus_variables.iter().cloned());

    if let Some(variable) = resolved_profile
        .dataset_semantic_profile
        .treatment_variable
        .as_ref()
    {
        targets.insert(variable.clone());
    }
    if let Some(variable) = resolved_profile
        .dataset_semantic_profile
        .visit_variable
        .as_ref()
    {
        targets.insert(variable.clone());
    }
    targets.extend(
        resolved_profile
            .dataset_semantic_profile
            .population_variables
            .iter()
            .cloned(),
    );

    targets
        .into_iter()
        .filter_map(|variable| {
            let domain = resolved_profile.variable_domains.get(&variable)?;
            let evidence = resolved_profile
                .domain_evidence
                .get(&variable)
                .cloned()
                .unwrap_or_default();

            Some(DomainFocusItem {
                role: infer_domain_focus_role(resolved_profile, &variable),
                variable,
                domain: domain.clone(),
                evidence,
            })
        })
        .collect()
}

fn infer_domain_focus_role(resolved_profile: &ProfilePayload, variable: &str) -> String {
    if resolved_profile
        .dataset_semantic_profile
        .treatment_variable
        .as_deref()
        == Some(variable)
    {
        return "treatment".to_string();
    }
    if resolved_profile
        .dataset_semantic_profile
        .visit_variable
        .as_deref()
        == Some(variable)
    {
        return "visit".to_string();
    }
    if resolved_profile
        .dataset_semantic_profile
        .population_variables
        .iter()
        .any(|candidate| candidate == variable)
    {
        return "population".to_string();
    }
    "variable".to_string()
}

fn merge_override_patch(overrides: &mut ProfileOverrides, patch: &ProfileOverridePatch) {
    if let Some(dataset_patch) = &patch.dataset_semantic_profile {
        let mut dataset_override = overrides
            .dataset_semantic_profile
            .clone()
            .unwrap_or_default();

        if let Some(grain) = &dataset_patch.grain {
            dataset_override.grain = Some(grain.clone());
        }
        if let Some(dataset_class) = &dataset_patch.dataset_class {
            dataset_override.dataset_class = Some(dataset_class.clone());
        }
        if let Some(subject_id_variable) = &dataset_patch.subject_id_variable {
            dataset_override.subject_id_variable = Some(subject_id_variable.clone());
        }
        if let Some(treatment_variable) = &dataset_patch.treatment_variable {
            dataset_override.treatment_variable = Some(treatment_variable.clone());
        }
        if let Some(visit_variable) = &dataset_patch.visit_variable {
            dataset_override.visit_variable = Some(visit_variable.clone());
        }
        if let Some(population_variables) = &dataset_patch.population_variables {
            dataset_override.population_variables = Some(population_variables.clone());
        }

        overrides.dataset_semantic_profile = Some(dataset_override);
    }

    for (variable_name, variable_patch) in &patch.variable_overrides {
        let variable_override = overrides
            .variable_overrides
            .entry(variable_name.clone())
            .or_default();

        if let Some(label) = &variable_patch.label {
            variable_override.label = Some(label.clone());
        }
        if let Some(technical_type) = &variable_patch.technical_type {
            variable_override.technical_type = Some(technical_type.clone());
        }
        if let Some(analysis_type) = &variable_patch.analysis_type {
            variable_override.analysis_type = Some(analysis_type.clone());
        }
        if let Some(semantic_role) = &variable_patch.semantic_role {
            variable_override.semantic_role = Some(semantic_role.clone());
        }
        if let Some(semantic_hints) = &variable_patch.semantic_hints {
            variable_override.semantic_hints = Some(semantic_hints.clone());
        }
    }
}

fn infer_technical_type(values: &[&str]) -> TechnicalValueType {
    if values.is_empty() {
        return TechnicalValueType::StringLike;
    }
    if values.iter().all(|value| is_integer_like(value)) {
        return TechnicalValueType::IntegerLike;
    }
    if values.iter().all(|value| is_decimal_like(value)) {
        return TechnicalValueType::DecimalLike;
    }
    if values.iter().all(|value| is_datetime_like(value)) {
        return TechnicalValueType::DateTimeLike;
    }
    if values.iter().all(|value| is_date_like(value)) {
        return TechnicalValueType::DateLike;
    }
    TechnicalValueType::StringLike
}

fn infer_analysis_type(
    name: &str,
    values: &[&str],
    technical_type: TechnicalValueType,
) -> StatisticalVariableType {
    let upper = name.to_ascii_uppercase();
    let unique_count = values.iter().copied().collect::<BTreeSet<_>>().len();

    if upper.contains("USUBJID") || upper.ends_with("SUBJID") {
        return StatisticalVariableType::IdLike;
    }
    if upper.ends_with("FL") || upper.contains("FLAG") {
        return StatisticalVariableType::FlagLike;
    }
    if matches!(
        technical_type,
        TechnicalValueType::DateLike | TechnicalValueType::DateTimeLike
    ) {
        return StatisticalVariableType::DateTime;
    }
    if unique_count <= 2 && values.iter().all(|value| is_binary_value(value)) {
        return if upper.ends_with("FL") {
            StatisticalVariableType::FlagLike
        } else {
            StatisticalVariableType::Binary
        };
    }
    if matches!(
        upper.as_str(),
        "AGE"
            | "WEIGHTBL"
            | "HEIGHTBL"
            | "BMIBL"
            | "SBPBL"
            | "DBPBL"
            | "PULSEBL"
            | "EGFRBL"
            | "ALTBL"
            | "ASTBL"
            | "ALPBL"
            | "BILBL"
            | "HBA1CBL"
    ) {
        return StatisticalVariableType::Continuous;
    }
    if matches!(
        technical_type,
        TechnicalValueType::IntegerLike | TechnicalValueType::DecimalLike
    ) {
        if upper.contains("GRADE") || upper.contains("STAGE") || upper.contains("SEV") {
            return StatisticalVariableType::Ordinal;
        }
        if unique_count > 12 {
            return StatisticalVariableType::Continuous;
        }
    }
    if unique_count <= 10 {
        return StatisticalVariableType::Categorical;
    }
    match technical_type {
        TechnicalValueType::IntegerLike | TechnicalValueType::DecimalLike => {
            StatisticalVariableType::Continuous
        }
        _ => StatisticalVariableType::Categorical,
    }
}

fn analysis_type_to_value_domain_kind(
    analysis_type: StatisticalVariableType,
) -> Option<ValueDomainKind> {
    match analysis_type {
        StatisticalVariableType::Categorical => Some(ValueDomainKind::Categorical),
        StatisticalVariableType::Binary => Some(ValueDomainKind::Binary),
        StatisticalVariableType::Ordinal => Some(ValueDomainKind::Ordinal),
        StatisticalVariableType::FlagLike => Some(ValueDomainKind::Flag),
        _ => None,
    }
}

fn infer_semantic_hints(
    name: &str,
    analysis_type: StatisticalVariableType,
) -> Vec<VariableSemanticHint> {
    let upper = name.to_ascii_uppercase();
    let mut hints = Vec::new();

    push_hint_if(
        &mut hints,
        upper.contains("USUBJID"),
        "subject_identifier",
        100,
        "变量名匹配 USUBJID / SUBJID 模式。",
    );
    push_hint_if(
        &mut hints,
        upper.starts_with("TRT") || upper.contains("ARM"),
        "treatment_variable",
        95,
        "变量名匹配治疗组模式。",
    );
    push_hint_if(
        &mut hints,
        upper.ends_with("FL")
            || upper.contains("ITT")
            || upper.contains("EFF")
            || upper.contains("SAF"),
        "population_flag",
        92,
        "变量名匹配分析集或 population flag 模式。",
    );
    push_hint_if(
        &mut hints,
        upper.contains("VISIT"),
        "visit_variable",
        90,
        "变量名匹配 visit 模式。",
    );
    push_hint_if(
        &mut hints,
        upper.contains("SITE"),
        "site_variable",
        88,
        "变量名匹配 site 模式。",
    );
    push_hint_if(
        &mut hints,
        upper.contains("COUNTRY"),
        "country_variable",
        88,
        "变量名匹配 country 模式。",
    );
    push_hint_if(
        &mut hints,
        upper.contains("REGION"),
        "region_variable",
        88,
        "变量名匹配 region 模式。",
    );
    push_hint_if(
        &mut hints,
        upper == "AGE"
            || upper == "SEX"
            || upper == "RACE"
            || upper.contains("BMI")
            || upper.contains("WEIGHT"),
        "baseline_characteristic",
        85,
        "变量名匹配常见人口学 / 基线变量模式。",
    );
    push_hint_if(
        &mut hints,
        upper.contains("RAND"),
        "stratification_factor",
        70,
        "变量名匹配随机化相关模式。",
    );

    if hints.is_empty() {
        let fallback_role = match analysis_type {
            StatisticalVariableType::Continuous => "covariate_candidate",
            StatisticalVariableType::Categorical => "grouping_candidate",
            StatisticalVariableType::Binary | StatisticalVariableType::FlagLike => {
                "analysis_set_candidate"
            }
            StatisticalVariableType::Ordinal => "ordinal_factor_candidate",
            StatisticalVariableType::DateTime => "timepoint_candidate",
            StatisticalVariableType::IdLike => "identifier_candidate",
        };

        hints.push(VariableSemanticHint {
            role: fallback_role.to_string(),
            confidence: 45,
            rationale: "基于统计学类型给出的保守默认提示。".to_string(),
        });
    }

    hints
}

fn infer_dataset_class(dataset_name: &str) -> Option<String> {
    let upper = dataset_name.to_ascii_uppercase();
    if upper == "ADSL" {
        Some("adsl".to_string())
    } else if upper == "ADLB" {
        Some("adlb".to_string())
    } else if upper == "ADAE" {
        Some("adae".to_string())
    } else if upper.starts_with("AD") {
        Some("adam_like".to_string())
    } else {
        None
    }
}

fn infer_dataset_semantic_profile(
    dataset_name: &str,
    dataset_class: Option<String>,
    variable_profiles: &[VariableStatProfile],
) -> DatasetSemanticProfile {
    let subject_id_variable = variable_profiles
        .iter()
        .find(|profile| has_role(profile, "subject_identifier"))
        .map(|profile| profile.name.clone());
    let treatment_variable = variable_profiles
        .iter()
        .find(|profile| has_role(profile, "treatment_variable"))
        .map(|profile| profile.name.clone());
    let visit_variable = variable_profiles
        .iter()
        .find(|profile| has_role(profile, "visit_variable"))
        .map(|profile| profile.name.clone());
    let population_variables = variable_profiles
        .iter()
        .filter(|profile| has_role(profile, "population_flag"))
        .map(|profile| profile.name.clone())
        .collect();

    DatasetSemanticProfile {
        dataset_name: dataset_name.to_string(),
        grain: if subject_id_variable.is_some() {
            "subject".to_string()
        } else {
            "record".to_string()
        },
        dataset_class,
        subject_id_variable,
        treatment_variable,
        visit_variable,
        population_variables,
    }
}

fn has_role(profile: &VariableStatProfile, role: &str) -> bool {
    profile.semantic_hints.iter().any(|hint| hint.role == role)
}

fn push_hint_if(
    hints: &mut Vec<VariableSemanticHint>,
    condition: bool,
    role: &str,
    confidence: u8,
    rationale: &str,
) {
    if condition {
        hints.push(VariableSemanticHint {
            role: role.to_string(),
            confidence,
            rationale: rationale.to_string(),
        });
    }
}

fn is_integer_like(value: &str) -> bool {
    value.parse::<i64>().is_ok()
}

fn is_decimal_like(value: &str) -> bool {
    value.parse::<f64>().is_ok()
}

fn is_binary_value(value: &str) -> bool {
    matches!(
        value.to_ascii_uppercase().as_str(),
        "Y" | "N" | "0" | "1" | "TRUE" | "FALSE"
    )
}

fn infer_positive_value_candidates(top_values: &[ValueFrequency]) -> Vec<String> {
    let preferred_order = ["Y", "YES", "TRUE", "1", "T"];
    let mut ranked = top_values
        .iter()
        .filter_map(|item| {
            let upper = item.value.trim().to_ascii_uppercase();
            preferred_order
                .iter()
                .position(|candidate| *candidate == upper)
                .map(|rank| (rank, item.value.clone()))
        })
        .collect::<Vec<_>>();

    ranked.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    ranked.into_iter().map(|(_, value)| value).collect()
}

fn is_date_like(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes.get(4) == Some(&b'-')
        && bytes.get(7) == Some(&b'-')
        && value
            .chars()
            .enumerate()
            .all(|(index, ch)| matches!(index, 4 | 7) || ch.is_ascii_digit())
}

fn is_datetime_like(value: &str) -> bool {
    value.contains('T') && value.len() >= 19
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{
        apply_override_patch, build_profile_review_packet, profile_dataset,
        suggestions_to_override_patch, DatasetFieldSuggestion, DatasetSemanticProfileOverride,
        ProfileDatasetCommand, ProfileOverridePatch, ProfileSampleRow, ProfileSuggestionBatch,
        StatisticalVariableType, VariableFieldSuggestion, VariableProfileOverride,
    };
    use crate::{
        MetadataLevelEvidence, ProjectDatasetSemantics, ProjectMetadata, ProjectVariableMetadata,
        ValueDomainSource,
    };

    #[test]
    fn profiles_adsl_like_dataset() {
        let csv = "USUBJID,TRT01A,SAFFL,AGE,SEX,AVISIT\n\
01-001,A,Y,45,Male,Baseline\n\
01-002,B,Y,51,Female,Baseline\n\
01-003,A,N,38,Female,Week 4\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: Some("indexeddb://datasets/ADSL.raw".to_string()),
            file_path: None,
            csv_text: Some(csv.to_string()),
            project_metadata: None,
        })
        .unwrap();

        assert_eq!(result.profile_name, "ADSL.profile");
        assert_eq!(result.profile.inferred_profile.dataset_profile.row_count, 3);
        assert_eq!(
            result
                .profile
                .resolved_profile
                .dataset_semantic_profile
                .subject_id_variable
                .as_deref(),
            Some("USUBJID")
        );
        assert_eq!(
            result
                .profile
                .resolved_profile
                .dataset_semantic_profile
                .treatment_variable
                .as_deref(),
            Some("TRT01A")
        );
        assert!(result
            .profile
            .inferred_profile
            .variable_catalog
            .iter()
            .any(|variable| {
                variable.name == "AGE" && variable.analysis_type.as_deref() == Some("Continuous")
            }));
        assert!(result
            .profile
            .inferred_profile
            .variable_semantic_hints
            .contains_key("AGE"));
        assert!(!result.profile.notices.is_empty());

        let age_hints = result
            .profile
            .resolved_profile
            .variable_semantic_hints
            .get("AGE")
            .unwrap();
        assert!(age_hints
            .iter()
            .any(|hint| hint.role == "baseline_characteristic"));

        assert!(result.profile.inferred_profile.dataset_profile.column_count > 0);
        assert_eq!(
            result.profile.inferred_profile.variable_catalog.len(),
            result.profile.resolved_profile.variable_catalog.len()
        );
        assert!(!result
            .profile
            .resolved_profile
            .dataset_semantic_profile
            .population_variables
            .is_empty());
        assert!(result
            .profile
            .inferred_profile
            .variable_catalog
            .iter()
            .all(|variable| !variable.name.is_empty()));
        assert!(result
            .profile
            .inferred_profile
            .variable_semantic_hints
            .values()
            .flatten()
            .any(|hint| hint.confidence > 0));
        assert!(result
            .profile
            .inferred_profile
            .variable_catalog
            .iter()
            .any(|variable| variable.name == "AGE"));
        assert!(
            result
                .profile
                .resolved_profile
                .dataset_semantic_profile
                .dataset_name
                == "ADSL"
        );
        let _ = StatisticalVariableType::Continuous;
    }

    #[test]
    fn applies_override_patch_into_resolved_profile() {
        let csv = "USUBJID,TRT01A,SAFFL,AGE,AVISIT\n\
01-001,A,Y,45,Baseline\n\
01-002,B,Y,51,Week 4\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: Some("indexeddb://datasets/ADSL.raw".to_string()),
            file_path: Some("adsl.csv".to_string()),
            csv_text: Some(csv.to_string()),
            project_metadata: None,
        })
        .unwrap();

        let mut variable_overrides = BTreeMap::new();
        variable_overrides.insert(
            "AVISIT".to_string(),
            VariableProfileOverride {
                semantic_role: Some("visit_variable".to_string()),
                analysis_type: Some("Categorical".to_string()),
                ..VariableProfileOverride::default()
            },
        );

        let patched = apply_override_patch(
            &result.profile,
            &ProfileOverridePatch {
                dataset_semantic_profile: Some(DatasetSemanticProfileOverride {
                    visit_variable: Some("AVISIT".to_string()),
                    ..DatasetSemanticProfileOverride::default()
                }),
                variable_overrides,
            },
        );

        assert_eq!(
            patched
                .resolved_profile
                .dataset_semantic_profile
                .visit_variable
                .as_deref(),
            Some("AVISIT")
        );
        assert_eq!(
            patched
                .resolved_profile
                .variable_catalog
                .iter()
                .find(|variable| variable.name == "AVISIT")
                .and_then(|variable| variable.semantic_role.as_deref()),
            Some("visit_variable")
        );
    }

    #[test]
    fn builds_review_packet_from_resolved_profile() {
        let csv = "USUBJID,TRT01A,SAFFL,AGE\n\
01-001,A,Y,45\n\
01-002,B,Y,51\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: Some("indexeddb://datasets/ADSL.raw".to_string()),
            file_path: Some("adsl.csv".to_string()),
            csv_text: Some(csv.to_string()),
            project_metadata: None,
        })
        .unwrap();

        let packet = build_profile_review_packet(
            &result.profile,
            &["AGE".to_string()],
            vec![ProfileSampleRow {
                row_index: 1,
                note: Some("首行样本".to_string()),
                values: BTreeMap::from([
                    ("USUBJID".to_string(), "01-001".to_string()),
                    ("TRT01A".to_string(), "A".to_string()),
                    ("AGE".to_string(), "45".to_string()),
                ]),
            }],
            Some("检查人口学变量角色".to_string()),
        );

        assert_eq!(packet.dataset_name, "ADSL");
        assert_eq!(packet.profile_name, "ADSL.profile");
        assert_eq!(packet.focus_variables.len(), 1);
        assert_eq!(packet.focus_variables[0].name, "AGE");
        assert!(packet
            .domain_focus
            .iter()
            .any(|item| item.variable == "TRT01A" && item.role == "treatment"));
        assert_eq!(packet.sample_rows.len(), 1);
    }

    #[test]
    fn infers_preferred_positive_value_for_population_flags() {
        let csv = "USUBJID,ITTFL\n\
01-001,Y\n\
01-002,N\n\
01-003,Y\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: Some("indexeddb://datasets/ADSL.raw".to_string()),
            file_path: Some("adsl.csv".to_string()),
            csv_text: Some(csv.to_string()),
            project_metadata: None,
        })
        .unwrap();

        let preview = result
            .profile
            .resolved_profile
            .variable_previews
            .get("ITTFL")
            .unwrap();
        assert_eq!(preview.preferred_positive_value.as_deref(), Some("Y"));
        assert!(preview
            .positive_value_candidates
            .iter()
            .any(|value| value == "Y"));

        let evidence = result
            .profile
            .resolved_profile
            .domain_evidence
            .get("ITTFL")
            .unwrap();
        assert_eq!(evidence.preferred_positive_value.as_deref(), Some("Y"));
        assert!(evidence
            .observed_levels
            .iter()
            .any(|level| level.value == "Y" && level.count == 2));

        let domain = result
            .profile
            .resolved_profile
            .variable_domains
            .get("ITTFL")
            .unwrap();
        assert_eq!(domain.source, ValueDomainSource::Merged);
        assert!(domain.levels.iter().any(|level| level.value == "Y"));
        assert!(domain.levels.iter().any(|level| level.value == "N"));
    }

    #[test]
    fn merges_visit_metadata_levels_into_resolved_domain() {
        let csv = "USUBJID,AVISIT\n\
01-001,Baseline\n\
01-002,Week 12\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: None,
            file_path: Some("adsl.csv".to_string()),
            csv_text: Some(csv.to_string()),
            project_metadata: None,
        })
        .unwrap();

        let domain = result
            .profile
            .resolved_profile
            .variable_domains
            .get("AVISIT")
            .unwrap();
        assert_eq!(domain.source, ValueDomainSource::Merged);
        assert_eq!(
            domain.levels.first().map(|level| level.value.as_str()),
            Some("Screening")
        );
        assert!(domain.levels.iter().any(|level| level.value == "Week 12"));

        let evidence = result
            .profile
            .resolved_profile
            .domain_evidence
            .get("AVISIT")
            .unwrap();
        assert!(evidence
            .metadata_levels
            .iter()
            .any(|level| level.value == "Screening"));
        assert!(evidence
            .notes
            .iter()
            .any(|note| note.contains("metadata-only visit levels")));
    }

    #[test]
    fn applies_project_metadata_into_profile_merge() {
        let csv = "USUBJID,TRT01A,AVISIT,SAFFL\n\
01-001,Placebo,Baseline,Y\n\
01-002,Low Dose,Week 4,Y\n";
        let result = profile_dataset(&ProfileDatasetCommand {
            dataset_name: "ADSL".to_string(),
            raw_data_ref: None,
            file_path: Some("adsl.csv".to_string()),
            csv_text: Some(csv.to_string()),
            project_metadata: Some(ProjectMetadata {
                dataset_semantics: Some(ProjectDatasetSemantics {
                    treatment_variable: Some("TRT01A".to_string()),
                    visit_variable: Some("AVISIT".to_string()),
                    population_variables: Some(vec!["SAFFL".to_string()]),
                }),
                variable_metadata: BTreeMap::from([
                    (
                        "TRT01A".to_string(),
                        ProjectVariableMetadata {
                            levels: vec![
                                MetadataLevelEvidence {
                                    value: "Placebo".to_string(),
                                    label: "Placebo".to_string(),
                                    order: 0,
                                },
                                MetadataLevelEvidence {
                                    value: "Low Dose".to_string(),
                                    label: "Low Dose".to_string(),
                                    order: 1,
                                },
                                MetadataLevelEvidence {
                                    value: "High Dose".to_string(),
                                    label: "High Dose".to_string(),
                                    order: 2,
                                },
                            ],
                            preferred_positive_value: None,
                        },
                    ),
                    (
                        "SAFFL".to_string(),
                        ProjectVariableMetadata {
                            levels: vec![
                                MetadataLevelEvidence {
                                    value: "Y".to_string(),
                                    label: "Included".to_string(),
                                    order: 0,
                                },
                                MetadataLevelEvidence {
                                    value: "N".to_string(),
                                    label: "Excluded".to_string(),
                                    order: 1,
                                },
                            ],
                            preferred_positive_value: Some("Y".to_string()),
                        },
                    ),
                ]),
            }),
        })
        .unwrap();

        let treatment_domain = result
            .profile
            .resolved_profile
            .variable_domains
            .get("TRT01A")
            .unwrap();
        assert!(treatment_domain
            .levels
            .iter()
            .any(|level| level.value == "High Dose"));

        let treatment_evidence = result
            .profile
            .resolved_profile
            .domain_evidence
            .get("TRT01A")
            .unwrap();
        assert!(treatment_evidence
            .notes
            .iter()
            .any(|note| note.contains("项目级 metadata 文件")));

        assert_eq!(
            result
                .profile
                .resolved_profile
                .dataset_semantic_profile
                .population_variables,
            vec!["SAFFL".to_string()]
        );
    }

    #[test]
    fn converts_suggestion_batch_to_override_patch() {
        let patch = suggestions_to_override_patch(&ProfileSuggestionBatch {
            dataset_changes: vec![DatasetFieldSuggestion {
                field: "visit_variable".to_string(),
                value: Some("AVISIT".to_string()),
                values: None,
                reason: Some("看起来是访视变量".to_string()),
            }],
            variable_changes: vec![VariableFieldSuggestion {
                variable: "AVISIT".to_string(),
                field: "semantic_role".to_string(),
                value: Some("visit_variable".to_string()),
                values: None,
                reason: Some("值域是 Baseline / Week 4".to_string()),
            }],
        });

        assert_eq!(
            patch
                .dataset_semantic_profile
                .as_ref()
                .and_then(|value| value.visit_variable.as_deref()),
            Some("AVISIT")
        );
        assert_eq!(
            patch
                .variable_overrides
                .get("AVISIT")
                .and_then(|value| value.semantic_role.as_deref()),
            Some("visit_variable")
        );
    }
}
