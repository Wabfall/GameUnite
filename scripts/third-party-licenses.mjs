#!/usr/bin/env node
// Writes src-tauri/resources/THIRD-PARTY-LICENSES.txt: the license texts of every Rust crate
// linked into the `gameunite` binary (any target platform), of the npm packages bundled into the
// interface, and of the other components shipped with the installers (rcheevos, SDL 3, fonts,
// ES-DE's system definitions). MIT, BSD and Apache require their notices to travel with the
// binary; the installers carry this file next to the executable.
//
//   node scripts/third-party-licenses.mjs           write the file
//   node scripts/third-party-licenses.mjs --check   fail when the file is out of date
//
// Needs `cargo` (reads `cargo metadata`, downloading the crates' sources if missing) and
// `npm ci --prefix ui` done (reads `ui/node_modules`).

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "src-tauri/resources/THIRD-PARTY-LICENSES.txt");
const LICENSE_FILE = /^(licen[cs]e|copying|notice|copyright|unlicense)([-._].*)?$/i;

/** Files of `dir` (not recursive) that hold a license or a notice, sorted. */
function licenseFiles(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => LICENSE_FILE.test(f) && statSync(join(dir, f)).isFile())
    .sort();
}

const read = (p) => readFileSync(p, "utf8").replace(/\r\n/g, "\n").trim();

// ---------------------------------------------------------------- Rust crates
function crates() {
  const meta = JSON.parse(
    execFileSync("cargo", ["metadata", "--format-version", "1", "--locked"], {
      cwd: root,
      maxBuffer: 512 * 1024 * 1024,
      encoding: "utf8",
    }),
  );
  const byId = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const members = new Set(meta.workspace_members);
  const start = meta.packages.find((p) => p.name === "gameunite" && members.has(p.id));
  if (!start) throw new Error("package `gameunite` not found in the workspace");

  // Normal dependencies only (no dev or build ones), every platform; proc-macros run in the
  // compiler and are not linked into the binary.
  const seen = new Set([start.id]);
  const queue = [start.id];
  while (queue.length) {
    const node = nodes.get(queue.shift());
    for (const d of node?.deps ?? []) {
      if (seen.has(d.pkg) || !d.dep_kinds.some((k) => k.kind === null)) continue;
      seen.add(d.pkg);
      queue.push(d.pkg);
    }
  }
  return [...seen]
    .map((id) => byId.get(id))
    .filter((p) => !members.has(p.id))
    .filter((p) => !p.targets.every((t) => t.kind.includes("proc-macro")))
    .map((p) => {
      const dir = dirname(p.manifest_path);
      const files = licenseFiles(dir).map((f) => join(dir, f));
      if (p.license_file) files.push(join(dir, p.license_file));
      return {
        name: p.name,
        version: p.version,
        license: p.license ?? "see the license file",
        authors: p.authors ?? [],
        texts: [...new Set(files)].filter(existsSync).map(read),
      };
    });
}

