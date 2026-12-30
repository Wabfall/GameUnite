/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { scaleWithTheScreen } from "./px-to-rem.ts";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  css: { postcss: { plugins: [scaleWithTheScreen()] } },
  server: { port: 5173, strictPort: true },
  // Styles also for WebKit (macOS, Linux): with Chromium alone the minifier kept only one of
  // `backdrop-filter` and its `-webkit-` name. See also src/lib/blur.test.ts.
  build: { target: "chrome120", cssTarget: ["chrome120", "safari16"], outDir: "dist", emptyOutDir: true },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    // Tests read the styles (contrast, blur): without this, every CSS file they import is empty.
    css: true,
    setupFiles: ["src/lib/i18n/all-languages.test-setup.ts"],
    // The logic; the views are tested by the end-to-end tests, which this does not count.
    coverage: {
      include: ["src/lib/**/*.ts"],
      exclude: ["src/lib/bindings/**", "**/*.test.ts", "**/*.test-setup.ts"],
      reporter: ["text-summary", "json-summary"],
      reportsDirectory: "../target/coverage-ui",
    },
  },
});
