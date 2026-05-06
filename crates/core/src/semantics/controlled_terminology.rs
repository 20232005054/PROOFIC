use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::semantics::value_domain::{MetadataLevelEvidence, ObservedLevelEvidence};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlledTerminologyMap {
    pub domain: String,
    pub version: String,
}

// 项目级 metadata 先只承接最小、稳定、可维护的先验信息，
// 不试图一开始就映射完整 CRF/define.xml。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectMetadata {
    pub dataset_semantics: Option<ProjectDatasetSemantics>,
    pub variable_metadata: BTreeMap<String, ProjectVariableMetadata>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectDatasetSemantics {
    pub treatment_variable: Option<String>,
    pub visit_variable: Option<String>,
    pub population_variables: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectVariableMetadata {
    pub levels: Vec<MetadataLevelEvidence>,
    pub preferred_positive_value: Option<String>,
}

// 当前仓库还没有外部 metadata/codelist 导入链路，
// 这里先提供一层内建术语推断器，专门服务 treatment / visit / population 三类关键轴。
// 后续接正式 metadata registry 时，优先替换这里的实现，而不是把 merge 逻辑散落回 profiling/compiler。
pub fn infer_metadata_codelist(
    variable_name: &str,
    semantic_role: &str,
    observed_levels: &[ObservedLevelEvidence],
    preferred_positive_value: Option<&str>,
) -> Vec<MetadataLevelEvidence> {
    match semantic_role {
        "treatment" => infer_treatment_codelist(observed_levels),
        "visit" => infer_visit_codelist(observed_levels),
        "population" => {
            infer_population_codelist(variable_name, observed_levels, preferred_positive_value)
        }
        _ => Vec::new(),
    }
}

fn infer_treatment_codelist(
    observed_levels: &[ObservedLevelEvidence],
) -> Vec<MetadataLevelEvidence> {
    let mut ranked = observed_levels
        .iter()
        .map(|level| {
            (
                treatment_rank(&level.value),
                level.value.clone(),
                MetadataLevelEvidence {
                    value: level.value.clone(),
                    label: level.value.clone(),
                    order: 0,
                },
            )
        })
        .collect::<Vec<_>>();

    ranked.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    ranked
        .into_iter()
        .enumerate()
        .map(|(index, (_, _, mut level))| {
            level.order = index;
            level
        })
        .collect()
}

fn infer_visit_codelist(observed_levels: &[ObservedLevelEvidence]) -> Vec<MetadataLevelEvidence> {
    let mut ranked = observed_levels
        .iter()
        .map(|level| {
            let (rank, label) = visit_rank_and_label(&level.value);
            (
                rank,
                label.clone(),
                MetadataLevelEvidence {
                    value: level.value.clone(),
                    label,
                    order: 0,
                },
            )
        })
        .collect::<Vec<_>>();

    let has_screening = ranked
        .iter()
        .any(|(_, _, level)| normalize_token(&level.value) == "screening");
    let has_baseline_or_postbaseline = ranked.iter().any(|(rank, _, _)| *rank >= 10);

    if has_baseline_or_postbaseline && !has_screening {
        ranked.push((
            0,
            "Screening".to_string(),
            MetadataLevelEvidence {
                value: "Screening".to_string(),
                label: "Screening".to_string(),
                order: 0,
            },
        ));
    }

    ranked.sort_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)));
    dedupe_and_reindex(ranked)
}

fn infer_population_codelist(
    variable_name: &str,
    observed_levels: &[ObservedLevelEvidence],
    preferred_positive_value: Option<&str>,
) -> Vec<MetadataLevelEvidence> {
    let positive_value = preferred_positive_value
        .map(ToOwned::to_owned)
        .or_else(|| observed_levels.first().map(|level| level.value.clone()));

    let Some(positive_value) = positive_value else {
        return Vec::new();
    };

    let negative_value = infer_negative_pair(&positive_value);
    let positive_label = infer_population_label(variable_name, true);
    let negative_label = infer_population_label(variable_name, false);

    let mut levels = vec![MetadataLevelEvidence {
        value: positive_value,
        label: positive_label,
        order: 0,
    }];

    if let Some(value) = negative_value {
        levels.push(MetadataLevelEvidence {
            value,
            label: negative_label,
            order: 1,
        });
    }

    levels
}

