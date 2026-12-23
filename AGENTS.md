# Instructions for coding agents (opencode, DeepSeek, Claude, Codex…)

GameUnite is a couch-friendly game launcher: Rust workspace (`crates/gu-*`), Tauri 2 app (`src-tauri/`), Svelte 5 interface (`ui/`), Playwright end-to-end tests (`e2e/`). Windows is the main platform today. The owner is Wabfall: **reply to him in French**, short and concrete; code, comments, commits, PRs and docs stay in **English**.

## Wabfall gives one short prompt: you do the rest

He does not run commands himself. Understand his prompt as one of these and act without asking him for git or shell steps:

| He says (examples) | You do |
|---|---|
| "fais S4", "lance D1", "implémente M1" | Section 1 for that milestone. |
| "ligne B", "suite de la ligne A", "suivant" | Pick the next milestone of that lane (or of the lane you worked on in this session) whose dependencies are merged and that is not done or in progress, per `docs/superpowers/plans/2026-11-12-execution-order.md`; tell him which one in one line, then section 1. |
| "vague 2", "qu'est-ce que je lance ?" | Section 2: list what can start now, one line per milestone, ready-to-paste prompts ("fais S1"), at most five. |
| "où on en est", "état" | Section 2, plus open PRs and what waits for him. |
| "corrige la PR #N", "il y a un retour sur la PR" | Read the PR's comments and review (`gh pr view N --comments`), fix in that PR's worktree, push, answer briefly. |

## 1. Implementing a milestone

