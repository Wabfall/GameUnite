# PC games · Jeux PC

The games of every store, and those of no store, in one list.

FR: Les jeux de toutes les boutiques, et ceux d'aucune, dans une seule liste.

## Promises

- **P1** Installed games of every supported store are found without an account.
  FR: Les jeux installés de chaque boutique prise en charge sont trouvés sans compte.
  Test: `crates/gu-pcgames/src/steam.rs › lists_installed_games_of_every_library`; `crates/gu-pcgames/src/epic.rs › reads_complete_game_manifests_only`; `crates/gu-pcgames/src/gog.rs › installed_games_from_registry_values`
- **P2** With an account, the games owned but not installed are listed too, greyed out, with Install.
  FR: Avec un compte, les jeux possédés mais pas installés sont aussi listés, grisés, avec « Installer ».
  Test: `e2e/tests/stores.spec.ts › an uninstalled game is greyed with its badge and offers Install`; `crates/gu-pcgames/src/steam.rs › owned_games_from_the_web_api`
- **P3** Games of no store are found in games folders, shortcuts, installed programs and applications.
  FR: Les jeux sans boutique sont trouvés dans les dossiers de jeux, les raccourcis, les programmes installés et les applications.
  Test: `crates/gu-pcgames/src/local/tests.rs › a_games_folder_gives_its_games_and_nothing_else`; `crates/gu-pcgames/src/local/tests.rs › mac_applications_filed_under_games`; `crates/gu-pcgames/src/local/tests.rs › linux_menu_entries_and_games_folder`
  Decisions: D38
- **P4** Tools, editors, servers, soundtracks and launchers are left out.
  FR: Outils, éditeurs, serveurs, bandes-son et lanceurs sont laissés de côté.
  Test: `crates/gu-pcgames/src/lib.rs › what_comes_beside_a_game_is_not_a_game`; `crates/gu-app/src/steam.rs › a_program_sold_on_steam_is_not_a_game`
  Decisions: D32
- **P5** A game is listed once, even when a shortcut or a second tool knows it too; the installed copy wins.
  FR: Un jeu est listé une fois, même si un raccourci ou un autre outil le connaît aussi ; la copie installée l'emporte.
  Test: `crates/gu-pcgames/src/local/tests.rs › a_store_game_is_not_listed_twice`; `crates/gu-app/src/pipeline.rs › an_installed_copy_wins_over_one_to_install`
- **P6** A program, a shortcut or a link can be added by hand, then removed.
  FR: Un programme, un raccourci ou un lien peut être ajouté à la main, puis retiré.
  Test: `e2e/tests/stores.spec.ts › Settings › Stores › Add a game puts it in PC, then it can be removed`
- **P7** Signing in happens on the store's own page: GameUnite never sees the password.
  FR: La connexion se fait sur la page de la boutique : GameUnite ne voit jamais le mot de passe.
  Test: `crates/gu-app/src/store_auth.rs › login_urls_carry_their_client`; `crates/gu-app/src/store_auth.rs › connection_is_the_tools_own_files`
- **P8** Without network, the last list read is kept.
  FR: Sans réseau, la dernière liste lue est gardée.
  Test: `crates/gu-app/src/stores.rs › an_error_keeps_the_last_good_list`

## Out of scope

- **O1** Replacing the stores' launchers: a game starts through its own when it needs it.
  FR: Remplacer les lanceurs des boutiques : un jeu passe par le sien quand il en a besoin.
- **O2** Ubisoft, EA, Battle.net and the Xbox app on macOS and Linux, where they do not exist.
  FR: Ubisoft, EA, Battle.net et l'app Xbox sur macOS et Linux, où ils n'existent pas.
- **O3** Cloud saves: left to the stores.
  FR: Les sauvegardes en ligne : laissées aux boutiques.

## Depends on

`steam`, `epic`, `gog`, `legendary`, `gogdl`, `heroic`, `lutris`

## Screens

`settings.stores`, `add-game`
