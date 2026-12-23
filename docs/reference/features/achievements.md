# Achievements · Succès

RetroAchievements, shown on the game's page and working in the emulators.

FR: RetroAchievements, affichés sur la fiche du jeu et actifs dans les émulateurs.

## Promises

- **P1** One sign-in is enough for GameUnite and every emulator; the password is not kept.
  FR: Une seule connexion suffit pour GameUnite et tous les émulateurs ; le mot de passe n'est pas gardé.
  Test: `crates/gu-app/src/cheevos.rs › login_stores_the_token_not_the_password`; `crates/gu-cheevos/src/emulators.rs › pcsx2_duckstation_dolphin_ppsspp`
  Decisions: D23
- **P2** The account can be typed on a phone, after scanning a code on the TV.
  FR: Le compte peut être tapé sur un téléphone, en scannant un code affiché sur la télé.
  Test: `e2e/tests/cheevos.spec.ts › connexion depuis le téléphone`
- **P3** A game shows its achievements, the earned ones first.
  FR: Un jeu montre ses succès, ceux obtenus d'abord.
  Test: `e2e/tests/cheevos.spec.ts › connexion, fiche et badges`; `ui/src/lib/cheevos.test.ts › earned first, most recent first, then locked in display order`
- **P4** A game is recognised by its content, whatever its file name.
  FR: Un jeu est reconnu à son contenu, quel que soit le nom du fichier.
  Test: `crates/gu-cheevos/src/hash.rs › a_zipped_rom_is_hashed_from_its_content`; `crates/gu-cheevos/src/hash.rs › a_known_chd_hash`

## Out of scope

- **O1** Steam, Xbox and PlayStation achievements.
  FR: Les succès Steam, Xbox et PlayStation.
- **O2** Achievements of a modified or translated game that RetroAchievements does not know.
  FR: Les succès d'un jeu modifié ou traduit que RetroAchievements ne connaît pas.

## Depends on

`retroachievements`, `emulators`

## Screens

`game.achievements`, `settings.cheevos`, `dialog.phone`
