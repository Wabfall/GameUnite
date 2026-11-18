# Standalone S3: first-run setup, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** On a clean Windows PC, a user installs GameUnite, plugs in a controller, and is playing in under 10 minutes with a controller only: a full-screen setup detects what is there (ES-DE, stores, ROM folders, emulators, BIOS, controllers, GPU), proposes a good default at each step ("press A all the way"), asks only what it cannot guess, runs long work in the background, and can be resumed, re-run or skipped step by step.

**Architecture:** The setup is mostly a new interface over existing features. The backend adds a setup state (`config_dir\setup.json`), a quick "where are the ROMs" probe built on S1's recogniser, a "start from scratch" folder creator, and one command per step that returns what was found and applies the proposal. The interface adds a full-screen `Setup` view with one component per step, all driven by the existing focus and pad handling. Each step calls the code of its feature (S4 stores, S1 roots, S2 discovery, E1 installs and BIOS, E2 players, E3 quality, E4 achievements, scraper accounts, autostart); nothing is duplicated. Spec: `docs/superpowers/specs/2026-11-12-standalone-design.md` section 7.

**Tech Stack:** Rust, Tauri 2, Svelte 5, Vitest, Playwright.

**Prerequisite:** S1 and S2 merged (E2 and E3 are, E4 optional). Branch `standalone-s3` from `main`.

---

## File structure

```
crates/gu-app/src/setup/mod.rs          NEW  Step, StepStatus, SetupState, load/save, next step, triggers
crates/gu-app/src/setup/probe.rs        NEW  candidate ROM folders with game counts (time-boxed)
crates/gu-app/src/setup/scratch.rs      NEW  "I'm starting from scratch" folders
crates/gu-app/src/setup/steps.rs        NEW  per-step "what was found / what is proposed / apply"
crates/gu-app/src/cli.rs                MODIFY --setup
src-tauri/src/commands.rs, state.rs     MODIFY setup_state, setup_step_info, setup_step_apply, setup_step_skip
ui/src/views/Setup.svelte               NEW  full-screen shell: progress, step, hints
ui/src/components/setup/*.svelte        NEW  one component per step (11)
ui/src/lib/setup.ts (+ setup.test.ts)   NEW  step order, labels, defaults, resume logic
ui/src/lib/ui.svelte.ts                 MODIFY page kind "setup"
ui/src/App.svelte                       MODIFY open Setup on first run
ui/src/views/Home.svelte                MODIFY the emulator assistant banner defers to the setup
ui/src/lib/settings/sections.ts         MODIFY "Setup" entry (re-run, incomplete steps)
ui/src/lib/i18n/en.json, fr.json        MODIFY setup.* keys
e2e/tests/setup.spec.ts                 NEW
docs/manual-tests/standalone-s3.md      NEW
```

## Steps (spec 7.2) and the code each one calls

| # | Step id | Found | Proposed (A) | Calls |
|---|---|---|---|---|
| 1 | `welcome` | system language, pad type | language, "TV" or "Desk" | settings `language`, `interface.density` and start-up options |
| 2 | `existing` | ES-DE install (data, ROM folder, games count) | import it; keep in sync only if ES-DE was used in the last 30 days (`es_settings.xml` mtime) | `load_sources`, `esde.write_back` |
| 3 | `stores` | stores installed (S4 detection), Galaxy / Heroic | keep all detected on; "Connect Steam" optional | S4 `stores_status`, `steam_connect` |
| 4 | `roms` | candidate folders with counts (probe) | tick the folders with games; "Start from scratch" | S1 `root_add`, `FolderPicker`, scratch |
| 5 | `emulators` | per system with games: found (S2) / missing | install everything missing (direct), queue guided ones | S2 `discover_now`, E1 install queue |
| 6 | `bios` | per system with games: BIOS present / missing | "Import from a folder" | E1 `bios::check`, `bios::import` |
| 7 | `players` | pads seen | keep order | E2 `Players` view content |
| 8 | `quality` | GPU, screen | level from E3's detection | E3 `quality_info` |
| 9 | `accounts` | ScreenScraper, RetroAchievements set or not | skip (both optional) | existing login flows |
| 10 | `startup` | autostart state | start with Windows, full screen | `autostart::sync` |
| 11 | `summary` | what ran, what runs, what was skipped | "Let's play" | â€” |

