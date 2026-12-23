# Emulators · Émulateurs

Found if they are there, installed if they are not, set up either way.

FR: Trouvés s'ils sont là, installés sinon, réglés dans les deux cas.

## Promises

- **P1** Emulators already on the device are found and used, wherever they were installed.
  FR: Les émulateurs déjà présents sont trouvés et utilisés, où qu'ils soient installés.
  Test: `crates/gu-emu/src/discover/mod.rs › finds_a_portable_folder_and_a_scoop_install`; `crates/gu-emu/src/discover/mod.rs › linux_flatpaks_appimages_and_path_binaries_are_found`; `crates/gu-emu/src/discover/mod.rs › macos_bundles_in_applications_and_the_caskroom_are_found`; `crates/gu-app/src/emulators.rs › on_android_an_emulator_is_found_by_its_installed_package`
  Decisions: D31
- **P2** A missing one is installed from its official source, after its SHA-256 is checked.
  FR: Un émulateur manquant est installé depuis sa source officielle, après contrôle de son empreinte SHA-256.
  Test: `e2e/tests/emulators.spec.ts › installer un émulateur depuis un catalogue local`; `crates/gu-install/src/download.rs › a_wrong_hash_deletes_everything`
  Decisions: D12
- **P3** The build made for this device's processor is used, and never with cores made for another one.
  FR: La version faite pour le processeur de l'appareil est utilisée, et jamais avec des cœurs faits pour un autre.
  Test: `crates/gu-emu/src/discover/pick.rs › a_native_build_beats_a_newer_translated_one`; `crates/gu-launcher/src/find.rs › a_core_of_another_architecture_is_passed_over_then_named`; `crates/gu-install/src/cores.rs › cores_follow_the_architecture_of_retroarch`
  Decisions: D35
- **P4** Its settings stay the player's: a backup first, no change while it runs, a key changed by hand left alone, the original files on request.
  FR: Ses réglages restent ceux du joueur : copie de secours d'abord, rien pendant qu'il tourne, un réglage changé à la main respecté, les fichiers d'origine sur demande.
  Test: `crates/gu-emu/src/apply.rs › writes_owns_and_backs_up_once`; `crates/gu-emu/src/apply.rs › refuses_while_the_emulator_runs`; `crates/gu-emu/src/apply.rs › a_hand_change_is_left_alone`; `crates/gu-emu/src/apply.rs › release_gives_the_files_back_byte_for_byte`
  Decisions: D14
- **P5** An update keeps saves and settings, and a new version is announced.
  FR: Une mise à jour garde sauvegardes et réglages, et une nouvelle version est annoncée.
  Test: `crates/gu-install/src/installs.rs › install_update_uninstall`; `crates/gu-install/src/live.rs › finds_a_newer_github_release_with_its_published_digest`
- **P6** On Android, an install goes through the Play Store, F-Droid or the system's installer, and asks for the permission first.
  FR: Sur Android, une installation passe par le Play Store, F-Droid ou l'installeur du système, et demande d'abord l'autorisation.
  Test: `crates/gu-install/src/android.rs › an_install_asks_the_permission_before_it_downloads`; `crates/gu-install/src/android.rs › without_a_choice_the_play_store_comes_first`
- **P7** On Android, an emulator whose settings cannot be written says what to set by hand.
  FR: Sur Android, un émulateur dont les réglages ne peuvent pas être écrits dit quoi régler à la main.
  Test: `crates/gu-emu/src/known.rs › android_configuration_is_writable_only_where_a_shared_path_is_known`

## Out of scope

- **O1** Installing a Switch emulator; one that is there is set up.
  FR: Installer un émulateur Switch ; celui qui est là est réglé.
  Decisions: D13
- **O2** Emulators missing from the catalogue: they can be used with a command of one's own, without automatic settings.
  FR: Les émulateurs absents du catalogue : utilisables avec sa propre commande, sans réglage automatique.
- **O3** How well a game runs in its emulator.
  FR: La qualité d'émulation d'un jeu.

## Depends on

`emulators`, `retroarch`

## Screens

`emulators`, `emulator`, `settings.emulators`
