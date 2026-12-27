// The documentation leads somewhere: every link between its pages opens a file, and every `#title`
// exists in it. The archive is history: its links are left as they were.
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, normalize, relative } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const pages = [
  ...readdirSync(root).filter((f) => f.endsWith(".md")),
  ...readdirSync(join(root, "docs"), { recursive: true })
    .filter((f) => f.endsWith(".md") && !normalize(f).startsWith(join("archive", "plans")))
    .map((f) => join("docs", f)),
];

/** The anchors GitHub gives to the titles of a page. */
function anchors(text) {
  const seen = new Map();
  return [...text.matchAll(/^#+ (.*)$/gm)].map(([, title]) => {
    const plain = title.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").toLowerCase();
    const anchor = plain.replace(/[^\p{L}\p{N}_\- ]/gu, "").replaceAll(" ", "-");
    const again = seen.get(anchor) ?? 0;
    seen.set(anchor, again + 1);
    return again ? `${anchor}-${again}` : anchor;
  });
}

test("every link of the documentation leads somewhere", () => {
  const broken = [];
  for (const page of pages) {
    const text = readFileSync(join(root, page), "utf8")
      .replace(/```.*?```/gs, "")
      .replace(/`[^`]*`/g, "");
    for (const [, link] of text.matchAll(/\]\(([^)\s]+)\)/g)) {
      if (/^[a-z]+:/.test(link)) continue;
      const [path, anchor] = link.split("#");
      const target = path ? join(root, dirname(page), path) : join(root, page);
      const name = relative(root, target);
      if (!existsSync(target)) broken.push(`${page}: ${link} (${name} does not exist)`);
      else if (anchor && target.endsWith(".md") && !anchors(readFileSync(target, "utf8")).includes(anchor))
        broken.push(`${page}: ${link} (no such title in ${name})`);
    }
  }
  assert.deepEqual(broken, []);
});
