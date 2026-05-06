import type { AuthoringMutationAction } from "./types";

export type WorkbenchDslActionPlan = {
  blockIndex: number;
  action: AuthoringMutationAction;
  reason: string;
  statusMessage: string;
};

// 这个模块现在只定义“要做什么 mutation”和“界面怎么提示”，
// 真正的 DSL 写回、重新 compile 与 render 统一交给 runtime。
export function applyPopulationSelectionAction(
  blockIndex: number,
  variableName: string,
  selectedValue: string,
): WorkbenchDslActionPlan | null {
  if (!variableName || !selectedValue) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "apply_population_selection",
      variable_name: variableName,
      selected_value: selectedValue,
    },
    reason: "population helper",
    statusMessage:
      selectedValue === "Y"
        ? `已把 population 选择写入 DSL: population ${variableName}`
        : `当前值不是 Y，暂用 where 写回 DSL: ${variableName} == "${selectedValue}"`,
  };
}

export function applyVisitSelectionAction(
  blockIndex: number,
  variableName: string,
  selectedValue: string,
): WorkbenchDslActionPlan | null {
  if (!variableName || !selectedValue) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "apply_visit_selection",
      variable_name: variableName,
      selected_value: selectedValue,
    },
    reason: "visit helper",
    statusMessage: `已把 visit 选择写入 DSL: visit ${variableName} = "${selectedValue}"`,
  };
}

export function applyVisitAxisAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "apply_visit_axis",
      variable_name: variableName,
    },
    reason: "visit axis helper",
    statusMessage: `已把 visit 维度写入 DSL: visit ${variableName}`,
  };
}

export function removeVisitAxisAction(blockIndex: number): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "remove_visit_axis",
    },
    reason: "visit axis helper",
    statusMessage: "已从 DSL 移除 visit 维度展开。",
  };
}

export function addVariableToSummaryAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "add_variable_to_summary",
      variable_name: variableName,
    },
    reason: "variable helper",
    statusMessage: `已把变量 ${variableName} 写入 summary 主句。`,
  };
}

export function setSummaryVariablesAction(
  blockIndex: number,
  variableNames: string[],
): WorkbenchDslActionPlan | null {
  if (variableNames.length === 0) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_summary_variables",
      variable_names: variableNames,
    },
    reason: "summary variable helper",
    statusMessage: `已把分析变量顺序写回 DSL: ${variableNames.join(" + ")}`,
  };
}

export function setSummaryStatsAction(
  blockIndex: number,
  variableKind: "continuous" | "categorical" | "binary",
  metricNames: string[],
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_stats",
      variable_kind: variableKind,
      metric_names: metricNames,
    },
    reason: "summary stats helper",
    statusMessage:
      metricNames.length > 0
        ? `已把 ${variableKind} 统计描述写回 DSL: ${metricNames.join(", ")}`
        : `已从 DSL 移除 ${variableKind} stats 语句。`,
  };
}

export function setSummaryOrdinalVariablesAction(
  blockIndex: number,
  variableNames: string[],
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_ordinal_variables",
      variable_names: variableNames,
    },
    reason: "summary ordinal helper",
    statusMessage:
      variableNames.length > 0
        ? `已把 ordinal 覆写写回 DSL: ${variableNames.join(", ")}`
        : "已从 DSL 移除 ordinal 语句，恢复 Profile 默认推断。",
  };
}

export function setSummaryGroupByAction(
  blockIndex: number,
  variableName: string | null,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_group_by",
      variable_name: variableName ?? "",
    },
    reason: "group helper",
    statusMessage: variableName
      ? `已把变量 ${variableName} 写入 by 分组。`
      : "已移除 by 分组，恢复 overall 视图。",
  };
}

export function writeWhereFilterAction(
  blockIndex: number,
  variableName: string,
  value: string,
): WorkbenchDslActionPlan | null {
  if (!variableName || !value) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "write_where_filter",
      variable_name: variableName,
      value,
    },
    reason: "filter helper",
    statusMessage: `已把变量 ${variableName} 的过滤条件写入 DSL。`,
  };
}

