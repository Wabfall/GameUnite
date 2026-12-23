# Collections · Collections

Games grouped by GameUnite, or by the player.

FR: Des jeux regroupés par GameUnite, ou par le joueur.

## Promises

- **P1** Collections are made from the games' genre, theme, decade, studio and series, and disappear when they get too small.
  FR: Des collections naissent du genre, du thème, de la décennie, du studio et de la série des jeux, et disparaissent si elles deviennent trop petites.
  Test: `crates/gu-library/src/smart.rs › genres_themes_decades_studios_from_metadata`; `crates/gu-library/src/smart.rs › a_collection_that_gets_too_small_goes_away_and_ids_stay`
- **P2** A series makes one from three games, and takes in those added later; a game removed by hand stays out.
  FR: Une série en fait une dès trois jeux et accueille ceux ajoutés ensuite ; un jeu retiré à la main reste dehors.
  Test: `crates/gu-library/src/smart.rs › three_games_of_a_series_make_a_collection`; `crates/gu-library/src/import.rs › a_collection_named_after_a_series_takes_its_new_games`
  Decisions: D39
- **P3** The player can create, rename, order and delete collections, from a game's options.
  FR: Le joueur peut créer, renommer, ranger et supprimer des collections, depuis les options d'un jeu.
  Test: `e2e/tests/library.spec.ts › quick menu: new collection, the game is in it, ES-DE's .cfg is written`; `e2e/tests/library.spec.ts › rename then delete a collection from the quick menu`
- **P4** Any collection can be moved or hidden.
  FR: Chaque collection peut être déplacée ou cachée.
  Test: `e2e/tests/more.spec.ts › Move up changes the order; hiding removes it from the tab, Show hidden collections brings it back`
- **P5** Two collections side by side do not share the same picture.
  FR: Deux collections côte à côte n'ont pas la même image.
  Test: `crates/gu-library/src/query.rs › collections_do_not_share_a_picture_while_there_are_others`

## Out of scope

- **O1** Sharing a collection with another player.
  FR: Partager une collection avec un autre joueur.

## Screens

`collections`, `collection`, `dialog.text`
