# Vérifications manuelles — émulation E1 (installation)

Sur une machine virtuelle Windows 11 neuve, avec ES-DE et une ludothèque de test (homebrew), sans aucun émulateur :
- [ ] L'assistant propose les émulateurs des consoles qui ont des jeux ; « Tout installer » les installe un par un, progression visible.
- [ ] Chaque console se lance (RetroArch : « Installer le cœur » depuis l'écran d'erreur la première fois).
- [ ] DuckStation : la page officielle s'ouvre, le zip téléchargé est installé seul.
- [ ] Eden / Ryujinx : « Non téléchargeable », avec l'explication.
- [ ] Fichiers système : état juste ; « Importer depuis un dossier » copie les BIOS reconnus, ne déplace rien.
- [ ] Mise à jour : modifier `installs.json` pour une version plus ancienne, « Mettre à jour » garde réglages et sauvegardes.
- [ ] Désinstaller (garder) : sauvegardes encore là ; Désinstaller tout : dossier supprimé.
- [ ] Coupure réseau pendant un téléchargement, puis reprise : le téléchargement reprend (`.part`).
- [ ] Chez Wabfall : ses émulateurs Scoop restent ceux utilisés (rien installé sans qu'il le demande).
