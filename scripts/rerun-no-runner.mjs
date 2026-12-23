#!/usr/bin/env node
// GitHub sometimes has no free Mac: the job is cancelled after 15 minutes without having started
// ("not acquired by Runner"), and the run fails although nothing is wrong. This runs those jobs
// again until a machine takes them (.github/workflows/rerun-no-runner.yml):
//
//   GITHUB_REPOSITORY=<owner/name> node scripts/rerun-no-runner.mjs <run id>
//
// Only for that cause: a run with a job that really failed is left as it is.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const ATTEMPTS = 8;

/** The jobs of a finished run that never got a machine, or [] when a job failed by itself.
 * `messages(job)`: what GitHub noted on that job. */
export function jobsWithoutRunner(jobs, messages) {
  const bad = jobs.filter((j) => !["success", "skipped", "neutral"].includes(j.conclusion));
  const never = (j) => !j.steps?.length && messages(j).some((m) => /not acquired by Runner/i.test(m));
  return bad.every(never) ? bad : [];
}

function gh(args) {
  const r = spawnSync("gh", args, { encoding: "utf8", maxBuffer: 64e6 });
  if (r.error) throw r.error;
  if (r.status !== 0) throw new Error(`gh ${args.join(" ")}: ${r.stderr.trim()}`);
  return r.stdout.trim();
}

async function main() {
  const repo = process.env.GITHUB_REPOSITORY;
  const id = process.argv[2];
  if (!repo || !/^\d+$/.test(id ?? "")) throw new Error("usage: GITHUB_REPOSITORY=<owner/name> rerun-no-runner.mjs <run id>");
  const api = (path) => JSON.parse(gh(["api", `repos/${repo}/${path}`]));
  const messages = (job) => api(`check-runs/${job.id}/annotations`).map((a) => a.message);

  for (;;) {
    let run = api(`actions/runs/${id}`);
    while (run.status !== "completed") {
      await new Promise((r) => setTimeout(r, 60_000));
      run = api(`actions/runs/${id}`);
    }
    if (run.conclusion === "success") return console.log(`run ${id} passed (attempt ${run.run_attempt})`);
    const jobs = jobsWithoutRunner(api(`actions/runs/${id}/jobs?per_page=100`).jobs, messages);
    if (!jobs.length) return console.log(`run ${id} did not fail for lack of a machine: left as it is`);
    const names = jobs.map((j) => j.name).join(", ");

    // Running an old commit's checks again would cancel those of the newer one (ci.yml's
    // `concurrency`), and nobody waits for them any more.
    let tip = null;
    try {
      tip = JSON.parse(gh(["api", `repos/${run.head_repository.full_name}/commits/${encodeURIComponent(run.head_branch)}`])).sha;
    } catch {
      // The branch is gone.
    }
    if (tip !== run.head_sha) return console.log(`${run.head_branch} moved on: run ${id} is left as it is`);

    if (run.run_attempt >= ATTEMPTS) {
      const local = `node scripts/release-local.mjs ${run.head_branch}`;
      throw new Error(
        `still no machine for ${names} after ${run.run_attempt} attempts` +
          (run.name === "Release" ? `. The release is still a draft: on a Mac, "${local} --platform macos", then "${local} --publish"` : ""),
      );
    }
    console.log(`no machine for ${names}: attempt ${run.run_attempt + 1}`);
    gh(["api", "-X", "POST", `repos/${repo}/actions/runs/${id}/rerun-failed-jobs`]);
    // GitHub takes a moment to mark the run as started again.
    await new Promise((r) => setTimeout(r, 60_000));
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((e) => {
    console.error(`::error::${e.message}`);
    process.exit(1);
  });
}
