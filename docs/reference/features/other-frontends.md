# Other frontends · Autres frontends

Come from ES-DE or another launcher without losing anything.

FR: Venir d'ES-DE ou d'un autre lanceur sans rien perdre.

## Promises

- **P1** ES-DE, RetroBat, LaunchBox, Pegasus, Playnite and OpenEmu are found and their games' information is taken over, after a preview.
  FR: ES-DE, RetroBat, LaunchBox, Pegasus, Playnite et OpenEmu sont trouvés et leurs informations reprises, après un aperçu.
  Test: `e2e/tests/library-roots.spec.ts › Pegasus metadata is found, previewed, then merged into the game`; `crates/gu-frontends/tests/launchbox.rs › reads_games_media_playlist_and_play_data`; `crates/gu-frontends/tests/playnite.rs › reads_an_emulated_library_with_play_data_and_media`; `crates/gu-frontends/tests/retrobat.rs › reads_gamelists_media_and_collections`; `crates/gu-frontends/src/openemu.rs › reads_titles_paths_play_counts_and_covers`
- **P2** Importing changes nothing in the other frontend.
  FR: L'import ne change rien dans l'autre frontend.
  Test: `crates/gu-app/tests/frontends.rs › a_dry_run_changes_nothing`
  By hand: `docs/manual-tests/standalone-s5.md`
- **P3** ES-DE can be kept up to date: only what changed in GameUnite is written, never while ES-DE runs, with a backup.
  FR: ES-DE peut être tenu à jour : seul ce qui a changé dans GameUnite est écrit, jamais pendant qu'ES-DE tourne, avec une copie de secours.
  Test: `crates/gu-app/src/esde_sync.rs › writes_only_queued_fields_and_waits_for_es_de`; `crates/gu-esde/src/write.rs › changes_only_the_given_fields`; `crates/gu-app/tests/collections_sync.rs › collections_go_to_es_de_files_and_settings`
  Decisions: D2, D9
- **P4** A file that cannot be read is left alone and reported.
  FR: Un fichier illisible est laissé tel quel et signalé.
  Test: `crates/gu-app/src/esde_sync.rs › unreadable_gamelist_is_left_alone_and_kept_queued`; `crates/gu-frontends/tests/launchbox.rs › a_malformed_platform_file_only_adds_a_warning`

## Out of scope

- **O1** ES-DE's themes.
  FR: Les thèmes d'ES-DE.
- **O2** Writing back to a frontend other than ES-DE.
  FR: Réécrire dans un autre frontend qu'ES-DE.

## Depends on

`es-de`, `retrobat`, `launchbox`, `pegasus`, `playnite`, `openemu`

## Screens

`import-frontend`
