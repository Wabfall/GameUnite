# Standalone S2: emulator discovery, implementation plan

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Emulators already on the PC (portable folders, installers, Scoop, Steam, other frontends' folders) are found and used, so that a user with a working setup does not get a second copy; when two installs of the same emulator exist, GameUnite recommends one and remembers the user's choice; a system's default command is the first one whose emulator is present.

**Architecture:** A pure discovery module in `gu-emu` takes a `DiscoverEnv` (file system, registry, environment) and returns `Candidate`s for the emulators of `gu_emu::KNOWN` (id, executable, version, layout, data root, source). Sources: GameUnite's installs (E1), the Windows uninstall list, Scoop, Start menu shortcuts, `PATH`, Steam libraries, common folders and other frontends' folders, ES-DE find rules. `gu-app::discover` runs it in the background, caches the result in `emulators/found.json`, picks one candidate per emulator (user choice > GameUnite install > recommendation) and puts the chosen executables in front of the find rules, the same way `emulators::add_installed` does today. `resolve::prepare` adds "the first command whose emulator is present" as the last preference before the system's first command. Spec: `docs/superpowers/specs/2026-11-12-standalone-design.md` section 6.

**Tech Stack:** Rust (winreg, windows `GetFileVersionInfoW`, `lnk` crate for shortcuts), Svelte 5.

**Prerequisite:** S0 merged (built-in find rules, commands with `emulator` ids). Branch `standalone-s2` from `main`. S1 is not required.

---

## File structure

```
crates/gu-emu/src/discover/mod.rs       NEW  Candidate, DiscoverEnv, discover()
crates/gu-emu/src/discover/sources.rs   NEW  one function per source
crates/gu-emu/src/discover/pick.rs      NEW  recommendation among candidates
crates/gu-emu/src/discover/real.rs      NEW  RealDiscoverEnv (Windows)
crates/gu-emu/src/version.rs            NEW  file version of an executable
crates/gu-app/src/discover.rs           NEW  background run, cache, choices, find rules
crates/gu-app/src/emulators.rs          MODIFY EmulatorRow: candidates, chosen, source
crates/gu-app/src/settings.rs           MODIFY emulators.paths (user choice per emulator)
crates/gu-app/src/resolve.rs            MODIFY default command = first present
src-tauri/src/commands.rs, state.rs     MODIFY discover_now, choose_emulator_path
ui/src/views/Emulators.svelte           MODIFY source line, conflict choice, "Search again"
ui/src/lib/emulators.ts (+ test)        MODIFY
ui/src/lib/i18n/en.json, fr.json        MODIFY
docs/manual-tests/standalone-s2.md      NEW
```

---

### Task 1: Candidates and the discovery environment

**Files:**
- Create: `crates/gu-emu/src/discover/mod.rs`, `sources.rs`, `pick.rs`
- Modify: `crates/gu-emu/src/lib.rs` (`pub mod discover; pub mod version;`)

- [x] **Step 1: Write the failing test** in `discover/mod.rs`:

```rust
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::{BTreeMap, HashMap};

    /// In-memory machine: files, uninstall entries, Scoop root, PATH, shortcuts, Steam libraries.
    #[derive(Default)]
    pub struct FakeEnv {
        pub files: HashMap<PathBuf, String>, // path -> version ("" = no version)
        pub uninstall: Vec<(String, Option<PathBuf>, Option<PathBuf>)>, // name, InstallLocation, DisplayIcon
        pub scoop: Option<PathBuf>,
        pub path: Vec<PathBuf>,
        pub shortcuts: Vec<PathBuf>, // targets
        pub steam_libraries: Vec<PathBuf>,
        pub common: Vec<PathBuf>,
        pub known: BTreeMap<String, PathBuf>,
    }

    impl DiscoverEnv for FakeEnv { /* each method reads the fields above; list_dir derives
        children from `files` keys; exists checks `files` keys and their parents */ }

    #[test]
    fn finds_a_portable_folder_and_a_scoop_install() {
        let mut env = FakeEnv::default();
        env.common = vec![PathBuf::from(r"D:\Emulation")];
        env.files.insert(PathBuf::from(r"D:\Emulation\PCSX2\pcsx2-qt.exe"), "2.2.0".into());
        env.files.insert(PathBuf::from(r"D:\Emulation\PCSX2\portable.ini"), "".into());
        env.scoop = Some(PathBuf::from(r"C:\Users\u\scoop"));
        env.files.insert(PathBuf::from(r"C:\Users\u\scoop\apps\dolphin\current\Dolphin.exe"), "2412".into());
        let found = discover(&env, &[]);
        let pcsx2 = found.iter().find(|c| c.id == "pcsx2").unwrap();
        assert_eq!(pcsx2.source, Source::Folder);
        assert_eq!(pcsx2.version.as_deref(), Some("2.2.0"));
        let dolphin = found.iter().find(|c| c.id == "dolphin").unwrap();
        assert_eq!(dolphin.source, Source::Scoop);
    }

    #[test]
    fn the_same_executable_is_listed_once() {
        let mut env = FakeEnv::default();
        let exe = PathBuf::from(r"C:\RetroArch-Win64\retroarch.exe");
        env.files.insert(exe.clone(), "1.20.0".into());
        env.path = vec![PathBuf::from(r"C:\RetroArch-Win64")];
        env.shortcuts = vec![exe.clone()];
        let found = discover(&env, &[]);
        assert_eq!(found.iter().filter(|c| c.id == "retroarch").count(), 1);
    }
}
```

Write the `FakeEnv` impl fully (it is test code, keep it simple: `list_dir(p)` returns the direct children of `p` among the keys and their ancestors).

- [x] **Step 2: Run it to verify it fails.** Run: `cargo test -p gu-emu discover`. Expected: FAIL.

- [x] **Step 3: Implement** `mod.rs`:

```rust
//! Emulators already on the machine (standalone spec section 6).

pub mod pick;
pub mod sources;
#[cfg(windows)]
pub mod real;

use crate::detect::{detect, DirEnv, Layout};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    GameUnite,
    Uninstall,
    Scoop,
    Shortcut,
    Path,
    Steam,
    Folder,
    Frontend,
    EsdeRules,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    /// `gu-emu` id.
    pub id: String,
    pub exe: PathBuf,
    pub version: Option<String>,
    pub portable: bool,
    /// Data root (saves, settings), from E0's detection.
    pub data_root: PathBuf,
    pub source: Source,
}

/// The machine, behind a trait for tests.
pub trait DiscoverEnv: DirEnv {
    fn list_dir(&self, dir: &Path) -> Vec<PathBuf>;
    fn file_version(&self, exe: &Path) -> Option<String>;
    /// `(DisplayName, InstallLocation, DisplayIcon)` of the uninstall list.
    fn uninstall_entries(&self) -> Vec<(String, Option<PathBuf>, Option<PathBuf>)>;
    fn scoop_root(&self) -> Option<PathBuf>;
    fn path_dirs(&self) -> Vec<PathBuf>;
    /// Targets of the Start menu shortcuts (user and all users).
    fn shortcut_targets(&self) -> Vec<PathBuf>;
    fn steam_libraries(&self) -> Vec<PathBuf>;
    /// Common emulation folders and other frontends' emulator folders that exist.
    fn common_dirs(&self) -> Vec<PathBuf>;
}

/// `already`: candidates known from elsewhere (GameUnite installs, ES-DE rules), kept first.
pub fn discover(env: &dyn DiscoverEnv, already: &[Candidate]) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = already.to_vec();
    let mut push = |exe: PathBuf, source: Source, out: &mut Vec<Candidate>| {
        if out.iter().any(|c| same_file(&c.exe, &exe)) {
            return;
        }
        let Some(d) = detect(&exe, env) else { return };
        out.push(Candidate {
            id: d.def.id.to_string(),
            version: env.file_version(&exe),
            portable: d.layout == Layout::Portable,
            data_root: d.root,
            exe,
            source,
        });
    };
    for exe in sources::uninstall(env) { push(exe, Source::Uninstall, &mut out); }
    for exe in sources::scoop(env) { push(exe, Source::Scoop, &mut out); }
    for exe in sources::shortcuts(env) { push(exe, Source::Shortcut, &mut out); }
    for exe in sources::path(env) { push(exe, Source::Path, &mut out); }
    for exe in sources::steam(env) { push(exe, Source::Steam, &mut out); }
    for exe in sources::folders(env) { push(exe, Source::Folder, &mut out); }
    out
}

fn same_file(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    n(a) == n(b)
}
```

`sources.rs`: each function returns executables whose file name `crate::known::identify` recognises:
- `uninstall`: `DisplayIcon` (strip `,0`), else the executables at the top of `InstallLocation`;
- `scoop`: `<root>\apps\<app>\current\` top level and one level down;
- `shortcuts`, `path`: as given / executables at the top of each `PATH` folder;
- `steam`: `<library>\steamapps\common\RetroArch\retroarch.exe` and any known executable at the top of a `common\<game>` folder whose name is an emulator name;
- `folders`: a walk of each common dir, depth 3, executables only, skipping `saves`, `roms`, `bios`, `shaders`, `cores`, `system`, `assets` folders (they are big and never hold the emulator).

`pick.rs` stays empty until Task 3. Run `cargo fmt`.

- [x] **Step 4: Run the tests.** Run: `cargo test -p gu-emu`. Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-emu
git commit -m "feat(emu): discover emulators already on the machine"
```

---

### Task 2: The real environment

**Files:**
- Create: `crates/gu-emu/src/discover/real.rs`, `crates/gu-emu/src/version.rs`
- Modify: `crates/gu-emu/Cargo.toml` (`winreg`, `windows` with `Win32_Storage_FileSystem`, `lnk` from crates.io: check its licence is MIT or Apache-2.0 and pin the version)

- [x] **Step 1: Write the failing test** (Windows only) in `version.rs`:

```rust
#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn reads_the_version_of_a_system_executable() {
        let v = super::file_version(std::path::Path::new(r"C:\Windows\System32\notepad.exe"));
        assert!(v.is_some_and(|v| v.chars().next().unwrap().is_ascii_digit()));
    }
}
```

- [x] **Step 2: Run it to verify it fails.** Run: `cargo test -p gu-emu version`. Expected: FAIL.

- [x] **Step 3: Implement.** `version.rs`: `pub fn file_version(exe: &Path) -> Option<String>` with `GetFileVersionInfoSizeW`, `GetFileVersionInfoW`, `VerQueryValueW` on `\` (`VS_FIXEDFILEINFO`, `dwFileVersionMS/LS` → `a.b.c.d`, trailing `.0` parts removed); when the fixed version is `0.0.0.0`, read `\StringFileInfo\<lang><codepage>\ProductVersion` from `\VarFileInfo\Translation`. Emulators that ship no version resource return `None` (the UI then shows the file date). `#[cfg(not(windows))]` returns `None`.

`real.rs`: `RealDiscoverEnv` implements `DirEnv` by delegating to `crate::detect::RealDirs`, and:
- `uninstall_entries`: the three uninstall roots (as in S4's `platform::uninstall_entries`; if S4 is merged, move that function to a small shared crate `gu-winreg` or into `gu-core::platform` and use it from both: do not copy it a second time);
- `scoop_root`: `SCOOP` environment variable, else `%USERPROFILE%\scoop`;
- `path_dirs`: `PATH` split on `;`;
- `shortcut_targets`: `.lnk` files of `%APPDATA%\Microsoft\Windows\Start Menu\Programs` and `%ProgramData%\Microsoft\Windows\Start Menu\Programs`, recursively, target read with the `lnk` crate;
- `steam_libraries`: through `gu_pcgames::steam::library_dirs` (add the dependency, or move `library_dirs` and the VDF reader to a place `gu-emu` can use without a cycle);
- `common_dirs`: those that exist among `C:\Emulators`, `C:\Emulation`, `<each fixed drive>:\Emulation`, `%USERPROFILE%\Emulation`, `%USERPROFILE%\Games`, `C:\RetroBat\emulators`, `<drive>:\RetroBat\emulators`, `%USERPROFILE%\LaunchBox\Emulators`, `<drive>:\LaunchBox\Emulators`, `%APPDATA%\EmuDeck\Emulators` (EmuDeck for Windows: check the real folder on a machine with EmuDeck and fix this entry), and the user's extra folders from the settings (Task 4).
- `file_version`: `crate::version::file_version`.

- [x] **Step 4: Run** `cargo test -p gu-emu` and, on the dev PC, an ignored test that prints `discover(&RealDiscoverEnv, &[])` (`cargo test -p gu-emu real_machine -- --ignored --nocapture`): check that the emulators of the machine are listed, paste the output (paths anonymised) in the PR.

- [x] **Step 5: Commit**

```bash
git add Cargo.toml Cargo.lock crates
git commit -m "feat(emu): Windows sources for emulator discovery and file versions"
```

---

### Task 3: Recommendation among several installs

**Files:**
- Modify: `crates/gu-emu/src/discover/pick.rs`

- [x] **Step 1: Write the failing tests**:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::discover::{Candidate, Source};
    use std::path::PathBuf;

    fn c(exe: &str, version: Option<&str>, source: Source) -> Candidate {
        Candidate { id: "pcsx2".into(), exe: exe.into(), version: version.map(Into::into), portable: true, data_root: PathBuf::from(exe).parent().unwrap().into(), source }
    }

    #[test]
    fn the_user_choice_wins() {
        let list = vec![c(r"A\pcsx2.exe", Some("2.2.0"), Source::Folder), c(r"B\pcsx2.exe", Some("1.6.0"), Source::Folder)];
        let p = pick(&list, Some(&PathBuf::from(r"B\pcsx2.exe")), &|_| 0);
        assert_eq!(p.unwrap().exe, PathBuf::from(r"B\pcsx2.exe"));
    }

    #[test]
    fn then_the_one_with_the_users_saves_then_the_newest() {
        let list = vec![c(r"A\pcsx2.exe", Some("2.2.0"), Source::Folder), c(r"B\pcsx2.exe", Some("1.6.0"), Source::Folder)];
        let saves = |root: &std::path::Path| if root.ends_with("B") { 40 } else { 0 };
        assert_eq!(pick(&list, None, &saves).unwrap().exe, PathBuf::from(r"B\pcsx2.exe"));
        assert_eq!(pick(&list, None, &|_| 0).unwrap().exe, PathBuf::from(r"A\pcsx2.exe"));
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(newer("2.10.0", "2.9.9"));
        assert!(!newer("1.6.0", "1.6.0"));
        assert!(newer("2412", "2409"));
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-emu pick`. Expected: FAIL.

- [x] **Step 3: Implement**: `pub fn pick<'a>(list: &'a [Candidate], chosen: Option<&Path>, user_files: &dyn Fn(&Path) -> usize) -> Option<&'a Candidate>`: the chosen path if it is in the list; else the candidate whose data root holds the most user files (`user_files` counts files in its saves and memory card folders: the caller computes it from E0's file roles); else GameUnite's own install; else the newest version (`newer` compares dot-separated numbers, missing parts as 0); else the first. `pub fn conflicts(list) -> Vec<&str>`: ids with more than one candidate.

- [x] **Step 4: Run the tests.** Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates/gu-emu
git commit -m "feat(emu): recommend one install when an emulator is found several times"
```

---

### Task 4: Use what was found

**Files:**
- Create: `crates/gu-app/src/discover.rs`
- Modify: `crates/gu-app/src/settings.rs`, `crates/gu-app/src/pipeline.rs` (`load_sources` adds the chosen executables to the rules), `crates/gu-app/src/emulators.rs`
- Modify: `src-tauri/src/state.rs` (run at start-up in the background, then when the user asks)

- [x] **Step 1: Write the failing tests** in `discover.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use gu_emu::discover::{Candidate, Source};

    #[test]
    fn chosen_executables_go_in_front_of_the_rules() {
        let mut rules = gu_esde::find_rules::FindRules::default();
        let chosen = vec![Candidate {
            id: "pcsx2".into(),
            exe: r"D:\Emulation\PCSX2\pcsx2-qt.exe".into(),
            version: None,
            portable: true,
            data_root: r"D:\Emulation\PCSX2".into(),
            source: Source::Folder,
        }];
        add_found(&mut rules, &chosen);
        let first = &rules.emulators["PCSX2"][0];
        assert_eq!(first.entries, vec![r"D:\Emulation\PCSX2\pcsx2-qt.exe".to_string()]);
    }

    #[test]
    fn the_cache_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let f = Found { at: 5, candidates: vec![] };
        save(tmp.path(), &f).unwrap();
        assert_eq!(load(tmp.path()), Some(f));
    }
}
```

- [x] **Step 2: Run them to verify they fail.** Run: `cargo test -p gu-app discover`. Expected: FAIL.

- [x] **Step 3: Implement.**
  - Settings: `EmulatorSettings { paths: BTreeMap<String, PathBuf>, extra_dirs: Vec<PathBuf> }` under `settings.emulators` (check whether E1 already has an `emulators` settings struct and extend it rather than adding a second one).
  - `discover.rs`: `Found { at: i64, candidates: Vec<Candidate> }` saved as `emulators_config_dir()/found.json`; `run(paths, settings) -> Found` builds `already` from E1's installs (`Source::GameUnite`) and from resolving each emulator's ES-DE rule names with the current rules (`Source::EsdeRules`), runs `discover` with `RealDiscoverEnv` (extra dirs added to `common_dirs`), saves; `chosen(found, settings) -> Vec<Candidate>` applies `pick` per id; `add_found(rules, chosen)` inserts a `StaticPath` rule with the executable at index 0 of every ES-DE name of the emulator (`def.esde_rules`), like `emulators::add_installed`.
  - `load_sources`: after the existing rules are built, `add_installed` then `add_found` (so the order of rules is: chosen > GameUnite install > ES-DE rules > built-in). A user who chose a path for an emulator sees it win even over GameUnite's own copy.
  - `state.rs`: at start-up, if `found.json` is older than 7 days or missing, run discovery on a background thread, then invalidate the cached `Sources` (as `import_now` does with `*locked(&self.sources) = None`).
  - `EmulatorRow`: `found` becomes `candidates: Vec<CandidateRow>` (exe, version, source, portable, chosen, recommended) — keep `found` (the chosen exe) for compatibility with the existing UI code until Task 6.

- [x] **Step 4: Run the tests.** Run: `cargo test --workspace`. Expected: PASS.

- [x] **Step 5: Commit**

```bash
git add crates src-tauri
git commit -m "feat(app): use the emulators found on the machine, user choice first"
```

---

### Task 5: Default command = first emulator present

**Files:**
- Modify: `crates/gu-app/src/resolve.rs`

- [x] **Step 1: Write the failing test** (copy the setup of the module's command-choice tests): a system with commands `A` (`%EMULATOR_PCSX2% …`) and `B` (`%EMULATOR_RETROARCH% …`), only RetroArch present in the fake `HostEnv`, no user or ES-DE choice: `prepare` picks `B`. With a user choice of `A`, `A` is picked even if PCSX2 is missing (the launch error screen then offers to install it, as today).
- [x] **Step 2: Run it to verify it fails.** Run: `cargo test -p gu-app resolve`. Expected: FAIL (picks `A`).
- [x] **Step 3: Implement**: in `prepare`, after `prefs.extend(p.emulator_prefs())`, push `first_present(def, &src.rules, env)`: the label of the first command whose `%EMULATOR_X%` is found by `gu_launcher::find::find_emulator` (no core check: a missing core is installed on demand by E1). `choose_command` already falls back to the first command when no preference matches.
- [x] **Step 4: Run the tests.** Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add crates/gu-app
git commit -m "feat(app): a system's default command uses the first emulator present"
```

