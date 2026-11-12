# GameUnite — reste à faire pour finir la v1

Date : 12/11/2026, après la fusion du jalon 5 (PR #5) et la revue complète du code (branche `revue-v1`).
Référence : `docs/superpowers/specs/2026-11-11-gameunite-design.md`.

## 0. Revue du 12/11/2026 : ce qui a été corrigé

Sur `revue-v1`, un commit par correction, chacune avec un test qui échoue sans elle :

| Problème | Effet | Correction |
|---|---|---|
| `@tauri-apps/cli` absent de `package.json` (présent dans le lockfile seulement) | **Toutes les CI depuis le jalon 3 ont échoué** à l'étape « build Tauri » ; l'installateur NSIS n'a jamais été produit par la CI | déclaré en `devDependencies` |
| Aucune attente SQLite entre connexions (`busy_timeout`) | L'import de démarrage écrit sur sa propre connexion : un favori, la fin d'une partie (**temps de jeu perdu sans message**) ou le scraper échouaient en « database is locked » | attente de 10 s, transactions d'écriture `IMMEDIATE` |
| Lancement raté après les scripts `game-start` | Les scripts `game-end` ne tournaient pas : `mode-jeu.py fin` jamais appelé (Ne pas déranger, plan d'alimentation restés en mode jeu) | `game-end` lancé aussi en cas d'échec |
| Verrou du moteur du scraper pris par `update_settings` | Un changement de réglage attendait la fin d'un travail du scraper (téléchargements compris) en tenant le verrou des réglages : toute l'interface figée ; inversion d'ordre de verrous possible | moteur marqué « périmé », reconstruit par le fil du scraper |
| Extension des médias prise dans la réponse de ScreenScraper | Un `format` inattendu (`../x`) pouvait écrire hors du dossier des médias | seules les extensions de médias connues sont gardées |
| Images PNG nommées `.jpg` (cache Steam, jaquettes ES-DE des `.bat` Minecraft) | Vignette impossible (« Illegal start bytes: 8950 » dans le journal), tuile vide | décodage selon le contenu |
| Une manette débranchée parmi deux | L'interface perdait les glyphes alors qu'une manette restait | les glyphes suivent la manette restante |

Points relevés, non corrigés (faible gravité, à traiter en phase 3) :
- l'objet de tâche est attribué après le démarrage du processus : un enfant créé dans la première milliseconde échappe au suivi (`CREATE_SUSPENDED` puis reprise) ;
- `open_uri` passe par `cmd /C start` : un `%…%` dans une URI peut être développé par cmd (`ShellExecuteW` à la place) ;
- quitter GameUnite pendant une partie laisse la session ouverte : temps de jeu perdu ;
- une panique du fil « game » laisse l'emplacement de partie occupé : plus aucun lancement avant un redémarrage ;
- en mode Enfant, `--launch` (ligne de commande ou seconde instance) ne revérifie pas que le jeu est autorisé ;
- en mode Kiosque, le favori (Y) reste permis : la spec dit « ni édition » ; à trancher ;
- `python` peut être le raccourci du Microsoft Store (`WindowsApps\python.exe`) pour les scripts `.py` ;
- `gilrs` journalise « No mapping found for UUID 0000… » à chaque manette XInput (bruit dans le journal).

## Vérifications automatiques du 12/11/2026 (installateur de la CI, version 0.1.0)

- Installateur NSIS de la PR #6 installé en silencieux (`/S`) dans `%LOCALAPPDATA%\GameUnite\` ; il lance GameUnite à la fin.
- `gameunite --import` : 2 796 jeux en 0,8 s ; au démarrage de l'interface, import fini 1,2 s après le lancement.
- `gameunite --resolve` sur un jeu de chacune des 31 consoles : un émulateur trouvé pour toutes. Cas particuliers bons : `.m3u` Dreamcast (Flycast), dossier `.ps3` (RPCS3 Directory), Forza Horizon GOD (`<folderlink>`), Diamant Étincelant avec `<altemulator>` Ryujinx, Steam (`install_dir` dans `D:\SteamLibrary`), Ubisoft (`uplay://launch/2688/0`), Epic.
- `gameunite --list recent --json` : JSON avec `launch` et `cover`. Les chemins de `cover` mélangent `/` et `\` (`scoop/persist/es-de/ES-DE\downloaded_media\…`) : valides sous Windows, à normaliser pour les outils externes.
- **Mémoire** : processus de rendu de l'interface à 416 Mo au repos sur l'accueil (579 Mo avec le cœur et les autres processus WebView2), au-dessus du budget de 400 Mo (§7.5) : à profiler (images de fond en taille d'origine, vidéos, nombre de vignettes rendues).
- `gameunite --help` n'existe pas (« unknown option ») : à ajouter.
- Journal : 4 avertissements `gilrs` « No mapping found » à chaque démarrage, filtrés depuis (niveau `error` pour `gilrs`).

### Tests de bout en bout (même jour)

57 scénarios dans `e2e/` (README, « Tests de bout en bout ») pilotent le vrai exécutable sur une ludothèque générée, en CI après le build : accueil et navigation (rangées, mémoire de position, onglets, retour, clavier, souris), favoris (et réécriture du gamelist), consoles, pastilles, tri, grille, saut par lettre, Surprends-moi, filtres et filtres enregistrés, recherche et clavier à l'écran, collections (création, `.cfg` d'ES-DE, renommage, suppression, ordre, masquage), lancement (session, temps de jeu, `playcount`/`playtime` écrits, second lancement refusé, fermeture rapide avec code et « Essayer avec », émulateur introuvable, choix d'émulateur et `altemulator`), scripts `game-start`/`game-end` (messages, code 2), multi-disques, éditeur de fiche (verrou, réimport, X), jeux masqués, modes Kiosque et Enfant avec le code et le blocage après 3 erreurs, écran de veille, réglages (rubriques, choix, langue, taille du texte), éditeur d'accueil, thèmes, remappage clavier et manette, glyphes, manuel PDF, consoles affichées, écran Scraper. Passés 3 fois de suite sans échec.

Bugs trouvés et corrigés en les écrivant :
- **les manuels PDF ne s'ouvraient jamais dans l'appli construite** : pdf.js lit le PDF par `fetch` depuis `tauri.localhost`, le protocole `gu` ne répondait pas d'en-tête CORS ;
- droite au bout d'une rangée courte (« Continuer ») sautait dans la rangée du dessous ;
- deux éléments marqués « focus » quand la vue qui avait le focus était cachée ;
- AltGr (`@ # { [ |` d'un clavier français) ignoré dans les saisies de texte ;
- une fenêtre qui s'ouvre sous un curseur immobile donnait le focus à la vignette sous le curseur.

Non couvert automatiquement : aperçus vidéo (pas de vidéo dans la ludothèque d'essai), vraies manettes (gilrs, combo de sortie, retour au premier plan), jeux Steam/Epic/Ubisoft, streaming Apollo, performances.

Reste manuel : tout ce qui demande l'écran et la manette (navigation, glyphes, aperçus, combo de sortie, lancements réels, retour de partie, streaming).

## Phase 1 — rendre la v1 utilisable au quotidien (critères des jalons 1 et 2)

1. **Fusionner `revue-v1`** et vérifier que la CI passe enfin entièrement, y compris le build NSIS ; installer l'artefact sur le PC.
2. **Vérifications manuelles** : aucune des 128 cases de `docs/verifications/jalon-*.md` n'est cochée (1b : 20, 2 : 24, 3 : 22, 4 : 24, 5 : 38). Les passer dans l'ordre des jalons, manette Xbox, PS4 et Pro Controller, écran 3440 × 1440 puis télé 1080p, en direct puis en streaming Apollo (Mac, téléphone). Tout écart devient un correctif.
3. **Budgets de la spec §2 et §7.5**, à mesurer et noter : démarrage < 2 s base en cache, 60 images/s sur 3 000 jeux (RTX 5070 et iGPU UHD 630), mémoire de l'interface < 400 Mo. Si une grille rame, faire la virtualisation complète prévue (§18 l'a remplacée par des tranches de 120).
4. **Migration chez Wabfall (§16)**, côté dépôt ref-configs, rien n'est encore fait :
   - applications Apollo « ES-DE » et « Continuer » → `gameunite` / `gameunite --continue` ; `pc/apollo-apps.py` lit `gameunite --list recent|favorites|collection:<nom> --json` ;
   - tâche planifiée « Retour-ESDE » désactivée (combo de sortie intégré) ;
   - `pc/mode-jeu.py debut|fin` en scripts `scripts\game-start` / `game-end` (ou prep-cmd Apollo gardées) ;
   - `pc/es-de-nouveautes.py` → rangée `recently_added` ;
   - ES-DE gardé installé jusqu'à une semaine complète sans lui (critère du jalon 2).
5. **Parité avec `jouer.py continuer`** avant de couper l'appli Apollo « Continuer » : `jouer.py` recharge l'état automatique de RetroArch et le `*.resume.p2s` de PCSX2 ; `gameunite --continue` relance seulement le jeu. Soit porter ce comportement (voir phase 2, Continuer / Nouvelle partie), soit garder `jouer.py` pour cette appli.

## Phase 2 — fonctions de la spec pas encore faites

| Spec | Prévu | État | À faire |
|---|---|---|---|
| §5.3 | Import incrémental : surveillance des dossiers (`notify`) et dates de modification | Import complet à chaque démarrage (0,9 à 2 s chez Wabfall) et réimport manuel | Surveiller les dossiers de ROMs, gamelists et médias ; réimporter le système touché (regroupement de 2 s, rien pendant une partie). Utile avec Syncthing et `roms-pool.ps1` |
| §5.5 | Images Steam : cache local, **sinon CDN** (`library_600x900`, `library_hero`, `logo`) mises en cache | Cache local seulement | Téléchargement CDN à la demande dans `cache\steam\<appid>\` |
| §5.5 | Fiches Steam en français (`appdetails`) | Absent : les jeux Steam n'ont de description que par LaunchBox | Récupérer et mettre en cache (comme `pc/jeux-pc-esde.py`), champs non verrouillés |
| §6.1 | Jeu PC lancé par un **exécutable direct** si réglé | Absent | Champ par jeu (éditeur de fiche), prioritaire sur l'URI |
| §7.1, §19 | Fiche : **Continuer / Nouvelle partie** | Reporté au jalon 2 | Table d'états de sauvegarde par émulateur (RetroArch : `-e`/état auto, PCSX2 `-statefile`, Dolphin, Eden…) ; reprend `jouer.py` |
| §9, §21 | Identifiants internes PS1, Switch, 3DS, CHD | Reportés | Série PS1 (`SYSTEM.CNF` dans le CHD), title ID Switch (en-tête NSP/XCI), 3DS (NCSD), CHD (`chdman` ou lecture des métadonnées) |
| §9 | Identifiants **développeur ScreenScraper** | Non demandés : sans eux, la source ScreenScraper est ignorée | Les demander à ScreenScraper ; les intégrer à la compilation (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`, secrets de la CI) |
| §11, §22 | Dossiers d'émulateurs supplémentaires ; sons de l'interface | Reportés | Décider s'ils restent dans la v1 |
| §13, §22 | Mise à jour automatique | Branchée mais coupée (dépôt privé) | Choisir l'hébergement des versions (Releases GitHub publiques, ou serveur du NAS), produire les artefacts signés (`createUpdaterArtifacts`, clé privée en secret CI) |
| §3 | Licence choisie avant toute publication | `UNLICENSED` | Choisir (MIT/Apache-2.0, GPL-3.0…) avant de rendre le dépôt public |

## Phase 3 — robustesse

Les huit points de faible gravité de la section 0, plus :
- Smoke test de l'application dans la CI (`gameunite --import` et `--resolve` sur les jeux d'essai avec l'exécutable construit, pas seulement les tests du crate) ;
- `tracing` : filtrer `gilrs` au niveau `error` ;
- vignettes en échec : les noter dans le cache pour ne pas redécoder l'image à chaque affichage.

État au 12/11/2026 (PR #39) : ces dix points sont faits, ainsi que « Continuer / Nouvelle partie » (§7.1) et les images et fiches Steam du §5.5. Restent en phase 2 : import incrémental (§5.3), exécutable direct par jeu (§6.1), identifiants PS1/Switch/3DS/CHD (§9, §21), identifiants ScreenScraper, dossiers d'émulateurs et sons, mise à jour automatique et licence (décisions de Wabfall).

## Après la v1 (§13)

v2 : macOS et Linux/Steam Deck (modules `platform` déjà isolés, règles ES-DE `linux`/`macos`, manettes `gilrs` sans XInput) ; v3 : Android (lancement par intents, commandes Android d'ES-DE).

Signature du catalogue d'émulateurs en CI (clé ed25519 en secret GitHub) et `REMOTE_URL` quand le dépôt sera public.

## Ordre conseillé

1. Phase 1, points 1 à 3 (une soirée de vérifications à la manette, corrections au fil de l'eau).
2. Images et fiches Steam (§5.5) : visibles dès l'accueil, petit travail.
3. Continuer / Nouvelle partie, puis migration complète (phase 1, points 4 et 5) et la semaine sans ES-DE.
4. Surveillance des dossiers, identifiants internes, identifiants ScreenScraper.
5. Licence, mise à jour, publication.
