# Decisions

What was chosen, why, and what was turned down. Nothing here is erased: a decision that no longer holds stays, says which one replaced it, and the new one says which one it replaces. The next number goes at the end. How to write one: [README](README.md).

## D1 · A light shell around the system's web view · Une coque légère autour du moteur web du système

2026-11-11 · Foundation

GameUnite is a Rust core and a Svelte interface shown by Tauri 2 in the web view the system already has. Turned down: Electron and an embedded Chromium, too heavy for an app that stays open behind games.

FR: GameUnite est un cœur en Rust et une interface Svelte, affichée par Tauri 2 dans le moteur web déjà présent sur l'appareil. Écarté : Electron et un Chromium embarqué, trop lourds pour une app qui reste ouverte derrière les jeux.

## D2 · GameUnite's own database is the truth · La base de GameUnite fait foi

2026-11-11 · Library

The library lives in GameUnite's SQLite database. ES-DE is an import and, if wanted, a copy kept up to date; it is never required.

FR: La bibliothèque vit dans la base SQLite de GameUnite. ES-DE est un import et, au choix, une copie tenue à jour ; il n'est jamais nécessaire.

## D3 · Windows only for the first version · Windows seulement pour la première version

2026-11-11 · Platforms · replaced by D17

macOS, Linux and Android come after the first version; the code only stays portable.

FR: macOS, Linux et Android viennent après la première version ; le code reste seulement portable.

## D4 · Controllers are read by the core · Les manettes sont lues par le cœur

2026-11-11 · Controllers

The core reads the controllers, also when GameUnite is behind a game: the exit combo and the glyphs depend on it. Turned down: the web page's own Gamepad API, which stops as soon as the window loses the focus.

FR: Le cœur lit les manettes, même quand GameUnite est derrière un jeu : la combinaison pour quitter et les symboles des boutons en dépendent. Écarté : l'API Gamepad de la page web, qui s'arrête dès que la fenêtre perd le focus.

## D5 · No account, no telemetry · Ni compte, ni télémétrie

2026-11-11 · Privacy

GameUnite has no account and sends no statistics. The network is used for what the player asks: descriptions and images, installs, updates, achievements, a store's own account, another device on the home network.

FR: GameUnite n'a pas de compte et n'envoie aucune statistique. Le réseau sert à ce que le joueur demande : fiches et images, installations, mises à jour, succès, compte d'une boutique, autre appareil de la maison.

## D6 · Personal set-ups plug in from outside · Les installations personnelles se branchent de l'extérieur

2026-11-11 · Automation

Saves on a NAS, a power plan, a helper program: event scripts and the command line serve them. Nothing about one player's installation is written in the code.

FR: Sauvegardes sur un NAS, mode d'alimentation, programme d'appoint : les scripts d'événements et la ligne de commande servent à ça. Rien de propre à l'installation d'un joueur n'est écrit dans le code.

## D7 · GameUnite only reads the games that are there · GameUnite lit seulement les jeux présents

2026-11-11 · Library · replaced by D18

No game is added or downloaded from GameUnite.

FR: Aucun jeu n'est ajouté ni téléchargé depuis GameUnite.

## D8 · A game that disappears keeps its data for a while · Un jeu disparu garde ses données un moment

2026-11-11 · Library

A game missing from its folder is hidden, and its play time, favourite and collections wait 30 days for it. Turned down: deleting at once, which a network drive that was off for an evening would have turned into a loss.

FR: Un jeu absent de son dossier est caché, et son temps de jeu, son favori et ses collections l'attendent 30 jours. Écarté : effacer tout de suite, car un disque réseau éteint un soir aurait suffi à tout perdre.

## D9 · ES-DE's files are changed with care · Les fichiers d'ES-DE sont modifiés avec précaution

2026-11-11 · Library

When ES-DE is kept up to date, only the fields changed in GameUnite are written, never while ES-DE runs, with a backup, and what GameUnite does not know is left as it was.

FR: Quand ES-DE est tenu à jour, seuls les champs changés dans GameUnite sont écrits, jamais pendant qu'ES-DE tourne, avec une copie de secours, et ce que GameUnite ne connaît pas reste tel quel.

## D10 · Scraping never overwrites what the player wrote · La récupération n'écrase jamais ce que le joueur a écrit

2026-11-11 · Info and images

A field edited by hand is locked against imports and online sources. By default they only fill what is empty.

FR: Un champ modifié à la main est verrouillé face aux imports et aux sources en ligne. Par défaut, elles ne remplissent que ce qui est vide.

## D11 · BIOS, firmware, keys and ROMs are never downloaded · BIOS, firmwares, clés et ROM ne sont jamais téléchargés

2026-11-12 · Emulators

GameUnite says which system files are missing, checks those that are there and puts in place the ones the player has. It never offers a link to get them.

FR: GameUnite dit quels fichiers système manquent, vérifie ceux qui sont là et range ceux que le joueur possède. Il ne propose jamais de lien pour les obtenir.

## D12 · Emulators come from their official source only · Les émulateurs viennent seulement de leur source officielle

2026-11-12 · Emulators

The catalogue pins a version and its SHA-256. Three policies: installed directly, guided (the player downloads, GameUnite installs) when the licence forbids redistribution, or only set up. Nothing is hosted by GameUnite.

FR: Le catalogue fixe une version et son empreinte SHA-256. Trois cas : installation directe, guidée (le joueur télécharge, GameUnite installe) quand la licence interdit la redistribution, ou réglage seulement. GameUnite n'héberge rien.

## D13 · Switch emulators are set up, never installed · Les émulateurs Switch sont réglés, jamais installés

2026-11-12 · Emulators

Their projects are sued and taken down. One that is already there is recognised and set up; none is offered.

