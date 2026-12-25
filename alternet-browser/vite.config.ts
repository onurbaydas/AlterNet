import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

export default defineConfig(({ mode }) => ({
  plugins: [react()],

  // `--mode demo` builds the browser demo for static hosting under /AlterNet/.
  base: mode === "demo" ? "/AlterNet/" : "/",
  build: {
    outDir: mode === "demo" ? "dist-demo" : "dist",
    // Fonts and images stay files: the app's content security policy has no data: fonts.
    assetsInlineLimit: 0,
  },

  // Keep Rust errors visible in `tauri dev`.
  clearScreen: false,
  server: {
    port: 1430,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1431 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
}));
