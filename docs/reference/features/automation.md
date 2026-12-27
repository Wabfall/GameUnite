# Scripts and command line · Scripts et ligne de commande

What a tinkerer plugs in, without GameUnite knowing about it.

FR: Ce qu'un bricoleur branche, sans que GameUnite ait à le connaître.

## Promises

- **P1** Scripts run at start, quit, before and after a game, around the screensaver and after a library update.
  FR: Des scripts tournent au démarrage, à la fermeture, avant et après un jeu, autour de l'écran de veille et après une mise à jour de la bibliothèque.
  Test: `e2e/tests/launch.spec.ts › game-start and game-end: their messages are shown`; `crates/gu-events/src/lib.rs › lists_scripts_in_name_order`
  Decisions: D6
- **P2** A script can show a message, and one that runs before a game can stop its launch.
  FR: Un script peut afficher un message, et celui qui tourne avant un jeu peut annuler son lancement.
  Test: `e2e/tests/launch.spec.ts › a script that exits with code 2 cancels the launch`
- **P3** A script that hangs is stopped and does not block a game.
  FR: Un script bloqué est arrêté et n'empêche pas un jeu de partir.
  Test: `crates/gu-events/src/lib.rs › slow_scripts_are_stopped`
- **P4** The command line lists, resolves and starts games without the interface.
  FR: La ligne de commande liste, résout et lance des jeux sans l'interface.
  Test: `crates/gu-app/tests/cli.rs › import_list_and_resolve_on_the_console`; `crates/gu-app/src/cli/mod.rs › game_arguments`

## Out of scope

- **O1** Scripts on Android.
  FR: Les scripts sur Android.
- **O2** Synchronising saves: an outside tool does it, called by a script.
  FR: Synchroniser les sauvegardes : un outil extérieur s'en charge, appelé par un script.
  Decisions: D6

## Screens

`settings.advanced`
