import { nativeImport, wasmRuntimeUrl } from "../nativeImport";
import { wasmAssetUrls } from "../wasmAssets";

type ReportWasmModule = {
  default?: (options?: { module_or_path: string }) => Promise<unknown>;
  compile_report_json(requestJson: string): string;
  version(): string;
};

let cached: { moduleUrl: string; module: Promise<ReportWasmModule> } | null = null;

export function loadReportEngine() {
  const runtimeUrl = wasmRuntimeUrl(wasmAssetUrls.report, "report_wasm_bg.wasm");
  if (!cached || cached.moduleUrl !== runtimeUrl.moduleUrl) {
    cached = {
      moduleUrl: runtimeUrl.moduleUrl,
      module: nativeImport<ReportWasmModule>(runtimeUrl.moduleUrl).then(async (engine) => {
        await engine.default?.({ module_or_path: runtimeUrl.wasmUrl });
        return engine;
      }),
    };
  }
  return cached.module;
}