---

### Task 1: Setup state

**Files:**
- Create: `crates/gu-app/src/setup/mod.rs`
- Modify: `crates/gu-app/src/lib.rs` (`pub mod setup;`), `crates/gu-core/src/paths.rs` (`setup_path()` = `config_dir/setup.json`)

- [x] **Step 1: Write the failing tests**:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_install_starts_at_welcome() {
        let s = SetupState::default();
        assert_eq!(s.next(), Some(Step::Welcome));
        assert!(s.needs_setup());
    }

    #[test]
    fn done_and_skipped_steps_are_not_proposed_again() {
        let mut s = SetupState::default();
        s.mark(Step::Welcome, StepStatus::Done, 1);
        s.mark(Step::Existing, StepStatus::Skipped, 2);
        assert_eq!(s.next(), Some(Step::Stores));
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 3);
        }
        assert_eq!(s.next(), None);
        assert!(!s.needs_setup());
    }

    #[test]
    fn a_failed_step_makes_the_setup_incomplete_but_not_blocking() {
        let mut s = SetupState::default();
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 1);
        }
        s.mark(Step::Emulators, StepStatus::Failed, 2);
        assert!(!s.needs_setup(), "the setup does not open again by itself");
        assert_eq!(s.incomplete(), vec![Step::Emulators]);
    }

    #[test]
    fn an_existing_user_is_not_sent_to_the_setup() {
        let s = SetupState::for_existing_install();
        assert!(!s.needs_setup());
        assert!(s.incomplete().is_empty());
    }

    #[test]
    fn round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("setup.json");
        let mut s = SetupState::default();
        s.mark(Step::Roms, StepStatus::Done, 7);
        s.answers.insert("roms.scratch".into(), serde_json::json!(false));
        save(&p, &s).unwrap();
        assert_eq!(load(&p), s);
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app setup`. Expected: FAIL.

- [x] **Step 3: Implement**:

```rust
//! First-run setup state (spec 7.3): `config_dir\setup.json`.

pub mod probe;
pub mod scratch;
pub mod steps;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Step {
    Welcome,
    Existing,
    Stores,
    Roms,
    Emulators,
    Bios,
    Players,
    Quality,
    Accounts,
    Startup,
    Summary,
}