// ---------------------------------------------------------------- packages without a file
// A few crates are published without their license file: write the standard text of the
// license they declare (the first one of an `OR` choice that is known here), with their
// authors as the copyright holders.
const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;
const BSD3 = `Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

/** Fills `texts` of the packages that have none, from texts found in other packages. */
function fillStandardTexts(items) {
  const all = items.flatMap((i) => i.texts);
  const full = (marker) => all.find((t) => t.includes(marker) && t.length > 5000);
  const apache = full("Version 2.0, January 2004");
  const mpl = full("Mozilla Public License Version 2.0");
  for (const it of items) {
    if (it.texts.length) continue;
    const holders = it.authors.map((a) => a.replace(/\s*<[^>]*>/, "")).join(", ") || `the ${it.name} authors`;
    const choices = it.license.split(/\s+OR\s+|\//).map((c) => c.replace(/[()]/g, "").trim());
    const pick = ["MIT", "Apache-2.0", "BSD-3-Clause", "MPL-2.0"].find((l) => choices.includes(l));
    const text = {
      MIT: `MIT License\n\nCopyright (c) ${holders}\n\n${MIT}`,
      "BSD-3-Clause": `BSD 3-Clause License\n\nCopyright (c) ${holders}\n\n${BSD3}`,
      "Apache-2.0": apache,
      "MPL-2.0": mpl,
    }[pick];
    if (!text) throw new Error(`${it.name} ${it.version}: no license file and no known text for ${it.license}`);
    it.texts = [text];
    it.license += ` (standard ${pick} text: the package ships no license file)`;
  }
  return items;
}

// ---------------------------------------------------------------- npm packages
function npmPackages() {
  const ui = join(root, "ui");
  const pkg = JSON.parse(readFileSync(join(ui, "package.json"), "utf8"));
  // Production dependencies, and Svelte: its runtime is compiled into the bundle although it
  // is a dev dependency.
  const wanted = [...Object.keys(pkg.dependencies ?? {}), "svelte"];
  const found = new Map();
  const visit = (name) => {
    if (found.has(name)) return;
    const dir = join(ui, "node_modules", name);
    if (!existsSync(join(dir, "package.json"))) throw new Error(`${name}: run npm ci --prefix ui`);
    const p = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
    found.set(name, {
      name,
      version: p.version,
      license: typeof p.license === "string" ? p.license : "see the license file",
      authors: [p.author?.name ?? p.author].filter((a) => typeof a === "string"),
      texts: licenseFiles(dir).map((f) => read(join(dir, f))),
    });
    for (const d of Object.keys(p.dependencies ?? {})) visit(d);
  };
  wanted.forEach(visit);
  return [...found.values()];
}

// ---------------------------------------------------------------- other components
function others() {
  const file = (p) => read(join(root, p));
  const esde = read(join(root, "THIRD-PARTY.md")).split("## ES-DE system definitions")[1];
  return [
    { name: "rcheevos", version: "submodule", license: "MIT", texts: [file("crates/gu-cheevos/rcheevos/LICENSE")] },
    { name: "SDL 3", version: "bundled library", license: "Zlib", texts: [file("src-tauri/resources/SDL3-LICENSE.txt")] },
    {
      name: "ES-DE system definitions and find rules (catalog/)",
      version: "3.5.0",
      license: "MIT",
      texts: [esde.split("\n## ")[0].replace(/^ and find rules\s*/, "").trim()],
    },
    {
      name: "Barlow Condensed font (Néon theme)",
      version: "",
      license: "OFL-1.1",
      texts: [file("themes/neon/OFL.txt")],
    },
  ];
}

// ---------------------------------------------------------------- output
function render(sections) {
  const lines = [
    "GameUnite: third-party software",
    "",
    "GameUnite is free software under the GNU General Public License, version 3 or later",
    "(https://github.com/Wabfall/GameUnite). It includes the components below, each under its own",
    "license. Generated by scripts/third-party-licenses.mjs; do not edit by hand.",
    "",
  ];
  // The same text (Apache-2.0, an identical MIT notice…) is written once and referred to.
  const textIds = new Map();
  const texts = [];
  const textId = (t) => {
    if (!textIds.has(t)) {
      textIds.set(t, `T${texts.length + 1}`);
      texts.push(t);
    }
    return textIds.get(t);
  };
  for (const [title, items] of sections) {
    lines.push("=".repeat(78), title, "=".repeat(78), "");
    for (const it of items.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version))) {
      const refs = it.texts.length ? it.texts.map(textId).join(", ") : "no license file in the package";
      lines.push(`${it.name} ${it.version}`.trim() + ` | ${it.license} | ${refs}`);
    }
    lines.push("");
  }
  lines.push("=".repeat(78), "License texts", "=".repeat(78), "");
  texts.forEach((t, i) => lines.push(`----- T${i + 1} ${"-".repeat(70)}`, "", t, ""));
  return lines.join("\n");
}

const text = render([
  ["Rust crates", fillStandardTexts(crates())],
  ["Interface (npm packages)", fillStandardTexts(npmPackages())],
  ["Other components", others()],
]);

if (process.argv.includes("--check")) {
  const current = existsSync(out) ? readFileSync(out, "utf8") : "";
  if (current !== text) {
    console.error(`${relative(root, out)} is out of date: run node scripts/third-party-licenses.mjs`);
    process.exit(1);
  }
  console.log(`${relative(root, out)} is up to date`);
} else {
  writeFileSync(out, text);
  console.log(`wrote ${relative(root, out)} (${(text.length / 1024).toFixed(0)} KiB)`);
}
