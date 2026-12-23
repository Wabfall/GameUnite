# Picture quality · Qualité d'image

The best picture this device can hold, without opening an emulator's settings.

FR: La meilleure image que l'appareil peut tenir, sans ouvrir les réglages d'un émulateur.

## Promises

- **P1** A level is chosen from the graphics card, and the resolution from the screen.
  FR: Un niveau est choisi d'après la carte graphique, et la définition d'après l'écran.
  Test: `crates/gu-quality/src/tier.rs › tiers_from_video_memory`; `crates/gu-quality/src/tier.rs › apple_silicon_families_map_to_e3_levels`; `crates/gu-quality/src/scale.rs › spec_examples`
- **P2** Each game can go one step up or down.
  FR: Chaque jeu peut monter ou descendre d'un cran.
  Test: `crates/gu-quality/src/tier.rs › bias_moves_one_step_and_stays_in_range`; `e2e/tests/launch.spec.ts › the Quality chip opens the game's quality dialog and follows it`
- **P3** Widescreen is on when a patch exists and the screen is wide; 60 fps is only offered.
  FR: L'écran large est activé quand un patch existe et que l'écran est large ; le 60 images/s est seulement proposé.
  Test: `crates/gu-app/src/quality.rs › widescreen_follows_the_screen_shape`; `ui/src/lib/gamequality.test.ts › shows widescreen and 60 fps only when a patch exists`
  Decisions: D22

## Out of scope

- **O1** The picture of PC games: the game sets it.
  FR: L'image des jeux PC : c'est le jeu qui la règle.
- **O2** Texture packs and shaders.
  FR: Les packs de textures et les filtres d'image.
- **O3** Patches from anywhere else than the emulator's own project.
  FR: Les patchs qui ne viennent pas du projet de l'émulateur.
  Decisions: D22

## Depends on

`emulators`, `retroarch`, `rpcs3`

## Screens

`settings.quality`
