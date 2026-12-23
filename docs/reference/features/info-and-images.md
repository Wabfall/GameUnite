# Info and images · Fiches et images

Description, pictures and manual of each game, found online or written by hand.

FR: Description, images et manuel de chaque jeu, trouvés en ligne ou écrits à la main.

## Promises

- **P1** A new game is completed alone, in the interface's language when the source has it.
  FR: Un nouveau jeu est complété tout seul, dans la langue de l'interface quand la source l'a.
  Test: `crates/gu-app/src/scrape_run.rs › a_game_is_filled_and_its_media_written_for_es_de`; `crates/gu-app/src/steam.rs › every_interface_language_has_its_steam_language`
- **P2** What the player wrote is never overwritten, and can be restored to its first value.
  FR: Ce que le joueur a écrit n'est jamais écrasé, et peut reprendre sa première valeur.
  Test: `crates/gu-library/src/edit.rs › an_edit_is_locked_survives_imports_and_can_be_reset`; `e2e/tests/manage.spec.ts › rename: ✎ lock, name rewritten in the gamelist, X restores`
  Decisions: D10
- **P3** What was found stays when the library is read again.
  FR: Ce qui a été trouvé reste quand la bibliothèque est relue.
  Test: `crates/gu-library/src/scrape.rs › what_was_scraped_survives_an_import_that_knows_nothing_of_it`
- **P4** A cut network or a used-up daily quota stops the work and resumes it later, without marking a game as not found.
  FR: Une coupure du réseau ou un quota du jour épuisé suspend le travail et le reprend plus tard, sans marquer un jeu comme introuvable.
  Test: `crates/gu-app/src/scrape_run.rs › files_the_network_dropped_are_asked_for_again`; `crates/gu-app/src/scrape_run.rs › quota_stops_the_queue_until_tomorrow`
- **P5** A game is matched by its content first, then by its name.
  FR: Un jeu est reconnu d'abord par son contenu, puis par son nom.
  Test: `crates/gu-scraper/src/screenscraper.rs › asks_by_sums_and_reads_everything`; `crates/gu-scraper/src/libretro.rs › exact_names_then_titles_in_the_preferred_region`
- **P6** A PDF manual opens from the game's page and is read with the controller, or with the fingers on a phone: a swipe turns the page, two fingers bring it closer.
  FR: Un manuel PDF s'ouvre depuis la fiche du jeu et se lit à la manette, ou au doigt sur un téléphone : un glissement tourne la page, deux doigts la rapprochent.
  Test: `e2e/tests/settings.spec.ts › the PDF manual opens from the game page and closes with B`; `e2e/tests/phone.spec.ts › the manual: a swipe turns the page, two fingers or two taps bring it closer`
- **P7** A game's cover can be changed for another of its images.
  FR: La jaquette d'un jeu peut être remplacée par une autre de ses images.
  Test: `crates/gu-app/src/media_files.rs › a_screenshot_becomes_the_cover`

## Out of scope

- **O1** Correcting a wrong description at its source.
  FR: Corriger une description fausse à sa source.
- **O2** A picture for every game: some exist nowhere.
  FR: Une image pour chaque jeu : certaines n'existent nulle part.

## Depends on

`screenscraper`, `launchbox-db`, `libretro-thumbnails`, `steam`

## Screens

`edit`, `manual`, `scraper`, `settings.scraper`