FR: Leurs projets sont poursuivis et retirés. Celui qui est déjà là est reconnu et réglé ; aucun n'est proposé.

## D14 · An emulator's settings stay the player's · Les réglages d'un émulateur restent ceux du joueur

2026-11-12 · Emulators

Before each launch GameUnite writes only the keys it needs, after a backup, and never while the emulator runs. A key changed by hand since is left alone, and the original files can be given back.

FR: Avant chaque lancement, GameUnite n'écrit que les réglages dont il a besoin, après une copie de secours, et jamais pendant que l'émulateur tourne. Un réglage changé à la main depuis n'est plus touché, et les fichiers d'origine peuvent être rendus.

## D15 · Free, open, not for sale · Libre, ouvert, pas à vendre

2026-11-12 · Project

GPL-3.0-or-later, no paid version, no ads. Data whose terms forbid it is not redistributed.

FR: Licence GPL-3.0-or-later, pas de version payante, pas de publicité. Les données dont les conditions l'interdisent ne sont pas redistribuées.

## D16 · GameUnite works on a bare machine · GameUnite marche sur une machine vierge

2026-11-12 · Library

The consoles, their file types and their emulators are built in. The first version read them from ES-DE's files; those are now one import among others.

FR: Les consoles, leurs types de fichiers et leurs émulateurs sont intégrés. La première version les lisait dans les fichiers d'ES-DE ; ce n'est plus qu'un import parmi d'autres.

## D17 · Every platform from the first release · Toutes les plateformes dès la première sortie

2026-11-12 · Platforms · replaces D3

Windows, macOS, Linux (Steam Deck included) and Android ship together, from one code base and one interface. iPhone, iPad and Apple TV are out: an app cannot open another app's games there.

FR: Windows, macOS, Linux (Steam Deck compris) et Android sortent ensemble, avec un seul code et une seule interface. iPhone, iPad et Apple TV sont exclus : une app ne peut pas y ouvrir les jeux d'une autre.

## D18 · Store games are installed from GameUnite · Les jeux des boutiques s'installent depuis GameUnite

2026-11-12 · Installs · replaces D7

A game owned on Steam, Epic, GOG or another client is installed from its page, as far as each store allows. ROMs still are not downloaded (D11).

FR: Un jeu possédé sur Steam, Epic, GOG ou un autre client s'installe depuis sa fiche, autant que chaque boutique le permet. Les ROM ne sont toujours pas téléchargées (D11).

## D19 · Remote play goes through Moonlight · Le jeu à distance passe par Moonlight

2026-11-12 · Remote play

Moonlight shows the game, Sunshine or Apollo sends it; GameUnite wakes, pairs, starts and closes. Turned down: a streaming engine of its own.

FR: Moonlight affiche le jeu, Sunshine ou Apollo l'envoie ; GameUnite réveille, associe, lance et ferme. Écarté : son propre moteur de diffusion.

## D20 · No paid Apple account for now · Pas de compte Apple payant pour l'instant

2026-11-12 · Distribution

The Mac app is signed without Apple's approval: the player allows it once in the system's settings.

FR: L'app Mac est signée sans l'approbation d'Apple : le joueur l'autorise une fois dans les réglages du système.

## D21 · GitHub first, app stores later · GitHub d'abord, les magasins d'apps plus tard

2026-11-12 · Distribution

Every platform is released on GitHub (with Obtainium on Android). Android folders are opened with the system's picker, so that a Play Store version stays possible.

FR: Chaque plateforme sort sur GitHub (avec Obtainium sur Android). Les dossiers Android s'ouvrent avec le sélecteur du système, pour qu'une version Play Store reste possible.

## D22 · Widescreen by default, 60 fps on request · Écran large d'office, 60 images/s sur demande

2026-11-12 · Picture quality

A 60 fps patch can change a game's speed or break a scene, so it is offered on the game's page and never applied alone. Only patches shipped by the emulator or its project are used.

FR: Un patch 60 images/s peut changer la vitesse d'un jeu ou casser une scène : il est proposé sur la fiche, jamais appliqué seul. Seuls les patchs fournis par l'émulateur ou son projet sont utilisés.

## D23 · Achievements without hardcore mode · Des succès sans mode hardcore

2026-11-12 · Achievements

RetroAchievements' hardcore mode forbids save states: it is off unless the player turns it on. The password is used once to get a token and is never kept.

FR: Le mode hardcore de RetroAchievements interdit les sauvegardes rapides : il est désactivé, sauf si le joueur l'active. Le mot de passe sert une fois à obtenir un jeton et n'est jamais gardé.

## D24 · A theme is data, never code · Un thème est fait de données, jamais de code

2026-11-13 · Interface

Colours, sizes, style sheet, fonts, sounds and pictures. No JavaScript: a theme found on the internet cannot do anything else than change the look.

FR: Couleurs, tailles, feuille de style, polices, sons et images. Pas de JavaScript : un thème trouvé sur internet ne peut rien faire d'autre que changer l'apparence.

## D25 · The layout follows the space, not the device · L'affichage suit la place, pas l'appareil

2026-11-14 · Interface

Four formats (phone upright, phone sideways, handheld, TV and desktop) are chosen from the window's size. Turned down: a list of device models, which the next phone would have broken.

FR: Quatre formats (téléphone debout, téléphone couché, console portable, télé et ordinateur) sont choisis d'après la taille de la fenêtre. Écarté : une liste de modèles d'appareils, que le prochain téléphone aurait cassée.

## D26 · Each setting has one place · Chaque réglage a une seule place

2026-11-14 · Interface

Elsewhere there is only a shortcut that opens the same dialog. What only a tinkerer changes is under Advanced.

FR: Ailleurs, il n'y a qu'un raccourci qui ouvre la même fenêtre. Ce que seul un bricoleur change est dans « Avancé ».