---

### Task 6: Emulators screen

**Files:**
- Modify: `src-tauri/src/commands.rs`, `state.rs` (`discover_now`, `choose_emulator_path(id, path | null)`, `add_emulator_dir(path)`)
- Modify: `ui/src/views/Emulators.svelte`, `ui/src/lib/emulators.ts`, `ui/src/lib/emulators.test.ts`, i18n files

- [x] **Step 1: Write the failing Vitest tests** in `emulators.test.ts`: the status line of a row ("Installed by GameUnite · 2.2.0", "Found: D:\Emulation\PCSX2 · 2.2.0 · portable", "Found twice: choose" when `candidates.length > 1` and no choice), and the order of candidates in the choice (recommended first, then by version).
- [x] **Step 2: Run them to verify they fail.** Run: `npm --prefix ui run test`. Expected: FAIL.
- [x] **Step 3: Implement**: the row shows the status line; A on a row with several candidates opens a `ChoiceModal` (existing component) listing them with their source and version and "Recommended" on the first; choosing calls `choose_emulator_path`. A "Search again" action at the top runs `discover_now` with a spinner; "Add a folder to search" uses S1's `FolderPicker` if S1 is merged, else a text field (on-screen keyboard). i18n keys under `emu.found.*`.
- [x] **Step 4: Run** `npm --prefix ui run test && npm --prefix ui run check`. Expected: PASS.
- [x] **Step 5: Commit**

