# Screen formats: phones, foldables, tablets and handhelds

Date: 14 November 2026. Status: approved by Wabfall (mockups: https://claude.ai/artifact/UERroN79pqV95D1cfHVTv4, "Option B" and "Toutes les tailles").

## 1. Problem

The Salon theme is drawn for a TV or a PC at about 1600 × 900 CSS px. On the Galaxy S24 Ultra (1080 × 2340 px, 450 dpi) Android gives the WebView 832 × 384 CSS px in landscape: the game presentation fills half the screen, one row of covers is visible, every text is two times too large for a hand-held screen. Android is also locked to landscape (`android:screenOrientation="sensorLandscape"`), so there is no portrait use at all.

The fix must not be "Android only": a Fold folded or unfolded, a tablet, a handheld console (Odin, Retroid) and a small PC window each have their own space. The layout follows the space the window has, measured in CSS px, and follows every rotation, fold or resize.

## 2. Four formats

A pure function picks the format from the viewport size (CSS px, `innerWidth` × `innerHeight`):

| Format | Rule (first match) | Examples |
|---|---|---|
| `narrow` | width < 600 | S24 upright (360-384 × 780-832), Fold cover upright (≈ 370 × 900) |
| `pocket` | height < 480 | S24 sideways (832 × 384), Fold cover sideways (≈ 900 × 370) |
| `medium` | height < 760 | handheld 960 × 540, Fold unfolded sideways (≈ 824 × 708) |
| `salon` | otherwise | PC, TV, tablet both ways (1280 × 800, 800 × 1280), Fold unfolded upright (≈ 708 × 824) |

`ui/src/lib/screen.ts` exports `screenFormat(width, height): Format`. App sets `document.documentElement.dataset.format` at start and on every `resize` (rotation, fold, window resize), and exposes it as `ui.format` for the few components that change their markup.

The existing Density setting (compact / normal / large → `--k`) and text scale (`--fs`) still apply on top of the format.

## 3. Sizes per format (landscape formats)

The landscape formats keep every screen's markup. A new stylesheet, `ui/src/styles/formats.css`, imported after `salon.css`, holds every format rule under `:root[data-format="…"]`: it sets the variables the theme already uses (`--tile-w`, `--poster-w`, `--sys-w`, `--anchor-base`, `--gl`/`--gr`) and overrides the few literal sizes of `salon.css` (tab bar, clock, hero name, meta, blurb, row titles, hints, settings items). `salon.css` itself is not edited, so the `salon` format cannot drift.

| | salon (today) | medium | pocket |
|---|---|---|---|
| Hero name | clamp(30, 4.4vw, 62) | 30 | 24 |
| Meta / blurb | 14 / 15 | 12 / 13.5 | 10.5 / 12 |
| Tabs | 15 | 13.5 | 12 |
| Row titles | 17 | 15 | 13 |
| Covers (poster width) | clamp(112, 10.2vw, 190) | 94 | 72 |
| Hints | 15 | 13 | 11 |
| Side gutter | max(16, 4.5vw) | 30 | 22 |
| Hero height (anchor) | 55vh | 55vh | 46vh |

`salon` values are the current ones: the Salon look stays identical to the pixel (the `theme-look` snapshots must not change). Themes can adjust a format with their own `:root[data-format="…"]` rules (`docs/themes.md` gets a short section).

## 4. The narrow format (portrait)

Four views get their own markup when `ui.format === "narrow"`; everything else reflows to one column.

- **Navigation**: a bottom tab bar with icons and labels (Accueil, Consoles, Collections, Favoris, Recherche), 66 px tall plus the bottom safe-area inset, replaces the top tabs. Its buttons are focusable (`.fx`) so a pad still reaches them; LB/RB still switch tabs.
- **Home**: a top bar (title of the tab, profile/menu button), a "Reprendre" feature card (cover, system, name, Play button) for the focused or last played game, then the rows scrolling horizontally with 92 px covers.
- **Lists** (system page, collection, favorites, search results): a cover grid with `repeat(auto-fill, minmax(104px, 1fr))` (three columns on 360-384 px), chips above it.
- **Game page**: backdrop at the top, cover, name, meta line, a full-width Play button with Options and Favorite beside it, then the description and the other sections stacked.
- **Other screens** (settings, setup, emulators, downloads, scraper, folder picker, modals, on-screen keyboard): one column, 16 px gutters; settings sections become a horizontal scrolling chip list above the items (the current ≤ 760 px rule, generalised).
- The hint bar keeps its touch behaviour from PR #70 (Back + Next in the setup; tappable everywhere) and sits above the bottom tab bar.

## 5. Orientation

- `AndroidManifest.xml`: `sensorLandscape` → `fullUser` (follows the sensor and the system rotation lock).
- New setting `interface.orientation`: `auto` (default) | `landscape` | `portrait`, in Settings › Interface, shown only when `capabilities.platform === "android"`.
- The `gu-android` plugin gets `setOrientation(mode)`, calling `activity.requestedOrientation` with `SCREEN_ORIENTATION_FULL_USER`, `SENSOR_LANDSCAPE` or `SENSOR_PORTRAIT`; applied at start and when the setting changes.
- Games are other apps: they keep their emulator's orientation. GameUnite is recreated by Android only if `configChanges` misses a flag; the manifest already lists `orientation|screenSize|smallestScreenSize|screenLayout`, so the WebView keeps its state across rotations.

## 6. Testing

- **Unit** (`screen.test.ts`): every device of the mockups, both orientations, and the boundaries (599/600, 479/480, 759/760).
- **e2e** (Playwright sets the viewport per test): `narrow` at 384 × 832 shows the bottom bar and no top tabs, a 3-column grid on a system page, the game page's Play button; `pocket` at 832 × 384 and `medium` at 960 × 540 show the hero name at the format size and at least two rows; rotating (resizing) from 832 × 384 to 384 × 832 switches the format without losing the focused game. The `theme-look` snapshots at 1600 × 900 stay unchanged.
- **On the S24** (adb over the VPN): screenshots in both orientations; `adb shell wm size 1812x2176` + `wm density` to simulate a Fold unfolded and `wm size 1600x2560` for a tablet, then `wm size reset`.

## 7. Out of scope

- A navigation rail or two-pane layouts for very large screens (tablets keep the Salon layout).
- Per-game orientation hints to emulators.
- Changing the Néon theme's look beyond what the shared variables give it.