## D27 · On Android, PC games go through GameNative or another PC · Sur Android, les jeux PC passent par GameNative ou un autre PC

2026-11-14 · Android

GameUnite does not run Windows games itself. It opens them in GameNative when it is installed, or streams them.

FR: GameUnite ne fait pas tourner lui-même les jeux Windows. Il les ouvre dans GameNative s'il est installé, ou les diffuse depuis un PC.

## D28 · The setup asks how you play first · L'assistant demande d'abord comment tu joues

2026-11-17 · First start

One question chooses the screens that follow: a PC player never sees ROMs or BIOS. Turned down: the same list of steps for everyone.

FR: Une question choisit les écrans suivants : un joueur PC ne voit jamais ni ROM ni BIOS. Écarté : la même liste d'étapes pour tout le monde.

## D29 · Fourteen languages, and "beta" where nobody has read them · Quatorze langues, et « bêta » là où personne n'a relu

2026-11-18 · Interface

Every text exists in every language. The twelve that no native speaker has read say "(beta)" in the list.

FR: Chaque texte existe dans toutes les langues. Les douze qu'aucun natif n'a relues portent « (bêta) » dans la liste.

## D30 · The mockups are the truth for screens · Les maquettes font foi pour les écrans

2026-11-19 · Interface · replaced by D44

A design canvas holds every screen of the app and is changed before the code.

FR: Une planche de maquettes contient tous les écrans de l'app et change avant le code.

## D31 · Use what is installed, else install it · Utiliser ce qui est installé, sinon l'installer

2026-12-19 · Remote play

The player's own Moonlight, Sunshine or Apollo is used and left as it is. When there is none, GameUnite installs one (Apollo on Windows, Sunshine elsewhere), sets it up, and only guides what cannot be done for the player. The rule is the same for emulators.

FR: Le Moonlight, Sunshine ou Apollo du joueur est utilisé et laissé tel quel. S'il n'y en a pas, GameUnite en installe un (Apollo sur Windows, Sunshine ailleurs), le règle, et ne guide que ce qu'il ne peut pas faire à la place du joueur. La règle est la même pour les émulateurs.

## D32 · Only games are listed · Seuls les jeux sont listés

2026-12-22 · Library

Updates, add-on content, system files, the parts of a disc, and on PC the tools, editors, servers and soundtracks, are left out completely. Turned down: showing them greyed out or grouped under their game.

FR: Mises à jour, contenus additionnels, fichiers système, morceaux de disque et, sur PC, outils, éditeurs, serveurs et bandes-son sont complètement cachés. Écarté : les montrer grisés ou rangés sous leur jeu.

## D33 · Two copies stay two games · Deux copies restent deux jeux

2026-12-22 · Library · replaced by D50

Two versions of one game (region, revision, console) are two entries, told apart on screen. Turned down: merging them, since one of the two would become impossible to start.

FR: Deux versions d'un même jeu (région, révision, console) sont deux entrées, qu'on distingue à l'écran. Écarté : les fusionner, car l'une des deux deviendrait impossible à lancer.

## D34 · A ROM hack keeps its own name · Un hack garde son vrai nom

2026-12-22 · Library

Sources know the original game and would rename the hack after it. Its file's name wins.

FR: Les sources connaissent le jeu d'origine et renommeraient le hack comme lui. Le nom de son fichier l'emporte.

## D35 · A fix serves every device · Une correction sert à tous les appareils

2026-12-22 · Platforms

A problem met on one machine is fixed by looking at what the device can do (its processor, its screen, its permissions), never at its model or its owner. An emulator built for another processor is passed over for the right one.

FR: Un problème vu sur une machine se corrige en regardant ce que l'appareil sait faire (processeur, écran, autorisations), jamais son modèle ni son propriétaire. Un émulateur prévu pour un autre processeur est écarté au profit du bon.

## D36 · One screen at a time: the game or the menus · Un seul écran à la fois : le jeu ou les menus

2026-12-22 · Launching

While a game starts or runs it has the whole screen, and the menus come back when it ends. Turned down: a launch card over menus that still move behind it.

FR: Tant qu'un jeu se lance ou tourne, il a tout l'écran ; les menus reviennent quand il se termine. Écarté : une carte de lancement posée sur des menus qui bougent encore derrière.

## D37 · A misplaced disc is listed under its console · Un disque mal rangé apparaît sous sa console

2026-12-22 · Library

A PSP game in the PlayStation folder shows under PSP. The file does not move.

FR: Un jeu PSP dans le dossier PlayStation apparaît sous PSP. Le fichier ne bouge pas.

## D38 · PC games of no store are found alone · Les jeux PC sans boutique sont trouvés seuls

2026-12-22 · PC games

Games folders, shortcuts and installed programs are read. Adding one by hand remains for what is not found.

FR: Les dossiers de jeux, les raccourcis et les programmes installés sont lus. L'ajout à la main reste pour ce qui n'est pas trouvé.

## D39 · A series makes a collection from three games · Une série fait une collection dès trois jeux

2026-12-22 · Collections

Mario, Zelda, Pokémon… are made from the titles, and take in the games added later. A game removed by hand stays out.

FR: Mario, Zelda, Pokémon… sont créées à partir des titres et accueillent les jeux ajoutés ensuite. Un jeu retiré à la main reste dehors.

## D40 · A release is all or nothing · Une version sort en entier ou pas du tout

2026-12-23 · Distribution

The files wait in a draft until Windows, macOS, Linux and Android are all there, on code whose checks passed. Before that, an incomplete release could be offered to installed copies.

FR: Les fichiers attendent dans un brouillon que Windows, macOS, Linux et Android soient tous là, sur un code dont les vérifications sont passées. Avant, une version incomplète pouvait être proposée aux copies installées.

## D41 · Three levels of support for devices · Trois niveaux de prise en charge des appareils

