# Performance

The design budgets (design.md §2 and §7): browse 3,000 games at 60 fps, start in under 2 s with a cached database, UI memory under 400 MB, on a high-end PC (RTX 5070) and on a modest one (Intel UHD 630).

The bench (`e2e/perf/`, [building](building.md#testing), "Performance bench") measures them on a generated library. This file keeps its results and what they mean.

## How to run

| Platform | Build | Run |
|---|---|---|
| Windows (the real WebView2) | `npm run perf:build` | `npm run perf` |
| macOS, Linux (end-to-end bridge, headless Chromium) | `npm run perf:build:bridge` | `npm run perf` |

`GU_PERF_GAMES=5000` changes the library size; `GU_PERF_KEEP=1` keeps the generated library (its path is printed). The report is `target/perf/<date>-<platform>.json`.

On Windows the bench attaches to the app's own WebView2, so frame times and memory are the real ones (the window shows while it runs). On macOS and Linux it goes through the end-to-end bridge: same core, same interface, but in Playwright's headless Chromium with a software compositor. There, the main-thread numbers (script, style, layout, long tasks, DOM size, layer count) are meaningful; frame times only say that the main thread kept up, and memory is Chromium's, not WKWebView's or WebKitGTK's.

### Reading the report

- `cold start` / `warm start`: from spawning the process to the home rows (`homeRowsMs`) and to the covers on screen loaded (`coversOnScreenMs`). Through the bridge this includes launching Chromium, not creating the app's window.
- `memory: …`: after a forced garbage collection. `coreMb` / `rendererMb` / `gpuMb` are resident sizes; `…FootprintMb` is what macOS charges to the process (Activity Monitor's figure). `decodedMb` is the decoded size of the images in the DOM, `layers` the composited layers.
- `memory-infra: …`: Chromium's own breakdown by allocator for each process (`cc/image_memory` = the compositor's decoded image cache, `cc/tile_memory` = rasterised tiles, `blink_gc` / `v8` = DOM and JavaScript).
- Browsing steps: `taskMs` is the renderer's main-thread busy time over the step (`scriptMs`, `styleMs`, `layoutMs` are parts of it), `longTasks` tasks over 50 ms, `over33ms` frames that missed two vsyncs, `blankTilesMax` / `blankSamplesPct` covers on screen still without their image (sampled every 100 ms).

## Now: 31 December 2026, version 0.6.0

### The blur behind the grid

The grid was drawn at 37 to 53 images a second without a graphics card, with the main thread free. One rule was the reason: the veil behind the pages blurred the backdrop with `backdrop-filter`, which is worked out again at every frame of what scrolls over it, for the whole screen. The backdrop does not move while a list scrolls: it is now blurred itself (`.stage.veiled`), once. The two pictures differ by 0.3 levels of 255 on average.

| 1,000-game grid, macOS bridge, no graphics card | Before | After |
|---|---|---|
| 20 rows down and up, same run | 37 fps | 59 fps |
| Held down to the end | 53 fps | 57 fps |

| Same grid, GitHub's Windows machine | Before | 0.6.0 |
|---|---|---|
| Held down to the end | 29–38 fps | 48 fps |
| Held up back to the top | 29–38 fps | 56 fps |

Each rule was removed in turn in the running app: shadows, masks and transitions cost nothing measurable. An end-to-end test refuses a `backdrop-filter` wider than half the screen behind what scrolls. A graphics card does the same work less, which a laptop or a handheld gains in battery (not measured).

### The first start on Windows

The first start looked for the PC games (stores, shortcuts, the registry) before it showed anything. The game folders come first now, then the page, then the PC games.

| 3,000 games, GitHub's Windows machine | Before | After |
|---|---|---|
| Cold start → covers on screen | 14.8 s | 8.6 s |
| Warm start → covers on screen | 2.1 s | 1.4 s |

The two runs were not on the same machine, and the second was a little faster: the order of what is done is the part that is sure. Of the 8.6 s, 6.8 are WebView2 creating its profile, once. That part belongs to the machine lent: two later runs of the same code gave 7.7 s (5.8 for WebView2) and 15.5 s (13.2). GameUnite's own share stays at 2 s.

### Behind the setup, on Android

The setup hides the whole picture, and the blur above was still worked out behind it. On an Android emulator without a graphics card, a frame took 200 ms where it took 89 before, and GitHub's stopped answering. Nothing is blurred behind the setup any more.

## 27 December 2026, macOS (bridge)

Same machine, library and conditions as in November, below. rc.10 is the release measured in the morning, "after" the code of rc.11.

| Measure | November | rc.10 | After | Budget |
|---|---|---|---|---|
| Cold start → covers on screen | 0.51 s | 1.9 s | 1.5 s | — |
| Warm start → covers on screen | 0.49 s | 1.72 s | 0.49 s | < 2 s ✓ (window creation not included) |
| Home, every row at the pad's repeat rate | 60 fps, 7 % busy | 60 fps, 4 % busy | 60 fps, 4 % busy | 60 fps ✓ (main thread) |
| 1,000-game grid held down to the end | 60 fps, 16 % busy | 51 fps, 15 % busy | 53 fps, 15 % busy | main thread ✓, drawing: see below |
| Core at rest | 50–95 MB | 111 MB | 104 MB | — |
| Renderer, home at rest | 130 MB | 169 MB | 153 MB | < 400 MB ✓ |
| Renderer, home after browsing every row | 300 MB | 267 MB | 256 MB | < 400 MB ✓ |
| Renderer, bottom of the 1,000-game grid | 735 MB | 764 MB | 743 MB | the compositor's image cache, below |

### Found and fixed: a start that read the whole history once per game

Between November and rc.10 the warm start went from 0.49 to 1.72 s, and nothing said so. One entry per game (D50) made SQLite count the games of each collection through the `shared_user` view, whose key had no type: it could not use its index, and read every play of every game for each game. The key now has its type, so the index is used (228 → 3 ms for the count); lists choose their games before they read media and texts; an import writes only the games that differ.

So that it does not come back unseen, CI starts the app on 3,000 games for every change and refuses one that takes longer than its limit (`npm run perf:startup`).

### The interface is read in parts

The main script went from 1.75 to 0.50 MB: each language and the manual reader (PDF) are files of their own, read when they are used.

### The game folders are read once

Each start listed the library's folders three times: for the folder watcher, for the import, and for the screens after the import (`roots:` lines in the log). Under a millisecond each on this disk, but a network share or Android's storage access framework lists them slowly. The start's import now takes what was just read, and any later import hands what it read to the screens. Fixed on 30 December, after the measures below.

### Seen, not changed

- The grid is drawn at 50 to 53 images a second where November had 60, with the main thread as free as before: the time goes into drawing, by the processor in this bench. A PC with a graphics card keeps 60 (below). Fixed on 30 December, above.
- The home's backdrops (1280 px) add up in the compositor's image cache while browsing, purgeable.

## 27 December 2026, Windows with a graphics card

Ryzen 9 9950X, GeForce RTX 5070, 32 GB, Windows 11, a 2500×1600 screen at 60 Hz. The real WebView2, the same generated library. "After" is the code of rc.11; one run each, three warm starts in it.

| Measure | rc.10 | After | Budget |
|---|---|---|---|
| Cold start → covers on screen | 14.3 s | 11.8 s | — |
| Warm start → covers on screen, second and third | 1.95 s | 0.66 s | < 2 s ✓ |
| Home, every row at the pad's repeat rate | 59 fps, 5 frames over 33 ms | 59 fps, 7 frames over 33 ms | 60 fps ✓ |
| 1,000-game grid held down to the end | 60 fps, longest frame 17 ms | 60 fps, longest frame 18 ms | 60 fps ✓ |
| Same, back to the top | 60 fps | 60 fps | 60 fps ✓ |
| Core at rest | 57 MB | 59 MB | — |
| Renderer, home at rest | 142 MB | 146 MB | < 400 MB ✓ |
| Renderer, bottom of the grid | 279 MB | 261 MB | < 400 MB ✓ |

With a graphics card the grid keeps every frame, and its covers live in the card's memory: the renderer stays under its budget to the bottom of the list. The grid's slower frames above and below are those of machines that draw with their processor.

The cold start is the very first one: it reads 3,000 games and makes their thumbnails.

## 17 November 2026, macOS (bridge)

MacBook Pro M5 Pro, 24 GB, macOS 27.0.1, release build of the core, Playwright 1.65 Chromium. 3,000 games over 30 systems (1,000 in `arcade`); 95 % with a 640×900 cover, 60 % a screenshot, 25 % a 1920×1080 fanart, 8 % a 640×480 preview video.

| Measure | Result | Budget |
|---|---|---|
| Import of 3,000 games (core log) | 0.1 s, first and later starts | — |
| Cold start → covers on screen | 0.51 s | — |
| Warm start → covers on screen | 0.49 s | < 2 s ✓ (window creation not included) |
| Home, every row at the pad's repeat rate | 60 fps, no long task, main thread 7 % busy | 60 fps ✓ (main thread) |
| 1,000-game grid held down to the end | 60 fps, no long task, main thread 16 % busy, no blank cover | 60 fps ✓ (main thread) |
| Thumbnails while scrolling a grid never shown before | keep up: no cover on screen without its image | — |
| Core at rest | 50–95 MB footprint (190 MB just after a cold start, while it makes thumbnails) | — |
| Renderer, home at rest | 130 MB footprint (JS heap 6 MB, 3,400 DOM nodes) | < 400 MB ✓ |
| Renderer, home after browsing every row | 300 MB | < 400 MB ✓ |
| Renderer, bottom of the 1,000-game grid | 735 MB, of which 362 MB is `cc/image_memory` | see below |
| Same, back on the home, after a memory pressure signal | 206 MB | ✓ |

### Found and fixed: one compositing layer per tile

Every `.tile` had a 3D transform at rest (`perspective(900px) rotateX(0) rotateY(0) scale(1)`, there for the focused tile's tilt). Any 3D transform, even at zero, gives the element its own compositing layer: 67 layers on the home and 1,015 at the bottom of the 1,000-game grid, each with its own backing store, all composited every frame. Tiles at rest now have a 2D `scale(1)`; the tilt stays on `.tile.f`, and the focus animation is unchanged.

| 1,000-game grid | Before | After |
|---|---|---|
| Composited layers at the bottom | 1,015 | 16 |
| Main-thread time, held down to the end (16 s) | 4.0 s | 2.6 s |
| Main-thread time, held up back to the top (16 s) | 4.9 s | 3.0 s |
| Layers on the home | 67 | 48 at start, 25 after browsing |

The gain on a real GPU (WebView2 on the UHD 630) should be larger than here: every layer also costs GPU memory and compositing work, which the software compositor of the bench does not show. To confirm with `npm run perf` on the PC.

### The grid's memory is the compositor's image cache, not a leak

At the bottom of the grid, 1,047 posters are in the DOM (the grid adds 120 at a time and never removes them) and the renderer is at 735 MB. Chromium's breakdown puts 362 MB of it in `cc/image_memory`: the compositor's cache of decoded images (1,000 thumbnails of 240×337 ≈ 315 MB). The DOM and JavaScript stay small (24,000 nodes, JS heap 18 MB).

That cache has its own budget and is purgeable: on a memory pressure signal the renderer goes back to 206 MB. Removing far-away covers from the DOM was tried (an IntersectionObserver around the grid's scroller): it brought only −70 MB, because the cache keeps the decoded images anyway, and covers showed up blank for a moment while scrolling. Not kept.

So the 400 MB budget holds at rest and while browsing the home; a deep scroll in a very large grid temporarily goes above it until Chromium trims its cache. There is little to win on GameUnite's side: a windowed grid would remove tiles from the DOM, which the trial above shows the cache does not follow, and smaller thumbnails would blur on big screens (the 240 px poster thumbnail is drawn at 163 px on a 1600 px window, but at up to 190 CSS px, 380 device pixels on a 4K TV at 200 %). What matters is how WebView2 sizes and trims this cache with a real GPU (`GpuImageDecodeCache`): the Windows run's `memory-infra` lines show it.

### Still to measure

- Windows with a modest graphics chip (UHD 630): between the RTX 5070 above and the machine without a graphics card below.
- macOS's WKWebView and Linux's WebKitGTK: not reachable by the bench (no DevTools protocol); Activity Monitor on the real app while browsing.
- Window creation and WebView start, which the bridge does not include in the startup times.

## 27 December 2026, Windows (GitHub runner)

The real WebView2, optimised build, same generated library. The machine is GitHub's `windows-latest`: shared processor, no graphics card, so every frame is drawn by the processor. Read it as a floor, not as what a gaming PC does. The `Speed` workflow (`.github/workflows/perf.yml`) runs it again, by hand or when the bench changes.

| Measure | Result | Budget |
|---|---|---|
| Import of 3,000 games, first start | 4.0 s | — |
| Import again, nothing changed on disk | 2.4 s | — |
| Cold start → covers on screen | 13.4 s, of which 5.9 s before the page exists | — |
| Warm start → covers on screen | 4.1 s, of which 0.6 s before the page exists | < 2 s ✗ on this machine |
| Home, every row at the pad's repeat rate | 60 fps, no frame over 33 ms, one 52 ms task | 60 fps ✓ |
| 1,000-game grid held down to the end | 37 fps, 47 frames over 33 ms, no long task, no blank cover | 60 fps ✗ on this machine |
| Same, back to the top | 42 fps | 60 fps ✗ on this machine |
| Renderer, home at rest | 176 MB | < 400 MB ✓ |
| Renderer, bottom of the grid | 726 MB, 271 MB after a memory pressure signal | as on macOS |

What it points to:

- **Warm start.** The page is there after 0.6 s and the first rows only after 4.0 s. Fixed since: the home waited for the count of each collection (see the top of this page), and the import wrote the 3,000 games again although nothing had changed.
- **The grid.** No long task and the main thread 37 % busy: the time goes into drawing. To measure again with a graphics card before changing anything. Fixed on 30 December: the blur behind the grid, at the top of this page.