export function setSummaryMethodAction(
  blockIndex: number,
  methodName: string,
): WorkbenchDslActionPlan | null {
  if (!methodName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_summary_method",
      method_name: methodName,
    },
    reason: "method helper",
    statusMessage: `已把统计方法写入 DSL: method ${methodName}`,
  };
}

export function setSummaryCompareAction(
  blockIndex: number,
  enabled: boolean,
  methodName: string,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_compare",
      enabled,
      method_name: methodName,
    },
    reason: "summary compare helper",
    statusMessage: enabled
      ? `已把简单比较写回 DSL: compare${methodName && methodName !== "auto" ? ` method=${methodName}` : ""}`
      : "已从 DSL 移除 compare 语句。",
  };
}

export function setSummaryCompareResultColumnsAction(
  blockIndex: number,
  columnNames: string[],
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_compare_result_columns",
      column_names: columnNames,
    },
    reason: "summary compare columns helper",
    statusMessage:
      columnNames.length > 0
        ? `已把 comparison 结果列顺序写回 DSL: ${columnNames.join(", ")}`
        : "已清空 comparison 结果列配置。",
  };
}

export function setSummaryComparePolicyAction(
  blockIndex: number,
  variableKind: "continuous" | "categorical",
  policyName: string,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_compare_policy",
      variable_kind: variableKind,
      policy_name: policyName,
    },
    reason: "summary compare policy helper",
    statusMessage: `已把 ${variableKind} comparison policy 写回 DSL: ${policyName}`,
  };
}

export function setSummaryCompareSettingAction(
  blockIndex: number,
  settingName: string,
  settingValue: string,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_compare_setting",
      setting_name: settingName,
      setting_value: settingValue,
    },
    reason: "summary compare setting helper",
    statusMessage: `已把 comparison 规则参数写回 DSL: ${settingName} ${settingValue}`,
  };
}

export function setSummaryReportItemsAction(
  blockIndex: number,
  reportItems: string[],
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_report_items",
      report_items: reportItems,
    },
    reason: "report helper",
    statusMessage:
      reportItems.length > 0
        ? `已把报告项写入 DSL: report ${reportItems.join(", ")}`
        : "已从 DSL 移除 report 语句，恢复方法默认报告项。",
  };
}

export function setSummaryAdjustVariablesAction(
  blockIndex: number,
  variableNames: string[],
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_summary_adjust_variables",
      variable_names: variableNames,
    },
    reason: "adjust helper",
    statusMessage:
      variableNames.length > 0
        ? `已把协变量写入 DSL: adjust ${variableNames.join(", ")}`
        : "已从 DSL 移除 adjust 语句。",
  };
}

export function setContrastResponseVariableAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_response_variable",
      variable_name: variableName,
    },
    reason: "contrast response helper",
    statusMessage: `已把变量 ${variableName} 写入 contrast 主句的 response。`,
  };
}

export function setContrastGroupByAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_group_by",
      variable_name: variableName,
    },
    reason: "contrast group helper",
    statusMessage: `已把变量 ${variableName} 写入 contrast 主句的 by 分组。`,
  };
}

export function setContrastSubjectVariableAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_subject_variable",
      variable_name: variableName,
    },
    reason: "contrast subject helper",
    statusMessage: `已把配对受试者变量写入 DSL: subject ${variableName}`,
  };
}

export function setContrastSuccessLevelAction(
  blockIndex: number,
  successLevel: string,
): WorkbenchDslActionPlan | null {
  if (!successLevel) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_success_level",
      success_level: successLevel,
    },
    reason: "contrast success helper",
    statusMessage: `已把二分类成功水平写入 DSL: success level "${successLevel}"`,
  };
}

export function setContrastCompareStrategyAction(
  blockIndex: number,
  strategy: string,
  referenceLevel?: string | null,
): WorkbenchDslActionPlan | null {
  if (!strategy) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_compare_strategy",
      strategy,
      reference_level: referenceLevel ?? null,
    },
    reason: "contrast compare strategy helper",
    statusMessage: `已把比较策略写入 DSL: compare ${strategy}`,
  };
}

