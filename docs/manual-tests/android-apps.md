# Manual checks: native Android games and GameNative (android-apps)

This page is for the S24 (and any Android handheld). Nothing here was run on a device yet;
it lists what to check and what is still unknown. No automated check covers the device side:
the intent extras, the package lookups and the import are covered by the Rust unit tests of
`gu-launcher`, `gu-systems`, `gu-app` and `gu-library`, and the plugin's pure helpers by
`:gu-android:testDebugUnitTest`.

## What this delivers

1. **Native Android games.** Installed apps that Android classifies as games
   (`ApplicationInfo.CATEGORY_GAME`, or the legacy `FLAG_IS_GAME`) are listed automatically in the
   **Android** system (`androidgames`), with their icon (and their TV banner when the app has one).
   Starting one launches it through its launch activity; play time comes from the usual intent
   session (`UsageStatsManager` by package).
   - **Every app** (Settings > Library, Android only, "Every app, not only games"): every
     launchable app is listed too. GameUnite itself, the emulators of the catalogue and the
     packages in `androidApps.exclude` are never listed.
   - ES-DE's `.app` files (a text file holding a package name) still work in `androidapps` and
     `androidgames`. When both exist, the automatic games are added to the scanned system.
2. **PC games through GameNative** (`app.gamenative`: Steam and GOG games run on Android through
   Wine/Box64). A PC game with a Steam or GOG store key gets a **Play with GameNative** button
   first, followed by **Play on <host>** when a paired host shares the game. A note under the
   button says the game must be installed in GameNative.
3. **Shortcut files and `.desktop` files.**
   - ES-DE's `.steam`, `.gog`, `.epic` and `.amazon` files: a text file whose first non-empty line
     is the game's numeric id. For example, the file `ROMs/steam/Portal 2.steam` containing
     `620` starts Portal 2 (Steam id 620) through GameNative. Only Steam and GOG ids are sent to
     GameNative (see the limits below).
   - Winlator and WinNative `.desktop` shortcuts in `ROMs/windows` go through the catalogue
     commands that already exist.

## The GameNative intent

Sources:

- GameNative `app/src/main/AndroidManifest.xml` (master): `.MainActivity`, exported, `singleTop`,
  action `app.gamenative.LAUNCH_GAME`, category `DEFAULT`.
- GameNative `utils/IntentLaunchManager.kt` (master): extra `app_id` is an **int** (read with
  `getIntExtra`, rejected when 0 or below); extra `game_source` is a string, upper-cased, one of
  the `GameSource` names (`STEAM`, `GOG`, `EPIC`, `AMAZON`, `CUSTOM_GAME`), `STEAM` when missing.
  Optional extras `exe`, `exec_args`, `container_config` (JSON) are not sent by GameUnite.
  GameNative's own game id is `"${gameSource}_$appId"`. It also accepts
  `gamenative://run?appid=…&gamesource=…`, which GameUnite does not use.
- ES-DE `resources/systems/android/es_systems.xml` (master): the GameNative command is
  `%EMULATOR_GAMENATIVE% %ACTION%=app.gamenative.LAUNCH_GAME %EXTRA_game_source%=STEAM
  %EXTRAINTEGER_app_id%=%INJECT%=%ROM%` (one per source), and the find rule `GAMENATIVE` resolves
  to `app.gamenative/.MainActivity`.

GameUnite sends exactly that: action `app.gamenative.LAUNCH_GAME`, string extra `game_source`
(`STEAM` or `GOG`), int extra `app_id`, component `app.gamenative/.MainActivity` (from the
`GAMENATIVE` find rule). The id is read from the store key `steam:<digits>` or `gog:<digits>`.

## Limits

- **GameNative's library is private.** GameUnite does not read it. It only knows the Steam and
  GOG games through the Steam owned list (GameUnite's own Steam login) or through the paired host.
  A game installed in GameNative but absent from those lists is not listed for GameNative.
- **Epic ids in GameNative are its own**, so GameUnite does not send Epic games to GameNative
  from the library. Epic only works through `.epic` files, whose number is taken as GameNative's
  id; this is unverified.
- **Not installed in GameNative:** GameNative is expected to open the game's page, but this is
  unverified. The manual check below records what it really shows.
- Ubisoft, EA, Battle.net and Xbox games have no GameNative path.
- GameUnite does not close GameNative when the game ends; the usual Android return to GameUnite
  applies.

## Checklist (S24)

- [ ] An installed Android game (e.g. a Play Store game) appears in "Android" with its icon and starts; play time counted after coming back.
- [ ] A non-game app does not appear; with "Every app" it does.
- [ ] GameUnite and the installed emulators do not appear.
- [ ] A Steam game shared by the PC shows "Play with GameNative" and "Play on <PC>"; GameNative starts that game.
- [ ] Same game not installed in GameNative: what GameNative shows (write it in the doc).
- [ ] A `.steam` file (`620`) in `ROMs/steam` appears and starts through GameNative.

## Results

Not run yet. Record here, for each item above, the date, the Android version, the GameNative
version and what GameNative actually displayed for the not-installed game.
