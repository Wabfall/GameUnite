#!/usr/bin/env node
// Bump GameUnite's version in every file that carries it, and keep Cargo.lock in sync.
// Usage: node bump.mjs <minor|patch|major|X.Y.Z> [--dry-run]

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';

const root = resolve(import.meta.dirname, '../../../..');
const argv = process.argv.slice(2);
const dryRun = argv.includes('--dry-run');
const requested = argv.find((a) => !a.startsWith('--'));

const escapeRegex = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

function read(rel) {
  return readFileSync(resolve(root, rel), 'utf8');
}

function write(rel, text) {
  writeFileSync(resolve(root, rel), text);
}

function replaceVersionJson(text, oldVersion, newVersion, limit) {
  const re = new RegExp('("version"\\s*:\\s*")' + escapeRegex(oldVersion) + '(")', 'g');
  let done = 0;
  return text.replace(re, (match, before, after) => (done++ < limit ? before + newVersion + after : match));
}

const cargoText = read('Cargo.toml');
// Semver, with an optional pre-release suffix (0.5.0-rc.1).
const SEMVER = /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/;
const currentMatch = cargoText.match(/^version = "(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)"$/m);
if (!currentMatch) {
  console.error('Could not find the workspace version in Cargo.toml ([workspace.package] version = "X.Y.Z").');
  process.exit(1);
}
const current = currentMatch[1];
// minor / patch / major count from the numbers: 0.5.0-rc.1 + patch = 0.5.1 (pass 0.5.0 for the final release).
const [major, minor, patch] = current.split('-')[0].split('.').map(Number);

let next;
if (!requested) {
  console.error(`Current version: ${current}`);
  console.error('Pass "minor", "patch", "major" or an explicit version such as 0.4.0 or 0.5.0-rc.1.');
  process.exit(2);
} else if (SEMVER.test(requested)) {
  next = requested;
} else if (requested === 'minor') {
  next = `${major}.${minor + 1}.0`;
} else if (requested === 'patch') {
  next = `${major}.${minor}.${patch + 1}`;
} else if (requested === 'major') {
  next = `${major + 1}.0.0`;
} else {
  console.error(`Unknown bump "${requested}": use minor, patch, major or an explicit version.`);
  process.exit(2);
}

if (next === current) {
  console.error(`Version is already ${current}, nothing to do.`);
  process.exit(1);
}

const plan = [
  { file: 'Cargo.toml', limit: 1, kind: 'cargo' },
  { file: 'src-tauri/tauri.conf.json', limit: 1, kind: 'json' },
  { file: 'ui/package.json', limit: 1, kind: 'json' },
  { file: 'ui/package-lock.json', limit: 2, kind: 'json' },
];

const updates = [];
for (const entry of plan) {
  const text = read(entry.file);
  let updated;
  if (entry.kind === 'cargo') {
    const re = new RegExp('^version = "' + escapeRegex(current) + '"$', 'm');
    updated = text.replace(re, `version = "${next}"`);
  } else {
    updated = replaceVersionJson(text, current, next, entry.limit);
  }
  if (updated === text) {
    console.error(`No version ${current} found in ${entry.file}; aborting before writing anything.`);
    process.exit(1);
  }
  updates.push({ file: entry.file, from: text, to: updated });
}

console.log(`${current} -> ${next}`);
for (const update of updates) {
  console.log(`  ${update.file}`);
}
if (dryRun) {
  console.log('(dry run: nothing written)');
  process.exit(0);
}

for (const update of updates) {
  write(update.file, update.to);
}

const cargo = process.platform === 'win32' && existsSync(`${process.env.USERPROFILE}\\.cargo\\bin\\cargo.exe`)
  ? `${process.env.USERPROFILE}\\.cargo\\bin\\cargo.exe`
  : 'cargo';
try {
  execFileSync(cargo, ['update', '--workspace', '--offline'], { cwd: root, stdio: 'inherit' });
} catch {
  console.error('cargo update --workspace --offline failed: fix Cargo.lock by hand before committing.');
  process.exit(1);
}

const lock = read('Cargo.lock');
if (!lock.includes(`name = "gu-core"\nversion = "${next}"`)) {
  console.error(`Cargo.lock does not show gu-core ${next}; run cargo update and check the lock file.`);
  process.exit(1);
}
console.log(`Version ${next} written to every file, Cargo.lock in sync.`);
