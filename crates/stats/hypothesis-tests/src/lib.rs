//! Proofic 统计方法包。
//!
//! 这个 crate 不属于 TableOut 或 FigureOut，而是面向 report system 的共享统计
//! executor。长期按“方法族”组织模块，避免每一个统计方法都生成一对 core/wasm
//! crate，导致目录和前端加载策略失控。

pub mod binary;
mod common;
pub mod t_test;

use report_shared::{Diagnostic, PluginManifest, ResultAtomBundle};
use serde::de::DeserializeOwned;

pub const PACKAGE_KEY: &str = "stats-hypothesis-tests";

pub fn manifests() -> Vec<PluginManifest> {
    let mut manifests = t_test::manifests();
    manifests.extend(binary::manifests());
    manifests
}

pub fn execute_method(method_key: &str, request_json: &str) -> ResultAtomBundle {
    match method_key {
        t_test::ONE_SAMPLE_KEY => {
            decode_and_execute(method_key, request_json, t_test::execute_one_sample)
        }
        t_test::INDEPENDENT_KEY => {
            decode_and_execute(method_key, request_json, t_test::execute_independent)
        }
        t_test::WELCH_KEY => decode_and_execute(method_key, request_json, t_test::execute_welch),
        t_test::PAIRED_KEY => decode_and_execute(method_key, request_json, t_test::execute_paired),
        t_test::WILCOXON_SIGNED_RANK_KEY => decode_and_execute(
            method_key,
            request_json,
            t_test::execute_wilcoxon_signed_rank,
        ),
        binary::RISK_DIFFERENCE_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_risk_difference)
        }
        binary::RISK_RATIO_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_risk_ratio)
        }
        binary::ODDS_RATIO_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_odds_ratio)
        }
        binary::FISHER_EXACT_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_fisher_exact)
        }
        binary::CHI_SQUARE_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_chi_square)
        }
        binary::CHI_SQUARE_YATES_KEY => {
            decode_and_execute(method_key, request_json, binary::execute_chi_square_yates)
        }
        _ => ResultAtomBundle {
            plugin_key: method_key.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.method.unsupported",
                format!("不支持的统计方法: {method_key}"),
            )],
        },
    }
}

fn decode_and_execute<T>(
    method_key: &str,
    request_json: &str,
    executor: impl FnOnce(T) -> ResultAtomBundle,
) -> ResultAtomBundle
where
    T: DeserializeOwned,
{
    match serde_json::from_str::<T>(request_json) {
        Ok(request) => executor(request),
        Err(error) => ResultAtomBundle {
            plugin_key: method_key.to_string(),
            atoms: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                "stats.method.invalid_request",
                format!("无法解析统计方法请求 JSON: {error}"),
            )],
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifests_include_t_test_method_family() {
        let keys = manifests()
            .into_iter()
            .map(|manifest| manifest.key)
            .collect::<Vec<_>>();

        assert!(keys.contains(&t_test::ONE_SAMPLE_KEY.to_string()));
        assert!(keys.contains(&t_test::INDEPENDENT_KEY.to_string()));
        assert!(keys.contains(&t_test::WELCH_KEY.to_string()));
        assert!(keys.contains(&t_test::PAIRED_KEY.to_string()));
        assert!(keys.contains(&t_test::WILCOXON_SIGNED_RANK_KEY.to_string()));
        assert!(keys.contains(&binary::RISK_DIFFERENCE_KEY.to_string()));
        assert!(keys.contains(&binary::FISHER_EXACT_KEY.to_string()));
    }

    #[test]
    fn execute_method_routes_one_sample_t_test() {
        let result = execute_method(
            t_test::ONE_SAMPLE_KEY,
            r#"{"values":[2,4,6,8],"mu":0,"ci_level":0.95,"tail":"two_sided"}"#,
        );

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.plugin_key, t_test::ONE_SAMPLE_KEY);
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "p_value"));
    }

    #[test]
    fn execute_method_routes_wilcoxon_signed_rank() {
        let result = execute_method(
            t_test::WILCOXON_SIGNED_RANK_KEY,
            r#"{"before":[10,12,14,9],"after":[8.5,10,11.5,7],"tail":"two_sided"}"#,
        );

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.plugin_key, t_test::WILCOXON_SIGNED_RANK_KEY);
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "p_value"));
    }

    #[test]
    fn execute_method_routes_binary_risk_difference() {
        let result = execute_method(
            binary::RISK_DIFFERENCE_KEY,
            r#"{"reference_success":15,"reference_total":30,"comparator_success":20,"comparator_total":30,"ci_level":0.95}"#,
        );

        assert!(result.diagnostics.is_empty());
        assert_eq!(result.plugin_key, binary::RISK_DIFFERENCE_KEY);
        assert!(result
            .atoms
            .iter()
            .any(|atom| atom.metric_key == "estimate"));
        assert!(result.atoms.iter().any(|atom| atom.metric_key == "ci95"));
    }

    #[test]
    fn execute_method_reports_unsupported_method() {
        let result = execute_method("unknown.method", "{}");

        assert!(result.atoms.is_empty());
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, "stats.method.unsupported");
    }
}
