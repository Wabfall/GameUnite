// The measure of `npm run coverage` counts the program's lines, not those of its tests.

import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "node:test";
import { countRust, testLines } from "./coverage.mjs";

const SOURCE = `fn run() {
    work();
}

#[cfg(test)]
use std::fs;

#[cfg(test)]
mod tests {
    #[test]
    fn runs() {
        super::run();
    }
}

fn after() {}
`;

test("the lines of the tests are known", () => {
  assert.deepEqual([...testLines(SOURCE)], [5, 6, 8, 9, 10, 11, 12, 13, 14]);
});

test("they are not counted, and each crate has its own total", () => {
  const file = (name, lines) => `SF:${join(import.meta.dirname, "..", name)}\n${lines}\nLF:9\nend_of_record\n`;
  const lcov =
    file("crates/gu-core/src/a.rs", "DA:1,3\nDA:2,0\nDA:11,1\nDA:12,1\nDA:16,0") + file("src-tauri/src/lib.rs", "DA:1,1");
  const { count, covered, parts } = countRust(lcov, () => SOURCE);
  assert.deepEqual({ count, covered }, { count: 4, covered: 2 });
  assert.deepEqual(parts, [
    ["crates/gu-core", { count: 3, covered: 1 }],
    ["src-tauri", { count: 1, covered: 1 }],
  ]);
});