1. **Find the plan.** The table of section 1 of `docs/superpowers/plans/2026-11-12-execution-order.md` maps ids (S0–S5, D1–D2, R1–R4, P0, M1–M3, L1–L3, A0–A3, V1) to plan files and dependencies. Read the execution order file and the milestone's plan completely before anything else.
2. **Check it can start.** `git fetch origin`, then: every dependency is merged into `origin/main` (its PR is merged: `gh pr list --state merged --search "<id>"`, or its plan's checkboxes are ticked on `main`), and nobody else works on it (no open PR and no remote branch for it: `gh pr list --state open`, `git branch -r`). If a dependency is missing, stop and tell Wabfall which one and the prompt that starts it.
3. **Your own worktree.** Never work in the main checkout (`C:\Users\Wabfall\Documents\Git\GameUnite`), never switch its branch: other sessions use it. Create, or reuse if it exists for the same branch, a worktree next to it:
   `git worktree add ../GameUnite-<branch> -b <branch> origin/main` (branch names are in each plan: `stores-s4`, `standalone-s0`, `installs-d1`, `remote-r1`, `platforms-p0`, `macos-m1`…). Run every command inside that folder (`cd` into it, or `git -C` / absolute paths) and edit only files under it. Install dependencies there once: `npm ci` and `npm ci --prefix ui`.
4. **Work task by task**, test first (write the failing test, run it and see it fail, write the code, run it and see it pass), one commit at least per task, Conventional Commits. Tick the task's checkboxes in the plan file as you go. Read every file a task names before changing it. Where a plan says "check" or "verify" (a file format, a CLI flag, an API, a URL), confirm it from the real source (docs, `--help`, a real file, the project's code) and write what you found in the PR; never guess silently.
5. **Respect the shared-file rules** of section 4 of the execution order (reserved migration numbers, new commands and settings in new files, i18n blocks per lane, regenerated bindings).
6. **When a step needs Wabfall** (real files from his PC, an account, a key, a UAC prompt, a Mac, a Steam Deck, an Android device: section 6 of the execution order), prepare everything, ask him in one clear French message what to do or to give, and continue with the next task that does not depend on it. A secret he gives (Steam Web API key…) goes only where the plan says (the credential store at run time), never in a file, a commit, a fixture or a log.
7. **Before the PR**, from the worktree:
   `npm run lint` (ESLint, Prettier, the reference check, typos, taplo, ruff, cargo-deny, cargo-machete; fix with `npm --prefix ui run format`, `taplo fmt`, `ruff format .`, `typos -w`), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm --prefix ui run check`, `npm --prefix ui test`; when the interface changed, also `npm run gallery` (macOS and Linux, after `npm run e2e:build:bridge`), `npm run e2e:build` then `npm run e2e` (`GU_EXE` as in `.github/workflows/ci.yml` if needed); on a Mac, `npm run e2e:build:bridge` then `npm run e2e` (README, "macOS and Linux"; run `cargo test` with `HOME` isolated). Regenerate the TypeScript bindings and commit them (`git diff --exit-code -- ui/src/lib/bindings` must be clean after the tests).
8. **Pull request**: rebase on `origin/main` (`git fetch && git rebase origin/main`), push the branch, open one PR to `main` with `gh pr create`: what it delivers, the tasks done, the last lines of each check command (GitHub Actions may not run: account billing), what was verified and how, what is left for Wabfall (manual test steps, hardware). Then tell him in French: the PR link, two or three lines of what changed, and what he has to do (review, merge, test on device).
9. **Never**: push to `main`, merge a PR, force-push a branch that is not yours, rewrite merged history, delete branches or worktrees you did not create, commit secrets or personal data, work around a failing test by weakening it, change the design of a plan without saying so in the PR.

## 2. Status and what to start next

From `origin/main` and GitHub: for each milestone of the execution order, its state (done: merged; in progress: open PR or remote branch; ready: dependencies merged; waiting: which dependency). Answer Wabfall with:
- what is in review (PR links) and what he must do;
- what can start now, as prompts to paste, one per opencode session ("fais S1"), respecting the lanes and at most five sessions at once;
- what waits for him (section 6 of the execution order).

## The reference: every change keeps it true

[`docs/reference/`](docs/reference/README.md) says what GameUnite shows, promises and decided. Read the sheet of a feature before changing it. In the same pull request:

- a new view, setup screen or dialog has its entry in `e2e/gallery/screens.ts` and its id in a feature sheet;
- a new or different behaviour has its promise in the sheet (`docs/reference/features/`), with the test that checks it;
- a choice someone could question later, or a reversal, is a new entry at the end of `docs/reference/decisions.md`; an old one is never rewritten or removed;
- a new setting, option or Android screen of an outside app is in its contract (`catalog/contracts.json`, written by the code) and was found in the app itself (`npm run contracts -- --accept`): a name that is not found is either put together by the app when it runs, or wrong;
- the pictures that changed (`npm run gallery`, then `npm run gallery:compare`, or the `gallery` job's summary) are the ones that should have.

A bug report starts there too: a broken promise is a bug, what a sheet puts out of scope is not, and when it says nothing, ask Wabfall and write the answer down. A new or changed screen is shown to him as a mockup before the code.

A problem met on one device is fixed by what the device can do (`Capabilities`, the window's space, the processor), never by its model.

## Interface text: every language, every time

The interface ships in 14 languages (`ui/src/lib/i18n/languages.ts`: en, fr, de, es, it, pt, nl, pl, ru, uk, tr, ja, ko, zh), one JSON file each next to `en.json`. Follow the `gameunite-i18n` skill (`.claude/skills/gameunite-i18n/SKILL.md`) whenever a change adds, renames or rewords a user-visible string:

- No user-visible text in code: every string goes through `t()` / `plural()` with a key in **every** locale file, translated (not English copied), with the same `{placeholders}`.
- Plurals use the language's own CLDR forms (`<key>.one`/`.other`, plus `.few`/`.many` for pl, ru, uk).
- Dates and numbers through `locale()` (`toLocaleString(locale())`), never `lang() === "fr"`.
- `npm --prefix ui test` (`i18n.test.ts`) fails when a file misses a key or a placeholder: never weaken it.

## Project facts

- Toolchain: Rust (see `rust-toolchain.toml`), Node 24, Windows with MSVC; `src-tauri` is the app (`gameunite`).
- Quality tools (installed on Wabfall's PC): typos, taplo, ruff, cargo-deny, cargo-machete, cargo-nextest, cargo-llvm-cov. `npm ci` at the root installs the lefthook pre-commit hook, which formats and lints the staged files; never bypass it with `--no-verify` or `LEFTHOOK=0` to commit code that fails it. Policies live in `deny.toml`, `_typos.toml`, `.taplo.toml`, `ruff.toml`, `.prettierrc.json`, `ui/eslint.config.js`. A formatting-only commit goes into `.git-blame-ignore-revs`.
- Tests use fakes (`FakeHttp`, `MemSecrets`, fake environments): no test touches the network, the registry or the real Steam folder.
- The emulation work (E0–E4), its spec and plans are done and merged; current work is in `docs/superpowers/plans/2026-11-12-*` and the specs in `docs/superpowers/specs/`.
- `docs/superpowers/plans/2026-11-12-reste-a-faire-v1.md` is in French (older plan); the others are in English.
