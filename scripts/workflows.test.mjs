// The workflows run other people's code with this repository's rights: each action is a commit, not
// a tag its owner can move, and says its version for the reader and for Dependabot.

import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const DIR = join(import.meta.dirname, "..", ".github", "workflows");
const workflows = readdirSync(DIR)
  .filter((f) => f.endsWith(".yml"))
  .map((f) => ({ file: f, text: readFileSync(join(DIR, f), "utf8") }));

test("every action is a commit, with its version beside it", () => {
  for (const { file, text } of workflows) {
    for (const [line] of text.matchAll(/^.*\buses:.*$/gm)) {
      if (/uses: \.\/\.github\/workflows\//.test(line)) continue; // one of ours, at this commit
      assert.match(line, /uses: [\w./-]+@[0-9a-f]{40} # (v\d+\.\d+\.\d+|master)$/, `${file}: ${line.trim()}`);
    }
  }
});

test("every workflow says what it may do", () => {
  for (const { file, text } of workflows) assert.match(text, /^permissions:$/m, file);
});
