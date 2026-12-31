# Outside apps · Les apps extérieures

GameUnite works with apps it does not control. This says what it needs from each one, how a change is noticed, and what is lost meanwhile.

FR: GameUnite travaille avec des apps qu'il ne contrôle pas. Voici ce qu'il attend de chacune, comment un changement est repéré, et ce qu'on perd en attendant.

## How a change is noticed

- **weekly**: every Monday, the newest build of the app is downloaded and read. A setting, an option or an Android screen that GameUnite uses and that is no longer in it opens an issue. The names come from the code (`catalog/contracts.json`), the last build read is in `catalog/checked.json`.
- **sample**: a copy of its files or answers is in the tests. It proves that GameUnite reads that version, not that the app has not changed since.
- **by hand**: seen when someone uses it.

`npm run contracts` runs the weekly check; `npm run contracts -- --accept` records what it found. A name is only looked for: that the app still understands it the same way is not proven. Try the emulator once after a major version.

GameUnite follows the current version of each app. With an older one, only what has been renamed since is lost (PPSSPP called the same setting `VSyncInterval`, then `VSync`, then `VerticalSync`).

## `emulators` Emulators · Émulateurs

Their executable, their settings files, the names of the settings GameUnite writes and their command-line options; on Android, their package, their screen and what is passed to it.

FR: Leur exécutable, leurs fichiers de réglages, le nom des réglages écrits par GameUnite et leurs options de lancement ; sur Android, leur paquet, leur écran et ce qui lui est transmis.

Checked: weekly

If it changes: the game still starts, without the setting that was renamed. A renamed option or Android screen stops the launch.
FR: Le jeu démarre toujours, sans le réglage renommé. Une option ou un écran Android renommé empêche le lancement.

## `retroarch` RetroArch · RetroArch

The same as the other emulators, its cores on `buildbot.libretro.com` and their own options, and on Android the folder it shares.

FR: Comme les autres émulateurs, plus ses cœurs sur `buildbot.libretro.com` et leurs options, et sur Android le dossier qu'il partage.

Checked: weekly

If it changes: a core that was renamed can no longer be installed; a renamed core option leaves the picture at its original size.
FR: Un cœur renommé ne s'installe plus ; une option de cœur renommée laisse l'image à sa taille d'origine.

## `rpcs3` RPCS3 · RPCS3

The same as the other emulators, its list of patches, and the PS3 system software it needs to start.

FR: Comme les autres émulateurs, plus sa liste de correctifs et le logiciel système de la PS3 dont il a besoin pour démarrer.

Checked: weekly

If it changes: the 60 fps and widescreen patches are no longer offered; the games still start.
FR: Les correctifs 60 images/s et grand écran ne sont plus proposés ; les jeux démarrent toujours.

## `moonlight` Moonlight · Moonlight

Its command line (`stream`, `list`, `pair` and their options); on Android, the screen its own shortcuts open.

FR: Sa ligne de commande (`stream`, `list`, `pair` et leurs options) ; sur Android, l'écran qu'ouvrent ses propres raccourcis.

Checked: weekly

If it changes: the games of the PC no longer open here, and the screen says to open Moonlight.
FR: Les jeux du PC ne s'ouvrent plus ici, et l'écran dit d'ouvrir Moonlight.

## `artemis` Artemis · Artemis

The same Android screen as Moonlight, of which it is a fork, plus the number of the app on the PC.

FR: Le même écran Android que Moonlight, dont il est dérivé, plus l'identifiant de l'app sur le PC.

Checked: by hand

If it changes: GameUnite opens Moonlight instead when it is installed.
FR: GameUnite ouvre Moonlight à la place s'il est installé.

## `apollo` Apollo · Apollo

Its list of apps (`apps.json`), its login and its web page, on the PC that sends the games.

FR: Sa liste d'apps (`apps.json`), son identifiant et sa page web, sur le PC qui envoie les jeux.

Checked: weekly
Test: `crates/gu-remote/src/apollo.rs › adds_the_app_and_keeps_every_other_entry`

If it changes: a new device can no longer be paired by itself: the code is typed in Apollo's page.
FR: Un nouvel appareil ne s'associe plus tout seul : le code se tape dans la page d'Apollo.

## `sunshine` Sunshine · Sunshine

The same files and web page as Apollo, which comes from it.

FR: Les mêmes fichiers et la même page web qu'Apollo, qui en est issu.

Checked: sample
Test: `crates/gu-remote/src/streamer_web.rs › the_pin_status_is_read_from_either_form`

If it changes: as for Apollo.
FR: Comme pour Apollo.

## `steam` Steam · Steam

Its library files (`libraryfolders.vdf`, `appmanifest_*.acf`), its `steam://` links, and its web API for the games owned.

FR: Ses fichiers de bibliothèque (`libraryfolders.vdf`, `appmanifest_*.acf`), ses liens `steam://` et son API web pour les jeux possédés.

