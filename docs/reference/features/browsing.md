# Browsing · Parcourir

Find a game in a large library, from the couch.

FR: Trouver un jeu dans une grande bibliothèque, depuis le canapé.

## Promises

- **P1** The home opens on the last game played, one press away from going on.
  FR: L'accueil s'ouvre sur le dernier jeu lancé, à une pression de la suite.
  Test: `e2e/tests/navigation.spec.ts › focus starts on the last game played, right and left stay in the row`
- **P2** Going back always lands where you were: same row, same game.
  FR: Le retour ramène toujours où tu étais : même rangée, même jeu.
  Test: `e2e/tests/navigation.spec.ts › A opens the game page, B comes back to the same tile`; `e2e/tests/library.spec.ts › grid: the controller moves through the rows, the page opens and B comes back to the same game`
- **P3** The search finds what players type: joined words, initials, years, Roman or Arabic numbers, a small mistake, a name without its accents.
  FR: La recherche trouve ce que tapent les joueurs : mots collés, initiales, années, chiffres romains ou arabes, petite faute, nom sans accents.
  Test: `crates/gu-library/src/search.rs › search_finds_what_players_type`; `crates/gu-library/src/loose.rs › a_typing_mistake`; `crates/gu-library/src/search.rs › search_prefix_diacritics_and_fields`
- **P4** A list can be filtered, sorted, and crossed letter by letter; a filter can be kept as a collection.
  FR: Une liste se filtre, se trie et se parcourt lettre par lettre ; un filtre peut devenir une collection.
  Test: `e2e/tests/library.spec.ts › Filter…: genre, then save as a custom filter in the collections`; `e2e/tests/library.spec.ts › LT / RT jump from letter to letter in a list sorted by name`; `e2e/tests/phone.spec.ts › the letters follow the finger along the edge of a long list`
- **P5** "Surprise me" picks from what is on screen, or from the whole library.
  FR: « Surprends-moi » pioche dans ce qui est affiché, ou dans toute la bibliothèque.
  Test: `e2e/tests/library.spec.ts › Select (Surprise me) opens the page of a game from the displayed list`; `e2e/tests/more.spec.ts › Surprise me from the home screen opens a game from the catalog`
- **P6** The home's rows can be added, moved, renamed and removed.
  FR: Les rangées de l'accueil s'ajoutent, se déplacent, se renomment et se retirent.
  Test: `e2e/tests/settings.spec.ts › the added row appears on the home screen`; `crates/gu-app/src/home.rs › user_file_wins_and_broken_file_falls_back`
- **P7** 3,000 games scroll at 60 images per second.
  FR: 3 000 jeux défilent à 60 images par seconde.
  By hand: `docs/performance.md`
- **P8** On a phone or a tablet, the home is one page that follows the finger, and the game at the top stays the same while you look at the others.
  FR: Sur un téléphone ou une tablette, l'accueil est une seule page qui suit le doigt, et le jeu du haut reste le même pendant que tu regardes les autres.
  Test: `e2e/tests/phone.spec.ts › sideways, the rows follow the finger and the game at the top stays the same`; `e2e/tests/phone.spec.ts › the home says more of the last game played, over rows that scroll with the page`; `e2e/tests/phone.spec.ts › the home read again while it is scrolled stays where the finger left it`; `ui/src/layouts/first.test.ts › the game on the card is not in the row under it`
  Decisions: D54
- **P9** On a phone, a tablet or a TV, the title of a row opens all of what it shows a part of.
  FR: Sur un téléphone, une tablette ou une télé, le titre d'une rangée ouvre tout ce dont elle montre une partie.
  Test: `e2e/tests/phone.spec.ts › the title of a row opens all of what it shows a part of`
- **P10** On a phone, a tablet or a TV, the consoles are one grid, whoever made them.
  FR: Sur un téléphone, une tablette ou une télé, les consoles forment une seule grille, quel que soit leur constructeur.
  Test: `e2e/tests/phone.spec.ts › a phone's consoles: one grid, without a heading for each maker`; `e2e/tests/phone.spec.ts › a tablet's consoles: the same grid, wider`
  Decisions: D54, D55
- **P11** On a phone, a tablet or a TV, a game's page goes on with games like it and the others of its console.
  FR: Sur un téléphone, une tablette ou une télé, la fiche d'un jeu continue avec des jeux du même esprit et les autres de sa console.
  Test: `e2e/tests/phone.spec.ts › a game's page has the other games of its console, and its options`
- **P12** On a phone, a tablet or a TV, the search opens on pictures to browse, and shows the games it finds before the places, unless a console is asked for by its name.
  FR: Sur un téléphone, une tablette ou une télé, la recherche s'ouvre sur des images à parcourir, et montre les jeux trouvés avant les lieux, sauf si une console est demandée par son nom.
  Test: `e2e/tests/phone.spec.ts › the search opens on pictures; the games found come before the places, unless a console is asked for`
  Decisions: D55
- **P13** The filter says how many games it leaves before it closes, and is cleared in one press.
  FR: Le filtre dit combien de jeux il laisse avant de se fermer, et s'efface en une pression.
  Test: `e2e/tests/library.spec.ts › the filter says how many games it leaves, and is cleared in one press`
- **P14** On a TV, the game at the top of the home is the one selected; up from the first row is Play, and A starts the game.
  FR: Sur une télé, le jeu du haut de l'accueil est celui qui est sélectionné ; au-dessus de la première rangée il y a « Jouer », et A lance le jeu.
  Test: `e2e/tests/tv.spec.ts › up from the first row reaches Play, and A starts the game`; `e2e/tests/tv.spec.ts › the game at the top is the one selected; from a lower row, up goes to the row above`
  Decisions: D56

## Out of scope

- **O1** Other home layouts than rows.
  FR: D'autres dispositions de l'accueil que les rangées.
- **O2** Suggestions from outside the library.
  FR: Des suggestions venues d'ailleurs que de la bibliothèque.
  Decisions: D5

## Screens

`home`, `systems`, `system`, `favorites`, `favorites.empty`, `search`, `search.results`, `search.none`, `home-editor`, `dialog.filter`, `dialog.quit`
