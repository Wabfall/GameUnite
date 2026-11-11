# GameUnite

Interface de salon pour lancer ses jeux (émulateurs et jeux PC) à la manette, dans le style de l'Apple TV : fond plein écran, aperçus vidéo, rangées, fiches. Compatible avec les fichiers d'ES-DE, sans en dépendre.

Statut : jalon 1b (interface) terminé : `npm run tauri dev` (développement) ou `npm run tauri build` (exécutable). Outil en ligne de commande : `cargo run -p gu-app --bin gameunite-cli -- import | stats | check-systems | resolve <système>/<fichier> | launch <jeu> | list favorites`.

Développement : Rust stable (MSVC), Node 24 ; `npm ci && npm ci --prefix ui` une fois, puis `npm run tauri dev`. Les types partagés avec l'interface (`ui/src/lib/bindings/`) se régénèrent par `cargo test --workspace`.

- Spec : [docs/superpowers/specs/2026-11-11-gameunite-design.md](docs/superpowers/specs/2026-11-11-gameunite-design.md)
- Écrans de la v1 : [docs/maquettes/ecrans-v1.html](docs/maquettes/ecrans-v1.html)
- Prototype interactif : [docs/maquettes/prototype/](docs/maquettes/prototype/)

Pile : Tauri 2 (cœur Rust, WebView2), Svelte 5 + TypeScript, SQLite. Cible v1 : Windows 10/11.