2026-12-23 · Platforms

Guaranteed: tried for real before each release. Should work: built and tested automatically. Best effort: never tried on the device. The list is in [devices.md](devices.md). Turned down: promising the same everywhere, which nobody could check.

FR: Garanti : essayé en vrai avant chaque sortie. Devrait marcher : construit et testé automatiquement. Au mieux : jamais essayé sur l'appareil. La liste est dans [devices.md](devices.md). Écarté : promettre la même chose partout, ce que personne ne pourrait vérifier.

## D42 · The feature sheets say what is a bug · Les fiches disent ce qui est un bug

2026-12-23 · Project

A promise that does not hold is a bug. What a sheet puts out of scope is not. When it says nothing, the case is decided and written down.

FR: Une promesse non tenue est un bug. Ce qu'une fiche met hors cadre n'en est pas un. Quand elle ne dit rien, on tranche et on l'écrit.

## D43 · The reference is made from the code · La référence est faite à partir du code

2026-12-23 · Project

The pictures of the screens are taken from the app, and a check refuses a view without a picture or a promise without a test. Turned down: a document kept by hand, which would be wrong after a few weeks.

FR: Les images des écrans sont prises dans l'app, et une vérification refuse une vue sans image ou une promesse sans test. Écarté : un document tenu à la main, qui serait faux au bout de quelques semaines.

## D44 · Mockups to decide, the gallery to remember · Les maquettes pour décider, la galerie pour se souvenir

2026-12-23 · Interface · replaces D30

A new or changed screen still starts with a mockup and its approval. Once the app has it, the gallery is the reference and the mockup is archived: the design canvas holds only what is under discussion, so it stays quick to open.

FR: Un écran nouveau ou modifié commence toujours par une maquette et sa validation. Une fois dans l'app, c'est la galerie qui fait référence et la maquette est archivée : la planche ne contient que ce qui est en discussion et reste rapide à ouvrir.

## D45 · On Android, GameUnite installs RetroArch's cores · Sur Android, GameUnite installe les cœurs de RetroArch

2026-12-23 · Android

RetroArch shares its folder through Android's documents: allowed once, GameUnite adds the cores the consoles need. Turned down: showing the steps to follow in RetroArch's menus, which stays only for when the download fails.

FR: RetroArch partage son dossier par les documents d'Android : une fois l'accès donné, GameUnite ajoute les cœurs dont les consoles ont besoin. Écarté : montrer les étapes à suivre dans les menus de RetroArch, ce qui ne reste que si le téléchargement échoue.

## D46 · Outside apps are followed in their current version · Les apps extérieures sont suivies dans leur version actuelle

2026-12-23 · Emulators

GameUnite writes the names of the current version of each emulator. With an older one the game still starts, without the settings renamed since, and GameUnite offers the update. Turned down: one set of names per version, which nobody could test, and refusing old versions, which would break what works.

FR: GameUnite écrit les noms de la version actuelle de chaque émulateur. Avec une plus ancienne, le jeu démarre quand même, sans les réglages renommés depuis, et GameUnite propose la mise à jour. Écarté : un jeu de noms par version, que personne ne pourrait tester, et le refus des anciennes versions, qui casserait ce qui marche.

## D47 · New versions are read every week · Les nouvelles versions sont lues chaque semaine

2026-12-23 · Emulators

Every Monday the newest build of each app is downloaded and read: a name GameUnite uses that has gone opens an issue. The names come from the code, so the list is never out of date. Switch emulators are left out, since GameUnite never downloads them (D13). Turned down: waiting for a player to report it, and starting every emulator with a real game, which needs games we cannot publish.

FR: Chaque lundi, la dernière version de chaque app est téléchargée et lue : un nom utilisé par GameUnite qui a disparu ouvre un ticket. Les noms viennent du code, la liste n'est donc jamais en retard. Les émulateurs Switch sont laissés de côté, puisque GameUnite ne les télécharge jamais (D13). Écarté : attendre qu'un joueur le signale, et lancer chaque émulateur avec un vrai jeu, ce qui demande des jeux qu'on ne peut pas publier.

## D48 · Fingers or controller: the last one used decides · Doigt ou manette : le dernier utilisé décide

2026-12-23 · Interface

On a phone, touching the screen gives buttons to touch and lists that follow the finger, with nothing selected; pressing a button gives a selection and the buttons' names at the bottom. Nothing else moves. The first press after the fingers only shows the selection, so that it never starts something by surprise. Turned down: following whether a controller is plugged in, which made a phone in its grip hard to use by touch, and a setting to choose, which nobody would look for.

FR: Sur un téléphone, toucher l'écran donne des boutons à toucher et des listes qui suivent le doigt, sans sélection ; appuyer sur un bouton donne une sélection et le nom des boutons en bas. Rien d'autre ne bouge. Le premier appui après le doigt montre seulement la sélection, pour ne jamais lancer quelque chose par surprise. Écarté : se fier à la manette branchée, ce qui rendait un téléphone dans son grip difficile à utiliser au doigt, et un réglage à choisir, que personne n'irait chercher.

## D49 · Where to play is chosen on the game's page · D'où jouer se choisit sur la fiche du jeu

2026-12-23 · Remote play

A game that is both on this device and on a paired PC has one Play button, and below it where it plays; the choice is kept for that game. The general setting only serves games without a choice. Turned down: two Play buttons, and asking at each start.

FR: Un jeu présent à la fois sur cet appareil et sur un PC associé a un seul bouton « Jouer », et dessous d'où il se joue ; le choix est gardé pour ce jeu. Le réglage général ne sert qu'aux jeux sans choix. Écarté : deux boutons « Jouer », et la question à chaque lancement.

## D50 · One entry per game, its copies on its page · Une entrée par jeu, ses copies sur sa fiche

