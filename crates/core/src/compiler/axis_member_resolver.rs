use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::intent::normalized_summary_intent::NormalizedSummaryIntent;
use crate::semantics::value_domain::VariableDomainProfile;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisMemberResolution {
    pub row_members: Vec<AxisMember>,
    pub column_members: Vec<AxisMember>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxisMember {
    pub axis: String,
    pub role: String,
    pub variable: Option<String>,
    pub value: Option<String>,
    pub label: String,
    pub order: usize,
    pub source: String,
}

pub fn resolve_axis_members(
    intent: &NormalizedSummaryIntent,
    variable_domains: &BTreeMap<String, VariableDomainProfile>,
) -> AxisMemberResolution {
    let mut diagnostics = Vec::new();
    let mut row_members = Vec::new();
    let mut column_members = Vec::new();

    if let Some(group_by) = &intent.group_by {
        if let Some(domain) = variable_domains.get(&group_by.value) {
            column_members.extend(domain.levels.iter().map(|level| AxisMember {
                axis: "column".to_string(),
                role: "group".to_string(),
                variable: Some(group_by.value.clone()),
                value: Some(level.value.clone()),
                label: level.label.clone(),
                order: level.order,
                source: format!("domain:{:?}", domain.source).to_ascii_lowercase(),
            }));
        } else {
            diagnostics.push(format!(
                "column axis 未找到 `{}` 的正式 domain，shell 将退回通用 group 占位。",
                group_by.value
            ));
            column_members.push(AxisMember {
                axis: "column".to_string(),
                role: "group".to_string(),
                variable: Some(group_by.value.clone()),
                value: None,
                label: format!("{} Group", group_by.value),
                order: 0,
                source: "synthetic".to_string(),
            });
        }
    } else {
        column_members.push(AxisMember {
            axis: "column".to_string(),
            role: "overall".to_string(),
            variable: None,
            value: None,
            label: "Overall".to_string(),
            order: 0,
            source: "summary-overall".to_string(),
        });
    }

    for (index, variable) in intent.variables.iter().enumerate() {
        if let Some(domain) = variable_domains.get(&variable.value) {
            if domain.levels.is_empty() {
                row_members.push(AxisMember {
                    axis: "row".to_string(),
                    role: "variable".to_string(),
                    variable: Some(variable.value.clone()),
                    value: None,
                    label: variable.value.clone(),
                    order: index,
                    source: "dsl".to_string(),
                });
                continue;
            }

            row_members.push(AxisMember {
                axis: "row".to_string(),
                role: "variable".to_string(),
                variable: Some(variable.value.clone()),
                value: None,
                label: variable.value.clone(),
                order: index,
                source: "dsl".to_string(),
            });

            row_members.extend(domain.levels.iter().map(|level| AxisMember {
                axis: "row".to_string(),
                role: "level".to_string(),
                variable: Some(variable.value.clone()),
                value: Some(level.value.clone()),
                label: level.label.clone(),
                order: level.order,
                source: format!("domain:{:?}", domain.source).to_ascii_lowercase(),
            }));
        } else {
            row_members.push(AxisMember {
                axis: "row".to_string(),
                role: "variable".to_string(),
                variable: Some(variable.value.clone()),
                value: None,
                label: variable.value.clone(),
                order: index,
                source: "dsl".to_string(),
            });
        }
    }

    AxisMemberResolution {
        row_members,
        column_members,
        diagnostics,
    }
}
