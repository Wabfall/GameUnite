# GameUnite

Interface de salon pour lancer ses jeux (émulateurs et jeux PC) à la manette, dans le style de l'Apple TV : fond plein écran, aperçus vidéo, rangées, fiches. Compatible avec les fichiers d'ES-DE, sans en dépendre.

Statut : jalon 1a (cœur Rust) terminé ; jalon 1b (interface) à venir. Outil de test : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.

- Spec : [docs/superpowers/specs/2026-11-11-gameunite-design.md](docs/superpowers/specs/2026-11-11-gameunite-design.md)
- Écrans de la v1 : [docs/maquettes/ecrans-v1.html](docs/maquettes/ecrans-v1.html)
- Prototype interactif : [docs/maquettes/prototype/](docs/maquettes/prototype/)

Pile : Tauri 2 (cœur Rust, WebView2), Svelte 5 + TypeScript, SQLite. Cible v1 : Windows 10/11.
