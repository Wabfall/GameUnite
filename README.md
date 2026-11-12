# GameUnite

Interface de salon pour lancer ses jeux (émulateurs et jeux PC) à la manette, dans le style de l'Apple TV : fond plein écran, aperçus vidéo, rangées, fiches. Compatible avec les fichiers d'ES-DE, sans en dépendre.

Statut : les 5 jalons de la v1 sont faits : `npm run tauri dev` (développement) ou `npm run tauri build` (exécutable). Outil en ligne de commande : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.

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
- `gameunite --scrape all|system:<id>|<système>/<fichier> [--overwrite]` : lance le scraper sans interface.
- `gameunite --scraper-login [--dev]` : enregistre un compte ScreenScraper (identifiant puis mot de passe sur deux lignes) ; `--dev` pour les identifiants de développeur.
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

## Gestion de la bibliothèque

- **Éditeur de fiche** : Menu → « Modifier la fiche… » sur un jeu. Nom, genre, joueurs, note (demi-étoiles), date (`JJ MM AAAA` ou année seule), développeur, éditeur, description, adapté aux enfants et masqué. Un champ modifié est verrouillé (✎) : un réimport ou le scraper n'y touchent plus ; X le rétablit.
- **Jeux masqués** : « Masquer ce jeu » dans le menu rapide ou l'éditeur ; « Afficher les jeux masqués » les remontre grisés, avec la mention « Masqué » sur leur fiche. Jamais en mode Kiosque ni Enfant.
- **Jaquette** : « Changer la jaquette… » copie une capture, un écran titre, une illustration… ou « Récupérer depuis le scraper » (jaquette seule, en écrasant). L'ancienne image est gardée en `.bak-gameunite`.
- **Scraper** : Menu → « Scraper… » ou « Récupérer les infos » sur un jeu / une console. Sources `scraper.sources` (défaut `screenscraper`, `launchbox`, `libretro`), régions `scraper.regions` (`fr`, `eu`, `us`, `wor`, `jp`), langues `scraper.languages` (`fr`, `en`), champs et médias `scraper.fields` / `scraper.media`, `scraper.overwrite`, `scraper.duringGame`, `scraper.retryDays` (30). Quota ScreenScraper respecté (arrêt à 15 requêtes du maximum) et reprise le lendemain ; la file reprend après une partie.
- **Compte ScreenScraper** : écran Scraper ou `gameunite --scraper-login` (utilisateur), `--scraper-login --dev` (identifiants de développeur). Stockés dans le gestionnaire d'identifiants de Windows, jamais dans `settings.json` ni dans le journal.
- **Médias** : écrits dans `downloaded_media` d'ES-DE quand la compatibilité est active, sinon dans `%APPDATA%\GameUnite\media\` (toujours pour les jeux des boutiques).
- **Manuels** : bouton « Manuel » quand le jeu a un PDF. LB / RB et ← → tournent les pages, LT / RT zooment (1 à 3), A bascule page entière / pleine largeur, les directions font défiler, B ferme. Clavier : flèches, Page précédente / suivante, `+` / `-`, Entrée, Échap.

## Réglages, thèmes et installation

Les **Réglages** s'ouvrent par Menu → Réglages… (mode Complet seulement) : Interface, Accueil, Thème et affichage, Commandes, Lancement, Bibliothèque, Scraper, Écran de veille, Modes et contrôle parental, Événements et À propos. LB / RB changent de rubrique, A modifie, B revient. Tout est enregistré dans `settings.json`.

