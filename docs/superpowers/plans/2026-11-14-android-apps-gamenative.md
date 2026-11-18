# Android native games and PC games through GameNative

> **Status:** done, merged into `main` in November 2026. Boxes still open are checks on real hardware or with real accounts (see `docs/manual-tests/`), not code left to write.

Branch `android-apps`, worktree `GameUnite-android-apps`, from `origin/main` (`fb92744`).

## Goal

On Android, GameUnite lists and starts:

1. **Native Android games**: installed apps Android classifies as games (`ApplicationInfo.CATEGORY_GAME` or the legacy `FLAG_IS_GAME`), automatically, in the `androidgames` system, with their icon. Optionally every launchable app (`androidapps`). ES-DE's `.app` files (a text file holding a package name) work too.
2. **PC games through GameNative** (`app.gamenative`, Steam/GOG/Epic games on Android through Wine/Box64): a Steam or GOG game of the library (owned list, or shared by a paired host) gets a "Play with GameNative" action next to "Play on <host>". ES-DE's `.steam`, `.gog`, `.epic`, `.amazon` shortcut files (a text file holding the game's numeric id) and Winlator / WinNative `.desktop` shortcuts work through the catalog commands that already exist.

## Facts checked (sources)

- GameNative `app/src/main/AndroidManifest.xml` (master): `.MainActivity`, exported, `singleTop`, intent filter action `app.gamenative.LAUNCH_GAME` + category `DEFAULT`. `utils/IntentLaunchManager.kt`: extras `app_id` (**int**, `getIntExtra`, rejected when ≤ 0), `game_source` (string, upper-cased, must be a `GameSource` name, defaults to `STEAM`), optional `exe`, `exec_args`, `container_config` (JSON). The game id becomes `"${gameSource}_$appId"`. Also `gamenative://run?appid=…&gamesource=…`.
- ES-DE `resources/systems/android/es_systems.xml` (master): `steam` extensions `.desktop .pcgame .steam`; `windows` extensions `.amazon .desktop .epic .gog .pcgame .steam`; `androidapps` / `androidgames` extensions `.app .APP`, command `%ANDROIDAPP%=%FILEINJECT%`. GameNative commands: `%EMULATOR_GAMENATIVE% %ACTION%=app.gamenative.LAUNCH_GAME %EXTRA_game_source%=STEAM %EXTRAINTEGER_app_id%=%INJECT%=%ROM%` (and `EPIC`, `GOG`, `AMAZON`, `CUSTOM_GAME`). Find rule `GAMENATIVE` → `app.gamenative/.MainActivity`.
- GameUnite already has those commands in `catalog/systems.json` and `app.gamenative` in the manifest `<queries>`, but `%INJECT%` and `%FILEINJECT%` are rejected by `gu-launcher` (`unsupported_catalog_variables_are_errors`), and the catalog only has the desktop extensions (`.bat .lnk .url`) for `steam`, `windows`, `epic`, and `.7z .zip` for the Android systems.
- Android 11 package visibility: an `<intent>` element with `MAIN` + `LAUNCHER` in `<queries>` makes every launcher app visible without `QUERY_ALL_PACKAGES` (Play policy allows it).

Unverified, to check on the device: what GameNative does with the id of a game that is not installed in it (expected: its game page).

## Design

