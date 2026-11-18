import { defineConfig } from "@playwright/test";

// README screenshots (docs/screenshots/): `npm run readme:shots` after `npm run e2e:build`
// (Windows) or `npm run e2e:build:bridge` (macOS, Linux; headless, nothing on screen).
export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.ts",
  outputDir: "../../target/readme-results",
  workers: 1,
  retries: 0,
  timeout: 300_000,
  reporter: "list",
});