2026-12-23 · Library · replaces D33

Two regions, two stores or a PC of the house for one game make one entry: one tile, one favourite, one play time. The page says which copy plays and lets the player choose; the last one chosen is the one shown, and every copy can still be started, which was the reason for D33. Two games of the same name stay two when their console or their year differs. Turned down: a tile per copy, which filled the lists with doubles, and hiding all but one, which made the others impossible to start.

FR: Deux régions, deux boutiques ou un PC de la maison pour un même jeu font une seule entrée : une tuile, un favori, un temps de jeu. La fiche dit quelle copie se joue et permet de choisir ; la dernière choisie est celle affichée, et chaque copie peut toujours être lancée, ce qui était la raison de D33. Deux jeux du même nom restent deux quand leur console ou leur année diffère. Écarté : une tuile par copie, qui remplissait les listes de doublons, et tout cacher sauf une, ce qui rendait les autres impossibles à lancer.

## D51 · Android's bar stays with the fingers, and goes with a controller · La barre d'Android reste avec le doigt, et part avec la manette

2026-12-23 · Android

In full screen, Android's first swipe only brings its bar back, and the second one goes back: a finger had to do it twice. By touch the navigation bar stays, and the page stops above it or beside it. With a controller and in a game, the whole screen is for GameUnite. Turned down: full screen all the time, and a setting to choose, since the last thing used already says it (D48).

FR: En plein écran, le premier balayage ne fait que ramener la barre d'Android, et c'est le deuxième qui revient en arrière : au doigt, il fallait le faire deux fois. Au doigt, la barre de navigation reste, et la page s'arrête au-dessus ou à côté. À la manette et en jeu, tout l'écran est pour GameUnite. Écarté : le plein écran tout le temps, et un réglage à choisir, puisque le dernier utilisé le dit déjà (D48).

## D52 · The code is digits, each with its button · Le code est fait de chiffres, chacun avec son bouton

2026-12-23 · Modes

The nine digits are drawn as on a telephone, and each is also a button of the controller, placed like the digits: LB, ↑ and RB on the first row, ←, A and → on the second, X, ↓ and Y on the third. A code chosen with the fingers works with the controller, and the codes chosen before still work. Turned down: a code of buttons only, which nobody could type on a screen, and digits to reach one by one with the arrows, which show the code to the room.

FR: Les neuf chiffres sont disposés comme sur un téléphone, et chacun est aussi un bouton de la manette, placé comme les chiffres : LB, ↑ et RB sur la première ligne, ←, A et → sur la deuxième, X, ↓ et Y sur la troisième. Un code choisi au doigt marche à la manette, et les codes déjà choisis marchent encore. Écarté : un code fait seulement de boutons, impossible à taper sur un écran, et des chiffres à atteindre un par un avec les flèches, ce qui montre le code à toute la pièce.

## D53 · The stream opens a closed GameUnite · Le flux ouvre un GameUnite fermé

2026-12-24 · Remote play

A PC that is awake with GameUnite closed is not asleep: Moonlight opens the PC's streamer, the streamer opens GameUnite, and GameUnite is then asked for the game. GameUnite starts outside the streamer's group of programs, so that it does not close with the stream. Turned down: turning on "Start with Windows" for the player, which is theirs to choose and does not help after GameUnite was closed, and a message asking to open GameUnite on the PC, which nobody is in front of.

FR: Un PC allumé où GameUnite est fermé n'est pas en veille : Moonlight ouvre le logiciel de diffusion du PC, celui-ci ouvre GameUnite, à qui le jeu est alors demandé. GameUnite démarre en dehors du groupe de programmes du logiciel de diffusion, pour ne pas se fermer avec le flux. Écarté : activer « Démarrer avec Windows » à la place du joueur, car c'est son choix et ça n'aide pas quand GameUnite a été fermé, et un message demandant d'ouvrir GameUnite sur le PC, devant lequel il n'y a personne.

## D54 · Phones and tablets show pictures first, more of them and smaller · Téléphone et tablette montrent d'abord les images, plus nombreuses et plus petites

2026-12-24 · Interface

On the owner's phone and tablet, everything looked too big and little of the library showed. The Salon theme now follows the Apple TV app there: the home is one page that scrolls, with the picture of the last game played behind its name, Play and the bar, then rows of small covers without their names, which the covers already carry. That game does not change with the selection, so the home plays no video there. A tablet has the room to say more of it: what it is, when it was played, for how long. What is rarely used leaves the page for its Options button, the emulator of a console included, and the consoles of an upright phone are no longer split by maker, which gave a heading to each console. The TV and the handhelds do not change. Turned down: the size setting as the answer, which makes the same page smaller without showing it better, and one card per game to swipe, which shows one game at a time.

FR: Sur le téléphone et la tablette du propriétaire, tout paraissait trop gros et on voyait peu de la bibliothèque. Le thème Salon y suit maintenant l'app Apple TV : l'accueil est une seule page qui défile, avec l'image du dernier jeu lancé derrière son nom, « Jouer » et la barre, puis des rangées de petites jaquettes sans leur nom, que les jaquettes portent déjà. Ce jeu ne change pas avec la sélection, donc l'accueil n'y lance pas de vidéo. Une tablette a la place d'en dire plus : ce que c'est, quand on y a joué, combien de temps. Ce qui sert rarement quitte la page pour son bouton « Options », y compris l'émulateur d'une console, et les consoles d'un téléphone debout ne sont plus séparées par constructeur, ce qui donnait un titre à chaque console. La télé et les consoles portables ne changent pas. Écarté : le réglage de la taille comme réponse, qui rapetisse la même page sans mieux la montrer, et une carte par jeu à faire défiler, qui n'en montre qu'un à la fois.

## D55 · The other pages of a phone and a tablet are lists and grids, not cards · Les autres pages du téléphone et de la tablette sont des listes et des grilles, pas des cartes