- `%INJECT%=<var>` and `%FILEINJECT%`: the value is the text of the game file (first non-empty line, trimmed, BOM removed, at most 4 KiB read). On Android the file is read through `Storage::read_head` (SAF). `IntentCtx` gets `rom_content: Option<&str>`; a template that needs it without content is `IntentError::NeedsFileContent`.
- Catalog: `System.extensionsByPlatform` (`{"android": [...]}`), which **replaces** `extensions` on that platform (ES-DE's per-platform files replace too). Filled for `steam`, `windows`, `epic` (same list as `windows`, minus nothing: `.amazon .desktop .epic .gog .pcgame .steam`), `androidapps`, `androidgames` (`.app`).
- An intent with a package and neither activity nor action (`%ANDROIDAPP%=com.foo`) starts the package's launch activity: Kotlin uses `getLaunchIntentForPackage`, then `getLeanbackLaunchIntentForPackage`.
- Native apps: the plugin's new `apps` command returns launchable apps (`package`, `activity`, `label`, `isGame`, `updatedAt`); `appIcon` writes the icon (and the TV banner when there is one) as PNG files. `src-tauri` exports the icons to `<media>/android/<package>.png` (re-exported when the app was updated after the file) and passes the list to the import. `gu-app::android_apps` (pure) selects the apps (games, or all when `androidApps.allApps`; never GameUnite itself, never an emulator of the catalog, never what `androidApps.exclude` lists) and builds the `androidgames` import system: path `android:<package>`, `launch_uri` `android:<package>/<activity>`, cover and marquee = icon, fanart = banner. When the ROM scan also built `androidgames` (ES-DE `.app` files), the automatic games are appended to it.
- GameNative for PC games: `gu-app::gamenative` (pure) maps a store key to an intent: `steam:<digits>` → `game_source=STEAM`, `gog:<digits>` → `GOG`; anything else (Epic app names, Ubisoft…) is not eligible. The component comes from the `GAMENATIVE` find rule through the Android `HostEnv`.
  - A local `pcgames` row on Android: Play starts GameNative, installed or not (the flag describes the PC).
  - A remote-only row (shared by a host) needs its store key: migration `0012_store_key.sql` adds `games.store_key`, written by `sync_remote` from `RemoteGame.key`; `LaunchPrefs` and `GameDetail` expose it. `prepare_at(.., PlayLocation::Local, ..)` on such a row on Android gives the GameNative intent.
  - `GameDetail.local_runner: Option<String>` (`"GameNative"`) when the build is Android, GameNative is installed and the key is eligible. The game page shows "Play with GameNative" first and keeps "Play on <host>".
- Settings: `AndroidAppsSettings { games: bool (true), all_apps: bool (false), exclude: Vec<String> }` in `gu-app::android_apps`, field `android_apps` of `Settings`; Settings screen, Library group, Android only: "Installed Android games" and "Every app". i18n prefix `androidApps.*`.
- Play time: unchanged, the existing intent session (`app-resumed`, `UsageStatsManager` by package).

## Tasks

Run `cargo` with `-j 2` (the PC is short on commit memory). Test first, one commit per task at least.

### Task 1: `%INJECT%` and `%FILEINJECT%` in `gu-launcher` — haiku
Files: `crates/gu-launcher/src/intent.rs`, every `IntentCtx { .. }` literal in the workspace (`rg "IntentCtx \{"`).
- [x] `IntentCtx.rom_content: Option<&'a str>`; `IntentError::NeedsFileContent` ("this command reads the game file, which could not be read").
- [x] In `expand_value`: a value `%INJECT%=<anything>` and the bare value `%FILEINJECT%` give `first_line(content)`; `first_line` strips a UTF-8 BOM, skips blank lines, trims.
- [x] Tests: GameNative command with content `" 620\n"` → `Extra::Int(620)`, `game_source` `STEAM`, package `app.gamenative`, activity `app.gamenative.MainActivity`; `%ANDROIDAPP%=%FILEINJECT%` with content `com.foo.game` → package `com.foo.game`, no activity; `%ANDROIDAPP%=%FILEINJECT%` with `com.foo/.Main` → activity `com.foo.Main`; no content → `NeedsFileContent`; remove the two from `unsupported_catalog_variables_are_errors`.

### Task 2: per-platform extensions in the catalog — sonnet
Files: `crates/gu-systems/src/lib.rs`, `convert.rs` (and wherever a `System` becomes a `SystemDef` for the running platform; read `gu-core::Platform`), `catalog/systems.json`, `catalog/SYSTEMS.md` if it documents fields.
- [x] `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] extensions_by_platform: BTreeMap<String, Vec<String>>`; a helper `System::extensions_for(platform) -> &[String]`; the `SystemDef` built for a platform uses it. `from_esde` keeps `previous`'s map.
- [x] Data: android lists above for `steam`, `windows`, `epic`, `androidapps`, `androidgames`.
- [x] Tests: `steam` on Android accepts `.steam`, on Windows `.bat`; catalog loads; the existing catalog round-trip test still passes.

### Task 3: launch activity of a bare package (Kotlin) — haiku
File: `plugins/gu-android/android/src/main/java/app/gameunite/android/GuAndroidPlugin.kt` (`launchIntent`).
- [x] When `activity`, `action` and `data` are all absent: `packageManager.getLaunchIntentForPackage(pkg) ?: getLeanbackLaunchIntentForPackage(pkg)`, reject "no launch activity in <pkg>" if null; then the same extras and flags.

### Task 4: list launchable apps and export icons (plugin) — sonnet
Files: `GuAndroidPlugin.kt` (new commands, or a new `Apps.kt` helper with a pure part unit-tested like `PadEvents`), `plugins/gu-android/src/{lib,mobile,desktop}.rs`, `plugins/gu-android/permissions/` (the plugin's command permissions: follow how `packages` is allowed), `src-tauri/gen/android/app/src/main/AndroidManifest.xml` and the `manifest_queries_every_catalog_android_package` test's expectations.
- [x] `<queries>`: `<intent><action MAIN/><category LAUNCHER/></intent>` and the same with `LEANBACK_LAUNCHER`.
- [x] `apps` → `[{package, activity, label, isGame, updatedAt}]` (`queryIntentActivities` for both categories, one entry per package, LAUNCHER first; `isGame` = `category == CATEGORY_GAME` (API 26+) or `FLAG_IS_GAME`; `updatedAt` = `lastUpdateTime / 1000`).
- [x] `appIcon {package, icon, banner}` writes `loadIcon` at 256 px and, when `loadBanner` is not null, the banner at its own size, as PNG; returns `{icon: bool, banner: bool}`. Adaptive icons drawn on a transparent bitmap.
- [x] Rust: `AndroidApp { package, activity, label, is_game, updated_at }` (Deserialize, camelCase) in `lib.rs`; `apps()` / `app_icon()` in `mobile.rs`; desktop stubs return an error like the others.

### Task 5: `gu-app::android_apps` (pure) and the import — sonnet
Files: new `crates/gu-app/src/android_apps.rs`, `lib.rs` (one `pub mod` line), `settings.rs` (one field line), `pipeline.rs`, `resolve.rs`, callers of `run_import_with_steam`.
- [x] `AndroidAppsSettings` (serde camelCase, defaults above). `pub struct AppEntry { package, activity, label, is_game, icon: Option<PathBuf>, banner: Option<PathBuf> }` (gu-app must not depend on the plugin).
- [x] `select(apps, settings, emulator_packages, own_package) -> Vec<AppEntry>`; `emulator_packages(rules: &FindRules) -> HashSet<String>` (the package part of every Android `androidpackage` entry).
- [x] `import_system(apps, order) -> ImportSystem` for `androidgames` (name "Android", full name "Android Games", manufacturer "Google"), games sorted by label, `source` `"android"`.
- [x] `run_import_with_steam` takes `android: &[AppEntry]` (empty on desktop); `build_batch` appends the games to an existing `androidgames` system or adds the system.
- [x] `resolve::prepare_at`: a row whose path starts with `android:` → `Plan::Intent` with package and activity from `launch_uri`, action `android.intent.action.MAIN`, category `android.intent.category.LAUNCHER`, no flags.
- [x] On Android, read `rom_content` for the intent (`src.storage.read_head(&game_loc, 4096)`, only when the template contains `INJECT%`).
- [x] Tests: selection (game kept, non-game dropped unless all apps, GameUnite and an emulator dropped, exclude), import system shape, merge with a scanned `androidgames`, the `android:` plan (prepare logic tested through a pure helper `android_app_plan(launch_uri)`).

### Task 6: GameNative for store keys — sonnet
Files: new `crates/gu-app/src/gamenative.rs`, `resolve.rs`, `crates/gu-library/migrations/0012_store_key.sql`, `crates/gu-library/src/{remote.rs,query.rs}`, the execution-order migration table.
- [x] `gamenative::source_of(key) -> Option<(&'static str, i64)>`: `steam:<digits>` → `("STEAM", n)`, `gog:<digits>` → `("GOG", n)`, else None (also n ≤ 0). `gamenative::intent(component, key) -> Option<IntentSpec>`: action `app.gamenative.LAUNCH_GAME`, extras `game_source`, `app_id` (Int).
- [x] Migration: `ALTER TABLE games ADD COLUMN store_key TEXT;` `sync_remote` writes `RemoteGame.key` on insert and update; `LaunchPrefs.store_key` (the row's own path for a local `pcgames` row, else the column); `GameDetail.store_key`.
- [x] `prepare_at`, Android only (`cfg(target_os = "android")`), location Local: a `pcgames` row (local or remote-only) with an eligible key and GameNative found (`find_emulator(&src.rules, "GAMENATIVE", ..)`) → `Plan::Intent`; the `installed` check does not apply then. Without GameNative: the current behaviour.
- [x] Tests: `source_of`, `intent`, migration + `sync_remote` stores the key, `LaunchPrefs.store_key` for both row kinds.

### Task 7: wiring in `src-tauri` — sonnet
Files: `src-tauri/src/state.rs` (`import_now`, game detail), new `src-tauri/src/android_apps.rs` (Android only), `commands*.rs` only if a command is needed.
- [x] Before the import on Android (and when `android_apps.games || all_apps`): `apps()`, icons exported to `paths.media_dir().join("android")` when missing or older than `updated_at`, then `AppEntry` list to `run_import_with_steam`. Errors are logged, the import goes on without the apps.
- [x] `GameDetail.local_runner`: Android + `gamenative::source_of(store_key).is_some()` + `app.gamenative` in `installed_packages()` → `Some("GameNative")`. Add the field to the `GameDetail` struct where it is defined (`gu-library` or `gu-app`), `#[ts(optional)]`-free plain `Option<String>`, bindings regenerated.
- [x] The Android own package (`app.gameunite…`, from the plugin's `filesDir` parent or the tauri identifier for Android: check `src-tauri/tauri.android.conf.json` / `gen/android/app/build.gradle.kts` `applicationId`) passed to `select`.

### Task 8: interface — sonnet
Files: `ui/src/views/Game.svelte`, `ui/src/lib/settings/sections.ts` (+ its test), `ui/src/lib/i18n/{en,fr}.json` (block `androidApps.*` at the end), bindings.
- [x] Game page: when `d.localRunner` is set, the primary button is "Play with GameNative" (`ui.launch(g.id, g.name, null, "play", "local")`), shown also for a remote-only row and for a not-installed PC row (instead of `InstallPanel` / `RemoteInstallPanel`), followed by "Play on <host>" when `remote` exists. Under it a small note: "The game must be installed in GameNative."
- [x] Settings, Library group, only when the capabilities say Android (follow how other Android-only items are gated): toggles `androidApps.games` ("Installed Android games") and `androidApps.allApps` ("Every app, not only games"); changing them re-imports like the other library toggles.
- [x] FR: « Jouer avec GameNative », « Le jeu doit être installé dans GameNative. », « Jeux Android installés », « Toutes les applis, pas seulement les jeux ».
- [x] `npm --prefix ui run check`, `npm --prefix ui test`.

### Task 9: docs and manual checks — haiku
- [x] `docs/` user doc for Android (find the existing Android page): native games, `.app`, GameNative (actions, ES-DE shortcut files with the id inside, Winlator `.desktop`), the unverified point above.
- [x] Manual checks list at the end of this plan.

## Manual checks (S24)

- [ ] An installed Android game (e.g. a Play Store game) appears in "Android" with its icon and starts; play time counted after coming back.
- [ ] A non-game app does not appear; with "Every app" it does.
- [ ] GameUnite and the installed emulators do not appear.
- [ ] A Steam game shared by the PC shows "Play with GameNative" and "Play on <PC>"; GameNative starts that game.
- [ ] Same game not installed in GameNative: what GameNative shows (write it in the doc).
- [ ] A `.steam` file (`620`) in `ROMs/steam` appears and starts through GameNative.
