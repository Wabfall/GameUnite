# WebView checks (P0 task 7)

GameUnite runs on WebView2 (Windows), WKWebView (macOS), WebKitGTK (Linux, Steam Deck)
and Android System WebView. This page records what each engine does with the salon
interface, and the fix or milestone for each difference. Theme fixes are preferred over
platform checks: a `@supports` fallback where possible.

Status: **not run yet**. The checks need a Mac, a Linux desktop (ideally a Steam Deck in
Desktop Mode) and later an Android device; they are for Wabfall.

## How to run a check

1. Build the app for the platform (`npm run tauri build -- --no-bundle`, or the CI artifact).
2. Start it with a scratch library so the real setup is untouched:
   `GAMEUNITE_DATA_DIR=<scratch folder> <path to gameunite>`.
3. Use the browser's own tools from the app's developer console (right click, Inspect) or a
   `requestAnimationFrame` counter added behind a debug flag for the blur measurement.
4. Write the result in the tables below, with the exact video file or screen used.

## Video previews

| File / codec | Windows (WebView2) | macOS (WKWebView) | Linux (WebKitGTK) | Android |
|---|---|---|---|---|
| H.264 MP4 | works (reference) | to check | to check | to check |
| HEVC MP4 | to check | to check | to check | to check |
| VP9 WebM | to check | to check | to check | to check |
| AV1 MKV/WebM | to check | to check | to check | to check |

For each failure: keep the preview silent and show the poster instead, transcode at scrape
time (a note for the scraper's video choice), or document the codec as unsupported.

## Blur and animation

| Check | Windows (reference) | macOS | Linux / Deck |
|---|---|---|---|
| Home with previews, frames per second | to check | to check | to check |
| `backdrop-filter` blur on the backdrop | works (reference) | to check | to check |
| Scrolling a long row, dropped frames | to check | to check | to check |

Planned fix: a theme option "light effects" that removes the blur and uses a plain scrim.
Implement with an `@supports` fallback where the engine lacks `backdrop-filter`.

## Text and navigation

| Check | macOS | Linux / Deck | Android |
|---|---|---|---|
| The theme's web fonts load | to check | to check | to check |
| Focus outline visible on every focused tile | to check | to check | to check |
| Scrolling and focus keep the focused tile on screen | to check | to check | to check |
| Keyboard navigation (arrows, Enter, Escape) | to check | to check | to check |
| Pad navigation, including the exit combo hints | to check | to check | to check |
| Touch: tap selects, long press opens the menu | - | - | to check |

## Findings

| Date | Platform / engine | Problem | Fix or milestone |
|---|---|---|---|
| | | | |
