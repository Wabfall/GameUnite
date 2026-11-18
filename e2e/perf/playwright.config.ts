import { defineConfig } from "@playwright/test";
import { join } from "node:path";

// The bench measures an optimised build: `npm run perf:build` (Windows) or
// `npm run perf:build:bridge` (macOS, Linux). `GU_EXE` points to another one.
process.env.GU_EXE ??= join(
  __dirname,
  "..",
  "..",
  "target",
  "release",
  process.platform === "win32" ? "gameunite.exe" : "gameunite",
);

// Performance bench: one GameUnite at a time, nothing else running beside it.
export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.ts",
  outputDir: "../../target/perf-results",
  workers: 1,
  retries: 0,
  reporter: "list",
});
