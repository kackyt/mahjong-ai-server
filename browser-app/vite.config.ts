import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  worker: { format: "es" },
  server: { fs: { allow: [".", fileURLToPath(new URL("../mahjong_wasm/pkg", import.meta.url))] } },
});