2026-12-24 · Interface

After the home and a game's page (D54), the owner asked for the same on every page. Settings, emulators, consoles and downloads are now lists of plain lines, grouped, with what a line is set to at its end; consoles and collections are pictures in one grid, and the search opens on pictures too. What acts on one thing is on its line when it is the obvious thing to do, such as Install or Play, and in a menu otherwise. A tablet opens that menu in the corner of its button, a phone at the bottom, and neither blurs the page. The owner asked to keep the icons in the settings and in the menus: they are how a line is found at a glance. What is not about the size of the screen changes everywhere: the filter says how many games it leaves, a game that cannot start says it in one line with the details behind a button. Turned down: lists without icons, as the first drawings had them, and a card for each emulator or download, which showed four of them on a phone.

FR: Après l'accueil et la fiche d'un jeu (D54), le propriétaire a demandé la même chose sur toutes les pages. Les réglages, les émulateurs, les consoles et les téléchargements sont maintenant des listes de lignes simples, groupées, avec la valeur en bout de ligne ; les consoles et les collections sont des images dans une seule grille, et la recherche s'ouvre aussi sur des images. Ce qui agit sur une chose est sur sa ligne quand c'est ce qu'on veut faire, comme « Installer » ou « Jouer », et dans un menu sinon. Une tablette ouvre ce menu dans le coin de son bouton, un téléphone en bas, et aucun ne floute la page. Le propriétaire a demandé de garder les icônes dans les réglages et dans les menus : c'est par elles qu'on trouve une ligne d'un coup d'œil. Ce qui ne dépend pas de la taille de l'écran change partout : le filtre dit combien de jeux il laisse, un jeu qui ne peut pas démarrer le dit en une ligne, les détails derrière un bouton. Écarté : des listes sans icônes, comme sur les premiers dessins, et une carte par émulateur ou par téléchargement, qui n'en montrait que quatre sur un téléphone.

## D56 · A TV shows a tablet's pages, larger, and its home still follows the selection · Une télé montre les pages de la tablette, en plus grand, et son accueil suit toujours la sélection

2026-12-24 · Interface

The owner validated the TV drawings together with those of the other pages (D55). A page is drawn once, for 1280 × 720, and a TV shows it larger: the styles are written in the pixels of the drawings and built in `rem`, so that 1080p and 4K get the same picture instead of a small one with room around. What is selected has a ring and no longer grows, Play is always the light button, and the hints say only what a player looks for. The home keeps what makes it a TV's: the game at the top is the one selected, with its video, and its rows slide under it. A theme that draws its own focus keeps it. This changes the reference pictures of Salon on purpose. Turned down: a home that scrolls like the tablet's, which would leave the video behind, and a zoom of the whole page, which blurs the text and breaks the measures of the scrolling. A handheld keeps its screens until they are drawn.

FR: Le propriétaire a validé les maquettes de la télé avec celles des autres pages (D55). Une page est dessinée une seule fois, pour 1280 × 720, et une télé la montre en plus grand : les styles sont écrits dans les pixels des maquettes et construits en `rem`, pour que le 1080p et la 4K donnent la même image au lieu d'une petite entourée de vide. Ce qui est sélectionné a un contour et ne grossit plus, « Jouer » est toujours le bouton clair, et les aides ne disent que ce qu'un joueur cherche. L'accueil garde ce qui en fait celui d'une télé : le jeu du haut est celui qui est sélectionné, avec sa vidéo, et les rangées glissent dessous. Un thème qui dessine sa propre sélection la garde. Les images de référence de Salon changent donc exprès. Écartés : un accueil qui défile comme celui de la tablette, qui laisserait la vidéo derrière, et un zoom de toute la page, qui floute le texte et fausse les mesures du défilement. Une console portable garde ses écrans tant qu'ils ne sont pas dessinés.

## D57 · Every computer screen has the pages of a TV, and a game's console is in a box · Tous les écrans d'ordinateur ont les pages d'une télé, et la console d'un jeu est dans un cadre

2026-12-25 · Interface

The owner asked for the Steam Deck, small laptops and 21:9 and 32:9 screens to be thought of too. A window lower than 760 points still had the screens from before D54: a 1080p laptop at 150 %, a MacBook's window, a handheld. That fourth layout is gone. A low window shows the page of D56 a little smaller, down to 14 pixels for 16, and what is touched keeps its size. On a screen wider than 21:9 the page stays in the middle, as wide as on a 21:9 one, because lines that cross a 32:9 screen are hard to read; the picture still fills the screen and the rows run to its edge. The settings' two columns scroll apart, so that the page's name and Back stay. The owner also missed the console's name in its box, lost with D54: it is back at the head of the line, on every screen. Turned down: pages spread over the whole of a 32:9 screen, and a layout for the Steam Deck alone, which is 1280 × 800 and shows the page as it was drawn.

FR: Le propriétaire a demandé de penser aussi au Steam Deck, aux petits portables et aux écrans 21:9 et 32:9. Une fenêtre de moins de 760 points de haut gardait les écrans d'avant D54 : un portable 1080p à 150 %, un MacBook en fenêtre, une console portable. Ce quatrième affichage disparaît. Une fenêtre basse montre la page de D56 un peu plus petite, jusqu'à 14 pixels au lieu de 16, et ce qui se touche garde sa taille. Sur un écran plus large que 21:9, la page reste au milieu, aussi large que sur un 21:9, car des lignes qui traversent un écran 32:9 se lisent mal ; l'image remplit toujours l'écran et les rangées vont jusqu'au bord. Les deux colonnes des réglages défilent séparément, pour que le nom de la page et « Retour » restent. Le nom de la console dans son cadre, perdu avec D54, manquait aussi au propriétaire : il est de retour en tête de ligne, sur tous les écrans. Écartés : des pages étalées sur tout un écran 32:9, et un affichage propre au Steam Deck, qui fait 1280 × 800 et montre la page telle qu'elle est dessinée.

