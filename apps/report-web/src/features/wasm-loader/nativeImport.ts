// Vite 不允许源码直接 import public/ 下的文件。
// wasm-pack 产物当前作为静态 smoke artifact 放在 public/wasm，
// 因此这里显式使用浏览器原生 dynamic import，避免被 Vite transform。
const importModule = new Function("url", "return import(url)") as <T>(url: string) => Promise<T>;

export function nativeImport<T>(url: string) {
  return importModule<T>(url);
}

export function wasmRuntimeUrl(jsUrl: string, wasmFileName?: string) {
  const moduleUrl = withDevCacheBust(jsUrl);
  return {
    moduleUrl,
    wasmUrl: siblingWasmUrl(moduleUrl, wasmFileName),
  };
}

function withDevCacheBust(url: string) {
  if (!isViteDev()) {
    return url;
  }

  const separator = url.includes("?") ? "&" : "?";
  return `${url}${separator}dev=${Date.now()}`;
}

function siblingWasmUrl(moduleUrl: string, wasmFileName?: string) {
  const [path, query = ""] = moduleUrl.split("?");
  const fileName = wasmFileName ?? path.split("/").pop()?.replace(/\.js$/, "_bg.wasm");
  const basePath = path.slice(0, path.lastIndexOf("/") + 1);
  return `${basePath}${fileName}${query ? `?${query}` : ""}`;
}

function isViteDev() {
  return (
    (import.meta as unknown as { env?: { DEV?: boolean } }).env?.DEV === true
  );
}
