# Remote play · Jouer à distance

Play here a game that runs on a PC of the house.

FR: Jouer ici à un jeu qui tourne sur un PC de la maison.

## Promises

- **P1** A PC on the same network is found alone, and pairs with a six-digit code shown on its screen.
  FR: Un PC du même réseau est trouvé seul, et s'associe avec un code à six chiffres affiché sur son écran.
  Test: `e2e/tests/remote.spec.ts › a pairing request shows its code on the host`; `crates/gu-link/src/pairing.rs › a_right_code_gives_a_token_once`; `crates/gu-link/src/mdns.rs › announce_and_browse_find_each_other`; `e2e/tests/two-devices.spec.ts › a device pairs with a PC, plays one of its games there, and the time counts on both`
- **P2** Its games join the library, with their images, once each.
  FR: Ses jeux rejoignent la bibliothèque, avec leurs images, une seule fois chacun.
  Test: `crates/gu-remote/src/client.rs › a_host_library_lands_in_the_client_with_its_image`; `crates/gu-library/src/remote.rs › a_local_pc_game_with_the_same_store_key_is_not_duplicated`
- **P3** Play wakes the PC, starts the game and shows it, with nothing to do on the PC.
  FR: « Jouer » réveille le PC, lance le jeu et l'affiche, sans rien faire sur le PC.
  Test: `crates/gu-remote/src/play.rs › a_sleeping_host_is_woken_and_probed_every_second`; `crates/gu-remote/src/play.rs › an_awake_host_connects_starts_and_streams`; `e2e/tests/two-devices.spec.ts › a device pairs with a PC, plays one of its games there, and the time counts on both`
  By hand: `docs/manual-tests/remote-r3.md`
- **P4** The Moonlight, Sunshine or Apollo already there is used; when there is none, one is installed and set up.
  FR: Le Moonlight, Sunshine ou Apollo déjà présent est utilisé ; sinon, un est installé et réglé.
  Test: `crates/gu-remote/src/moonlight.rs › the_users_moonlight_wins_over_the_installed_copy`; `crates/gu-remote/src/host_prep.rs › the_app_is_written_into_an_existing_streamer_only`; `crates/gu-remote/src/host_prep.rs › installing_apollo_does_everything_else_too`
  Decisions: D31
- **P5** The picture has the size chosen in Moonlight, else the size of this screen.
  FR: L'image a la taille choisie dans Moonlight, sinon celle de cet écran.
  Test: `crates/gu-remote/src/moonlight_settings.rs › the_resolution_chosen_in_moonlight_wins_over_the_screen`; `crates/gu-remote/src/moonlight.rs › a_macbooks_camera_band_is_left_out_of_the_stream`
- **P6** When the game ends, or fails, the menus come back and say what happened; a game that never began is not counted as played.
  FR: Quand le jeu se termine, ou échoue, les menus reviennent et disent ce qui s'est passé ; un jeu qui n'a jamais commencé n'est pas compté.
  Test: `e2e/tests/remote.spec.ts › a streamed game has the whole screen until it ends, then the menus come back`; `crates/gu-remote/src/play.rs › a_game_that_never_began_is_not_counted_as_played`; `crates/gu-remote/src/play.rs › a_host_that_never_wakes_fails_with_a_fix`
  Decisions: D36
- **P7** When the PC cannot start the game, the screen says why and what to do; "Try again" asks the PC again, never this device.
  FR: Quand le PC ne peut pas lancer le jeu, l'écran dit pourquoi et quoi faire ; « Réessayer » redemande au PC, jamais à cet appareil.
  Test: `ui/src/lib/launch.test.ts › says in the player's language why a game did not start on its PC, and asks the PC again`
- **P8** On Android, the game opens in Moonlight or Artemis, whichever is installed; with both, the one that works is kept.
  FR: Sur Android, le jeu s'ouvre dans Moonlight ou Artemis, selon celui qui est installé ; avec les deux, celui qui marche est gardé.
  Test: `crates/gu-app/src/android.rs › the_streaming_application_is_the_installed_one_then_the_one_that_works`; `crates/gu-app/src/android.rs › a_device_without_a_client_or_a_pc_without_a_streamer_says_which`
- **P9** Closing the game here closes it on the PC.
  FR: Fermer le jeu ici le ferme sur le PC.
  Test: `crates/gu-remote/src/play.rs › closing_the_game_here_closes_it_on_the_host_and_keeps_its_time`; `e2e/tests/two-devices.spec.ts › the PC busy with another game says which; a game is left from the device; a PC is forgotten`
