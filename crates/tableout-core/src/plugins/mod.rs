//! TableOut plugin 绑定层。
//!
//! 这里先只放轻量 manifest。重型统计 executor 应通过独立 wasm/native/server
//! package 按需加载，不要默认编入 `tableout-core`。

use report_shared::{
    manifest_only_loading, ExecutionLocation, ExecutionNode, ExecutionPlan, ExecutionScope,
    LoadingHint, PluginFamily, PluginManifest, PluginRuntimeKind,
};

pub fn builtin_manifests() -> Vec<PluginManifest> {
    vec![
        builtin_manifest("table.listing", PluginFamily::Custom),
        manifest(
            "binary.risk_difference",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "binary.risk_ratio",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "binary.odds_ratio",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "binary.fisher_exact",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "binary.chi_square",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "binary.chi_square_yates",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "summary_simple_comparison",
            PluginFamily::Summary,
            "tableout-plugin-summary",
        ),
        manifest("summary.mean", PluginFamily::Summary, "stats-summary"),
        manifest("summary.mean_se", PluginFamily::Summary, "stats-summary"),
        manifest("summary.mean_ci", PluginFamily::Summary, "stats-summary"),
        manifest(
            "summary.median_q1q3",
            PluginFamily::Summary,
            "stats-summary",
        ),
        manifest("summary.count", PluginFamily::Summary, "stats-summary"),
        manifest("summary.baseline", PluginFamily::Summary, "stats-summary"),
        manifest("summary.compare", PluginFamily::Summary, "stats-summary"),
        manifest("lm.fit", PluginFamily::Regression, "stats-linear-models"),
        manifest(
            "logistic.fit",
            PluginFamily::Regression,
            "stats-linear-models",
        ),
        manifest(
            "ancova",
            PluginFamily::Comparison,
            "tableout-plugin-regression",
        ),
        manifest(
            "anova",
            PluginFamily::Comparison,
            "tableout-plugin-regression",
        ),
        manifest(
            "cox_regression",
            PluginFamily::Survival,
            "tableout-plugin-survival",
        ),
        manifest("survival.km", PluginFamily::Survival, "stats-survival"),
        manifest("survival.logrank", PluginFamily::Survival, "stats-survival"),
        manifest("cox_ph.fit", PluginFamily::Survival, "stats-survival"),
        manifest(
            "survival.rmst_contrast",
            PluginFamily::Survival,
            "stats-survival",
        ),
        manifest(
            "rmst.regression.fit",
            PluginFamily::Survival,
            "stats-survival",
        ),
        manifest(
            "mmrm.fit",
            PluginFamily::MixedEffects,
            "stats-mixed-effects",
        ),
        manifest(
            "ttest.one_sample",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "ttest.independent",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "ttest.welch",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "ttest.paired",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
        manifest(
            "wilcoxon.signed_rank",
            PluginFamily::Comparison,
            "stats-hypothesis-tests",
        ),
    ]
}

pub fn resolve_method_key(method: &str) -> Option<String> {
    let key = match method.trim() {
        "summary_simple_comparison" => "summary_simple_comparison",
        "summary.mean" => "summary.mean",
        "summary.mean_se" => "summary.mean_se",
        "summary.mean_ci" => "summary.mean_ci",
        "summary.median_q1q3" => "summary.median_q1q3",
        "summary.count" => "summary.count",
        "summary.baseline" => "summary.baseline",
        "summary.compare" => "summary.compare",
        "table.listing" => "table.listing",
        "binary.risk_difference" | "risk_difference" | "score" => "binary.risk_difference",
        "binary.risk_ratio" | "risk_ratio" => "binary.risk_ratio",
        "binary.odds_ratio" | "odds_ratio" => "binary.odds_ratio",
        "binary.fisher_exact" | "fisher" | "exact" => "binary.fisher_exact",
        "binary.chi_square" | "chi_square" => "binary.chi_square",
        "binary.chi_square_yates" | "chi_square_yates" | "yates" => "binary.chi_square_yates",
        "lm.fit" => "lm.fit",
        "logistic.fit" => "logistic.fit",
        "ancova" => "ancova",
        "anova" => "anova",
        "cox_regression" => "cox_regression",
        "survival.km" => "survival.km",
        "survival.logrank" => "survival.logrank",
        "cox_ph.fit" => "cox_ph.fit",
        "survival.rmst_contrast" => "survival.rmst_contrast",
        "rmst.regression.fit" => "rmst.regression.fit",
        "mixed_effects" => "mmrm.fit",
        "mmrm.fit" => "mmrm.fit",
        "ttest.one_sample" => "ttest.one_sample",
        "ttest.independent" => "ttest.independent",
        "ttest.welch" => "ttest.welch",
        "ttest.paired" => "ttest.paired",
        "wilcoxon.signed_rank" | "wilcoxon" | "signed_rank" => "wilcoxon.signed_rank",
        _ => return None,
    };

    Some(key.to_string())
}

pub fn execution_plan_for_methods(methods: &[String]) -> ExecutionPlan {
    let manifests = builtin_manifests();
    let mut nodes = Vec::new();

    for method in methods {
        let manifest = manifests.iter().find(|manifest| manifest.key == *method);
        nodes.push(ExecutionNode {
            node_id: format!("table:{method}"),
            method_key: method.clone(),
            scope: ExecutionScope::Table,
            loading: manifest
                .map(|manifest| manifest.loading.clone())
                .unwrap_or_else(manifest_only_loading),
            input_roles: manifest
                .map(|manifest| manifest.input_roles.clone())
                .unwrap_or_default(),
            output_fields: manifest
                .map(|manifest| manifest.output_fields.clone())
                .unwrap_or_default(),
            result_contract: None,
        });
    }

    ExecutionPlan { nodes }
}

pub fn loading_for_method(method: &str) -> Option<LoadingHint> {
    builtin_manifests()
        .into_iter()
        .find(|manifest| manifest.key == method)
        .map(|manifest| manifest.loading)
}

fn builtin_manifest(key: &str, family: PluginFamily) -> PluginManifest {
    PluginManifest {
        key: key.to_string(),
        family,
        version: "0.1.0".to_string(),
        input_roles: Vec::new(),
        output_fields: Vec::new(),
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::Builtin,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: None,
            export_name: Some("execute_method_json".to_string()),
        },
    }
}

