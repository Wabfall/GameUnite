// node --test 'scripts/*.test.mjs'   (npm run test:scripts)
import assert from "node:assert/strict";
import { test } from "node:test";

import { parseArgs } from "./android-first-start.mjs";
import { checksState, releaseNotes, versionProblems } from "./release-ready.mjs";
import { jobsWithoutRunner } from "./rerun-no-runner.mjs";

const changelog = "# Changelog\n\n## Unreleased\n\n## 0.5.0-rc.5 (release candidate, 23 December 2026)\n";

test("the tag, the version and the changelog agree", () => {
  assert.deepEqual(versionProblems({ tag: "v0.5.0-rc.5", version: "0.5.0-rc.5", changelog }), []);
  assert.equal(versionProblems({ tag: "v0.5.0-rc.6", version: "0.5.0-rc.5", changelog }).length, 1);
  // The section of another version that starts the same is not enough.
  assert.equal(versionProblems({ tag: "v0.5.0", version: "0.5.0", changelog }).length, 1);
});

test("a required check passed, failed or is still to come", () => {
  const run = (name, conclusion, status = "completed") => ({ name, conclusion, status });
  const required = ["lint", "build", "check-unix (macos-latest)"];
  const passed = required.map((n) => run(n, "success"));
  assert.deepEqual(checksState(required, passed), { failed: [], waiting: [] });
  assert.deepEqual(checksState(required, [passed[0], run("build", "failure"), run(required[2], null, "queued")]), {
    failed: ["build"],
    waiting: [required[2]],
  });
  // No machine for it yet: it will run again. One that never reported is waited for too.
  assert.deepEqual(checksState(required, [passed[0], run(required[2], "cancelled")]), {
    failed: [],
    waiting: ["build", required[2]],
  });
  // A skipped required check checked nothing.
  assert.deepEqual(checksState(["build"], [run("build", "skipped")]).failed, ["build"]);
});

test("only jobs that never got a machine are run again", () => {
  const ok = { name: "windows", conclusion: "success", steps: [{}] };
  const noMac = { name: "macos", conclusion: "cancelled", steps: [] };
  const after = { name: "publish", conclusion: "skipped", steps: [] };
  const broken = { name: "linux-appimage", conclusion: "failure", steps: [{}] };
  const messages = (j) => (j === noMac ? ["The job was not acquired by Runner of type hosted even after multiple attempts"] : []);
  assert.deepEqual(jobsWithoutRunner([ok, noMac, after], messages), [noMac]);
  assert.deepEqual(jobsWithoutRunner([ok, noMac, broken], messages), [], "a real failure stays visible");
  // Cancelled by hand, or by a newer push.
  assert.deepEqual(jobsWithoutRunner([ok, noMac], () => []), []);
});

test("the Android check only runs on an emulator: it erases the app's data", () => {
  assert.equal(parseArgs(["a.apk"]).serial, "emulator-5554");
  assert.throws(() => parseArgs(["a.apk", "--serial", "ABC123"]), /not an emulator/);
  assert.throws(() => parseArgs([]), /usage/);
});

test("the release notes are the version's own section of the changelog", () => {
  const changelog = "# Changelog\n\n## 0.6.0 (31 December 2026)\n\n### Added\n\n- One.\n\n## 0.5.0-rc.12\n\n- Two.\n";
  assert.match(releaseNotes({ version: "0.6.0", changelog }), /^### Added\n\n- One\.\n\nEverything that changed: /);
  assert.match(releaseNotes({ version: "0.5.0-rc.12", changelog }), /^- Two\.\n\nEverything/);
});
