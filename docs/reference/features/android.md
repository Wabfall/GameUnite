# Android · Android

GameUnite as the home of a phone or a handheld.

FR: GameUnite comme accueil d'un téléphone ou d'une console portable.

## Promises

- **P1** The games installed on the device are listed with their icon, and no other app.
  FR: Les jeux installés sur l'appareil sont listés avec leur icône, et aucune autre app.
  Test: `crates/gu-app/src/android_apps.rs › games_are_kept_and_other_apps_dropped`; `crates/gu-app/src/android_apps.rs › launchers_and_streaming_clients_are_not_games`
- **P2** A ROM opens directly in its emulator: the installed one, whichever it is.
  FR: Une ROM s'ouvre directement dans son émulateur : celui qui est installé, quel qu'il soit.
  Test: `crates/gu-app/src/resolve.rs › android_options_are_the_installed_apps`; `crates/gu-app/src/resolve.rs › android_prefers_an_installed_standalone_app_over_a_retroarch_core`; `crates/gu-launcher/src/intent.rs › retroarch_command_becomes_an_intent`
  By hand: `docs/manual-tests/android-a1.md`
- **P3** A console that RetroArch cannot run, for want of its core, is said so before the launch.
  FR: Une console que RetroArch ne peut pas lancer, faute de cœur, est signalée avant le lancement.
  Test: `crates/gu-app/src/retroarch_android.rs › the_play_store_version_says_which_cores_it_has`; `ui/src/lib/launch.test.ts › asks once for a core it cannot see`
- **P4** The ROM folder is chosen with Android's own picker, on the device or on a card.
  FR: Le dossier des ROM se choisit avec le sélecteur d'Android, sur l'appareil ou sur une carte.
  Test: `crates/gu-app/tests/saf.rs › a_saf_tree_and_the_same_folder_give_the_same_games`; `crates/gu-app/src/setup/steps.rs › android_rom_folders_are_picked_instead_of_probed`
  Decisions: D21
- **P5** PC games open in GameNative when it is installed.
  FR: Les jeux PC s'ouvrent dans GameNative s'il est installé.
  Test: `crates/gu-app/src/resolve.rs › gamenative_starts_eligible_pc_games_only`; `crates/gu-app/src/gamenative.rs › the_intent_carries_source_and_id`
  Decisions: D27
- **P6** GameUnite can be chosen as the device's home screen.
  FR: GameUnite peut être choisi comme écran d'accueil de l'appareil.
  By hand: `docs/manual-tests/android-a0.md`

## Out of scope

- **O1** Closing a game, seeing whether it still runs, or quitting it with a combo.
  FR: Fermer un jeu, savoir s'il tourne encore ou le quitter avec une combinaison.
- **O2** Writing in the private folder of another app: only an emulator that keeps its settings in shared storage is set up automatically.
  FR: Écrire dans le dossier privé d'une autre app : seul un émulateur qui garde ses réglages dans le stockage partagé est réglé automatiquement.
- **O3** Processors that are not ARM 64 bits.
  FR: Les processeurs autres qu'ARM 64 bits.

## Depends on

`emulators`, `retroarch`, `gamenative`, `obtainium`

## Screens

`settings.startup`
