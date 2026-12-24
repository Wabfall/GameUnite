# Look, sounds and languages · Apparence, sons et langues

The same app on a phone and on a TV, in the player's language and colours.

FR: La même app sur un téléphone et sur une télé, dans la langue et les couleurs du joueur.

## Promises

- **P1** Every screen fits a phone held either way, a handheld and a TV; turning the phone keeps the place.
  FR: Chaque écran tient sur un téléphone dans les deux sens, une console portable et une télé ; tourner le téléphone garde la place.
  Test: `ui/src/lib/screen.test.ts › devices of the mockups`; `ui/src/lib/screen.test.ts › a touched screen is a tablet a little sooner`; `e2e/tests/formats.spec.ts › turning the phone keeps the focused game`; `e2e/gallery/gallery.spec.ts › every screen on every device`
  Decisions: D25
- **P2** Everything is written in the 14 languages, with their plurals, dates and numbers.
  FR: Tout est écrit dans les 14 langues, avec leurs pluriels, dates et nombres.
  Test: `ui/src/lib/i18n/coverage.test.ts › every key read with t() exists in English (else the key itself shows on screen)`; `ui/src/lib/i18n/coverage.test.ts › formats dates and numbers in the interface's locale, not the system's`; `e2e/tests/i18n.spec.ts › Welcome lists 14 languages; 日本語 reloads the setup in Japanese, every screen translated`
  Decisions: D29
- **P3** A theme changes colours, sizes, fonts, sounds and pictures; a broken one falls back to Salon.
  FR: Un thème change couleurs, tailles, polices, sons et images ; un thème cassé laisse la place à Salon.
  Test: `crates/gu-app/src/themes.rs › a_broken_theme_falls_back_to_salon`; `e2e/tests/theme-neon.spec.ts › loads as shipped: values, font and stylesheet`; `e2e/tests/settings.spec.ts › duplicate Salon then change the accent: the color applies`
  Decisions: D24
- **P4** The Salon theme does not change by accident.
  FR: Le thème Salon ne change pas par accident.
  Test: `e2e/tests/theme-look.spec.ts › home`; `e2e/tests/theme-look.spec.ts › game page`; `e2e/tests/theme-look.spec.ts › settings`
- **P5** The video of the game in focus plays after a moment, and its sound is a choice.
  FR: La vidéo du jeu sélectionné se lance après un instant, et son son est au choix.
  Test: `ui/src/lib/preview.test.ts › starts after the delay, once per game`; `e2e/tests/console.spec.ts › on by default, configurable, and navigation goes on without sound`
- **P6** The screensaver starts after the chosen delay, never during a game, and A starts the game shown.
  FR: L'écran de veille démarre après le délai choisi, jamais pendant un jeu, et A lance le jeu affiché.
  Test: `ui/src/lib/screensaver.test.ts › starts after the delay, never while a game runs`; `e2e/tests/manage.spec.ts › A launches the game shown`
- **P7** Text size, density and margins fit the TV and the eyes.
  FR: La taille du texte, la densité et les marges s'adaptent à la télé et aux yeux.
  Test: `ui/src/lib/display.test.ts › text scale and safe margins`; `e2e/tests/settings.spec.ts › text size: the --fs variable follows`
- **P8** On a phone, the settings are a list that says what each section is set to, then the section on its own page; sideways, the two are side by side.
  FR: Sur un téléphone, les réglages sont une liste qui dit la valeur de chaque rubrique, puis la rubrique sur sa page ; couché, les deux sont côte à côte.
  Test: `e2e/tests/formats.spec.ts › settings: the list of sections, then a section on its own page`; `ui/src/lib/settings/sections.test.ts › a phone's list says what a section is set to, by a line this section really has`
- **P9** On a phone, a menu closes by pulling it down or by touching beside it; sideways it opens at the right and leaves the page in sight.
  FR: Sur un téléphone, un menu se ferme en le tirant vers le bas ou en touchant à côté ; couché, il s'ouvre à droite et laisse voir la page.
  Test: `e2e/tests/phone.spec.ts › pulling the options down by their top closes them; a small pull does not`; `e2e/tests/formats.spec.ts › sideways, the options open at the right: the page stays in sight`
- **P10** On a tablet, a menu opens in the corner of its button, and the page stays in sight.
  FR: Sur une tablette, un menu s'ouvre dans le coin de son bouton, et la page reste visible.
  Test: `e2e/tests/phone.spec.ts › a game's page has the other games of its console, and its options`
  Decisions: D55
- **P11** On a TV, the pages are a tablet's, drawn larger: they take the same part of the screen in 1080p and in 4K.
  FR: Sur une télé, les pages sont celles d'une tablette, en plus grand : elles prennent la même part de l'écran en 1080p et en 4K.
  Test: `e2e/tests/formats.spec.ts › a TV shows the page drawn for 1280 × 720, larger: the same part of the screen in 4K`; `ui/src/lib/screen.test.ts › a TV shows the page of 1280 × 720 larger, whatever its size`
  Decisions: D56
- **P12** With a controller, a page starts on the first thing to choose, and what is selected has a ring around it.
  FR: À la manette, une page commence sur la première chose à choisir, et ce qui est sélectionné est entouré.
  Test: `e2e/tests/tv.spec.ts › the emulators: the selection starts on the first one`; `e2e/tests/tv.spec.ts › the filter: a pad starts on the sort, and Clear is up from there`; `e2e/tests/tv.spec.ts › the selected game has a ring and does not move`
  Decisions: D56

## Out of scope

- **O1** Reading the screen aloud.
  FR: La lecture de l'écran à voix haute.
- **O2** A theme that adds functions.
  FR: Un thème qui ajoute des fonctions.
  Decisions: D24

## Screens

`screensaver`, `settings`, `settings.interface`, `settings.theme`, `settings.saver`
