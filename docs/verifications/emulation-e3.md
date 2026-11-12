# Vérifications manuelles — émulation E3 (qualité)

Avant : ne plus lancer `pc/emulateurs-boost.ps1` ; dans `pc/mode-jeu.py`, remplacer `ECHELLES` par `gameunite --display <WxH@Hz>` au début et `--display clear` à la fin.

- [ ] `--quality` : carte, écran et niveau cohérents avec la machine. Sur le PC de Wabfall au moment du test : `NVIDIA GeForce RTX 5070`, `3024×1890 @ 120 Hz` (écran principal courant), niveau automatique « Très élevé ».
- [ ] Valeurs écrites à 1440 lignes = celles de ref-configs (PCSX2 6x, Dolphin 5x, Azahar 6x, Eden 3x) ; tableau de comparaison ci-dessous.
- [ ] Streaming 1080p (Mac, téléphone) : définitions plus basses, jeu fluide.
- [ ] « Plus fluide » sur un jeu PS2 lourd : un cran plus bas au lancement suivant.
- [ ] Écran large : Okami ou Vice City en 16:9 (PCSX2), Sunshine (Dolphin, code de sa base), Demon's Souls (RPCS3, patch 21:9).
- [ ] 60 fps : proposé seulement pour les jeux qui ont un patch ; avertissement affiché.
- [ ] Machine virtuelle sans GPU dédié : niveau Léger, jeux 2D et PS1 jouables.
- [ ] Rendre la main (Qualité) : fichiers d'avant.

## Comparaison avec les valeurs vérifiées de ref-configs

`ref-configs` n'est pas dans le dépôt : les tests unitaires encodent les valeurs vérifiées ; la comparaison sur les vrais fichiers reste manuelle.

| Émulateur | Valeur vérifiée (1440 lignes) | Valeur calculée (tests) |
|---|---|---|
| PCSX2 | `upscale_multiplier = 6` | 6 (Très élevé, 1440) |
| Dolphin | `InternalResolution = 5` | 5 (Très élevé, 1440) |
| Azahar | `resolution_factor = 6` (haut à 1:1) | 6 (1440) |
| Eden | `resolution_setup = 7` (3x) | 7 (Très élevé, 1440) |
| Eden | `resolution_setup = 6` (2x) à 1080 | 6 (Élevé, 1080) |
| RPCS3 | 300 % (3x) | 300 (Très élevé, 1440) |
| xemu | `surface_scale = 4` (référence locale) | 3 (Très élevé, 1440 ; maximum du niveau) |
| Xenia | ×3 | 3 (Très élevé, 1440) |

À 1080p, PCSX2 en Très élevé vaut 5 (1080 × 2 ÷ 448 = 4,8 → 5) alors que `ECHELLES` donnait 4. Décision : garder le sur-échantillonnage du niveau ; pour un flux qui rame, « Plus fluide » sur le jeu ou un niveau forcé Élevé redonne 4.

## Notes sur ce qui a été implémenté

- Sondes DXGI/GDI : adaptateur haute performance et écran principal. Aucun écran secondaire n'est suivi (décision E3).
- `--display 1920x1080@60` écrit `cache/display-target.json` ; `--display clear` l'efface ; GameUnite l'efface aussi au démarrage de l'interface (pas pour les commandes console).
- Presets : PCSX2, DuckStation, PPSSPP, Dolphin, Azahar, Eden, Cemu, RPCS3, xemu, Xenia, RetroArch. Vulkan par défaut, Direct3D 12 sur GPU Intel pour DuckStation et Dolphin.
- Améliorations par jeu : codes Dolphin de `Sys/GameSettings/<id>.ini` (activés dans `User/GameSettings/<id>.ini`, format `[OnFrame_Enabled]` via `Format::IniList`) et patchs RPCS3 de la base officielle (`patch.yml` téléchargé une fois par semaine, SHA-256 vérifié, repli sur `<rpcs3>/patches/patch.yml`), écrits dans `config/patch_config.yml` et `patch_config.yml`.
- Le YAML de RPCS3 a deux modes : `Yaml` (E0/E2, un parent absent reste une erreur pour ne pas créer de bloc `Player N Input` partiel) et `YamlCreate` (E3, parents créés pour les patchs, clés entre guillemets si nécessaire).
- Préférences par jeu : migration `0006_quality.sql` (`quality_bias`, `widescreen`, `fps_patch`), menu rapide et Réglages › Qualité.
- PCSX2 n'a pas de patch 60 fps en v1 (ses patchs 60 fps vivent dans `patches.zip`) ; le menu ne propose donc que l'écran large pour lui.

## Vérifications automatiques

Exécutées le 12/11/2026 sur la machine de Wabfall, toutes vertes :

- `cargo test --workspace` : 569 tests, 0 échec (38 suites, y compris les tests de bindings ts-rs).
- `cargo clippy --workspace --all-targets -- -D warnings` : aucune erreur.
- `cargo fmt --all -- --check` : propre.
- `npx vitest run` (dans `ui/`) : 85 tests, 0 échec.
- `npm run check` (dans `ui/`) : 0 erreur, 0 avertissement.

`gameunite --quality` a été lancé sur la machine : `NVIDIA GeForce RTX 5070`, `3024×1890 @ 120 Hz`, niveau automatique « Très élevé », Eden ×3, xemu ×3, Xenia ×3, RetroArch (atomiswave) ×8. L'écran 3440×1440 de la référence ref-configs n'était pas l'écran principal au moment du test ; les tests unitaires couvrent les valeurs à 1440 lignes.
