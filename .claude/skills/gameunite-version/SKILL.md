---
name: gameunite-version
description: Bump GameUnite's version number everywhere it lives (Cargo.toml, Cargo.lock, src-tauri/tauri.conf.json, ui/package.json, ui/package-lock.json) - a minor bump 0.x+1 for a big change, a patch bump 0.x.y+1 for a small one, or an explicit version. Use it whenever Wabfall asks to pass GameUnite to a new version, to bump/monter the version, to tag a release or a milestone ("passe en 0.4.0", "version 0.3.1", "monte en 0.4"), even if he does not name the files.
---

# Bump GameUnite's version

The version lives in five places and they must all agree, otherwise the app, the installer, the Android APK and the TypeScript package report different numbers. `scripts/bump.mjs` updates them in one go and keeps `Cargo.lock` in sync.

Reply to Wabfall in French, short; the files and commits stay in English (`AGENTS.md`).

## Choose the bump

- **Minor** (`0.x+1`, e.g. 0.3.0 → 0.4.0): a big change - a new feature, a finished milestone or plan, anything worth a release note.
- **Patch** (`0.x.y+1`, e.g. 0.3.0 → 0.3.1): a small change - a fix, a polish, docs, a small UI tweak.
- **Explicit**: if he gives a number ("0.4.2"), use it as is, whatever the size of the change.
- **Release candidate**: a version to test before a public release takes a pre-release suffix (`0.5.0-rc.1`, then `rc.2`…); the final release is the explicit number without it (`0.5.0`). `scripts/release-local.mjs` publishes a suffixed version as a GitHub pre-release, which only installed release candidates are offered.

If the prompt does not make the size obvious ("bump la version" with no context), ask one short French question: "grosse évolution (0.4.0) ou petit changement (0.3.1) ?" Do not guess.

## Run it

From the repository root:

```sh
node .claude/skills/gameunite-version/scripts/bump.mjs minor    # or patch, or 0.4.2
```

Add `--dry-run` to print the target version and the files it would touch without writing. The script also runs `cargo update --workspace --offline` so `Cargo.lock` follows the workspace version (it finds `%USERPROFILE%\.cargo\bin\cargo.exe` when cargo is not on `PATH`).

Then check what changed:

```sh
git diff --stat
git diff
```

Expected: `Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json`, `ui/package-lock.json` (two version fields) and `Cargo.lock` (one line per workspace crate). Anything else - especially test fixtures such as the example strings in `src-tauri/src/android_update.rs` - was not touched on purpose: do not "fix" them.

## After

- Do not commit, rebuild or open a PR unless he asks. When he asks for a commit: `chore(release): 0.4.0` (Conventional Commits).
- A rebuild is `npm run tauri build`; the installer name follows the version (`GameUnite_<version>_x64-setup.exe`). The Android APK reads `tauri.conf.json` too, so nothing else to change there.
- If `npm ci --prefix ui` later fails on a locked `node_modules` file, that is unrelated to the version - it is a running process holding a native module.
