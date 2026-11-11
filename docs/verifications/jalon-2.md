# Jalon 2 — vérifications manuelles

À faire sur le PC de Wabfall avec `target/release/gameunite.exe` (`npm run tauri build -- --no-bundle`), ES-DE fermé sauf mention contraire.

## Lancement
- [ ] Un jeu de chaque console se lance depuis la fiche avec l'émulateur d'ES-DE (`gameunite --resolve <système>/<fichier>` donne la même commande qu'ES-DE).
- [ ] Émulateur alternatif : choisi sur la fiche d'un jeu, puis sur la page de sa console ; « Par défaut » revient au choix de la console. Après fermeture de GameUnite, ES-DE affiche les mêmes choix (`<altemulator>`, `<alternativeEmulator>`).
- [ ] Jeu multi-disques (`.m3u`) : les disques ne sont pas listés ; « Disque : … » lance le disque choisi.
- [ ] PS3 en dossier `.ps3`, Wii U en dossier (`<folderlink>`), Xbox 360 GOD (Forza Horizon) se lancent.
- [ ] Jeux PC : un Steam, un Epic, un Ubisoft se lancent ; la session dure jusqu'à la fermeture du jeu (pas du lanceur) ; temps de jeu compté.
- [ ] Émulateur introuvable (renommer un exécutable) : écran d'erreur avec les chemins essayés et les autres émulateurs ; « Essayer avec … » lance sans changer le choix enregistré.
- [ ] Fermeture rapide (jeu Switch qui plante, ou ROM corrompue) : code de sortie (hexadécimal pour un plantage), dernières lignes du journal d'Eden/Cemu/RPCS3 quand il existe, « Ouvrir le journal ».

## Pendant et après la partie
- [ ] Select + Start deux fois ferme Dolphin, PCSX2, Eden, Azahar, Cemu, RPCS3, xemu, Xenia (fenêtre, puis arrêt forcé après 6 s) ; ne ferme pas RetroArch ; un jeu PC est fermé (12 s).
- [ ] Le combo avec LB ou RB enfoncé ne fait rien (combo de Moonlight).
- [ ] La manette ne fait pas bouger GameUnite pendant la partie ; les aperçus vidéo sont arrêtés.
- [ ] Fin de partie : GameUnite revient au premier plan (même lancé depuis Big Picture ou avec un autre programme devant), panneau « Session terminée · durée / Total », le jeu est en tête de « Continuer » et a le focus.
- [ ] `launch.minimizeOnLaunch: true` dans `settings.json` : la fenêtre se réduit au lancement et revient à la fin.

## Scripts d'événements
- [ ] `%APPDATA%\GameUnite\scripts\game-start\mode-jeu.bat` appelant `pc/mode-jeu.py debut` et `game-end\…` appelant `fin` : comportement identique aux prep-cmd d'Apollo.
- [ ] Un script `game-end` qui écrit `gameunite-toast: sauvegarde synchronisée` : la ligne apparaît dans le panneau de fin.
- [ ] Un script `game-start` qui sort avec le code 2 empêche le lancement et affiche son message.
- [ ] Un script trop long (> 10 s) est arrêté et noté dans le journal ; GameUnite ne se bloque pas.

## Ligne de commande et streaming
- [ ] `gameunite --continue` relance le dernier jeu, fenêtre cachée ; à la fin, GameUnite s'affiche sur ce jeu.
- [ ] `gameunite --launch steam:<appid>` pendant que GameUnite est ouvert : la première instance lance le jeu.
- [ ] `gameunite --list recent --json` (depuis PowerShell ou Python) : JSON avec `launch` et `cover`.
- [ ] Applications Apollo « GameUnite » (`gameunite.exe`) et « Continuer » (`gameunite.exe --continue`) : depuis le Mac et le téléphone, la manette virtuelle Xbox 360 navigue, lance, et le combo ferme le jeu.

## ES-DE
- [ ] Après une partie et un favori, `gamelists/<système>/gamelist.xml` contient `playcount`, `lastplayed`, `playtime`, `favorite` ; `gamelist.xml.bak-gameunite` existe ; ordre des entrées et champs inconnus inchangés (comparer avec `git diff --no-index`).
- [ ] ES-DE ouvert pendant une partie lancée par GameUnite : rien n'est écrit tant qu'ES-DE tourne, tout l'est dans la minute qui suit sa fermeture.
- [ ] Un jeu retiré du pool (`pc/roms-pool.ps1 remove`) disparaît des listes et revient avec son temps de jeu après `add`.
- [ ] Une semaine d'usage sans ES-DE (critère du jalon).
