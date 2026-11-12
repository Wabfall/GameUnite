# Vérifications manuelles — émulation E4 (succès)

- [ ] Réglages › Succès : connexion avec le compte `wabfall` (clé d'API web + mot de passe) ; le mot de passe n'apparaît nulle part (gestionnaire d'identifiants : seulement le jeton).
- [ ] RetroArch, PCSX2, Dolphin : connectés au premier lancement d'un jeu, sans rien saisir dans l'émulateur.
- [ ] Débloquer un succès dans RetroArch puis dans PCSX2 : visible sur la fiche au retour.
- [ ] Rangée « Succès en cours » ajoutée dans l'éditeur d'accueil : jeux commencés.
- [ ] Jeu en CHD (PS1, PS2) et jeu au nom accentué : empreinte trouvée.
- [ ] Traduction FR ou romhack : pas de bloc Succès (empreinte inconnue), pas d'erreur.
- [ ] Hardcore activé : écrit dans chaque émulateur ; désactivé par défaut.
- [ ] Rendre la main (Succès) : clés d'avant.

## Points vérifiés pendant E4

- `rc_hash` v12.5.0 (tag `v12.5.0`) : API classique `rc_hash_generate_from_file` / `rc_hash_generate_from_buffer`, lecteur de fichiers personnalisé pour les chemins Unicode, lecteur CD personnalisé pour les CHD (métadonnées `CHTR`/`CHT2`, secteurs de 2352 octets sur des trames de 2448).
- Les `.zip` sont décompressés avant le hachage : la version 12.5 de rcheevos hache sinon l'archive elle-même pour une console connue.
- Un CHD réel n'est pas présent sur cette machine : le test `a_known_chd_hash` est `#[ignore]` et se lance avec `GU_TEST_CHD` (et `GU_TEST_CHD_HASH` si l'empreinte attendue est connue).
- Champs de l'API vérifiés sur les exemples des pages `GetGameList`, `GetGameInfoAndUserProgress` et `GetUserCompletionProgress`.
- Jeton `login2` dans les émulateurs : à demander à l'équipe RetroAchievements avant publication (spec §11.1).
