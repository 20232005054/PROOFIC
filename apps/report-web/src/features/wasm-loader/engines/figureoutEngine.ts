import { nativeImport, wasmRuntimeUrl } from "../nativeImport";
import { wasmAssetUrls } from "../wasmAssets";

type FigureOutWasmModule = {
  default?: (options?: { module_or_path: string }) => Promise<unknown>;
  bind_figure_json(requestJson: string): string;
  compile_figure_json(requestJson: string): string;
  pattern_registry_json(): string;
  render_figure_svg_json(requestJson: string): string;
  version(): string;
};

let cached: { moduleUrl: string; module: Promise<FigureOutWasmModule> } | null = null;

export function loadFigureOutEngine() {
  const runtimeUrl = wasmRuntimeUrl(wasmAssetUrls.figureout, "figureout_wasm_bg.wasm");
  if (!cached || cached.moduleUrl !== runtimeUrl.moduleUrl) {
    cached = {
      moduleUrl: runtimeUrl.moduleUrl,
      module: nativeImport<FigureOutWasmModule>(runtimeUrl.moduleUrl).then(async (engine) => {
        await engine.default?.({ module_or_path: runtimeUrl.wasmUrl });
        return engine;
      }),
    };
  }
  return cached.module;
}