fn dedupe_and_reindex(
    ranked: Vec<(usize, String, MetadataLevelEvidence)>,
) -> Vec<MetadataLevelEvidence> {
    let mut deduped = Vec::new();
    for (_, _, level) in ranked {
        if deduped
            .iter()
            .any(|existing: &MetadataLevelEvidence| existing.value == level.value)
        {
            continue;
        }
        deduped.push(level);
    }

    deduped
        .into_iter()
        .enumerate()
        .map(|(index, mut level)| {
            level.order = index;
            level
        })
        .collect()
}

fn treatment_rank(value: &str) -> usize {
    let normalized = normalize_token(value);
    if normalized.contains("placebo") {
        0
    } else if normalized.contains("low") {
        10
    } else if normalized.contains("medium") || normalized.contains("mid") {
        20
    } else if normalized.contains("high") {
        30
    } else if normalized.contains("active") {
        40
    } else {
        100
    }
}

fn visit_rank_and_label(value: &str) -> (usize, String) {
    let normalized = normalize_token(value);
    if matches!(normalized.as_str(), "screening" | "screen" | "scr") {
        return (0, "Screening".to_string());
    }
    if normalized == "baseline" {
        return (10, "Baseline".to_string());
    }
    if normalized.starts_with("day") {
        let number = extract_first_number(&normalized).unwrap_or(0);
        return (20 + number, format!("Day {number}"));
    }
    if normalized.starts_with("week") {
        let number = extract_first_number(&normalized).unwrap_or(0);
        return (100 + number, format!("Week {number}"));
    }
    if normalized.starts_with("visit") {
        let number = extract_first_number(&normalized).unwrap_or(0);
        return (200 + number, format!("Visit {number}"));
    }
    if normalized.contains("followup") || normalized.contains("follow-up") {
        return (900, "Follow-up".to_string());
    }
    if normalized.contains("eot") || normalized.contains("endoftreatment") {
        return (910, "End of Treatment".to_string());
    }
    if normalized.contains("eos") || normalized.contains("endofstudy") {
        return (920, "End of Study".to_string());
    }
    (500, value.to_string())
}

fn infer_negative_pair(value: &str) -> Option<String> {
    match normalize_token(value).as_str() {
        "y" => Some("N".to_string()),
        "yes" => Some("No".to_string()),
        "true" => Some("FALSE".to_string()),
        "1" => Some("0".to_string()),
        "t" => Some("F".to_string()),
        _ => None,
    }
}

fn infer_population_label(variable_name: &str, included: bool) -> String {
    let prefix = if variable_name.to_ascii_uppercase().contains("SCRN") {
        "Screened"
    } else if variable_name.to_ascii_uppercase().contains("ITT") {
        "ITT"
    } else if variable_name.to_ascii_uppercase().contains("EFF") {
        "Efficacy"
    } else if variable_name.to_ascii_uppercase().contains("PPS") {
        "Per Protocol"
    } else if variable_name.to_ascii_uppercase().contains("SAF") {
        "Safety"
    } else {
        "Included"
    };

    if included {
        if prefix == "Included" {
            "Included".to_string()
        } else {
            format!("{prefix} Included")
        }
    } else if prefix == "Included" {
        "Excluded".to_string()
    } else {
        format!("{prefix} Excluded")
    }
}

fn normalize_token(value: &str) -> String {
    value
        .trim()
        .to_ascii_lowercase()
        .replace('_', " ")
        .replace('-', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("")
}

fn extract_first_number(value: &str) -> Option<usize> {
    let digits = value
        .chars()
        .skip_while(|char| !char.is_ascii_digit())
        .take_while(|char| char.is_ascii_digit())
        .collect::<String>();

    if digits.is_empty() {
        None
    } else {
        digits.parse::<usize>().ok()
    }
}
