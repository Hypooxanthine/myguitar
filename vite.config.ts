import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

// The UI lives in ui/; Tauri serves the dev server, then embeds ui/dist.
export default defineConfig({
  root: here("ui"),
  plugins: [svelte({ configFile: here("svelte.config.js") }), svelteTesting()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { outDir: "dist", emptyOutDir: true, target: "es2022" },
  test: {
    environment: "jsdom",
    setupFiles: [here("ui/src/test-setup.ts")],
    include: ["src/**/*.test.ts"],
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,svelte}"],
      // Startup and desktop glue, like crates/app/src/main.rs.
      exclude: [
        "src/main.ts",
        "src/platform.ts",
        "src/**/*.test.ts",
        "src/test-setup.ts",
      ],
      thresholds: { lines: 90 },
      reportsDirectory: here("coverage"),
    },
  },
});
