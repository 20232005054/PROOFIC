use serde::{Deserialize, Serialize};

use crate::compiler::AxisMemberResolution;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShapeReconciliation {
    pub status: ReconciliationStatus,
    pub row_diff: Vec<MemberDiff>,
    pub column_diff: Vec<MemberDiff>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconciliationStatus {
    Exact,
    Compatible,
    Conflict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberDiff {
    pub axis: String,
    pub kind: String,
    pub planned_label: Option<String>,
    pub actual_label: Option<String>,
    pub planned_value: Option<String>,
    pub actual_value: Option<String>,
}

pub fn reconcile_shape(
    planned: &AxisMemberResolution,
    actual: &AxisMemberResolution,
) -> ShapeReconciliation {
    let row_diff = reconcile_axis("row", &planned.row_members, &actual.row_members);
    let column_diff = reconcile_axis("column", &planned.column_members, &actual.column_members);
    let diagnostics = row_diff
        .iter()
        .chain(column_diff.iter())
        .filter(|diff| diff.kind != "exact_match")
        .map(|diff| match diff.kind.as_str() {
            "missing_in_actual" => format!(
                "{} axis: shell 预期成员 `{}` 未在实际结果中出现。",
                diff.axis,
                diff.planned_label
                    .clone()
                    .unwrap_or_else(|| "-".to_string())
            ),
            "extra_in_actual" => format!(
                "{} axis: 实际结果返回了 shell 未声明成员 `{}`。",
                diff.axis,
                diff.actual_label.clone().unwrap_or_else(|| "-".to_string())
            ),
            "relabeled" => format!(
                "{} axis: 成员 label 从 `{}` 对账为 `{}`。",
                diff.axis,
                diff.planned_label
                    .clone()
                    .unwrap_or_else(|| "-".to_string()),
                diff.actual_label.clone().unwrap_or_else(|| "-".to_string())
            ),
            _ => format!("{} axis 发现结构差异。", diff.axis),
        })
        .collect::<Vec<_>>();

    let status = if row_diff
        .iter()
        .chain(column_diff.iter())
        .any(|diff| diff.kind == "extra_in_actual" || diff.kind == "missing_in_actual")
    {
        ReconciliationStatus::Conflict
    } else if diagnostics.is_empty() {
        ReconciliationStatus::Exact
    } else {
        ReconciliationStatus::Compatible
    };

    ShapeReconciliation {
        status,
        row_diff,
        column_diff,
        diagnostics,
    }
}

fn reconcile_axis(
    axis: &str,
    planned: &[crate::compiler::AxisMember],
    actual: &[crate::compiler::AxisMember],
) -> Vec<MemberDiff> {
    let mut diffs = Vec::new();

    for planned_member in planned {
        let matched = actual.iter().find(|actual_member| {
            actual_member.variable == planned_member.variable
                && actual_member.value == planned_member.value
        });

        if let Some(actual_member) = matched {
            let kind = if planned_member.label == actual_member.label {
                "exact_match"
            } else {
                "relabeled"
            };
            diffs.push(MemberDiff {
                axis: axis.to_string(),
                kind: kind.to_string(),
                planned_label: Some(planned_member.label.clone()),
                actual_label: Some(actual_member.label.clone()),
                planned_value: planned_member.value.clone(),
                actual_value: actual_member.value.clone(),
            });
        } else {
            diffs.push(MemberDiff {
                axis: axis.to_string(),
                kind: "missing_in_actual".to_string(),
                planned_label: Some(planned_member.label.clone()),
                actual_label: None,
                planned_value: planned_member.value.clone(),
                actual_value: None,
            });
        }
    }

    for actual_member in actual {
        let matched = planned.iter().any(|planned_member| {
            planned_member.variable == actual_member.variable
                && planned_member.value == actual_member.value
        });

        if !matched {
            diffs.push(MemberDiff {
                axis: axis.to_string(),
                kind: "extra_in_actual".to_string(),
                planned_label: None,
                actual_label: Some(actual_member.label.clone()),
                planned_value: None,
                actual_value: actual_member.value.clone(),
            });
        }
    }

    diffs
}