`settings.json` et `home.json` vivent dans `%APPDATA%\GameUnite\` (ou dans `data\` à côté de l'exécutable en mode portable). `home.json` peut être modifié à la main : l'accueil le relit en 2 secondes. Un fichier refusé est signalé et l'ancien accueil reste ; `home.json.bak` garde la version précédente.

### Sons, aperçus et veille

- **Sons de l'interface** : petits bruitages synthétisés (déplacement, butée en bout de rangée, validation, retour, onglet, menu, favori, lancement, erreur). `interface.uiSounds` (actifs par défaut) et `interface.uiSoundVolume` (0 à 100, 60).
- **Aperçu repris par la fiche** : A sur un jeu dont la vidéo joue sur l'accueil ouvre la fiche sans couper ni relancer la vidéo ; elle continue aussi au retour sur l'accueil.
- **Fenêtre en arrière-plan** : quand une autre fenêtre passe devant, GameUnite coupe le son de ses aperçus et de ses bruitages (pas de double son avec un jeu).
- **Veille pendant une partie** (avec `launch.pauseInterface`) : 1,5 s après que le jeu est passé devant, le moteur de la WebView2 est suspendu (ni script, ni vidéo, ni son ; mémoire réduite), le processus passe en mode efficacité (EcoQoS) et la manette n'est plus lue qu'à 20 Hz, ce qui suffit au combo de sortie. Revenir sur GameUnite pendant la partie le réveille ; la fin de la partie aussi, avant que la fenêtre ne réapparaisse.

- **Quitter** : B (rond) depuis l'accueil remonte à la barre d'onglets, puis demande « Quitter GameUnite ? » (Annuler en premier) ; aussi Menu → Quitter GameUnite.
- **Combo de sortie** (Select + Start deux fois en 3 s) : suivi bouton par bouton, un appui bref compte ; bip Windows au premier appui pendant une partie. Le jeu reçoit une demande de fermeture, puis est arrêté au bout de `launch.killAfterS` secondes, et GameUnite revient devant. Revenu sur GameUnite pendant une partie, Menu → « Fermer le jeu » fait de même.

### Thèmes

Un thème est un dossier `themes\<id>\` (dans le dossier de configuration) avec :

- `theme.json` : nom, version, auteur, couleurs (`#rgb` ou `#rrggbb`), polices, tailles en pourcentage, coins, flou et assombrissement du fond, ancre des rangées, vidéos et animations ;
- `theme.css` (optionnel), chargé après le style de base ;
- des polices `.woff2`, `.woff`, `.ttf` ou `.otf` citées par `fonts.display` / `fonts.text` (nom de fichier sans espace).

Exemple minimal :

```json
{
  "name": "Mon thème",
  "version": "1.0",
  "author": "Moi",
  "colors": { "background": "#0b1426", "surface": "#15171d", "glass": "#2a2c36", "glassOpacity": 0.55, "text": "#f4f5f7", "accent": "#4da3ff", "accentText": "#0b0c10", "favorite": "#ff5a6e" },
  "fonts": { "display": null, "text": null },
  "sizes": { "tile": 100, "poster": 100, "system": 100 },
  "shapes": {},
  "radius": 100,
  "backdrop": { "blur": 18, "dim": 0.75 },
  "anchor": 55,
  "videos": true,
  "animations": "normal"
}
```

Le thème Salon est intégré : dupliquez-le depuis Réglages › Thème et affichage pour le personnaliser. Un thème supprimé est seulement renommé (`<id>.deleted-<date>`) ; un thème illisible est remplacé par Salon avec un message.

### Installateur

`npm run tauri build` produit un installateur NSIS par utilisateur (sans droits d'administrateur) dans `target\release\bundle\nsis\`. La CI le publie comme artefact `gameunite-setup`.

Les mises à jour sont préparées mais désactivées tant que le dépôt est privé (`updates.enabled` faux, `updates.endpoint` vide). Pour les activer plus tard : produire les artefacts de mise à jour (`createUpdaterArtifacts`), signer avec `TAURI_SIGNING_PRIVATE_KEY` (clé privée hors dépôt), publier `latest.json`, puis renseigner `updates.endpoint` (une URL `https://`) dans `settings.json` ou Réglages › À propos.
## Tests de bout en bout

`e2e/` pilote le vrai `gameunite.exe` (cœur Rust et WebView2) avec Playwright, branché sur le port de débogage de WebView2 : chaque test génère une ludothèque d'essai au format ES-DE (consoles, fiches, jaquettes, collection, manuel, multi-disques, faux émulateurs qui jouent, plantent ou manquent) et lance GameUnite dessus, isolé par `GAMEUNITE_DATA_DIR` (ni instance unique, ni démarrage avec Windows, ni profil WebView2 partagés avec l'installation habituelle). Les commandes de manette passent par l'événement `nav` que le cœur émet ; le clavier et la souris sont ceux de Playwright.

- `npm run e2e:build` : exécutable de test (`target\debug\gameunite.exe`, interface embarquée) ;
- `npm run e2e` : tous les tests (`npm run e2e -- tests/launch.spec.ts -g "Jouer"` pour un seul) ; `GU_EXE` désigne un autre exécutable (la CI teste celui de release).

En cas d'échec : capture et trace Playwright dans `target\e2e-results\`, dossier de données gardé (journal dans `gameunite\logs`). Les fenêtres de test s'ouvrent à l'écran pendant les tests.
