# Updates of GameUnite · Mises à jour de GameUnite

A new version is offered, checked and installed from the app.

FR: Une nouvelle version est proposée, vérifiée et installée depuis l'app.

## Promises

- **P1** A new version is offered at start-up and installed only if the player says so.
  FR: Une nouvelle version est proposée au démarrage et installée seulement si le joueur le veut.
  Test: `crates/gu-app/src/settings.rs › update_endpoint_defaults_to_the_github_release`; `src-tauri/src/android_update.rs › a_newer_release_is_offered`
- **P2** A release candidate is offered only to those who have one, then the final version.
  FR: Une version candidate n'est proposée qu'à ceux qui en ont une, puis la version finale.
  Test: `src-tauri/src/releases.rs › a_release_never_looks_at_pre_releases`; `src-tauri/src/releases.rs › a_release_candidate_is_older_than_its_release`; `src-tauri/src/android_update.rs › a_release_candidate_is_offered_the_next_one`
- **P3** A version appears only when every platform's file is there and its signature is right.
  FR: Une version n'apparaît que lorsque les fichiers de toutes les plateformes sont là et bien signés.
  Test: `scripts/release-local.test.mjs › a complete release has a file to update from on every platform`; `scripts/release-local.test.mjs › a release file is checked against its signature or its checksum`
  Decisions: D40
- **P4** An update keeps the library, the settings, the emulators and the paired devices.
  FR: Une mise à jour garde la bibliothèque, les réglages, les émulateurs et les appareils associés.
  Test: `crates/gu-library/src/lib.rs › migrating_an_old_database_makes_a_backup`; `crates/gu-app/src/settings.rs › partial_file_keeps_defaults`
  By hand: `docs/manual-tests/milestone-5.md`
- **P5** After an update, GameUnite starts again by itself, with its window.
  FR: Après une mise à jour, GameUnite se rouvre tout seul, avec sa fenêtre.
  Test: `src-tauri/src/updates.rs › the_version_an_update_starts_shows_its_window_once`
  By hand: `docs/building.md`

## Out of scope

- **O1** Going back to an older version from the app: the library may already have been converted.
  FR: Revenir à une version plus ancienne depuis l'app : la bibliothèque a pu être convertie.

## Depends on

`github`

## Screens

`settings.about`, `licenses`
