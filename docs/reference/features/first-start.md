# First start · Premier démarrage

From a bare device to a first game, with a controller only.

FR: D'un appareil vierge au premier jeu, avec la manette seule.

## Promises

- **P1** The setup opens by itself on a first start, comes back if it was interrupted, and never again once finished.
  FR: L'assistant s'ouvre seul au premier démarrage, revient s'il a été interrompu, et plus jamais une fois terminé.
  Test: `e2e/tests/setup.spec.ts › l'assistant s'ouvre, revient s'il est interrompu, puis ne revient plus`; `src-tauri/src/commands/setup.rs › a_first_start_opens_the_setup_until_it_is_answered`
- **P2** It asks how you play, then shows only the screens that serve it.
  FR: Il demande comment tu joues, puis ne montre que les écrans utiles.
  Test: `ui/src/lib/setup.test.ts › shows only the screens of the ways chosen`
  Decisions: D28
- **P3** Every step can be skipped and is found again in the settings.
  FR: Chaque étape peut être passée et se retrouve dans les réglages.
  Test: `e2e/tests/setup.spec.ts › Y passe toutes les étapes et les Réglages les listent`
- **P4** ROM folders already on the device are proposed with the number of games; code folders and saves are not taken for games.
  FR: Les dossiers de ROM déjà présents sont proposés avec leur nombre de jeux ; les dossiers de code et les sauvegardes ne sont pas pris pour des jeux.
  Test: `crates/gu-app/src/setup/probe.rs › finds_roms_folders_and_counts_games_per_system`; `crates/gu-app/src/setup/probe.rs › code_and_saves_are_not_taken_for_games`
  Decisions: D16
- **P5** Each console with games says if it is ready, or what is missing.
  FR: Chaque console qui a des jeux dit si elle est prête, ou ce qui manque.
  Test: `crates/gu-app/src/setup/steps.rs › emulators_are_present_installable_guided_or_manual`; `crates/gu-app/src/setup/steps.rs › bios_are_not_needed_missing_or_ok`
- **P6** At the end, the collection is installed and the first game opens.
  FR: À la fin, la collection est installée et le premier jeu s'ouvre.
  Test: `e2e/tests/setup.spec.ts › A jusqu'au bout installe la collection et ouvre le jeu`
- **P7** On a phone, the setup opens on a first start and only then.
  FR: Sur un téléphone, l'assistant s'ouvre au premier démarrage, et seulement là.
  Test: `src-tauri/src/commands/setup.rs › a_setup_gone_through_without_a_folder_does_not_come_back`
  By hand: `docs/manual-tests/android-a0.md`
- **P8** The button that goes on is on screen from the start, on a handheld and on a phone held sideways too.
  FR: Le bouton pour continuer est à l'écran dès le début, sur une console portable et un téléphone couché aussi.
  Test: `e2e/tests/setup.spec.ts › « Continuer » est à l'écran sur une console portable et un téléphone couché`
- **P9** Consoles and emulators are said by their name, never by the id GameUnite uses for them, even before the first import.
  FR: Les consoles et les émulateurs sont dits par leur nom, jamais par l'identifiant que GameUnite leur donne, même avant le premier import.
  Test: `e2e/tests/setup.spec.ts › les consoles trouvées ont leur nom avant même le premier import`; `crates/gu-app/src/setup/steps.rs › an_emulator_is_named_whoever_installs_it`; `src-tauri/src/state/tests.rs › a_console_without_games_has_its_name`; `ui/src/lib/setup.test.ts › is said by its name, with the system files still missing`
- **P10** On a TV or a computer, a collection found on the device is offered in sight, above the button that goes on.
  FR: Sur une télé ou un ordinateur, la collection trouvée sur l'appareil est proposée sans défiler, au-dessus du bouton pour continuer.
  Test: `e2e/tests/setup.spec.ts › la collection à reprendre se voit au-dessus de « Continuer » sur une télé`

## Out of scope

- **O1** Finding ROMs, BIOS or keys for the player.
  FR: Trouver des ROM, des BIOS ou des clés à la place du joueur.
  Decisions: D11
- **O2** The first run of an emulator that insists on asking its own questions.
  FR: Le premier démarrage d'un émulateur qui tient à poser ses propres questions.

## Depends on

`emulators`, `steam`, `epic`, `moonlight`, `sunshine`, `apollo`

## Screens

`setup.welcome`, `setup.profile`, `setup.stores`, `setup.roms`, `setup.emulators`, `setup.remote`, `setup.host`, `setup.summary`
