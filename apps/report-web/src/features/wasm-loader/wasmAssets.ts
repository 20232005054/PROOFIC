const WASM_CACHE_KEY = "figure-bland-altman-v1-20260506";

const wasmAssetPaths = {
  report: "/wasm/report-wasm/report_wasm.js",
  tableout: "/wasm/tableout-wasm/tableout_wasm.js",
  figureout: "/wasm/figureout-wasm/figureout_wasm.js",
  statsHypothesisTests: "/wasm/stats-hypothesis-tests/stats_hypothesis_tests_wasm.js",
  statsSummary: "/wasm/stats-summary/stats_summary_wasm.js",
  statsLinearModels: "/wasm/stats-linear-models/stats_linear_models_wasm.js",
  statsMixedEffects: "/wasm/stats-mixed-effects/stats_mixed_effects_wasm.js",
  statsSurvival: "/wasm/stats-survival/stats_survival_wasm.js",
} as const;

export const wasmAssetUrls = Object.fromEntries(
  Object.entries(wasmAssetPaths).map(([key, path]) => [key, withWasmCacheKey(path)]),
) as Record<keyof typeof wasmAssetPaths, string>;

export const browserWasmExecutorUrls: Record<string, string> = {
  "stats-hypothesis-tests": wasmAssetUrls.statsHypothesisTests,
  "stats-summary": wasmAssetUrls.statsSummary,
  "stats-linear-models": wasmAssetUrls.statsLinearModels,
  "stats-mixed-effects": wasmAssetUrls.statsMixedEffects,
  "stats-survival": wasmAssetUrls.statsSurvival,
};

function withWasmCacheKey(path: string) {
  return `${path}?v=${WASM_CACHE_KEY}`;
}
