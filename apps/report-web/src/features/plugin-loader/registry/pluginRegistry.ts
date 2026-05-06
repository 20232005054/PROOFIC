export type PluginLoadingHint = {
  pluginKey: string;
  packageName: string;
  exportName: string;
};

const loadingHints: Record<string, PluginLoadingHint> = {
  "summary.mean": {
    pluginKey: "summary.mean",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.mean_se": {
    pluginKey: "summary.mean_se",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.mean_ci": {
    pluginKey: "summary.mean_ci",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.median_q1q3": {
    pluginKey: "summary.median_q1q3",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.count": {
    pluginKey: "summary.count",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.baseline": {
    pluginKey: "summary.baseline",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "summary.compare": {
    pluginKey: "summary.compare",
    packageName: "stats-summary",
    exportName: "execute_method_json",
  },
  "lm.fit": {
    pluginKey: "lm.fit",
    packageName: "stats-linear-models",
    exportName: "execute_method_json",
  },
  "logistic.fit": {
    pluginKey: "logistic.fit",
    packageName: "stats-linear-models",
    exportName: "execute_method_json",
  },
  "survival.km": {
    pluginKey: "survival.km",
    packageName: "stats-survival",
    exportName: "execute_method_json",
  },
  "survival.logrank": {
    pluginKey: "survival.logrank",
    packageName: "stats-survival",
    exportName: "execute_method_json",
  },
  "cox_ph.fit": {
    pluginKey: "cox_ph.fit",
    packageName: "stats-survival",
    exportName: "execute_method_json",
  },
  "survival.rmst_contrast": {
    pluginKey: "survival.rmst_contrast",
    packageName: "stats-survival",
    exportName: "execute_method_json",
  },
  "rmst.regression.fit": {
    pluginKey: "rmst.regression.fit",
    packageName: "stats-survival",
    exportName: "execute_method_json",
  },
  "ttest.one_sample": {
    pluginKey: "ttest.one_sample",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "ttest.independent": {
    pluginKey: "ttest.independent",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "ttest.welch": {
    pluginKey: "ttest.welch",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "ttest.paired": {
    pluginKey: "ttest.paired",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "wilcoxon.signed_rank": {
    pluginKey: "wilcoxon.signed_rank",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.risk_difference": {
    pluginKey: "binary.risk_difference",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.risk_ratio": {
    pluginKey: "binary.risk_ratio",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.odds_ratio": {
    pluginKey: "binary.odds_ratio",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.fisher_exact": {
    pluginKey: "binary.fisher_exact",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.chi_square": {
    pluginKey: "binary.chi_square",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  "binary.chi_square_yates": {
    pluginKey: "binary.chi_square_yates",
    packageName: "stats-hypothesis-tests",
    exportName: "execute_method_json",
  },
  summary_simple_comparison: {
    pluginKey: "summary_simple_comparison",
    packageName: "tableout-plugin-summary",
    exportName: "execute",
  },
  ancova: {
    pluginKey: "ancova",
    packageName: "tableout-plugin-regression",
    exportName: "execute",
  },
  cox_regression: {
    pluginKey: "cox_regression",
    packageName: "tableout-plugin-survival",
    exportName: "execute",
  },
  "mmrm.fit": {
    pluginKey: "mmrm.fit",
    packageName: "stats-mixed-effects",
    exportName: "execute_method_json",
  },
  mixed_effects: {
    pluginKey: "mmrm.fit",
    packageName: "stats-mixed-effects",
    exportName: "execute_method_json",
  },
};

export function resolvePluginLoadingHint(pluginKey: string) {
  return loadingHints[pluginKey] ?? null;
}
