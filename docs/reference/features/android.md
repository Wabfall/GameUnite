# Android · Android

GameUnite as the home of a phone or a handheld.

FR: GameUnite comme accueil d'un téléphone ou d'une console portable.

## Promises

- **P1** The games installed on the device are listed with their icon, and no other app.
  FR: Les jeux installés sur l'appareil sont listés avec leur icône, et aucune autre app.
  Test: `crates/gu-device/src/android_apps.rs › games_are_kept_and_other_apps_dropped`; `crates/gu-device/src/android_apps.rs › launchers_and_streaming_clients_are_not_games`
- **P2** A ROM opens directly in its emulator: the installed one, whichever it is.
  FR: Une ROM s'ouvre directement dans son émulateur : celui qui est installé, quel qu'il soit.
  Test: `crates/gu-app/src/resolve.rs › android_options_are_the_installed_apps`; `crates/gu-app/src/resolve.rs › android_prefers_an_installed_standalone_app_over_a_retroarch_core`; `crates/gu-launcher/src/intent.rs › retroarch_command_becomes_an_intent`
  By hand: `docs/manual-tests/android-a1.md`
- **P3** A RetroArch core that a console needs is installed by GameUnite: Android asks once for access to RetroArch, then the game starts by itself.
  FR: Le cœur RetroArch dont une console a besoin est installé par GameUnite : Android demande une fois l'accès à RetroArch, puis le jeu démarre seul.
  Test: `crates/gu-device/src/retroarch_android.rs › a_missing_core_is_downloaded_then_handed_over_whole`; `ui/src/lib/corechoice.test.ts › asks once for the folder, then does the rest`; `ui/src/lib/corechoice.test.ts › falls back on RetroArch's own menu when the download fails, without trying again by itself`
  Decisions: D45
- **P4** The ROM folder is chosen with Android's own picker, on the device or on a card.
  FR: Le dossier des ROM se choisit avec le sélecteur d'Android, sur l'appareil ou sur une carte.
  Test: `crates/gu-app/tests/saf.rs › a_saf_tree_and_the_same_folder_give_the_same_games`; `crates/gu-setup/src/steps.rs › android_rom_folders_are_picked_instead_of_probed`
  Decisions: D21
- **P5** PC games open in GameNative when it is installed.
  FR: Les jeux PC s'ouvrent dans GameNative s'il est installé.
  Test: `crates/gu-app/src/resolve.rs › gamenative_starts_eligible_pc_games_only`; `crates/gu-device/src/gamenative.rs › the_intent_carries_source_and_id`
  Decisions: D27
- **P6** GameUnite can be chosen as the device's home screen.
  FR: GameUnite peut être choisi comme écran d'accueil de l'appareil.
  By hand: `docs/manual-tests/android-a0.md`
- **P7** By touch, Android's navigation bar stays on screen, so that its Back is one gesture away; with a controller and in a game, GameUnite takes the whole screen.
  FR: Au doigt, la barre de navigation d'Android reste à l'écran : son geste « Retour » marche du premier coup ; à la manette et en jeu, GameUnite prend tout l'écran.
  Decisions: D51
  By hand: `docs/manual-tests/android-a0.md`

## Out of scope

- **O1** Closing a game, seeing whether it still runs, or quitting it with a combo.
  FR: Fermer un jeu, savoir s'il tourne encore ou le quitter avec une combinaison.
- **O2** Setting up an emulator that keeps its settings in its private folder: GameUnite says what to set by hand.
  FR: Régler un émulateur qui garde ses réglages dans son dossier privé : GameUnite dit quoi régler à la main.
- **O3** Processors that are not ARM 64 bits.
  FR: Les processeurs autres qu'ARM 64 bits.

## Depends on

`emulators`, `retroarch`, `gamenative`, `obtainium`

## Screens

`settings.startup`
