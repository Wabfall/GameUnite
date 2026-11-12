# Vérifications manuelles — émulation E2 (manettes)

Avant : désactiver `pc/manette-bascule.py --surveille` (tâche planifiée ou session ouverte) pour qu'il n'écrive pas dans les mêmes fichiers en même temps que GameUnite.

Manettes à essayer : Xbox, PS4, Switch Pro, manette Moonlight (Apollo, depuis le Mac et depuis le téléphone).

- [ ] `--pads` : nom, GUID et index cohérents avec ceux des fichiers vérifiés de ref-configs. La sortie est de la forme `P<n>  <nom>  raw=<GUID RawInput> xinput=<GUID XInput> index=<i> slot=<s> sensors=<bool>`.
- [ ] Un jeu par émulateur géré (RetroArch, PCSX2, DuckStation, Dolphin GC et Wii, Azahar, Eden, Cemu, RPCS3, xemu) : la manette répond sans réglage.
- [ ] Pro Controller sur GameCube : A = A (étiquette) ; Xbox : A GameCube = bouton du bas.
- [ ] Gyroscope : Pro Controller dans Eden (visée), Cemu, pointeur Wiimote de Dolphin.
- [ ] Raccourcis : Select + RB sauve, Select + LB charge, Select + RT avance rapide dans RetroArch, PCSX2, Dolphin.
- [ ] Deux manettes : joueurs 1 et 2 dans Dolphin, PCSX2, RetroArch, Eden (deux manettes Moonlight identiques : ports 0 et 1).
- [ ] « Devenir joueur 1 » change l'ordre au lancement suivant.
- [ ] Rendre la main (Pads) sur chaque émulateur : les fichiers reviennent à leur état d'avant.

## Notes sur ce qui a été implémenté

- xemu : `gamepad_id` vit dans `[input] gamepad_mappings = [ { gamepad_id = '…' } ]`, un tableau de tables en ligne que l'éditeur TOML actuel ne sait pas adresser. GameUnite écrit seulement `[input.bindings] portN` (GUID de la passe RawInput) et laisse `gamepad_id` tel quel ; un TODO reprendra ce champ quand l'éditeur saura modifier un tableau de tables.
- DuckStation : son `settings.ini` de test est presque vide (seulement `[Main]` et `[AutoUpdater]`). Les noms de raccourcis (`FastForward`, `Rewind`, `SaveSelectedSaveState`…) n'ont donc pas été vérifiés sur un fichier réel ; les tests ne contrôlent que la forme écrite.
- Cemu : le gabarit SDL vient de la sauvegarde vérifiée `controller0.xml.bak-20261027-sdl` (API `SDLController`, uuid `<index>_<GUID>`). Le profil courant est en DSU + XInput et n'est pas utilisé. Les joueurs 2 à 4 prennent le gabarit « Wii U Pro Controller ».
- Ryujinx : `id = "<rang parmi les manettes de même GUID>-<GUID brut au format .NET Guid>"`. Le GUID brut garde son CRC ; les trois premiers groupes sont inversés comme le fait .NET (`SDL2GamepadDriver.GenerateGamepadId`).
- Dolphin : `SIDevice0` est absent du `Dolphin.ini` par défaut et ajouté par GameUnite ; les profils fournis contiennent déjà `SIDevice1` à `SIDevice3` dans `[Core]`. `BackgroundInput` est écrit dans `[Input]`.
- Azahar n'a qu'un joueur : toutes les lignes `guid:` de `[Controls]` prennent le GUID brut de la manette 1. Eden écrit `player_N_type = 0` et une ligne `\default=false` pour chaque clé du gabarit.
- RPCS3 : seuls `Handler: SDL` et `Device` sont écrits ; les correspondances (`Config:`) restent celles que RPCS3 a écrites. Un bloc `Player N Input` absent n'est pas créé par l'éditeur YAML.
- Les confirmations de fermeture sont désactivées pour PCSX2, DuckStation, Dolphin, Eden et Azahar ; RetroArch gère sa propre sortie.
- GUID et index : RetroArch, RPCS3 et xemu s'appuient sur la passe RawInput ; Eden prend le GUID de la passe XInput sans CRC ; Azahar, Cemu et Ryujinx prennent le GUID brut de la passe RawInput ; PCSX2, DuckStation et RetroArch écrivent l'index SDL.

## Vérifications automatiques

Exécutées le 12/11/2026 sur la machine de Wabfall, toutes vertes :

- `cargo test --workspace` : 489 tests, 0 échec.
- `cargo clippy --workspace --all-targets -- -D warnings` : aucune erreur.
- `cargo fmt --all -- --check` : propre.
- `npx vitest run` : 84 tests, 0 échec.
- `npm run check` : 0 erreur, 0 avertissement.

`gameunite-cli pads` a aussi été lancé avec `GU_SDL3_DLL=src-tauri/resources/SDL3.dll` : il voit la manette Xbox (`raw=0300b9695e0400008e02000000007200`, `xinput=0300fa675e0400008e02000014017801`, index 0, slot 0), cohérente avec les fichiers vérifiés de ref-configs.
