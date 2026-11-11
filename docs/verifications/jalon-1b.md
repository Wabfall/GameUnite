# Jalon 1b — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (ou `npm run tauri dev`), ES-DE fermé.

## Bibliothèque
- [ ] Premier démarrage : la fenêtre s'ouvre en moins de 2 s ; « Lecture de la bibliothèque… » puis les rangées.
- [ ] Compte : `cargo run -p gu-app --bin gameunite-cli -- stats` donne le même total que l'en-tête de l'écran Consoles.
- [ ] Les jeux Steam, Epic, Ubisoft apparaissent dans la console « PC » avec leurs images ; plus de doublon dans « Microsoft Windows » (Minecraft, PokeMMO y restent).

## Navigation
- [ ] Accueil fluide en maintenant une direction (répétition 360 ms puis 105 ms), sur l'écran 3440 × 1440 et sur une télé 1080p (F11 plein écran). Outils de développement (clic droit › Inspecter en mode dev) › Performance : 60 i/s.
- [ ] La rangée active remonte sous la présentation, celles du dessus s'effacent, on y remonte par le haut ; on retrouve la vignette quittée dans chaque rangée.
- [ ] Fond en fondu ; aperçu vidéo après 1,3 s (accueil) et 0,8 s (fiche), description effacée pendant la vidéo ; son après la première action, X / M le coupe.
- [ ] Consoles (par constructeur), Collections, Favoris (filtre par console), pages console et collection (filtres rapides), grande console (PS2) parcourue jusqu'au bout.
- [ ] Recherche : une lettre tapée depuis un onglet ouvre la recherche ; clavier à l'écran à la manette ; suggestions ; consoles et collections trouvées.
- [ ] Fiche : Jouer, Favori (Y / F, notification, cœur sur les vignettes, conservé après redémarrage), Voir aussi, Dans le même esprit.
- [ ] Souris : survol = focus avec inclinaison et reflet ; clic ouvre ; molette sur l'accueil change de rangée.

## Manettes
- [ ] Manette Xbox : glyphes A/B/X/Y, LB/RB changent d'onglet.
- [ ] Manette PS4 : glyphes ✕ ○ □ △.
- [ ] Pro Controller : A (droite) valide, B (bas) revient ; glyphes Nintendo.
- [ ] Débranchement / rebranchement : le bas de l'écran l'indique.
- [ ] Une fois un jeu lancé et au premier plan, la manette ne fait plus bouger GameUnite.

## Lancement
- [ ] Un jeu de chaque console se lance depuis la fiche (même émulateur qu'ES-DE ; liste des consoles : `gameunite-cli stats`).
- [ ] Un jeu Steam, un jeu Epic, un jeu Ubisoft se lancent.
- [ ] Un émulateur introuvable affiche une notification « Impossible de lancer … » avec la raison.

## Streaming
- [ ] Depuis le Mac par Moonlight (application Apollo pointée sur `gameunite.exe` pour l'essai) : la manette virtuelle Xbox 360 navigue.

## Journal
- [ ] `%LOCALAPPDATA%\GameUnite\logs\gameunite.<date>.log` contient le démarrage, l'import et les lancements.
