import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Port 1430 keeps the dev server clear of franziska-studio's 1420.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1430,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  // The capture window is a page of its own, so that it stays small.
  build: { rolldownOptions: { input: ["index.html", "capture.html"] } },
  test: { environment: "node", include: ["src/**/*.test.{ts,tsx}"], setupFiles: ["src/testing.ts"] },
});
