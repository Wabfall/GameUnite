# Launching a game · Lancer un jeu

One press on Play, the game has the whole screen, and the menus come back when it ends.

FR: Une pression sur « Jouer », le jeu a tout l'écran, et les menus reviennent quand il se termine.

## Promises

- **P1** The game runs, the session ends with it, and its play time is counted.
  FR: Le jeu tourne, la session se termine avec lui, et le temps de jeu est compté.
  Test: `e2e/tests/launch.spec.ts › Play: the game runs, the session ends, play time is counted and written for ES-DE`; `crates/gu-launcher/src/process.rs › children_keep_the_game_running_after_the_parent_exits`
- **P2** The game or the menus: never both on screen.
  FR: Le jeu ou les menus : jamais les deux à l'écran.
  Test: `e2e/tests/remote.spec.ts › a streamed game has the whole screen until it ends, then the menus come back`; `e2e/tests/console.spec.ts › the UI sleeps during the game and wakes up at the end`
  Decisions: D36
- **P3** A game that cannot start says why and offers what to do: install the emulator, try another one, choose the missing core.
  FR: Un jeu qui ne peut pas démarrer dit pourquoi et propose quoi faire : installer l'émulateur, en essayer un autre, choisir le cœur manquant.
  Test: `e2e/tests/launch.spec.ts › missing emulator: what is wrong, in one line`; `e2e/tests/launch.spec.ts › a game that closes at once: the end of its log is shown, and folds away`; `e2e/tests/launch.spec.ts › closing within 3 s: error screen with the exit code and the alternative emulator`; `ui/src/lib/launch.test.ts › offers to install the missing emulator`
- **P4** An empty file or an encrypted 3DS dump is announced before the launch.
  FR: Un fichier vide ou une copie 3DS chiffrée est annoncé avant le lancement.
  Test: `crates/gu-app/src/rom_check.rs › an_empty_file_cannot_start`; `crates/gu-app/src/rom_check.rs › an_encrypted_3ds_dump_is_told_apart_from_a_decrypted_one`; `e2e/tests/phone.spec.ts › an empty file: what is wrong and how to go on, instead of a Play that would fail`
- **P5** The emulator can be chosen for one game or for a console, and the choice is kept.
  FR: L'émulateur se choisit pour un jeu ou pour une console, et le choix est gardé.
  Test: `e2e/tests/launch.spec.ts › choosing a game's emulator: saved, written as altemulator, then Default`; `crates/gu-app/tests/launch.rs › emulator_choice_lists_the_system_commands`; `e2e/tests/phone.spec.ts › a console on a phone: its emulator is in the options, one button away`
- **P6** Select + Start pressed twice closes the game, from any controller; the game's screen closes it too, after a question.
  FR: Select + Start deux fois ferme le jeu, depuis n'importe quelle manette ; l'écran du jeu le ferme aussi, après une question.
  Test: `crates/gu-input/src/combo.rs › two_presses_within_three_seconds_fire_on_release`; `e2e/tests/launch.spec.ts › the game screen closes the game, after a question`; `crates/gu-app/tests/play.rs › stop_request_closes_then_kills`
- **P7** A game on several discs is one game, with a choice of disc.
  FR: Un jeu en plusieurs disques est un seul jeu, avec le choix du disque.
  Test: `e2e/tests/more.spec.ts › the .m3u is the game, its discs are not listed; Disc: picks a disc`; `crates/gu-app/tests/launch.rs › discs_without_a_playlist_are_offered_too`
- **P8** A second launch during a game is refused.
  FR: Un second lancement pendant un jeu est refusé.
  Test: `e2e/tests/launch.spec.ts › a second launch during a game is refused`
- **P9** On Android, play time is counted from the moment the game opens to the return to GameUnite.
  FR: Sur Android, le temps de jeu est compté de l'ouverture du jeu au retour dans GameUnite.
  Test: `crates/gu-app/src/android.rs › the_session_ends_at_the_next_app_resumed`; `crates/gu-app/src/android.rs › usage_stats_replace_the_interval`

## Out of scope

- **O1** Closing a game on Android, or the exit combo there: the system does not allow it.
  FR: Fermer un jeu sur Android, ou la combinaison pour quitter : le système ne le permet pas.
- **O2** A crash inside a game or an emulator: GameUnite reports it, it cannot repair it.
  FR: Un plantage dans un jeu ou un émulateur : GameUnite le signale, il ne peut pas le réparer.

## Depends on

`emulators`, `retroarch`, `steam`, `gamenative`

## Screens

`game`, `game.empty-file`, `game.options`, `game.emulator`, `play.running`, `play.ended`, `play.no-emulator`, `play.crash`, `play.core`, `settings.launch`
