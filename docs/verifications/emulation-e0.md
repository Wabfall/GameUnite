# Vérifications manuelles — émulation E0 (socle)

- [ ] `--emulators` : chaque console de la ludothèque affiche son émulateur et le bon dossier de données (Scoop : `scoop\persist\<nom>` atteint par `current`).
- [ ] `--prepare <jeu> --dry-run` sur un jeu de chaque émulateur connu : aucune erreur.
- [ ] Écriture de test : `etat.json` avec `quality: true` pour PCSX2 et une source de test (branche locale), un lancement, puis `--release pcsx2` : `PCSX2.ini` identique à l'octet (`fc /b`).
- [ ] Lancer un jeu PCSX2 pendant que PCSX2 est déjà ouvert : le jeu part, toast « non appliqués ».
- [ ] Modifier à la main une clé écrite par GameUnite, relancer : la valeur à la main reste, `--prepare --dry-run` l'affiche « by hand ».