export function setContrastCompareReferenceAction(
  blockIndex: number,
  referenceLevel: string,
  comparatorLevels: string[],
): WorkbenchDslActionPlan | null {
  if (!referenceLevel || comparatorLevels.length === 0) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_compare_reference",
      reference_level: referenceLevel,
      comparator_levels: comparatorLevels,
    },
    reason: "contrast compare members helper",
    statusMessage: `已把 reference/comparators 写入 DSL: ${referenceLevel} vs ${comparatorLevels.join(", ")}`,
  };
}

export function setContrastEffectTypeAction(
  blockIndex: number,
  effectType: string,
): WorkbenchDslActionPlan | null {
  if (!effectType || effectType === "difference" || effectType === "change_difference") {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_effect_type",
      effect_type: effectType,
    },
    reason: "contrast effect helper",
    statusMessage: `已把 effect 写入 DSL: effect ${effectType}`,
  };
}

export function setContrastDecisionAction(
  blockIndex: number,
  family: string,
  direction?: string | null,
  margin?: string | null,
  marginLower?: string | null,
  marginUpper?: string | null,
): WorkbenchDslActionPlan | null {
  if (!family) {
    return null;
  }

  const statusMessage =
    family === "equivalence"
      ? margin
        ? `已把 decision 写入 DSL: equivalence ${margin}`
        : `已把 decision 写入 DSL: equivalence lower ${marginLower ?? ""} upper ${marginUpper ?? ""}`.trim()
      : direction && margin
        ? `已把 decision 写入 DSL: ${family} ${direction} ${margin}`
        : `已把 decision 写入 DSL: ${family}`;

  return {
    blockIndex,
    action: {
      kind: "set_contrast_decision",
      family,
      direction,
      margin,
      margin_lower: marginLower,
      margin_upper: marginUpper,
    },
    reason: "contrast decision helper",
    statusMessage,
  };
}

export function setContrastAlphaAction(
  blockIndex: number,
  alpha: string,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_contrast_alpha",
      alpha,
    },
    reason: "contrast alpha helper",
    statusMessage: alpha ? `已把 alpha 写入 DSL: alpha ${alpha}` : "已从 DSL 移除 alpha 语句。",
  };
}

export function setContrastSidednessAction(
  blockIndex: number,
  sidedness: string,
): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "set_contrast_sidedness",
      sidedness,
    },
    reason: "contrast sidedness helper",
    statusMessage: sidedness
      ? `已把 sidedness 写入 DSL: sidedness ${sidedness}`
      : "已从 DSL 移除 sidedness 语句。",
  };
}

export function setContrastPairedVariableAction(
  blockIndex: number,
  variableName: string,
): WorkbenchDslActionPlan | null {
  if (!variableName) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_paired_variable",
      variable_name: variableName,
    },
    reason: "contrast paired helper",
    statusMessage: `已把配对维度写入 DSL: paired ${variableName}`,
  };
}

export function setContrastPairedStrategyAction(
  blockIndex: number,
  strategy: string,
  referenceLevel?: string | null,
): WorkbenchDslActionPlan | null {
  if (!strategy) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_paired_strategy",
      strategy,
      reference_level: referenceLevel ?? null,
    },
    reason: "contrast paired strategy helper",
    statusMessage:
      strategy === "all_vs_control" && referenceLevel
        ? `已把配对策略写入 DSL: paired ${strategy} reference "${referenceLevel}"`
        : `已把配对策略写入 DSL: paired ${strategy}`,
  };
}

export function setContrastPairedReferenceAction(
  blockIndex: number,
  referenceLevel: string,
  comparatorLevels: string[],
): WorkbenchDslActionPlan | null {
  if (!referenceLevel || comparatorLevels.length === 0) {
    return null;
  }

  return {
    blockIndex,
    action: {
      kind: "set_contrast_paired_reference",
      reference_level: referenceLevel,
      comparator_levels: comparatorLevels,
    },
    reason: "contrast paired reference helper",
    statusMessage: `已把配对比较写回 DSL: paired reference "${referenceLevel}" vs ${comparatorLevels
      .map((level) => `"${level}"`)
      .join(", ")}`,
  };
}

export function removeContrastPairedAction(blockIndex: number): WorkbenchDslActionPlan {
  return {
    blockIndex,
    action: {
      kind: "remove_contrast_paired",
    },
    reason: "contrast paired helper",
    statusMessage: "已从 DSL 移除 paired 组内纵向比较。",
  };
}