fn manifest(key: &str, family: PluginFamily, package: &str) -> PluginManifest {
    let export_name = if package == "stats-hypothesis-tests"
        || package == "stats-summary"
        || package == "stats-linear-models"
        || package == "stats-mixed-effects"
        || package == "stats-survival"
    {
        "execute_method_json"
    } else {
        "execute"
    };

    PluginManifest {
        key: key.to_string(),
        family,
        version: "0.1.0".to_string(),
        input_roles: Vec::new(),
        output_fields: Vec::new(),
        loading: LoadingHint {
            runtime_kind: PluginRuntimeKind::WasmPackage,
            preferred_location: ExecutionLocation::BrowserWasm,
            package: Some(package.to_string()),
            export_name: Some(export_name.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_canonical_method_keys() {
        assert_eq!(
            resolve_method_key("ttest.paired").as_deref(),
            Some("ttest.paired")
        );
        assert_eq!(resolve_method_key("paired t-test"), None);
        assert_eq!(resolve_method_key("welch_t_test"), None);
    }

    #[test]
    fn stats_mixed_effects_uses_method_json_export() {
        let loading = loading_for_method("mmrm.fit").expect("mmrm.fit loading hint");

        assert_eq!(loading.package.as_deref(), Some("stats-mixed-effects"));
        assert_eq!(loading.export_name.as_deref(), Some("execute_method_json"));
    }
}