- **P10** The page of a game that is here and on a PC says where it plays, and the choice is kept for that game.
  FR: La fiche d'un jeu présent ici et sur un PC dit d'où il se joue, et le choix est gardé pour ce jeu.
  Test: `ui/src/lib/sources.test.ts › the player's choice wins, then the setting, then what is there`; `e2e/tests/phone.spec.ts › where to play is kept for each game`; `crates/gu-app/src/resolve.rs › play_starts_where_the_player_chose_as_far_as_the_game_is_there`
  Decisions: D49, D50
- **P11** Whatever the PC is doing, Play goes to the game: GameUnite closed there opens by itself and stays open afterwards, a session left open is taken back, the same game goes on where it was. Another game already open there is never closed; its name is given.
  FR: Quoi que fasse le PC, « Jouer » mène au jeu : GameUnite fermé là-bas s'ouvre tout seul et reste ouvert ensuite, une session laissée ouverte est reprise, le même jeu continue où il en était. Un autre jeu déjà ouvert là-bas n'est jamais fermé ; son nom est donné.
  Test: `crates/gu-app/tests/remote_cases.rs › gameunite_closed_on_the_pc`; `crates/gu-app/tests/remote_cases.rs › a_gameunite_session_left_paused`; `crates/gu-app/tests/remote_cases.rs › another_game_runs_already`; `src-tauri/src/stream_session.rs › a_gameunite_started_by_the_stream_does_not_close_with_it`
  By hand: `docs/manual-tests/remote-r3.md`
  Decisions: D53
- **P12** A PC that does not answer is said not to answer, never to be asleep; one that is on is said to be on, also with GameUnite closed there.
  FR: Un PC qui ne répond pas est dit « Ne répond pas », jamais « En veille » ; un PC allumé est dit allumé, même si GameUnite y est fermé.
  Test: `crates/gu-remote/src/client.rs › a_silent_host_is_not_said_to_be_asleep`; `ui/src/lib/remote.test.ts › says what a paired host answered, and never that a silent one is asleep`
  Decisions: D58
- **P13** On a network that does not lead to the PC (another house, a VPN that is off), Play says so at once instead of waiting for the PC to wake up.
  FR: Sur un réseau qui ne mène pas au PC (une autre maison, un VPN coupé), « Jouer » le dit tout de suite au lieu d'attendre le réveil du PC.
  Test: `crates/gu-app/tests/remote_cases.rs › this_device_is_on_another_network`; `crates/gu-app/tests/remote_cases.rs › the_wrong_house_wakes_the_pc_for_the_next_try`; `crates/gu-remote/src/network.rs › another_house_with_the_same_addresses_is_elsewhere`; `crates/gu-remote/src/network.rs › mobile_data_is_elsewhere_and_the_vpn_is_not`
  By hand: `docs/manual-tests/remote-r3.md`
  Decisions: D58
- **P14** The steps of a launch are ticked when they are done: a PC being woken is not connected yet.
  FR: Les étapes d'un lancement sont cochées quand elles sont faites : un PC qu'on réveille n'est pas encore connecté.
  Test: `crates/gu-app/tests/remote_cases.rs › waking_up_comes_before_the_connection`; `e2e/tests/remote.spec.ts › a PC being woken is not said to be connected`
- **P15** When its port is taken by another program, the PC tries again until it is free: the other devices find it without a new start.
  FR: Quand son port est pris par un autre programme, le PC réessaie jusqu'à ce qu'il se libère : les autres appareils le trouvent sans redémarrer.
  Test: `e2e/tests/remote.spec.ts › the other devices find it once the port is free`

## Out of scope

- **O1** Playing from outside the house without a VPN.
  FR: Jouer depuis l'extérieur de la maison sans VPN.
- **O2** Delay, picture and sound of the stream: Moonlight, Sunshine and the network make them.
  FR: Le délai, l'image et le son de la diffusion : c'est l'affaire de Moonlight, de Sunshine et du réseau.
  Decisions: D19
- **O3** A console, or a PC without GameUnite, as the one that sends the game.
  FR: Une console, ou un PC sans GameUnite, comme appareil qui envoie le jeu.

## Depends on

`moonlight`, `artemis`, `sunshine`, `apollo`

## Screens

`game.remote`, `game.where`, `game.copies`, `play.remote-failed`, `play.remote-away`, `remote.connecting`, `remote.moonlight-pin`, `settings.remote`
