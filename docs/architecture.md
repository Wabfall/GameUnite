# Architecture

The map of the code. The full design is in [design.md](design.md), what is true today in [reference/](reference/README.md).

```
┌──────────────────────── GameUnite.exe ────────────────────────┐
│  UI (WebView2, Svelte 5)                                      │
│   views · focus engine · themes · i18n                        │
│        ▲ typed Tauri commands        │ events                 │
│        │ (request → response)        ▼ (core → UI)            │
│  Rust core (src-tauri)                                        │
│   app ─┬─ library (SQLite)        ┌─ input (gilrs, combos)    │
│        ├─ pcgames (Steam, Epic,   ├─ media (cache, protocol)  │
│        │   Ubisoft)               ├─ scraper                  │
│        ├─ launcher (commands,     ├─ events (scripts)         │
│        │   processes, play time)  └─ settings, i18n, logs     │
│        └─ esde (optional import / sync)                       │
└───────────────────────────────────────────────────────────────┘
        │ launches                            │ imports (optional)
   emulators, Steam,                    an ES-DE library
   Epic, Ubisoft
```

Stack: Tauri 2 (Rust core, WebView2), Svelte 5 + TypeScript (Vite), SQLite.

| Crate | Role |
|---|---|
| `gu-core` | Shared types (`GameId`, `System`, `Game`, `MediaKind`…), errors, configuration paths |
| `gu-library` | SQLite database: schema, migrations, queries (lists, filters, full-text search, home rows) |
| `gu-esde` | Optional ES-DE import and sync (gamelists, media, collections, system and emulator rules) |
| `gu-pcgames` | Steam, Epic and Ubisoft game detection |
| `gu-launcher` | Command resolution, launching, process monitoring, forced quit |
| `gu-media` | Thumbnails, disk cache, image and video path resolution |
| `gu-scraper` | ScreenScraper, LaunchBox, libretro thumbnails; work queue and quota |
| `gu-input` | Controllers (`gilrs`; on macOS Apple's GameController for the pads it decodes), key repeat, combos, remapping, glyphs |
| `gu-events` | Event scripts |
| `gu-app` | Application services shared by the app and the CLI |
| `gameunite` (`src-tauri`) | The Tauri application: commands, events, window, command line |

The domain crates do not depend on Tauri, so they can be tested and reused on their own.
