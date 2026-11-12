# Jalon 4 — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`), ES-DE fermé sauf mention contraire. Identifiants de développeur ScreenScraper posés une fois : `gameunite --scraper-login --dev` (identifiant puis mot de passe sur deux lignes).

## Éditeur de fiche
- [ ] Menu → « Modifier la fiche… » sur un jeu : nom, genre (liste puis « Autre… »), joueurs, note, date (`20 03 2020`, puis `1994`), développeur, éditeur, description, adapté aux enfants, masqué ; chaque champ modifié montre ✎.
- [ ] X sur un champ modifié remet la valeur d'avant et retire ✎.
- [ ] Un champ modifié survit à un réimport (`gameunite --import`) ; un champ rétabli suit à nouveau ES-DE.
- [ ] Après fermeture de GameUnite, le `gamelist.xml` du système contient les éléments modifiés (`name`, `genre`, `players`, `rating`, `releasedate`…) et rien d'autre de changé (comparer avec `gamelist.xml.bak-gameunite`) ; ES-DE ouvert pendant la modification : écrit dans la minute qui suit sa fermeture.
- [ ] « Changer la jaquette… » : la capture devient la jaquette, visible tout de suite dans GameUnite et dans ES-DE ; l'ancienne est gardée en `.bak-gameunite`.
- [ ] Valeur refusée (date `32 13 2020`) : message « Valeur refusée », rien n'est changé.

## Jeux masqués
- [ ] « Masquer ce jeu » depuis sa fiche : retour à la liste, le jeu a disparu (accueil, console, recherche).
- [ ] « Afficher les jeux masqués » : il revient grisé, sa fiche dit « Masqué » ; « Ne plus masquer ce jeu » le rétablit ; ES-DE le cache aussi (`<hidden>true</hidden>`).
- [ ] En mode Kiosque ou Enfant, aucune de ces entrées n'apparaît et les jeux masqués restent cachés.

## Scraper
- [ ] Sans compte : Menu → « Scraper… » → Compte ScreenScraper, saisie de l'identifiant et du mot de passe (affiché en points) ; « Identifiants de développeur absents » n'apparaît pas.
- [ ] Vérifier les identifiants de système ScreenScraper de `crates/gu-scraper/src/platforms.rs` avec `systemesListe.php` (au moins snes, n64, gc, wii, nds, n3ds, psx, ps2, psp, megadrive, dreamcast, switch) ; corriger la table si un id diffère.
- [ ] « Récupérer les infos » sur un jeu sans fiche : description française, genre, date, jaquette, capture, logo, vidéo, manuel arrivent dans la minute ; les fichiers sont dans `downloaded_media/<système>/<type>/` et ES-DE les affiche.
- [ ] Une console entière (Menu sur sa page) : l'écran Scraper avance, les lignes disent ✓ / ≈ / ✕ / — ; un jeu déjà complet passe sans requête.
- [ ] « Ne remplir que les champs vides » décoché + « Tout le catalogue » : un nom ou un genre non verrouillé est remplacé, un champ verrouillé jamais.
- [ ] Quota : avec un compte au quota presque épuisé (ou en simulant 430 par un proxy), la file s'arrête sur « Quota atteint, reprise … », le jeu en cours reste en file, rien n'est marqué introuvable ; le lendemain elle reprend seule.
- [ ] Pendant une partie, le scraper s'arrête (`scrape_progress` immobile) et repart à la fin de la partie.
- [ ] Jeux PC (Epic, Ubisoft) : fiche LaunchBox (`Windows`) et images dans `%APPDATA%\GameUnite\media\pcgames\`.
- [ ] GameCube/Wii (`.rvz`) et PS2 (`.iso`) au nom de scène : trouvés par identifiant interne (`matched_by = id` dans `scrape_state`).
- [ ] Le journal (`%LOCALAPPDATA%\GameUnite\logs`) ne contient ni mot de passe ni URL de ScreenScraper.
- [ ] `gameunite --scrape system:gb` affiche une ligne par jeu et s'arrête proprement sur le quota.

## Manuels
- [ ] Un jeu avec un PDF : bouton « Manuel » sur sa fiche ; LB / RB et ← → tournent les pages, LT / RT zooment, A bascule pleine largeur, le stick fait défiler, B revient à la fiche.
- [ ] Clavier : flèches, Page précédente / suivante, `+` / `-`, Entrée, Échap.
- [ ] Un manuel de 100 pages reste fluide (pas plus d'une page dessinée à la fois).
- [ ] Le manuel se lit aussi en mode Enfant.
