# Jalon 3 — vérifications manuelles

À faire à la manette seule (Xbox, PS4, Pro Controller), en direct puis en streaming Apollo depuis le Mac.

## Listes, filtres, lettres
- [ ] Page d'une console : tri par nom par défaut ; « Tri : … » change de tri à chaque appui ; les pastilles Tous, Favoris, Mieux notés, Jamais lancés filtrent.
- [ ] « Filtrer… » : genres, joueurs, note, consoles (sur Favoris), favoris, jamais lancés, recherche ; la liste suit en direct ; « Tout effacer » revient à Tous.
- [ ] « Enregistrer en filtre perso… » : le filtre apparaît dans Collections ; `{"type":"collection","collection":"<nom>"}` dans `home.json` en fait une rangée.
- [ ] LT / RT sautent de lettre en lettre (Écho sous E, 1942 sous #), lettre en grand, réglette à droite ; hors tri par nom, un message le dit.
- [ ] Menu › « Aller à la lettre… » passe au tri par nom puis saute à la lettre choisie.

## Surprends-moi, menu rapide
- [ ] Select (relâché seul) ouvre un jeu au hasard : de la liste filtrée dans une liste, de tout le catalogue ailleurs ; Select + Start ne le déclenche pas, Start + Select + LB + RB (Moonlight) non plus.
- [ ] Menu (relâché seul) ouvre le menu rapide, titré par le jeu ou la collection qui a le focus ; B le ferme et le focus revient où il était.
- [ ] Clavier : R Surprends-moi, F10 menu, Page précédente / suivante les lettres.

## Collections
- [ ] Ajouter un jeu à une collection, en créer une depuis le menu, en retirer un jeu sur la page de la collection.
- [ ] Renommer, monter, descendre, ranger dans un groupe, supprimer (confirmation).
- [ ] Masquer « Multijoueur », l'afficher à nouveau par « Afficher les collections masquées ».
- [ ] ES-DE fermé : `collections/custom-<nom>.cfg` écrit, ancien en `.bak-gameunite`, `CollectionSystemsCustom` à jour dans `es_settings.xml` ; la collection apparaît dans ES-DE ; une collection qu'ES-DE masquait reste masquée.
- [ ] ES-DE ouvert : rien n'est écrit tant qu'il tourne ; écrit dans la minute après sa fermeture.
- [ ] Un jeu Steam dans une collection reste dans GameUnite après réimport (absent du `.cfg`).

## Écran de veille
- [ ] Avec `"screensaver": {"delayMin": 1}` : démarre après une minute ; vidéos sans son, sinon diaporama ; nom, console, heure.
- [ ] A lance le jeu affiché ; tout autre bouton revient sans autre effet ; jamais pendant une partie ; scripts `screensaver-start` / `screensaver-end`.
- [ ] Menu › « Écran de veille » le lance tout de suite.

## Modes
- [ ] Mode › Enfant la première fois : choix du code (deux fois) ; seuls les jeux « adaptés aux enfants » et les rangées autorisées restent ; la recherche ne trouve rien d'autre.
- [ ] Mode Kiosque : menu réduit (Surprends-moi, filtres, lettre, écran de veille, Mode, Quitter) ; « Changer d'émulateur » de la fiche refusé.
- [ ] Sortir d'un mode demande le code ; B annule ; trois erreurs bloquent 30 s, même en relançant l'interface (F5).
- [ ] `kid.maxAge` dans `settings.json` ajoute les jeux classés jusqu'à cet âge (quand le scraper l'a rempli).

## Affichage
- [ ] 3440 × 1440 et télé 1080p : panneau de filtres et liste des lettres défilent à la manette, réglette lisible.
