import { browser } from "$app/environment";
import type {
  ApplyAuthoringMutationRequest,
  ApplyAuthoringMutationCompileRequest,
  ApplyAuthoringMutationCompileResponse,
  ApplyAuthoringMutationResponse,
  CompileDslRequest,
  CompileDslResponse,
  PluginCapabilityDescriptor,
  ProfileDatasetCommand,
  ProfileDatasetResult,
  RenderHtmlRequest,
  RenderHtmlResponse,
} from "../types";

type WasmModule = {
  default: (input?: RequestInfo | URL | Response | BufferSource | WebAssembly.Module) => Promise<unknown>;
  compile_dsl: (requestJson: string) => string;
  apply_authoring_mutation: (requestJson: string) => string;
  apply_authoring_mutation_and_compile: (requestJson: string) => string;
  describe_plugin_capability: (methodName: string) => string;
  profile_dataset: (requestJson: string) => string;
  render_html: (requestJson: string) => string;
};

let wasmModulePromise: Promise<WasmModule> | null = null;

async function loadWasmModule(): Promise<WasmModule> {
  if (!browser) {
    throw new Error("wasmClient 只能在浏览器环境调用。");
  }

  if (!wasmModulePromise) {
    const moduleUrl = "/wasm/tableout_wasm.js";
    wasmModulePromise = import(/* @vite-ignore */ moduleUrl) as Promise<WasmModule>;
  }

  const wasmModule = await wasmModulePromise;
  await wasmModule.default("/wasm/tableout_wasm_bg.wasm");
  return wasmModule;
}

export async function profileDataset(
  request: ProfileDatasetCommand,
): Promise<ProfileDatasetResult> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.profile_dataset(JSON.stringify(request));
  const response = JSON.parse(responseJson);

  if (response.error) {
    throw new Error(response.error);
  }

  return response as ProfileDatasetResult;
}

export async function compileDsl(
  request: CompileDslRequest,
): Promise<CompileDslResponse> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.compile_dsl(JSON.stringify(request));
  return JSON.parse(responseJson) as CompileDslResponse;
}

export async function applyAuthoringMutation(
  request: ApplyAuthoringMutationRequest,
): Promise<ApplyAuthoringMutationResponse> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.apply_authoring_mutation(JSON.stringify(request));
  const response = JSON.parse(responseJson);

  if (response.error) {
    throw new Error(response.error);
  }

  return response as ApplyAuthoringMutationResponse;
}

export async function applyAuthoringMutationAndCompile(
  request: ApplyAuthoringMutationCompileRequest,
): Promise<ApplyAuthoringMutationCompileResponse> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.apply_authoring_mutation_and_compile(JSON.stringify(request));
  const response = JSON.parse(responseJson);

  if (response.error) {
    throw new Error(response.error);
  }

  return response as ApplyAuthoringMutationCompileResponse;
}

export async function describePluginCapability(
  methodName: string,
): Promise<PluginCapabilityDescriptor> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.describe_plugin_capability(methodName);
  return JSON.parse(responseJson) as PluginCapabilityDescriptor;
}

export async function renderHtml(
  request: RenderHtmlRequest,
): Promise<RenderHtmlResponse> {
  const wasmModule = await loadWasmModule();
  const responseJson = wasmModule.render_html(JSON.stringify(request));
  const response = JSON.parse(responseJson);

  if (response.error) {
    throw new Error(response.error);
  }

  return response as RenderHtmlResponse;
}