## D58 · A PC that does not answer is not said to be asleep · Un PC qui ne répond pas n'est pas dit en veille

2026-12-26 · Remote play

With the PC out of reach, GameUnite said it was asleep, tried to wake it for a minute and a half, then spoke of its BIOS. From another device, a PC that is asleep, off or in another house gives the same silence, so the lists now say only that it does not answer. To tell the last case, GameUnite remembers the networks where the PC answered, by their router: two houses often use the same addresses. On another one, Play says it at once and still sends the wake-up packet once, so that a new router at home costs one more press and not a trip to the PC. When it is not sure, it wakes the PC as before. Turned down: the name of the Wi-Fi, which needs the location permission on Android, comparing addresses only, and a shorter wait for everyone, which would leave slow PCs asleep.

FR: Quand le PC était hors de portée, GameUnite le disait en veille, essayait de le réveiller pendant une minute et demie, puis parlait de son BIOS. Vu d'un autre appareil, un PC en veille, éteint ou dans une autre maison donne le même silence : les listes disent donc seulement qu'il ne répond pas. Pour reconnaître le dernier cas, GameUnite retient les réseaux où le PC a répondu, par leur box : deux maisons utilisent souvent les mêmes adresses. Sur un autre réseau, « Jouer » le dit tout de suite et envoie quand même une fois le paquet de réveil, pour qu'une nouvelle box à la maison coûte un appui de plus et pas un aller jusqu'au PC. Quand il n'est pas sûr, il réveille le PC comme avant. Écartés : le nom du Wi-Fi, qui demande la localisation sur Android, la comparaison des adresses seules, et une attente plus courte pour tous, qui laisserait dormir les PC lents.

## D59 · What is selected has the system's focus · Ce qui est sélectionné a le focus du système

2026-12-27 · Interface

GameUnite draws its own selection, moved by a controller, and the system knew nothing of it: a screen reader stayed silent and a magnifier did not move. The selected element now has the system's focus as well, so Narrator, NVDA, VoiceOver, Orca and TalkBack say it, in the player's language, and the magnifiers follow. The page is declared an application, which leaves the arrow keys to GameUnite instead of the screen reader. A mouse passing over selects without taking the focus, or a field would lose the letters being typed. Nothing changes on screen. Turned down: a voice inside GameUnite, which would read worse than the system's in 14 languages and speak over it, and hidden texts that repeat the selection, which break as soon as a screen is forgotten.

FR: GameUnite dessine sa propre sélection, déplacée à la manette, et le système n'en savait rien : un lecteur d'écran restait muet et une loupe ne bougeait pas. L'élément sélectionné a maintenant aussi le focus du système : Narrateur, NVDA, VoiceOver, Orca et TalkBack le disent, dans la langue du joueur, et les loupes le suivent. La page est déclarée comme une application, ce qui laisse les flèches à GameUnite et non au lecteur d'écran. La souris qui passe sélectionne sans prendre le focus, sinon un champ perdrait les lettres en cours de frappe. Rien ne change à l'écran. Écartés : une voix dans GameUnite, qui lirait moins bien que celle du système en 14 langues et parlerait par-dessus, et des textes cachés qui répètent la sélection, qui cassent dès qu'un écran est oublié.

## D60 · The pairing code proves which PC answers · Le code d'association prouve quel PC répond

2026-12-27 · Remote play

A device accepted the certificate of the first PC that answered, then sent it the six digits. Another computer of the network could answer first, pass the digits on to the real PC and keep the access for itself. The digits are now never sent: each side proves to the other that it has them and that it sees the same certificate (SPAKE2, from the RustCrypto project, which nobody outside it has audited). Devices already paired stay paired. A new pairing needs this version on both sides: the device refuses an older PC and says to update it, because sending the digits as before would only take a computer that pretends to be old. Turned down: comparing the certificate's fingerprint by eye, which nobody does from a couch, a longer code, and a proof made of a plain hash of the code, which a computer tries a million times in a moment.

FR: Un appareil acceptait le certificat du premier PC qui répondait, puis lui envoyait les six chiffres. Un autre ordinateur du réseau pouvait répondre d'abord, transmettre les chiffres au vrai PC et garder l'accès pour lui. Les chiffres ne sont plus jamais envoyés : chaque côté prouve à l'autre qu'il les a et qu'il voit le même certificat (SPAKE2, du projet RustCrypto, que personne d'extérieur n'a audité). Les appareils déjà associés le restent. Une nouvelle association demande cette version des deux côtés : l'appareil refuse un PC plus ancien et dit de le mettre à jour, car il suffirait sinon à un ordinateur de se faire passer pour ancien pour recevoir les chiffres. Écartés : comparer l'empreinte du certificat à l'œil, ce que personne ne fait depuis un canapé, un code plus long, et une preuve faite d'un simple hachage du code, qu'un ordinateur essaie un million de fois en un instant.

## D61 · Texts are larger on a TV · Les textes sont plus grands sur une télé

2026-12-27 · Interface

A TV showed the page drawn for a tablet in proportion (D56), and with it texts of 18 to 22 pixels in 1080p: fine in the hands, small from a couch. Apple asks for 23 pixels at least on a TV and 29 for the running text, Microsoft for 24 at least. The owner chose between two sizes on the app's own pictures: no text is now under 24 pixels, the running text is 29, and what was already large does not move. The menus and the list of the settings are a little wider to hold them, and a long list shows about one line less. The sizes stay written once, in the pixels of the drawings, and the styles compute the larger ones, so a new screen gets them without a thought. A computer's screen has the pages of a TV (D57), so its texts grow too, and the text size of the settings still applies on top. Turned down: 26 pixels for the running text, closer to what was there, and enlarging the whole page, which would show fewer games.

