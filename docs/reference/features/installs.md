# Installs and downloads · Installations et téléchargements

Install an owned game from its page and follow it until Play.

FR: Installer un jeu possédé depuis sa fiche et le suivre jusqu'à « Jouer ».

## Promises

- **P1** An install is followed from Install to Play, with its progress, speed and time left.
  FR: Une installation est suivie d'« Installer » à « Jouer », avec sa progression, sa vitesse et le temps restant.
  Test: `e2e/tests/downloads.spec.ts › a Steam install is followed from Install to Play`; `crates/gu-downloads/src/speed.rs › speed_and_eta_over_a_window`
  Decisions: D18
- **P2** Before it starts, the page says the size, the folder and the free space.
  FR: Avant de commencer, la fiche dit la taille, le dossier et la place libre.
  Test: `crates/gu-app/src/pc_library.rs › the_folder_is_the_users_choice_else_a_proposed_one`; `crates/gu-app/src/disks.rs › the_drive_is_the_longest_mount_prefix`
  By hand: `docs/manual-tests/installs-d1.md`
- **P3** Downloads go one at a time per store, can be paused, put first or removed, and stop while a game runs.
  FR: Les téléchargements passent un par un et par boutique, se mettent en pause, en tête ou se retirent, et s'arrêtent pendant un jeu.
  Test: `src-tauri/src/downloads.rs › one_tool_download_runs_at_a_time_per_store`; `src-tauri/src/downloads.rs › queue_actions_move_remove_and_pause`
  By hand: `docs/manual-tests/installs-d2.md`
- **P4** Cancelling deletes only what that download wrote.
  FR: Annuler ne supprime que ce que ce téléchargement a écrit.
  Test: `crates/gu-downloads/src/tool.rs › cancel_never_deletes_outside_the_library`; `crates/gu-downloads/src/tool.rs › cancel_kills_and_deletes_only_the_game_folder`
- **P5** The queue of a paired PC is shown and can be used from here.
  FR: La file d'un PC associé est affichée et s'utilise d'ici.
  Test: `crates/gu-app/src/remote_client.rs › a_host_queue_is_fetched_and_an_install_is_forwarded`
- **P6** A download that stopped says why, with the room to free when the drive is full, and starts again with one button.
  FR: Un téléchargement arrêté dit pourquoi, avec la place à libérer si le disque est plein, et repart avec un seul bouton.
  Test: `src-tauri/src/downloads.rs › a_download_that_failed_starts_again`; `ui/src/lib/downloads.test.ts › says how much is to free, and where`

## Out of scope

- **O1** Skipping Steam's own confirmation, or the client of the stores that have no open tool.
  FR: Éviter la confirmation de Steam, ou le client des boutiques qui n'ont pas d'outil ouvert.
- **O2** Pausing an install that runs inside another client: that client does it.
  FR: Mettre en pause une installation qui se fait dans un autre client : c'est lui qui le fait.

## Depends on

`steam`, `epic`, `gog`, `legendary`, `gogdl`

## Screens

`game.install`, `game.downloading`, `downloads`, `downloads.empty`
