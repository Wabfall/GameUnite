# Library · Bibliothèque

Folders become a list of games, each under its console, with nothing else in it.

FR: Des dossiers deviennent une liste de jeux, chacun sous sa console, et rien d'autre.

## Promises

- **P1** A folder is recognised whatever its name: by its name, its file types, then what the files hold.
  FR: Un dossier est reconnu quel que soit son nom : par son nom, ses types de fichiers, puis le contenu des fichiers.
  Test: `crates/gu-app/src/roots.rs › multi_system_root_with_any_folder_names`; `crates/gu-app/src/roots.rs › a_folder_named_anything_full_of_one_system_is_recognised`; `crates/gu-app/src/roots.rs › a_mixed_folder_has_each_of_its_files_recognised`
- **P2** Only games are listed: no update, add-on content, system file or disc part.
  FR: Seuls les jeux sont listés : ni mise à jour, ni contenu additionnel, ni fichier système, ni morceau de disque.
  Test: `crates/gu-app/src/pipeline.rs › only_games_are_listed_and_copies_stay_apart`; `crates/gu-esde/src/extras.rs › switch_updates_and_dlc_by_title_id`; `crates/gu-esde/src/extras.rs › system_files_are_not_games`
  Decisions: D32
- **P3** A game has one entry, whatever its number of copies; its page says which copy plays and starts the one chosen.
  FR: Un jeu a une seule entrée, quel que soit son nombre de copies ; sa fiche dit laquelle se joue et lance celle choisie.
  Test: `crates/gu-library/src/copies.rs › the_copies_of_a_game_are_one_entry`; `crates/gu-library/src/copies.rs › the_copy_chosen_is_the_one_shown_and_what_was_done_is_shared`; `crates/gu-library/src/copies.rs › two_games_with_a_year_or_another_console_stay_two`; `e2e/tests/copies.spec.ts › are one game in the lists, and its page starts the copy chosen`
  Decisions: D50
- **P4** A ROM hack is shown under its own name.
  FR: Un hack est affiché sous son vrai nom.
  Test: `crates/gu-app/src/pipeline.rs › a_rom_hack_keeps_its_name`; `crates/gu-core/src/title.rs › hacks_show_their_own_name`
  Decisions: D34
- **P5** A disc left in another console's folder is listed under its own, and the file does not move.
  FR: Un disque laissé dans le dossier d'une autre console apparaît sous la sienne, et le fichier ne bouge pas.
  Test: `crates/gu-app/src/pipeline.rs › a_disc_in_the_wrong_folder_is_listed_under_its_console`
  Decisions: D37
- **P6** What is not recognised is listed with a suggestion, and one choice settles it for good.
  FR: Ce qui n'est pas reconnu est listé avec une suggestion, et un seul choix le règle pour toujours.
  Test: `e2e/tests/library-roots.spec.ts › an unknown folder is listed, and fixing it puts its game in that console`
- **P7** A game that disappears is hidden and keeps its play time, favourite and collections for 30 days.
  FR: Un jeu qui disparaît est caché et garde son temps de jeu, son favori et ses collections 30 jours.
  Test: `crates/gu-library/src/import.rs › absent_games_are_kept_hidden_then_purged`
  Decisions: D8
- **P8** 3,000 files are read in under 10 seconds.
  FR: 3 000 fichiers sont lus en moins de 10 secondes.
  Test: `crates/gu-app/tests/pipeline.rs › scan_3000_files_under_10_s`
- **P9** A game added to or removed from a folder shows up without doing anything, and the game in focus keeps it.
  FR: Un jeu ajouté ou retiré d'un dossier se voit sans rien faire, et le jeu sélectionné le reste.
  Test: `crates/gu-app/src/watch.rs › reading_a_game_starts_no_import_writing_one_does`; `e2e/tests/library.spec.ts › a library change (a scan that ends) keeps the focused game on a list`
- **P10** Tidying the ROM folders shows its plan first, deletes nothing and can be undone.
  FR: Le rangement des ROM montre d'abord son plan, ne supprime rien et peut s'annuler.
  Test: `crates/gu-app/src/organise.rs › apply_then_undo_restores_everything`

## Out of scope

- **O1** Watching a network folder live: it is read again at the next start or on request.
  FR: Surveiller un dossier réseau en direct : il est relu au prochain démarrage ou à la demande.
- **O2** Repairing, converting or decrypting a game file.
  FR: Réparer, convertir ou déchiffrer un fichier de jeu.
- **O3** Downloading ROMs.
  FR: Télécharger des ROM.
  Decisions: D11

## Screens

`roots`, `folder-picker`, `unrecognised`, `organise`, `settings.library`, `systems-editor`
