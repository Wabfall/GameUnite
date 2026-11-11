# GameUnite

Interface de salon pour lancer ses jeux (émulateurs et jeux PC) à la manette, dans le style de l'Apple TV : fond plein écran, aperçus vidéo, rangées, fiches. Compatible avec les fichiers d'ES-DE, sans en dépendre.

Statut : jalon 3 (salon et navigation) terminé : `npm run tauri dev` (développement) ou `npm run tauri build` (exécutable). Outil en ligne de commande : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.

Développement : Rust stable (MSVC), Node 24 ; `npm ci && npm ci --prefix ui` une fois, puis `npm run tauri dev`. Les types partagés avec l'interface (`ui/src/lib/bindings/`) se régénèrent par `cargo test --workspace`.

- Spec : [docs/superpowers/specs/2026-11-11-gameunite-design.md](docs/superpowers/specs/2026-11-11-gameunite-design.md)
- Écrans de la v1 : [docs/maquettes/ecrans-v1.html](docs/maquettes/ecrans-v1.html)
- Prototype interactif : [docs/maquettes/prototype/](docs/maquettes/prototype/)

Pile : Tauri 2 (cœur Rust, WebView2), Svelte 5 + TypeScript, SQLite. Cible v1 : Windows 10/11.

## Ligne de commande

- `gameunite` : ouvre l'interface (instance unique).
- `gameunite --continue` : relance le dernier jeu joué ; l'interface s'affiche à la fin.
- `gameunite --launch <système>/<fichier>` ou `--launch steam:<appid>` (`epic:…`, `ubisoft:…`).
- `gameunite --resolve <jeu>` : la commande, l'émulateur et la règle, sans lancer.
- `gameunite --import` : import ES-DE et jeux PC sans interface.
- `gameunite --list recent|favorites|collection:<nom>|search:<texte> [--limit N] --json` : pour des outils externes (`launch` = argument de `--launch`, `cover` = jaquette).

Depuis `cmd.exe`, la sortie s'affiche après l'invite (programme fenêtré) : utiliser PowerShell, une redirection ou `start /wait`.

## Scripts d'événements

`%APPDATA%\GameUnite\scripts\<événement>\*.bat|.cmd|.ps1|.py|.exe`, exécutés dans l'ordre alphabétique, sans fenêtre, 10 s au plus (`events.timeoutS`). Événements : `startup`, `quit`, `game-start`, `game-end`, `library-updated`, `screensaver-start`, `screensaver-end`. Arguments des scripts de jeu : chemin du jeu, nom, console, nom complet de la console ; variables `GU_GAME_ID`, `GU_SYSTEM`, `GU_EMULATOR`, `GU_PLAYTIME_S` (fin de partie). Une ligne `gameunite-toast: <message>` s'affiche dans l'interface ; un script `game-start` qui sort avec le code 2 annule le lancement.

## Collections, filtres et modes

- Collections automatiques : Tous les jeux, Favoris, Derniers joués (50), Multijoueur (3 joueurs et plus) ; masquables, elles reviennent en tête.
- Collections perso et filtres : menu rapide (Menu) pour ajouter un jeu, créer, renommer, déplacer, grouper, masquer ou supprimer une collection ; « Enregistrer en filtre perso… » dans le panneau de filtres. Rangée d'accueil par `{"type":"collection","collection":"<nom>"}` dans `home.json`.
- ES-DE fermé, GameUnite réécrit `collections/custom-<nom>.cfg` et `CollectionSystemsCustom` de `settings/es_settings.xml` (sauvegardes `.bak-gameunite`) ; rien n'est écrit pendant qu'ES-DE tourne.
- Modes dans `settings.json` : `interface.mode` (`full`, `kiosk`, `kid`) et `interface.code` (4 touches) ; `kid.maxAge` et `kid.collections` limitent le mode Enfant. Les éditions sont refusées en Kiosque et Enfant ; sortir de ces modes demande le code (3 erreurs bloquent 30 s).
- Écran de veille : `screensaver.delayMin` (10 ; 0 = jamais), `kind` (`video` ou `slideshow`) et `source` (`all`, `favorites`, `collection:<nom>`).
- Commandes : Menu (options), Select (Surprends-moi), LT / RT (lettres) ; clavier F10, R, Page précédente / suivante.