impl Step {
    pub const ALL: &'static [Step] = &[
        Step::Welcome, Step::Existing, Step::Stores, Step::Roms, Step::Emulators, Step::Bios,
        Step::Players, Step::Quality, Step::Accounts, Step::Startup, Step::Summary,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StepStatus {
    Done,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StepRecord {
    pub status: StepStatus,
    #[ts(type = "number")]
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct SetupState {
    pub steps: BTreeMap<Step, StepRecord>,
    /// Answers given (`roms.scratch`, `existing.sync`â€¦), to resume and to re-run.
    #[ts(type = "Record<string, unknown>")]
    pub answers: BTreeMap<String, serde_json::Value>,
}

impl SetupState {
    /// For an install that was used before S3: every step counts as done.
    pub fn for_existing_install() -> Self {
        let mut s = Self::default();
        for step in Step::ALL {
            s.mark(*step, StepStatus::Done, 0);
        }
        s
    }

    pub fn mark(&mut self, step: Step, status: StepStatus, at: i64) {
        self.steps.insert(step, StepRecord { status, at });
    }

    pub fn next(&self) -> Option<Step> {
        Step::ALL.iter().copied().find(|s| !self.steps.contains_key(s))
    }

    /// Open the setup by itself: a step was never answered.
    pub fn needs_setup(&self) -> bool {
        self.next().is_some()
    }

    /// Failed steps, shown in Settings â€º Setup.
    pub fn incomplete(&self) -> Vec<Step> {
        self.steps.iter().filter(|(_, r)| r.status == StepStatus::Failed).map(|(s, _)| *s).collect()
    }

    /// A step whose result got worse (a root folder disappearedâ€¦) is asked again.
    pub fn reopen(&mut self, step: Step) {
        self.steps.remove(&step);
    }
}

pub fn load(path: &Path) -> SetupState {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(path: &Path, s: &SetupState) -> std::io::Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(s)?)
}
```

`BTreeMap<Step, _>` serialises with string keys through serde's enum key support; check the JSON looks like `{"steps":{"welcome":{...}}}` and add `#[serde(rename_all)]`-compatible handling if `serde_json` refuses enum keys (then key the map by `String`).

At start-up (`state.rs`): if `setup.json` does not exist and the library database already has games or `settings.json` existed before this start, write `SetupState::for_existing_install()` (existing users are not pushed into the setup; Settings â€º Setup lets them run it).

- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates src-tauri
git commit -m "feat(app): first-run setup state"
```

---

### Task 2: Where are the ROMs? (probe)

**Files:**
- Create: `crates/gu-app/src/setup/probe.rs`

- [x] **Step 1: Write the failing tests**:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn touch(p: &std::path::Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, b"").unwrap();
    }

    #[test]
    fn finds_roms_folders_and_counts_games_per_system() {
        let tmp = tempfile::tempdir().unwrap();
        touch(&tmp.path().join("Games/roms/snes/a.sfc"));
        touch(&tmp.path().join("Games/roms/snes/b.sfc"));
        touch(&tmp.path().join("Games/roms/gba/c.gba"));
        touch(&tmp.path().join("Downloads/setup.exe"));
        touch(&tmp.path().join("Stuff/PS2/x.iso"));
        let found = probe(&[tmp.path().to_path_buf()], gu_systems::catalog(), Duration::from_secs(5));
        let roms = found.iter().find(|c| c.path == tmp.path().join("Games/roms")).unwrap();
        assert!(roms.multi_system);
        assert_eq!(roms.counts.get("snes"), Some(&2));
        assert_eq!(roms.counts.get("gba"), Some(&1));
        assert!(found.iter().all(|c| !c.path.ends_with("Downloads")));
    }

    #[test]
    fn stops_at_the_time_budget() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 0..2000 {
            touch(&tmp.path().join(format!("d{i}/x.txt")));
        }
        let start = std::time::Instant::now();
        let _ = probe(&[tmp.path().to_path_buf()], gu_systems::catalog(), Duration::from_millis(50));
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app probe`. Expected: FAIL.

- [x] **Step 3: Implement**: `pub struct Candidate { path, multi_system: bool, system: Option<String>, counts: BTreeMap<String, usize>, source: CandidateSource }` (`#[derive(TS)]`); `pub fn probe(starts: &[PathBuf], catalog, budget: Duration) -> Vec<Candidate>`: breadth-first walk from each start, depth 4, skipping system and program folders (`Windows`, `Program Files*`, `ProgramData`, `AppData`, `$Recycle.Bin`, `node_modules`, `.git`, `steamapps`); a folder whose sub-folders include at least one system alias (S1 `Recogniser::folder`) is a multi-system candidate (counts: files with a system extension in each recognised sub-folder, one level, capped at 10,000); a folder whose files are mostly recognised by `Recogniser::extension` for one system is a single-system candidate; stop walking below a candidate; stop when the budget is over and return what was found. `pub fn default_starts() -> Vec<PathBuf>`: every fixed and network drive root, `%USERPROFILE%`, `%USERPROFILE%\Documents`, `%USERPROFILE%\Games`, and the ROM folder of an ES-DE, EmuDeck or RetroBat install when one is detected (put first, `source` says which). Results sorted by total games, descending.

- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates/gu-app
git commit -m "feat(setup): find candidate ROM folders within a time budget"
```

---

### Task 3: Start from scratch

**Files:**
- Create: `crates/gu-app/src/setup/scratch.rs`

- [x] **Step 1: Write the failing test**:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_one_folder_per_chosen_system_and_a_readme() {
        let tmp = tempfile::tempdir().unwrap();
        let root = create(tmp.path(), &["snes", "ps2"], gu_systems::catalog()).unwrap();
        assert_eq!(root, tmp.path().join("Games").join("roms"));
        assert!(root.join("snes").is_dir() && root.join("ps2").is_dir());
        let readme = std::fs::read_to_string(root.join("snes").join("_info.txt")).unwrap();
        assert!(readme.contains(".sfc"));
        create(tmp.path(), &["snes"], gu_systems::catalog()).unwrap();
    }
}
```

- [x] **Step 2: Run it to verify it fails.** Expected: FAIL.
- [x] **Step 3: Implement**: `create(drive_root, systems, catalog) -> io::Result<PathBuf>` makes `<drive>\Games\roms\<id>` for each system (existing folders are fine, nothing is overwritten) with an `_info.txt` naming the system and its extensions (in the interface language: pass the text in, or keep it English and short; `_info.txt` is debris for S1 so it is never imported). The default system list for "from scratch" is the systems whose default emulator can be installed directly by E1 (`policy: direct`).
- [x] **Step 4: Run the test.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates/gu-app
git commit -m "feat(setup): create a ROM folder layout for a new collection"
```

---

### Task 4: One backend contract for every step

**Files:**
- Create: `crates/gu-app/src/setup/steps.rs`
- Modify: `src-tauri/src/commands.rs`, `src-tauri/src/state.rs`

- [x] **Step 1: Write the failing tests** for the pure parts of `steps.rs`:
  - `existing_info(location, games, last_used)` proposes `import: true` when ES-DE has games and `sync: true` only when `es_settings.xml` changed in the last 30 days;
  - `emulators_info(systems_with_games, found, catalog)` returns, per system, `present` (S2 candidate or GameUnite install), `install` (direct), `guided` (with E1's explanation), `configure_only`;
  - `bios_info(systems_with_games, table, folder)` returns per system `ok`, `missing` (names), `notNeeded`;
  - `summary(state, running_jobs)` lists done, running and skipped steps with where to find each later (`settings section id`).
  Write each test with two or three cases built from small literal inputs.
- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app steps`. Expected: FAIL.
- [x] **Step 3: Implement** the functions, then the commands:

```rust
#[tauri::command(async)]
pub fn setup_state(app: AppHandle) -> CmdResult<SetupState> { â€¦ }

/// What the step found and proposes (a JSON object per step, typed on the UI side).
#[tauri::command(async)]
pub fn setup_step_info(app: AppHandle, step: Step) -> CmdResult<serde_json::Value> { â€¦ }

/// Applies the step with the user's answers, records it as done (or failed, with the error).
#[tauri::command(async)]
pub fn setup_step_apply(app: AppHandle, step: Step, answers: serde_json::Value) -> CmdResult<()> { â€¦ }

#[tauri::command(async)]
pub fn setup_step_skip(app: AppHandle, step: Step) -> CmdResult<()> { â€¦ }
```

Each step's `info` and `apply` live in `AppState` methods that call the existing features: `roms` apply adds the ticked candidates with S1's `add_root` (multi-system or single-system as probed) and starts an import in the background; `emulators` apply queues E1 installs (direct ones start at once, guided ones open their page one at a time, as the Emulators view does) and does not wait for them; `bios` apply runs E1's `bios::import` on a chosen folder; `startup` apply calls `autostart::sync`. Typed results: define one `#[derive(TS)]` struct per step info (`ExistingInfo`, `StoresInfo`, `RomsInfo`, `EmulatorsInfo`, `BiosInfo`, `QualityInfo`, `AccountsInfo`, `StartupInfo`, `SummaryInfo`) and return them as `serde_json::Value` from one command, or one command per step if the generic one gets awkward in TypeScript (decide while writing the UI; keep it consistent).

Re-open rule (spec 7.1, "a step whose state got worse"): at start-up, if a root of `library.roots` is missing and it is not a network root, `reopen(Step::Roms)`; if a system with games lost its emulator (S2 finds none and no GameUnite install), `reopen(Step::Emulators)`. The setup then opens on that step only (Task 6).

- [x] **Step 4: Run** `cargo test --workspace`. Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates src-tauri ui/src/lib/bindings
git commit -m "feat(setup): step information and actions on top of the existing features"
```

---

### Task 5: Setup interface logic

**Files:**
- Create: `ui/src/lib/setup.ts`, `ui/src/lib/setup.test.ts`

- [x] **Step 1: Write the failing tests**:

```ts
import { describe, expect, it } from "vitest";
import { firstStep, nextStep, progress, stepsToShow } from "./setup";

describe("setup flow", () => {
  it("starts at the first unanswered step", () => {
    expect(firstStep({ steps: { welcome: { status: "done", at: 1 } }, answers: {} })).toBe("existing");
  });

  it("hides steps that have nothing to show", () => {
    const shown = stepsToShow({ existing: { found: false }, bios: { systems: [] } });
    expect(shown).not.toContain("existing");
    expect(shown).not.toContain("bios");
    expect(shown[0]).toBe("welcome");
    expect(shown.at(-1)).toBe("summary");
  });

  it("goes forward and reports progress", () => {
    const shown = ["welcome", "roms", "summary"] as const;
    expect(nextStep([...shown], "welcome")).toBe("roms");
    expect(nextStep([...shown], "summary")).toBeNull();
    expect(progress([...shown], "roms")).toEqual({ index: 2, total: 3 });
  });
});
```

- [x] **Step 2: Run them to verify they fail.** Run: `npm --prefix ui run test`. Expected: FAIL.
- [x] **Step 3: Implement** `setup.ts` with the types from the generated bindings (`Step`, `SetupState`), `STEP_ORDER` matching the Rust `Step::ALL`, `stepsToShow(infos)` (a step with nothing found and nothing to propose is marked skipped automatically and not shown: no ES-DE â†’ no `existing`; no system needing a BIOS â†’ no `bios`), `firstStep`, `nextStep`, `progress`.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add ui/src/lib/setup.ts ui/src/lib/setup.test.ts
git commit -m "feat(ui): setup flow logic"
```

---

### Task 6: Setup view and step components

**Files:**
- Create: `ui/src/views/Setup.svelte`, `ui/src/components/setup/{Welcome,Existing,Stores,Roms,Emulators,Bios,Players,Quality,Accounts,Startup,Summary}.svelte`
- Modify: `ui/src/lib/ui.svelte.ts` (page kind `{ kind: "setup"; only?: Step }`), `ui/src/App.svelte`, `ui/src/views/Home.svelte`, `ui/src/lib/settings/sections.ts`, i18n files

- [x] **Step 1:** Read `ui/src/views/Players.svelte`, `Emulators.svelte` and `SystemFiles.svelte`: the `players`, `emulators` and `bios` steps reuse their content. Extract the list part of each into a component (`PlayersList.svelte`, â€¦) used by both the view and the step, rather than copying markup.
- [x] **Step 2: Implement `Setup.svelte`**: full screen (no top bar), a progress line ("Step 4 of 9"), the step component, and a hints bar with A "Do it" / X "Change" / Y "Skip" / B "Back" (use the existing `Hints` component and keymap). It loads `setup_state` and every step's `setup_step_info` in parallel at open, computes `stepsToShow`, and opens `firstStep` (or `only` when opened for one step). A step calls `setup_step_apply` with its answers, then the view moves on without waiting for background work (imports, installs): those show in the `summary` step and in the existing install progress component.
- [x] **Step 3: Implement each step component** with the found / proposed / A layout of the table at the top of this plan. Specific points:
  - `Welcome`: "Press A on your controller" detects the pad family (glyphs) through the existing input code; language list with the system language first.
  - `Roms`: candidate list with counts ("SNES 120 Â· GBA 45"), all ticked when they have games; "Add another folder" opens S1's `FolderPicker`; "I'm starting from scratch" asks the drive (picker at drive level), creates the folders (Task 3), and opens the folder in Explorer when not over Moonlight (if the session is a stream, show the path and a QR code is not needed: the user is at the PC or will copy files later).
  - `Stores`: S4's Stores section items in a compact form; Steam connection stays optional.
  - `Accounts`: the existing ScreenScraper and RetroAchievements login flows (they already use the on-screen keyboard).
  - `Summary`: done / running / skipped with the Settings section where each lives; "Let's play" opens Home.
- [x] **Step 4: First run**: `App.svelte` opens `{ kind: "setup" }` when `setup_state` says `needsSetup`; `Home.svelte` hides the "consoles have games but no emulator" banner while the setup has not passed the `emulators` step; Settings gets a "Setup" entry: "Run the setup again" (clears the state after confirmation and opens it), and one line per incomplete step opening `{ kind: "setup", only: step }`.
- [x] **Step 5: i18n**: `setup.*` keys in English and French for every visible string (titles, proposals, buttons, summary lines). Follow the existing tone of each file.
- [x] **Step 6: Run** `npm --prefix ui run test && npm --prefix ui run check`. Expected: PASS.
- [x] **Step 7: Commit**

```bash
git add ui
git commit -m "feat(ui): full-screen first-run setup, controller first"
```

---

### Task 7: `--setup` and the end-to-end test

**Files:**
- Modify: `crates/gu-app/src/cli.rs` (`--setup`: clears `setup.json` and starts the app; the window opens on the setup), `src-tauri/src/main.rs` or `lib.rs` (pass the flag to the UI, the way other start-up flags are passed)
- Create: `e2e/tests/setup.spec.ts`

- [x] **Step 1:** Read `e2e/fixture.ts`: add a fixture variant with no `setup.json`, an empty library, a temporary home with `Games/roms/snes/a.sfc` and `Games/roms/gba/b.gba`, and the test emulator catalogue (`GU_TEST_CATALOG`) where RetroArch is installable from a local file.
- [x] **Step 2: Write the test**: the app opens on the setup; pressing A (keyboard Enter mapped to A in the e2e helpers) at every step reaches the summary; then Home lists SNES and GBA with their games; `setup.json` has every shown step done. A second test: Y at every step reaches the summary with everything skipped and Settings shows "Setup: N steps skipped".
- [x] **Step 3: Run it.** Run: `npm run e2e -- setup`. Expected: PASS.
- [x] **Step 4: Commit**

```bash
git add crates src-tauri e2e
git commit -m "test(e2e): first-run setup with A all the way, and with every step skipped"
```

---

### Task 8: Manual test and PR

**Files:**
- Create: `docs/manual-tests/standalone-s3.md`

- [x] **Step 1: Manual test** (the milestone's acceptance test, spec section 12):
  1. Clean Windows VM (or new local account), a USB drive with a ROM folder (SNES, GBA, PS1 CHD, PS2), a controller: install GameUnite, go through the setup with the controller only, time it from the installer's end to the first game running. Target: under 10 minutes. Write the time and the steps that took longest.
  2. Same over Moonlight from another device.
  3. ES-DE user upgrading: the setup does not open by itself; Settings â€º Setup â€º Run again shows ES-DE found and import already done.
  4. Interrupt the setup (close the window) at the emulators step: it resumes there.
  5. Remove the ROM drive and restart: the setup opens on the ROM step only.
  6. "Start from scratch": folders created, `_info.txt` present, never imported as games.
- [x] **Step 2: Full check**: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run test && npm --prefix ui run check && npm run e2e`. Expected: PASS.
- [x] **Step 3: Commit and open the PR** "feat: first-run setup (standalone S3)".

---

## Self-review against the spec

| Spec | Where |
|---|---|
| 7.1 full screen, controller first, works over Moonlight | Tasks 6, 8 |
| 7.1 found / proposed / Do it / Skip / Change, A all the way | Tasks 5, 6, 7 |
| 7.1 questions only when needed | `stepsToShow` hides empty steps (Task 5); defaults in Task 4 |
| 7.1 background work | Task 4 (apply does not wait), Task 6 (summary) |
| 7.1 re-run: Settings, `--setup`, step whose state got worse | Tasks 4, 6, 7 |
| 7.2 the eleven steps | table at the top, Tasks 4 and 6 |
| 7.3 `setup.json` with status, date, answers; "Setup incomplete" in Settings | Tasks 1, 6 |
| Milestone test: clean VM, controller only, under 10 minutes | Task 8 |

