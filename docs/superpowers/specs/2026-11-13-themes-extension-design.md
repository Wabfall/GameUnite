# Themes: room for rich themes

Date: 2026-11-13. Branch `themes-idees`. Starting ideas: `docs/themes-idees.md` (Pastel, Neon, Console).

## Goal

Make room for themes very different from Salon (a light theme, animated neon, console-like menus) **without changing a single pixel of Salon**. This work ships no new theme: it adds the extension points those themes will need.

Out of scope: layouts other than rows (XMB, full-screen home), changes by time of day or season, the Pastel, Neon and Console themes themselves.

## Principle

One theme format, today's (design §10.2), extended with **optional** fields. A missing field takes the value that reproduces Salon as it is. An existing `theme.json` stays valid and looks the same. No format version number.

A theme is still data (`theme.json`), CSS (`theme.css`) and files (fonts, sounds, images, videos): never JavaScript.

## 1. New `theme.json` fields

In `crates/gu-app/src/themes.rs` (`Theme`, `#[serde(default)]`), validated by `check()` (refusal `theme_invalid:<field>`, the theme replaced by Salon with a warning, as today).

| Field | Type | Default (= Salon) | Purpose |
|---|---|---|---|
| `layout` | string | `"rows"` | Home layout. Only accepted value for now: `rows`. |
| `focus.scale` | % (100 to 130) | 110 | Zoom of the focused tile. |
| `focus.tilt` | bool | `true` | 3D tilt that follows the pointer. |
| `focus.bounce` | bool | `false` | Small bounce when a tile gets the focus. |
| `focus.glow` | color or `null` | `null` | Glow around the focused tile. |
| `focus.glowSize` | px (0 to 60) | 24 | Size of that glow (unused without `glow`). |
| `focus.outline` | px (0 to 8) | 0 | Outline of the focused tile, in the `accent` color. |
| `focus.shadow` | 0 to 1 | 0.6 | Opacity of the focused tile's drop shadow. |
| `backdrop.lift` | 0 to 1 | 0 | Light veil over the background, for light themes (`dim` still darkens). |
| `backdrop.layer` | object or `null` | `null` | A layer the theme ships (below). |
| `textOnImage` | `"theme"`, `"auto"` | `"theme"` | Color of the hero text written over the background image. `theme`: the theme's text color. `auto`: dark or light from the image's average brightness. |
| `sounds` | object | `{}` | One file per interface sound; a missing sound keeps today's synthesised one. |
| `accents` | object | `{}` | Accent color per system (`"snes": "#7b5cff"`), on that system's page and on its games' pages. |
| `preview` | file or `null` | `null` | Preview image shown when choosing a theme. |

`backdrop.layer`:
- `file`: an image (png, jpg, webp) or a looping, muted video (webm, mp4) of the theme's folder;
- `place`: `"over"` (on top of the game's image and video, under the gradients, at `opacity`) or `"replace"` (instead of the game's image and video);
- `opacity`: 0 to 1 (default 1).

`sounds`: keys `move`, `accept`, `back`, `tab`, `bump`, `open`, `toggle`, `launch`, `error` (the sounds of `ui/src/lib/sfx.ts`); value = a file of the theme (ogg, wav, mp3). Unknown key: refused.

## 2. CSS variables and attributes

`css_vars()` adds, always present, Salon's values by default: `--focus-scale`, `--focus-tilt` (1 or 0), `--focus-glow`, `--focus-glow-size`, `--focus-outline`, `--focus-shadow`, `--focus-anim`, `--bg-lift`.

`ui/src/styles/salon.css` replaces the matching hard-coded values of the focused tile (`scale(1.1)`, the shadow `rgba(0,0,0,.6)`, the tilt) with these variables. With the defaults the result on screen is the same as today. Other focusable items (`.tab.f`, `.btn.f`, `.chipb.f`, `.key.f`) do not change: only tiles are tunable.

Attributes `theme.css` can target:
- on `body`: `data-theme="<id>"`, `data-layout="rows"`, `data-view="<view>"` (the current tab: `home`, `systems`, `collections`, `favorites`, `search`; or the kind of the open page: `game`, `system`, `collection`, `settings`…);
- `data-system="<id>"` on the root of a system page and on the scroll container (`.scroller`) of a game page.

An `accents` color for that system overrides `--accent` and `--on-accent` (computed by `textOn`) on that page's root.

## 3. Interface

- **Layouts**: the part of `ui/src/views/Home.svelte` that draws the hero and the rows moves to `ui/src/layouts/Rows.svelte`. `ui/src/layouts/index.ts` maps `layout` → component (`rows` only). `Home.svelte` keeps the state (rows, hero, focus, alignment) and renders the chosen component. A future layout = one more component and one more accepted value in `check()`.
- **Background**: `ui/src/components/Stage.svelte` adds the theme's layer and the `--bg-lift` veil. With reduced animations a video layer is not played (`replace` then shows the background color only).
- **Sounds**: `ui/src/lib/sfx.ts` loads and decodes the active theme's files (Web Audio, same master volume and compressor); a sound that is not loaded or failed falls back to the synthesised one. Changing theme reloads the sounds.
- **Text over the image**: `textOnImage: "auto"` sets `--on-image` on the root element (read by `.hero`) from the average brightness of the background (16×16 canvas) at each background change; `theme` leaves it to `--fg`.
- **Bounce**: a keyframe on the `scale` property, disabled by the existing `reduced` class.
- **Preview**: the theme choice (Settings › Theme) shows each theme's `preview`, served by `gu://localhost/theme-preview/<id>`.

## 4. Files and security

- Sounds, layer and preview follow the font rules: a plain file name in the theme's folder (`safe_file`), present on disk, extension in the allowed list, served by `gu://localhost/theme/<file>` (already limited to the active theme's folder, `src-tauri/src/protocol.rs`) with the right MIME type; the preview of any listed theme by `theme-preview/<id>` (only the file its `theme.json` names).
- Maximum sizes: sound 1 MB, image 8 MB, video 64 MB. Over that: refused, `theme_invalid:<field>`.
- "Duplicate" also copies these files (today: `theme.css` and fonts only).

## 5. "Salon unchanged" guarantee

1. **Reference screenshots**: before any other change, Playwright tests (`e2e/`) photograph Salon on the home screen, a game page, a system page and the settings (`toHaveScreenshot`, previews off), and the reference images are committed. After the work these tests pass without updating the references.
2. **Rust**: a test that `css_vars(salon())` has all the previous variables with the same values, and the new ones with their defaults; `themes/salon/theme.json` does not change.
3. **Test theme** (written by the e2e tests in the data folder) using every new field: Rust validation tests (out-of-range values, missing files, unknown keys) and an e2e test checking that the focus, layer, veil, per-system accent and attributes take effect.

## 6. Documentation

`docs/themes.md`: how to make a theme (folder, every field with its range and default, CSS variables, `data-*` attributes, file formats and sizes, what a theme cannot do). Design §10.2 of `docs/design.md` links to it.

## Errors

Unchanged: an invalid theme is reported in Settings › Theme and replaced by Salon. A sound or layer file that fails to load (present but unreadable) does not invalidate the theme: the synthesised sound or the game's background alone is used, and the error is logged in the console.
