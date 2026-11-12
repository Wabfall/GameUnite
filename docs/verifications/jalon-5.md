# Jalon 5 — vérifications manuelles

À faire sur le PC de Wabfall (3440 × 1440) puis sur la télé (1080p), à la manette Xbox, PS4 et Pro Controller, puis au clavier.

## Réglages
- [ ] Menu → Réglages… ouvre l'écran ; absent en mode Kiosque et Enfant.
- [ ] LB / RB passent d'une rubrique à l'autre ; B revient.
- [ ] Langue → English : l'interface se recharge en anglais ; retour en français.
- [ ] Délai d'arrêt forcé à 10 s : `settings.json` le dit (`launch.killAfterS`), une sortie forcée le respecte.
- [ ] Aperçus vidéo décochés : plus de vidéo sur l'accueil ni sur la fiche ; son « Toujours » : l'aperçu a le son dès le lancement.
- [ ] Démarrer en plein écran : au lancement suivant, GameUnite est en plein écran.
- [ ] Démarrer avec Windows coché : valeur `GameUnite` dans `HKCU\…\CurrentVersion\Run` ; GameUnite démarre à l'ouverture de session ; décoché : la valeur disparaît.
- [ ] Réinitialiser les réglages : tout revient, sauf le mode et le code.

## Bibliothèque
- [ ] Consoles affichées : masquer une console, ses jeux disparaissent de la recherche et de l'accueil ; Y saisit une console, ↑ ↓ la déplacent : l'onglet Consoles suit après l'import.
- [ ] Menu d'un jeu Steam → Exclure de GameUnite : il disparaît ; il revient en le retirant de « Jeux PC exclus ».
- [ ] Fichiers illisibles : la liste correspond au journal du dernier import.

## Accueil
- [ ] Éditeur : A saisit une rangée, ↑ ↓ la déplacent, A la pose ; l'accueil derrière change aussitôt.
- [ ] Ajouter une rangée « Une collection » (Canapé), forme large, 12 jeux : elle apparaît.
- [ ] Ajouter « Filtre perso » : genres RPG, note 4/5 : la rangée ne montre que des RPG bien notés.
- [ ] Y supprime une rangée (avec confirmation) ; la dernière rangée ne se supprime pas.
- [ ] Revenir à l'accueil par défaut ; `home.json.bak` garde l'ancien.
- [ ] `home.json` modifié à la main (une rangée retirée) : l'accueil suit en 2 s, sans redémarrer.

## Thèmes et affichage
- [ ] Dupliquer Salon (« Salon perso ») : le dossier `%APPDATA%\GameUnite\themes\salon-perso\` existe.
- [ ] Accent bleu : vignettes, boutons et onglets qui ont le focus passent en bleu, texte lisible dessus.
- [ ] Taille des vignettes 130 %, coins 0 %, flou 30 px : l'interface suit sans redémarrer.
- [ ] Police : un `.woff2` copié dans le dossier du thème et déclaré dans `theme.json` (`fonts.display`) s'affiche dans les titres.
- [ ] `theme.css` avec `.tile { outline: 2px solid red; }` : appliqué.
- [ ] `theme.json` cassé à la main : message « Thème illisible », Salon est utilisé.
- [ ] Densité Grande puis Compacte ; texte 130 % ; marges 3 % sur la télé : rien n'est rogné, aucun défilement horizontal.
- [ ] Supprimer le thème : retour à Salon, le dossier est renommé `salon-perso.deleted-<date>`.

## Commandes
- [ ] Manette Xbox : Favori sur X → Y prend « Son » ; les aides affichent X pour Favori.
- [ ] Menu sur R3 : il s'ouvre au relâchement de R3 seul ; Start fait l'ancienne action de R3 (aucune).
- [ ] Revenir aux boutons par défaut.
- [ ] Clavier : Favori sur G ; F ne fait plus rien ; Entrée, Échap et flèches marchent toujours.
- [ ] Glyphes « PlayStation » forcés avec une manette Xbox : les aides montrent ✕ ○ △ □.
- [ ] Combo de sortie sur LB + RB : deux appuis en 3 s ferment le jeu ; Select + Start ne le fait plus.
- [ ] Capture : 8 s sans rien presser ferme la fenêtre sans rien changer ; Échap annule.

## Événements et à propos
- [ ] Un script `scripts\game-start\essai.bat` qui écrit `gameunite-toast: bonjour` : « Tester » montre le code 0 et « bonjour ».
- [ ] À propos : version, ouvrir les dossiers de configuration et des journaux.
- [ ] Rechercher une mise à jour (mises à jour désactivées) : message « Mises à jour désactivées ».

## Installateur
- [ ] `GameUnite_0.1.0_x64-setup.exe` installe sans demande d'administrateur, dans `%LOCALAPPDATA%\Programs\GameUnite` (ou le dossier proposé), raccourci dans le menu Démarrer « GameUnite ».
- [ ] Désinstallation par Paramètres › Applications : `%APPDATA%\GameUnite` (réglages, base) reste.
- [ ] L'artefact `gameunite-setup` de la CI contient le même installateur.
