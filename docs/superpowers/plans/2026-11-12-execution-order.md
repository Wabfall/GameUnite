# Execution order for a multi-agent implementation

Date: 12 November 2026. For the coding agents (DeepSeek or any other) that implement the plans of `docs/superpowers/plans/` in parallel, and for Wabfall, who merges and runs the hardware tests.

This file says **who does what, in which order, and how parallel work avoids stepping on each other**. The plans themselves say how to do each task.

## 1. The plans

| Id | Plan | Depends on |
|---|---|---|
| S4 | `2026-11-12-standalone-s4-stores.md` | nothing (E0–E4 are merged) |
| S0 | `2026-11-12-standalone-s0-systems.md` | nothing (no migration; runs beside S4) |
| S1 | `2026-11-12-standalone-s1-library-roots.md` | S0 |
| S2 | `2026-11-12-standalone-s2-emulator-discovery.md` | S0 |
| S3 | `2026-11-12-standalone-s3-first-run-setup.md` | S1, S2 |
| S5 | `2026-11-12-standalone-s5-other-frontends.md` | S1 (S3 for its setup step) |
| D1 | `2026-11-12-installs-d1-d2.md`, tasks 1–7 | S4 |
| D2 | same file, tasks 8–13 | D1 |
| R1 | `2026-11-12-remote-play-r1-r4.md`, tasks 1–5 | S4 |
| R2 | same file, tasks 6–10 | R1 (Mac client part: M1; Linux client part: L1) |
| R3 | same file, task 11 | R1, A1 |
| R4 | same file, task 12 | R1, D1 |
| P0 | `2026-11-12-platforms-p0-groundwork.md` | tasks 1–4: nothing; task 5: S0 |
| M1–M3 | `2026-11-12-platforms-macos.md` | P0, S0; M2: E1–E4; M3: S3 |
| L1–L3 | `2026-11-12-platforms-linux-steam-deck.md` | P0, M1 (shared Unix code); L3: S3 |
| A0–A3 | `2026-11-12-platforms-android.md` | P0; A1: S0, S1 |
| V1 | `2026-11-12-reste-a-faire-v1.md`, phases 2 and 3 only | nothing |
| PR | `2026-11-17-public-release.md` (public release), agent tasks A1–A7 | A2: GitHub Actions running again (E1); A3: E8 |

## 2. Waves and lanes

At most **five agents at once**. Each agent owns one **lane** and works on one milestone at a time. A wave starts when the merges it waits for are done; a lane that is blocked takes the next item of its own list or helps with reviews, never starts a milestone whose dependencies are not merged.

| Wave | Lane A "stores" | Lane B "library" | Lane C "platforms" | Lane D "remote" | Lane E "extra" |
|---|---|---|---|---|---|
| 1 | **S4** | **S0** | **P0** tasks 1–4 | **V1**: Continuer / Nouvelle partie, phase 3 robustness | — |
| 2 (after S4 and S0) | **D1** | **S1** | **P0** task 5, then **M1** | **R1** | **S2** |
| 3 | **D2** | **S3** (after S1 and S2) | **M2** | **R2** (Windows client first, Mac client after M1) | **A0** |
| 4 | **R4** (after D1 and R1) | **S5** | **M3** (after S3) | **L1** | **A1** (after S1) |
| 5 | free: V1 leftovers, reviews | free | **L2**, then **L3** | free | **R3**, then **A2**, **A3** |

Critical path: S0 → S1 → S3 → M3 (the "Mac from zero" test). Lane B gets the strongest agent.

Why this split:
- Lanes A and D share S4's model but touch different files after it (downloads vs link); D starts R1 as soon as S4 is merged because Wabfall's own setup benefits first (Mac and S24 already stream from the PC).
- V1 in wave 1 keeps lane D busy on items that touch `play.rs`/`resolve.rs`, which no wave-1 milestone touches heavily. It must **not** take "Steam images and descriptions" (§5.5 of the V1 list): that touches `gu-pcgames`, owned by S4 in wave 1; give it to lane A after D1.
- S2 runs beside S1 (both only need S0) so that S3 is not delayed.

## 3. Branches, worktrees and pull requests

