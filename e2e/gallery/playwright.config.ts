import { defineConfig } from "@playwright/test";

// Pictures of every screen on every device (`npm run gallery`, after `npm run e2e:build:bridge`;
// macOS and Linux, headless). One core serves every device, one after the other.
export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.ts",
  outputDir: "../../target/gallery-results",
  workers: 1,
  retries: 0,
  timeout: 20 * 60_000,
  reporter: "list",
});