```bash
git add src-tauri ui
git commit -m "feat(ui): emulators found on the machine, choice between several installs"
```

---

### Task 7: Manual test and PR

**Files:**
- Create: `docs/manual-tests/standalone-s2.md`

- [x] **Step 1: Manual test**:
  1. PC with a portable RetroArch in `D:\Emulation`, PCSX2 from Scoop, Dolphin from its installer, RetroArch from Steam: all found, right source and version; games launch with them without installing anything.
  2. Two PCSX2 (old in `C:\Emulators`, new from Scoop), saves only in the old one: the old one is recommended; choosing the new one is remembered after a restart.
  3. A RetroBat or LaunchBox install: its emulators are found.
  4. Nothing on the PC: nothing found, E1's install offers unchanged.
  5. Discovery time on the dev PC (target: under 5 s; write it in the PR).
- [x] **Step 2: Full check**: `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm --prefix ui run test && npm --prefix ui run check && npm run e2e`. Expected: PASS.
- [x] **Step 3: Commit and open the PR** "feat: emulator discovery (standalone S2)".

---

## Self-review against the spec

| Spec | Where |
|---|---|
| Sources: gu-emu table, uninstall keys, Scoop, Start menu, PATH, Steam, common folders, other frontends, ES-DE rules | Tasks 1, 2, 4 (`winget`/MSIX: emulators are not shipped there today; left out, noted in the PR) |
| Version and layout through E0's detection | Tasks 1, 2 |
| Conflicts shown once with a recommendation (newest, the one with the saves), choice stored | Tasks 3, 4, 6 |
| Default command uses the first emulator present; missing ones offered by E1 | Task 5 (E1's offers unchanged) |