- One branch per milestone, named in the plan (`stores-s4`, `standalone-s0`, `installs-d1`, `remote-r1`, `platforms-p0`, `macos-m1`, …), each in its own worktree next to the main checkout: `git worktree add ../GameUnite-<branch> -b <branch> origin/main`.
- Start every milestone from an up-to-date `origin/main`. Rebase (not merge) on `main` before opening the PR and again before Wabfall merges it.
- One PR per milestone, to `main`, never stacked on another unmerged branch (stacked PRs merged into their base instead of `main` caused trouble before: see #14/#15 → #21).
- PR body: what the milestone delivers, the tasks done, the manual test file and which of its steps need Wabfall (section 6), anything unverified (fixtures marked "not captured", signatures guessed from docs).
- Commits: Conventional Commits, at least one per task, each with its tests. No commit that leaves the workspace failing `cargo test --workspace` or `npm --prefix ui test`.
- Tick the plan's checkboxes (`- [x]`) in the same PR, so the plan file shows progress on `main`.

## 4. Shared files: rules that prevent conflicts

**Database migrations.** Numbers are reserved now; never reuse or edit a merged migration:

| Number | Milestone | Content |
|---|---|---|
| `0008_owned.sql` | S4 | `installed`, `install_uri` |
| `0009_roots.sql` | S1 | `root_id`, `unrecognised` table |
| `0010_updates.sql` | D2 | `update_available` (if D2 stores it in the library) |
| `0011_remote.sql` | R2 | `remote_host`, `remote_game`, `remote_alt_*` |
| `0012_store_key.sql` | android-apps | `store_key` |

If a milestone needs a migration not listed here, take the next free number at rebase time and update this table in the same PR.

**`gu-library/src/import.rs` SQL parameters** (`INSERT_SQL`, `update_sql`): S4, S1, D2 and R2 each append columns. Append at the end only, and renumber the `?N` placeholders at rebase time; these four PRs must be merged one at a time, each rebased on the previous.

**Hotspot files** (several lanes edit them): `Cargo.toml`, `Cargo.lock`, `crates/gu-app/src/settings.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/state.rs`, `src-tauri/src/main.rs`, `ui/src/lib/api.ts`, `ui/src/lib/ui.svelte.ts`, `ui/src/App.svelte`, `ui/src/lib/settings/sections.ts`, `ui/src/lib/i18n/*.json` (every locale file), `ui/src/components/Poster.svelte`, `Wide.svelte`, `ui/src/views/Game.svelte`, `ui/src/lib/bindings/`.
- New code goes in **new files** whenever the plan allows (new module, new component), and hotspot files get only the few lines that wire it in.
- New Tauri commands: in a new file `src-tauri/src/commands_<lane>.rs` (`commands_stores.rs`, `commands_remote.rs`…), registered with one line in the handler list.
- New settings: a new struct in the lane's own module, added to `Settings` with one field line.
- i18n: keys under the lane's own prefix (`store.*`, `download.*`, `remote.*`, `setup.*`, `roots.*`, `systems.*`, `emu.found.*`), added as a block at the end of every locale file (`ui/src/lib/i18n/*.json`, 14 languages), all translated in the same commit (skill `gameunite-i18n`).
- `ui/src/lib/bindings/` is generated: never hand-edit; regenerate after rebase and commit the result.
- `Cargo.lock`: on conflict, take `main`'s and run `cargo build` to update it.

**Ownership in a wave.** A crate created by a milestone (`gu-systems`, `gu-downloads`, `gu-link`, `gu-frontends`) belongs to its lane until merged. `gu-pcgames` belongs to lane A in waves 1–2; `gu-launcher` to lane C from wave 2 (M1 rewrites its Unix platform code; R2's Remote plan lives in `gu-app`, not `gu-launcher`).

## 5. Definition of done for a milestone

1. Every task of the plan done, its checkboxes ticked.
2. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm --prefix ui run test`, `npm --prefix ui run check` pass locally; `npm run e2e` on Windows when the milestone touches the interface.
3. The bindings are regenerated and committed.
4. The manual test file exists, with the steps the agent could run already ticked and the others marked "for Wabfall".
5. No secret, token, key or personal path in the code, fixtures or logs (fixtures anonymised as the plans say).
6. PR open, rebased on `main`.

GitHub Actions is currently not starting jobs (account billing, 12 November 2026): until Wabfall fixes it, step 2 is the proof; paste the command outputs' last lines in the PR.

## 6. Steps only Wabfall can do

Agents prepare these and stop; they never fake them or skip them silently.

| When | What |
|---|---|
| Now | Fix GitHub Actions billing (Settings › Billing and plans). Close #26 (`emulation-e2` → `emulation-e1`, superseded by #29) after a quick check; decide on #28 (`ci/economie`) and the Dependabot PRs. |
| S4 task 0, D1 task 2, D2 task 11 | Capture real files (Steam `loginusers.vdf`, Web API answer, Steam manifests during a download, GOG Galaxy database, Legendary / gogdl outputs) on his PC; give the Steam Web API key; Epic and GOG accounts for D2. |
| R1 task 4, R1 task 5 | Accept the UAC prompt that adds the "GameUnite" app to Apollo; Wake-on-LAN settings already done on the PC (ref-configs notes). |
| R2 task 10 | Test from the Mac (time from A to game). |
| M1 to M3 | Everything marked "on the Mac"; M3: the test from zero in a new standard macOS account. |
| L3 | A Steam Deck (or SteamOS) for the Gaming Mode checks and the test from zero. |
| A0 to A3, R3 | A handheld, the S24, an Android TV box; create the Android release keystore and store it in the password manager (two copies). |
| Public release (PR) | Steps E1–E8 of `2026-11-17-public-release.md`: builds without paid Actions, ScreenScraper developer account, Windows signing, history before going public, hardware tests with the release build. |
| Every milestone | Review and merge the PR; run the manual test steps marked for him. |

## 7. Brief for each agent

Paste this at the start of each agent's session, with its lane and milestone filled in:

> You implement milestone **<id>** of GameUnite, lane **<lane>**, following `docs/superpowers/plans/<plan file>` task by task, and the rules of `docs/superpowers/plans/2026-11-12-execution-order.md` (branches, shared files, migrations, definition of done). Work in the worktree `../GameUnite-<branch>` on branch `<branch>` from `origin/main`. Test first (write the failing test, see it fail, make it pass), commit after each task. Read the files a task names before changing them; the plans give exact code where it matters and say "check" or "verify" where a format or API must be confirmed: confirm it (docs, real files, `--help`) instead of guessing, and write what you found in the PR. When a step needs Wabfall (section 6), prepare everything, write what he must do in the PR, and continue with the next task that does not depend on it. Never push to `main`, never merge, never rewrite merged history, never commit secrets. If the plan is wrong or a dependency is missing, stop that task, explain in the PR, and do not invent a workaround that changes the design.

If the agent framework has no "superpowers" skills, the plans' header line about sub-skills can be ignored: follow the tasks in order with the same test-first discipline.
