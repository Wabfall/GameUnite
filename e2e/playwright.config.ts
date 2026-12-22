import { defineConfig } from "@playwright/test";

// Each test starts its own gameunite.exe on its own test library and DevTools port.
export default defineConfig({
  testDir: "./tests",
  outputDir: "../target/e2e-results",
  timeout: 60_000,
  // The whole run, so that a hung test cannot hold a Windows runner for hours.
  // On CI the Windows suite is split into parts, one runner each (`--shard`, ci.yml).
  globalTimeout: process.env.CI ? 16 * 60_000 : undefined,
  // When the app does not start at all, every test fails the same way: stop early.
  maxFailures: process.env.CI ? 6 : 0,
  expect: { timeout: 8_000 },
  fullyParallel: true,
  workers: process.env.CI ? 2 : 3,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [["list"], ["html", { outputFolder: "../target/e2e-report", open: "never" }]] : "list",
  use: { trace: "retain-on-failure" },
});