Checked: sample
Test: `crates/gu-pcgames/src/steam.rs › lists_installed_games_of_every_library`; `crates/gu-pcgames/src/steam.rs › owned_games_from_the_web_api`; `crates/gu-downloads/src/steam.rs › reads_the_progress_of_a_running_install`

If it changes: the games it installed are no longer listed; Steam itself still starts them.
FR: Les jeux qu'il a installés ne sont plus listés ; Steam les lance toujours.

## `epic` Epic Games Launcher · Epic Games Launcher

Its list of installed games (`*.item`) and its links.

FR: Sa liste de jeux installés (`*.item`) et ses liens.

Checked: sample
Test: `crates/gu-pcgames/src/epic.rs › reads_complete_game_manifests_only`

If it changes: the games installed by the launcher are no longer listed.
FR: Les jeux installés par le launcher ne sont plus listés.

## `gog` GOG Galaxy · GOG Galaxy

The games in the Windows registry, and Galaxy's local database for the games owned.

FR: Les jeux inscrits dans le registre de Windows, et la base locale de Galaxy pour les jeux possédés.

Checked: sample
Test: `crates/gu-pcgames/src/gog.rs › owned_games_from_the_galaxy_database`

If it changes: the games owned but not installed are no longer listed.
FR: Les jeux possédés mais pas installés ne sont plus listés.

## `legendary` Legendary · Legendary

The Epic games: the lists it prints as JSON, its install command and its progress lines.

FR: Les jeux Epic : les listes qu'il affiche en JSON, sa commande d'installation et ses lignes de progression.

Checked: sample
Test: `crates/gu-pcgames/src/legendary_games.rs › owned_epic_games_from_legendary`; `crates/gu-downloads/src/legendary.rs › legendary_progress_lines`

If it changes: Epic games no longer install from GameUnite, or without a progress bar. The weekly check only sees that there is a new version: it unpacks itself in memory.
FR: Les jeux Epic ne s'installent plus depuis GameUnite, ou sans barre de progression. La vérification hebdomadaire voit seulement qu'il y a une nouvelle version : il se décompresse en mémoire.

## `gogdl` gogdl · gogdl

The GOG games: its download command and its progress lines.

FR: Les jeux GOG : sa commande de téléchargement et ses lignes de progression.

Checked: sample
Test: `crates/gu-downloads/src/gogdl.rs › gogdl_progress_lines`

If it changes: as for Legendary, with GOG games.
FR: Comme pour Legendary, avec les jeux GOG.

## `heroic` Heroic · Heroic

On Linux, its lists of installed and owned games, and its `heroic://launch` links.

FR: Sous Linux, ses listes de jeux installés et possédés, et ses liens `heroic://launch`.

Checked: sample
Test: `crates/gu-pcgames/src/heroic.rs › a_heroic_folder_reads_both_stores`

If it changes: its games are no longer listed.
FR: Ses jeux ne sont plus listés.

## `lutris` Lutris · Lutris

On Linux, its database (`pga.db`) and the command of its own shortcuts.

FR: Sous Linux, sa base (`pga.db`) et la commande de ses propres raccourcis.

Checked: sample
Test: `crates/gu-pcgames/src/lutris.rs › installed_games_start_through_lutris`

If it changes: its games are no longer listed.
FR: Ses jeux ne sont plus listés.

## `gamenative` GameNative · GameNative

On Android, the screen that starts a Steam or GOG game.

FR: Sur Android, l'écran qui lance un jeu Steam ou GOG.

Checked: sample
Test: `crates/gu-device/src/gamenative.rs › the_intent_carries_source_and_id`

If it changes: PC games no longer start on the device; playing them from the PC still works.
FR: Les jeux PC ne démarrent plus sur l'appareil ; y jouer depuis le PC marche toujours.

## `obtainium` Obtainium · Obtainium

On Android, the app that keeps GameUnite and Moonlight up to date from their releases on GitHub. GameUnite only names it.

FR: Sur Android, l'app qui garde GameUnite et Moonlight à jour depuis leurs versions sur GitHub. GameUnite ne fait que la citer.

Checked: by hand

If it changes: the APK is downloaded from GitHub by hand.
FR: L'APK se télécharge à la main depuis GitHub.

## `sdl` SDL 3 · SDL 3

The library emulators read controllers with: GameUnite asks it for the identifier each emulator expects.

FR: La bibliothèque avec laquelle les émulateurs lisent les manettes : GameUnite lui demande l'identifiant que chacun attend.

Checked: sample
Test: `crates/gu-pads/src/sdl.rs › passes_are_matched_by_vendor_product_and_order`

If it changes: a controller works in the menus and not in an emulator.
FR: Une manette marche dans les menus et pas dans un émulateur.

## `retroachievements` RetroAchievements · RetroAchievements

Its login, its list of games and the achievements of a player.

FR: Sa connexion, sa liste de jeux et les succès d'un joueur.

