#!/usr/bin/env node
// What must hold before a tag is built (first job of .github/workflows/release.yml):
//
//   node scripts/release-ready.mjs <tag>
//
// - the tag is the version of src-tauri/tauri.conf.json, and CHANGELOG.md has its section;
// - the release is not public yet;
// - the checks main requires passed on this very code: on the tagged commit, or on the head of the
//   pull request it merged when nothing else came in between (same tree). Those still running are
//   waited for.
//
// Then it creates the draft release the builds add their files to. One draft, made here: GitHub
// accepts several drafts for a tag, so jobs creating it side by side could each have their own.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const WAIT_MINUTES = 90;

/** Why the tag, the version and the changelog disagree; empty when they agree. */
export function versionProblems({ tag, version, changelog }) {
  const problems = [];
  if (tag !== `v${version}`) problems.push(`the tag is ${tag}, but tauri.conf.json says ${version}`);
  const titles = changelog.split("\n").filter((l) => l.startsWith("## "));
  if (!titles.some((l) => l.slice(3).split(/\s/)[0] === version)) problems.push(`CHANGELOG.md has no "## ${version}" section`);
  return problems;
}

/** What the release page and the update window show: the version's own section of the changelog. */
export function releaseNotes({ version, changelog }) {
  const lines = changelog.split("\n");
  const from = lines.findIndex((l) => l.startsWith("## ") && l.slice(3).split(/\s/)[0] === version);
  const length = lines.slice(from + 1).findIndex((l) => l.startsWith("## "));
  const section = lines.slice(from + 1, length < 0 ? undefined : from + 1 + length);
  const more = "Everything that changed: [CHANGELOG.md](https://github.com/Wabfall/GameUnite/blob/main/CHANGELOG.md).";
  return `${section.join("\n").trim()}\n\n${more}`;
}

/** Where the required checks stand on a commit. `runs`: its latest check runs. A cancelled one is
 * not a verdict: GitHub had no machine for it, or it is about to run again. */
export function checksState(required, runs) {
  const state = { failed: [], waiting: [] };
  for (const name of required) {
    const run = runs.find((r) => r.name === name);
    if (run?.conclusion === "success") continue;
    const verdict = run?.status === "completed" && run.conclusion !== "cancelled";
    state[verdict ? "failed" : "waiting"].push(name);
  }
  return state;
}

function gh(args) {
  const r = spawnSync("gh", args, { cwd: root, encoding: "utf8", maxBuffer: 64e6 });
  if (r.error) throw r.error;
  if (r.status !== 0) throw new Error(`gh ${args.slice(0, 2).join(" ")}: ${r.stderr.trim()}`);
  return r.stdout.trim();
}
const api = (path) => JSON.parse(gh(["api", path]));

/** The tagged commit, and the head of a pull request it merged when it holds the same files. */
function sameCode(repo, sha) {
  const tree = (c) => api(`repos/${repo}/git/commits/${c}`).tree.sha;
  const heads = api(`repos/${repo}/commits/${sha}/pulls`)
    .filter((p) => p.merge_commit_sha === sha)
    .map((p) => p.head.sha);
  const wanted = tree(sha);
  return [sha, ...heads.filter((h) => tree(h) === wanted)];
}

export async function waitForChecks(repo, sha) {
  const required = api(`repos/${repo}/rules/branches/main`)
    .filter((r) => r.type === "required_status_checks")
    .flatMap((r) => r.parameters.required_status_checks.map((c) => c.context));
  if (!required.length) throw new Error("main requires no check: its ruleset changed?");
  const commits = sameCode(repo, sha);
  const end = Date.now() + WAIT_MINUTES * 60_000;
  for (;;) {
    const states = commits.map((c) =>
      checksState(required, api(`repos/${repo}/commits/${c}/check-runs?filter=latest&per_page=100`).check_runs),
    );
    const passed = states.findIndex((s) => !s.failed.length && !s.waiting.length);
    if (passed >= 0) {
      console.log(`checks passed on ${commits[passed]}: ${required.join(", ")}`);
      return;
    }
    if (states.every((s) => s.failed.length)) {
      throw new Error(`checks failed on this code: ${[...new Set(states.flatMap((s) => s.failed))].join(", ")}`);
    }
    const waiting = states.filter((s) => !s.failed.length).map((s) => s.waiting.join(", "));
    if (Date.now() > end) throw new Error(`checks not finished after ${WAIT_MINUTES} minutes: ${waiting.join(" / ")}`);
    console.log(`waiting for ${waiting.join(" / ")}`);
    await new Promise((r) => setTimeout(r, 60_000));
  }
}

function createDraft(repo, tag, version, changelog) {
  // `release view` also finds a draft, which a rerun of this job may have left.
  const r = spawnSync("gh", ["release", "view", tag, "-R", repo, "--json", "isDraft"], { encoding: "utf8" });
  if (r.status === 0) {
    if (JSON.parse(r.stdout).isDraft) return console.log(`draft release ${tag} already there`);
    throw new Error(`${tag} is already public: a published version is never built again`);
  }
  const args = ["release", "create", tag, "-R", repo, "--verify-tag", "--draft"];
  args.push("--title", `GameUnite ${version}`, "--notes", releaseNotes({ version, changelog }));
  // A version with a suffix (0.5.0-rc.2) is a pre-release: never GitHub's "latest", so only
  // copies of a pre-release are offered it (src-tauri/src/releases.rs).
  if (version.includes("-")) args.push("--prerelease");
  gh(args);
  console.log(`draft release ${tag} created`);
}

async function main() {
  const tag = process.argv[2];
  const repo = process.env.GITHUB_REPOSITORY;
  if (!tag || !repo) throw new Error("usage: GITHUB_REPOSITORY=<owner/name> release-ready.mjs <tag>");
  const { version } = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
  const changelog = readFileSync(join(root, "CHANGELOG.md"), "utf8");
  const problems = versionProblems({ tag, version, changelog });
  if (problems.length) throw new Error(problems.join("; "));
  const sha = spawnSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" }).stdout.trim();
  await waitForChecks(repo, sha);
  createDraft(repo, tag, version, changelog);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`::error::${e.message}`);
    process.exit(1);
  });
}
