# Controllers · Manettes

Everything in GameUnite with a controller, and the same controller ready in every emulator.

FR: Tout GameUnite à la manette, et la même manette prête dans chaque émulateur.

## Promises

- **P1** Every screen can be used with a controller only, on-screen keyboard included.
  FR: Chaque écran s'utilise à la manette seule, clavier à l'écran compris.
  Test: `e2e/tests/navigation.spec.ts › down changes rows, the row above fades out, up finds the tile left behind`; `e2e/tests/library.spec.ts › on-screen keyboard usable with a controller`
  By hand: `docs/manual-tests/milestone-1b.md`
- **P2** The keyboard and the mouse do the same, and the focus never moves under a still cursor.
  FR: Clavier et souris font pareil, et la sélection ne bouge jamais sous un curseur immobile.
  Test: `e2e/tests/navigation.spec.ts › the keyboard does the same: arrows, Enter, Esc`; `e2e/tests/navigation.spec.ts › a mouse event without movement (still cursor) does not take the focus`
- **P3** The buttons drawn on screen are those of the connected controller.
  FR: Les boutons dessinés à l'écran sont ceux de la manette branchée.
  Test: `e2e/tests/settings.spec.ts › glyphs: those of the connected controller`; `crates/gu-input/src/thread.rs › when_a_pad_leaves_the_glyphs_follow_the_one_left`
- **P4** Every action can be moved to another button or key; taking a used button swaps the two.
  FR: Chaque action peut aller sur un autre bouton ou une autre touche ; prendre un bouton occupé échange les deux.
  Test: `crates/gu-input/src/profile.rs › assigning_swaps_with_the_previous_button`; `e2e/tests/settings.spec.ts › keyboard: G does Favorite instead of F`
- **P5** Before a game, players 1 to 4 are set up in the emulator, with the same shortcuts everywhere.
  FR: Avant un jeu, les joueurs 1 à 4 sont réglés dans l'émulateur, avec les mêmes raccourcis partout.
  Test: `crates/gu-pads/src/adapters/retroarch.rs › players_and_hotkeys`; `crates/gu-pads/src/adapters/pcsx2.rs › pcsx2_player_one_and_hotkeys`; `crates/gu-pads/src/adapters/dolphin.rs › gamecube_wii_and_hotkeys`
  By hand: `docs/manual-tests/emulation-e2.md`
- **P6** Buttons follow their position, except a Nintendo controller on a Nintendo console, which follows the letters.
  FR: Les boutons suivent leur position, sauf une manette Nintendo sur une console Nintendo, qui suit les lettres.
  Test: `crates/gu-pads/src/model.rs › nintendo_pads_on_nintendo_consoles_go_by_label`
- **P7** The controller plugged in first is player 1, and the order can be changed.
  FR: La première manette branchée est le joueur 1, et l'ordre se change.
  Test: `crates/gu-pads/src/players.rs › saved_order_first_then_connection_order`; `crates/gu-pads/src/players.rs › making_a_pad_player_one`
- **P8** On a phone, the last thing used decides: fingers, and nothing is selected; the controller, and its buttons show. The first press after the fingers only shows where you are.
  FR: Sur un téléphone, le dernier utilisé décide : le doigt, et rien n'est sélectionné ; la manette, et ses boutons s'affichent. Le premier appui après le doigt montre seulement où tu es.
  Test: `e2e/tests/phone.spec.ts › a pad's first press shows the selection, the next one acts; a tap takes it away`; `e2e/tests/phone.spec.ts › the bar's tab touched after the pad opens that tab, not the game behind it`; `e2e/tests/phone.spec.ts › the pad starts from what the finger scrolled to, and nothing moves`; `e2e/tests/phone.spec.ts › Android's Back gesture goes back at once, a pad plugged in or not`
  Decisions: D48

## Out of scope

- **O1** Setting the controllers of PC games: the game or Steam does it.
  FR: Régler les manettes des jeux PC : le jeu ou Steam s'en charge.
- **O2** More than four players.
  FR: Plus de quatre joueurs.
- **O3** Motion, pointer and special accessories, beyond what the emulator does alone.
  FR: Mouvements, pointeur et accessoires spéciaux, au-delà de ce que l'émulateur fait seul.

## Depends on

`emulators`, `sdl`

## Screens

`players`, `settings.gamepads`, `settings.controls`, `settings.keyboard`, `dialog.capture`