Checked: sample
Test: `crates/gu-cheevos/src/api.rs › game_progress_lists_achievements`

If it changes: achievements are no longer shown; the emulators still unlock them.
FR: Les succès ne s'affichent plus ; les émulateurs les débloquent toujours.

## `screenscraper` ScreenScraper · ScreenScraper

Its answers about a game, and the number of requests left for the day.

FR: Ses réponses sur un jeu, et le nombre de demandes restantes pour la journée.

Checked: sample
Test: `crates/gu-scraper/src/screenscraper.rs › asks_by_sums_and_reads_everything`

If it changes: the next source is asked. What is already saved stays.
FR: La source suivante est interrogée. Ce qui est déjà enregistré reste.

## `launchbox-db` LaunchBox games database · Base de jeux LaunchBox

Its `Metadata.zip` file, turned into an index once a month.

FR: Son fichier `Metadata.zip`, transformé en index une fois par mois.

Checked: sample
Test: `crates/gu-scraper/src/launchbox.rs › builds_the_index_once_and_matches`

If it changes: the next source is asked. What is already saved stays.
FR: La source suivante est interrogée. Ce qui est déjà enregistré reste.

## `libretro-thumbnails` libretro thumbnails · Vignettes libretro

The pages that list its images, by the names of the No-Intro sets.

FR: Les pages qui listent ses images, par les noms des collections No-Intro.

Checked: sample
Test: `crates/gu-scraper/src/libretro.rs › exact_names_then_titles_in_the_preferred_region`

If it changes: covers come from the other sources.
FR: Les jaquettes viennent des autres sources.

## `es-de` ES-DE · ES-DE

Its folders, its game lists and its collections, which GameUnite reads and writes; its systems and commands, which GameUnite starts from.

FR: Ses dossiers, ses listes de jeux et ses collections, que GameUnite lit et écrit ; ses consoles et commandes, dont GameUnite part.

Checked: sample
Test: `crates/gu-app/src/esde_sync.rs › writes_only_queued_fields_and_waits_for_es_de`; `crates/gu-esde/src/write.rs › changes_only_the_given_fields`

If it changes: a list GameUnite cannot read is left as it is, and said so.
FR: Une liste que GameUnite ne sait pas lire est laissée telle quelle, et signalée.

## `retrobat` RetroBat · RetroBat

Its game lists, images and collections, read once to import them.

FR: Ses listes de jeux, images et collections, lues une fois pour les importer.

Checked: sample
Test: `crates/gu-frontends/tests/retrobat.rs › reads_gamelists_media_and_collections`

If it changes: the import says what it could not read. Nothing is written in RetroBat.
FR: L'import dit ce qu'il n'a pas pu lire. Rien n'est écrit dans RetroBat.

## `launchbox` LaunchBox · LaunchBox

Its platforms, playlists and images, read once to import them.

FR: Ses plateformes, listes et images, lues une fois pour les importer.

Checked: sample
Test: `crates/gu-frontends/tests/launchbox.rs › reads_games_media_playlist_and_play_data`

If it changes: as for RetroBat.
FR: Comme pour RetroBat.

## `pegasus` Pegasus · Pegasus

Its `metadata.pegasus.txt` files and their images, read once to import them.

FR: Ses fichiers `metadata.pegasus.txt` et leurs images, lus une fois pour les importer.

Checked: sample
Test: `crates/gu-frontends/tests/pegasus.rs › reads_games_descriptions_rating_media_and_collections`

If it changes: as for RetroBat.
FR: Comme pour RetroBat.

## `playnite` Playnite · Playnite

Its library (versions 9 and 10), read once to import the emulated games.

FR: Sa bibliothèque (versions 9 et 10), lue une fois pour importer les jeux émulés.

Checked: sample
Test: `crates/gu-frontends/tests/playnite.rs › detect_ignores_a_missing_or_unsupported_library`

If it changes: a library of another version is left alone. Nothing is written in Playnite.
FR: Une bibliothèque d'une autre version est laissée de côté. Rien n'est écrit dans Playnite.

## `openemu` OpenEmu · OpenEmu

On a Mac, its library, read once to import the games and their covers.

FR: Sur Mac, sa bibliothèque, lue une fois pour importer les jeux et leurs jaquettes.

Checked: sample
Test: `crates/gu-frontends/src/openemu.rs › reads_titles_paths_play_counts_and_covers`

If it changes: as for RetroBat.
FR: Comme pour RetroBat.

## `github` GitHub · GitHub

Where GameUnite's own versions, and those of most emulators, are published.

FR: Là où sont publiées les versions de GameUnite et de la plupart des émulateurs.

Checked: weekly
Test: `crates/gu-install/src/live.rs › a_failing_source_is_reported`

If it changes: nothing new can be installed; everything already there still works.
FR: Rien de nouveau ne s'installe ; tout ce qui est déjà là continue de marcher.
