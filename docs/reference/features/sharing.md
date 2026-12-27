# Sharing this PC · Partager ce PC

Let another device of the house play the games of this one.

FR: Laisser un autre appareil de la maison jouer aux jeux de celui-ci.

## Promises

- **P1** Off until the player turns it on.
  FR: Désactivé tant que le joueur ne l'active pas.
  Test: `crates/gu-app/src/settings.rs › remote_defaults_are_off_and_clear_of_sunshine`
- **P2** A new device needs a code read on this screen; wrong codes are limited, and a device can be removed.
  FR: Un nouvel appareil a besoin d'un code lu sur cet écran ; les essais sont limités, et un appareil peut être retiré.
  Test: `crates/gu-link/src/pairing.rs › codes_expire_and_attempts_are_limited`; `crates/gu-link/src/pairing.rs › revoking_a_device_invalidates_its_token`; `crates/gu-link/src/client.rs › only_the_pinned_certificate_is_accepted`
- **P3** One question prepares everything on the PC: the streaming app, the firewall and the wake-up over the network.
  FR: Une seule question prépare tout sur le PC : l'app de diffusion, le pare-feu et le réveil par le réseau.
  Test: `crates/gu-remote/src/host_prep.rs › one_script_installs_then_opens_then_writes_the_app`; `crates/gu-remote/src/firewall.rs › the_script_removes_the_old_rules_then_opens_private_and_the_public_subnet`
  By hand: `docs/manual-tests/remote-r1.md`
- **P4** What the player already set in Sunshine or Apollo is kept.
  FR: Ce que le joueur a déjà réglé dans Sunshine ou Apollo est gardé.
  Test: `crates/gu-remote/src/apollo.rs › adds_the_app_and_keeps_every_other_entry`; `crates/gu-remote/src/apollo.rs › an_unreadable_file_changes_nothing`
  Decisions: D31
- **P5** The PC games and the consoles that have an emulator are shared; consoles can be left out.
  FR: Les jeux PC et les consoles qui ont un émulateur sont partagés ; on peut en exclure.
  Test: `crates/gu-app/src/remote_host.rs › shares_owned_pc_games_and_systems_with_an_emulator`; `e2e/tests/settings.spec.ts › the shared consoles and an empty list open and close`
- **P6** The code never leaves the device where it is typed, and another computer of the network cannot pair in its place.
  FR: Le code ne quitte jamais l'appareil où il est tapé, et un autre ordinateur du réseau ne peut pas s'associer à sa place.
  Test: `crates/gu-link/src/client.rs › a_computer_that_relays_the_pairing_gets_no_token`; `crates/gu-link/src/client.rs › the_code_is_never_sent_to_a_host_that_only_knows_the_old_way`
  Decisions: D60

## Out of scope

- **O1** Sharing from Android: the system cannot send a game.
  FR: Partager depuis Android : le système ne peut pas envoyer un jeu.
- **O2** Copying game files from one device to another.
  FR: Copier des fichiers de jeu d'un appareil à l'autre.

## Depends on

`sunshine`, `apollo`

## Screens

`remote.code`, `settings.host`, `dialog.report`