FR: Une télé montrait en proportion la page dessinée pour une tablette (D56), et donc des textes de 18 à 22 pixels en 1080p : bien dans les mains, petits depuis un canapé. Apple demande au moins 23 pixels sur une télé et 29 pour le texte courant, Microsoft au moins 24. Le propriétaire a choisi entre deux tailles sur de vraies images de l'app : aucun texte ne fait plus moins de 24 pixels, le texte courant en fait 29, et ce qui était déjà grand ne bouge pas. Les menus et la liste des réglages sont un peu plus larges pour les contenir, et une longue liste montre environ une ligne de moins. Les tailles restent écrites une seule fois, dans les pixels des maquettes, et les styles calculent les plus grandes : un nouvel écran les a sans y penser. Un écran d'ordinateur a les pages d'une télé (D57), donc ses textes grandissent aussi, et la taille du texte des réglages s'applique toujours par-dessus. Écartés : 26 pixels pour le texte courant, plus proche de l'existant, et l'agrandissement de toute la page, qui montrerait moins de jeux.

## D62 · 5 % margins on a TV, and lighter greys · Des marges de 5 % sur une télé, et des gris plus clairs

2026-12-30 · Interface

Some TVs crop the sides of the picture, and Android TV asks for 5 % left empty there; the pages of a TV started at 3.4 %. Titles, covers, buttons and hints now stay 5 % away, approved by the owner on pictures of the app before and after. The grid of a console loses a column for slightly larger covers, and the choices above it are closer together to stay on one line. The letters of a long list stay in the margin: moving them would take the width of another column, and nothing is lost without them. The faintest texts had a contrast of 3.3 to 1; they have 5.5, on phones and tablets too, where WCAG asks for 4.5. Turned down: relying on the safe margins of the settings alone, which nobody opens before seeing a cut title. They still add to these.

FR: Certaines télés rognent les côtés de l'image, et Android TV demande d'y laisser 5 % vides ; les pages d'une télé commençaient à 3,4 %. Les titres, jaquettes, boutons et aides restent maintenant à 5 %, validés par le propriétaire sur des images de l'app avant et après. La grille d'une console perd une colonne, avec des jaquettes un peu plus grandes, et les choix au-dessus sont plus serrés pour tenir sur une ligne. Les lettres d'une longue liste restent dans la marge : les déplacer prendrait la largeur d'une colonne de plus, et rien ne manque sans elles. Les textes les plus discrets avaient un contraste de 3,3 pour 1 ; ils ont 5,5, sur téléphone et tablette aussi, là où WCAG demande 4,5. Écarté : compter seulement sur les marges de sécurité des réglages, que personne n'ouvre avant d'avoir vu un titre coupé. Elles s'ajoutent toujours à celles-ci.

## D63 · Six more emulators, and all of them played on GitHub · Six émulateurs de plus, et tous essayés sur GitHub

2026-12-30 · Emulators

GameUnite announced 19 emulators and installed 13. Rather than lower the number, ares, mGBA, Stella, SameBoy, openMSX and ScummVM join the catalogue: each is open source, still published by its authors, and plays consoles that only RetroArch covered here, or, for ScummVM, games that nothing covered. A list proves nothing by itself, so every emulator is now installed by GameUnite's own installer on three systems and starts a free game there, each week and at each change of the catalogue; the pictures of the screens are kept. The games are homebrew downloaded from their authors during the check, or two cartridges written for it: none is in the repository, nor in the app. Turned down: Mesen, whose author archived it in June 2026; and testing with commercial games, which cannot be shared.

FR: GameUnite annonçait 19 émulateurs et en installait 13. Plutôt que de baisser le nombre, ares, mGBA, Stella, SameBoy, openMSX et ScummVM entrent au catalogue : chacun est libre, encore publié par ses auteurs, et fait tourner des consoles que seul RetroArch couvrait ici ou, pour ScummVM, des jeux que rien ne couvrait. Une liste ne prouve rien à elle seule : chaque émulateur est donc installé par l'installeur de GameUnite sur trois systèmes et y démarre un jeu libre, chaque semaine et à chaque changement du catalogue ; les images des écrans sont gardées. Les jeux sont des créations d'amateurs téléchargées chez leurs auteurs pendant le contrôle, ou deux cartouches écrites pour lui : aucun n'est dans le dépôt, ni dans l'app. Écartés : Mesen, archivé par son auteur en juin 2026 ; et des essais avec des jeux du commerce, qui ne se partagent pas.

## D64 · Ten covers in a row on a TV, the letters beside them · Dix jaquettes par rangée sur une télé, les lettres à côté

2026-12-30 · Interface

The 5 % margins (D62) had taken a column from the grids and left the letters of a long list in the part a TV may crop. The covers are 11 % narrower: ten fit in a row again, with a strip of 28 pixels on their right for the letters, which stop above the line of the buttons. A tablet, which crops nothing, keeps its covers and its letters where they were. Turned down: letters over the last column, which would hide the covers, and nine larger covers, which show fewer games at a time.

FR: Les marges de 5 % (D62) avaient pris une colonne aux grilles et laissé les lettres d'une longue liste dans la partie qu'une télé peut rogner. Les jaquettes sont 11 % moins larges : il en tient à nouveau dix par rangée, avec à leur droite une bande de 28 pixels pour les lettres, qui s'arrêtent au-dessus de la ligne des boutons. Une tablette, qui ne rogne rien, garde ses jaquettes et ses lettres là où elles étaient. Écartés : les lettres par-dessus la dernière colonne, qui cacheraient les jaquettes, et neuf jaquettes plus grandes, qui montrent moins de jeux à la fois.
