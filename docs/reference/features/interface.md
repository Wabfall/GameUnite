# Look, sounds and languages · Apparence, sons et langues

The same app on a phone and on a TV, in the player's language and colours.

FR: La même app sur un téléphone et sur une télé, dans la langue et les couleurs du joueur.

## Promises

- **P1** Every screen fits a phone held either way, a handheld and a TV; turning the phone keeps the place.
  FR: Chaque écran tient sur un téléphone dans les deux sens, une console portable et une télé ; tourner le téléphone garde la place.
  Test: `ui/src/lib/screen.test.ts › devices of the mockups`; `e2e/tests/formats.spec.ts › turning the phone keeps the focused game`; `e2e/gallery/gallery.spec.ts › every screen on every device`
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
- **P13** On a computer too, the pages fit the screen: a Steam Deck, a laptop or a small window has the same ones as a TV, and on a 32:9 screen they stay in the middle while the picture fills it.
  FR: Sur un ordinateur aussi, les pages s'adaptent à l'écran : un Steam Deck, un portable ou une petite fenêtre a les mêmes qu'une télé, et sur un écran 32:9 elles restent au milieu pendant que l'image le remplit.
  Test: `ui/src/lib/screen.test.ts › computers: a Steam Deck, a laptop, 21:9 and 32:9 screens have the same pages`; `e2e/tests/formats.spec.ts › a low window (laptop, handheld) shows the page of a TV, a little smaller`; `e2e/tests/formats.spec.ts › on a 32:9 screen the page stays in the middle, on a 21:9 one it takes the whole width`
  Decisions: D57
- **P14** The console of a game is in a box beside its year and its genre, on the home and on the game's page.
  FR: La console d'un jeu est dans un cadre à côté de son année et de son genre, sur l'accueil et sur la fiche du jeu.
  Test: `e2e/tests/formats.spec.ts › a game's console is in a box, on the home and on its page`
  Decisions: D57
- **P15** In the settings, the page's name and Back stay on screen while the list of sections scrolls.
  FR: Dans les réglages, le nom de la page et « Retour » restent à l'écran pendant que la liste des rubriques défile.
  Test: `e2e/tests/formats.spec.ts › the settings: the page's name and Back stay while the list of sections scrolls`
- **P16** The system's screen reader says what is selected, with its state, and its magnifier follows it, whatever moved the selection: a controller, the keyboard or the mouse's click.
  FR: Le lecteur d'écran du système dit ce qui est sélectionné, avec son état, et sa loupe le suit, que la sélection bouge à la manette, au clavier ou d'un clic.
  Test: `e2e/tests/accessibility.spec.ts › the system's focus follows the pad: a screen reader says the game, its console and its row`; `e2e/tests/accessibility.spec.ts › the first start: each new screen is said, with its title`; `e2e/screen-reader/orca.spec.ts › a game is found and opened by ear`; `e2e/screen-reader/nvda.spec.ts › a game is found, opened and made a favourite by ear`; `e2e/screen-reader/voiceover.spec.ts › a game is found and opened by ear`; `e2e/tests/accessibility.spec.ts › tabs, switches and choices say their state`; `e2e/gallery/gallery.spec.ts › every screen on every device`
  Decisions: D59
- **P17** The texts of the themes GameUnite ships can be read, and the system's contrast settings are followed.
  FR: Les textes des thèmes fournis avec GameUnite se lisent, et les réglages de contraste du système sont suivis.
  Test: `ui/src/lib/contrast.test.ts › the texts, bright and grey, on the %s`; `e2e/tests/accessibility.spec.ts › with the system's high contrast colours, what is selected and what is on still show`; `e2e/tests/accessibility.spec.ts › with the system set to more contrast, the grey texts become nearly white`
- **P18** On a 1080p TV no text is under 24 pixels and most are 29, in proportion on any other screen; a phone and a tablet keep their sizes.
  FR: Sur une télé en 1080p, aucun texte ne fait moins de 24 pixels et la plupart en font 29, en proportion sur tout autre écran ; un téléphone et une tablette gardent leurs tailles.
  Test: `e2e/tests/formats.spec.ts › on a 1080p TV no text is under 24 px, and most are 29`; `e2e/tests/formats.spec.ts › a tablet keeps its sizes, whatever its screen`; `ui/src/lib/px-to-rem.test.ts › lets the screen enlarge a text, before the player's own text size`
  Decisions: D61
- **P19** On a TV or a computer no text is in the outer 5 % of the sides, which some TVs crop, the letters of a long list included, and a grid still has ten covers in a row. The safe margins of the settings add to it.
  FR: Sur une télé ou un ordinateur, aucun texte n'est dans les 5 % des bords gauche et droit, que certaines télés rognent, lettres d'une longue liste comprises, et une grille garde dix jaquettes par rangée. Les marges de sécurité des réglages s'y ajoutent.
  Test: `e2e/tests/formats.spec.ts › on a TV no text is in the outer 5 % of the sides, which some crop`
  Decisions: D62, D64

## Out of scope

- **O1** A voice of its own: the system's screen reader speaks (Narrator, NVDA, VoiceOver, Orca, TalkBack).
  FR: Une voix à elle : c'est le lecteur d'écran du système qui parle (Narrateur, NVDA, VoiceOver, Orca, TalkBack).
  Decisions: D59
- **O2** A theme that adds functions.
  FR: Un thème qui ajoute des fonctions.
  Decisions: D24

## Screens

`screensaver`, `settings`, `settings.interface`, `settings.theme`, `settings.saver`
