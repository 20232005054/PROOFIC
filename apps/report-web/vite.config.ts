import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  build: {
    // 前端预览会同时拉起编辑器和 WASM glue code；按运行时边界拆 vendor，避免主入口块被第三方库体积主导。
    chunkSizeWarningLimit: 1000,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes("/node_modules/")) {
            return;
          }

          if (id.includes("/react/") || id.includes("/react-dom/") || id.includes("/scheduler/")) {
            return "vendor-react";
          }

          if (
            id.includes("/@codemirror/view/") ||
            id.includes("/@codemirror/state/") ||
            id.includes("/style-mod/") ||
            id.includes("/w3c-keyname/") ||
            id.includes("/crelt/") ||
            id.includes("/@marijn/find-cluster-break/")
          ) {
            return "vendor-codemirror-view";
          }

          if (
            id.includes("/@codemirror/language/") ||
            id.includes("/@codemirror/commands/") ||
            id.includes("/@codemirror/autocomplete/") ||
            id.includes("/@codemirror/lang-") ||
            id.includes("/@lezer/")
          ) {
            return "vendor-codemirror-language";
          }
        },
      },
    },
  },
});
