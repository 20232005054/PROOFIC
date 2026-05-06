import { nativeImport, wasmRuntimeUrl } from "../nativeImport";
import { wasmAssetUrls } from "../wasmAssets";

type TableOutWasmModule = {
  default?: (options?: { module_or_path: string }) => Promise<unknown>;
  bind_table_json(requestJson: string): string;
  compile_table_json(requestJson: string): string;
  metric_format_registry_json(): string;
  pattern_registry_json(): string;
  plugin_manifest_json(): string;
  version(): string;
};

let cached: { moduleUrl: string; module: Promise<TableOutWasmModule> } | null = null;

export function loadTableOutEngine() {
  const runtimeUrl = wasmRuntimeUrl(wasmAssetUrls.tableout, "tableout_wasm_bg.wasm");
  if (!cached || cached.moduleUrl !== runtimeUrl.moduleUrl) {
    cached = {
      moduleUrl: runtimeUrl.moduleUrl,
      module: nativeImport<TableOutWasmModule>(runtimeUrl.moduleUrl).then(async (engine) => {
        await engine.default?.({ module_or_path: runtimeUrl.wasmUrl });
        return engine;
      }),
    };
  }
  return cached.module;
}
