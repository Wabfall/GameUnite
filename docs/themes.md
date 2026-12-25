# Theme author guide

A theme changes how GameUnite looks without any code: a folder with a `theme.json` (values), optionally a `theme.css` (what the variables do not cover) and media files. A theme is data only: never JavaScript.

Sources: `crates/gu-app/src/themes.rs` (fields, ranges, defaults, `css_vars()`), `ui/src/` (the attributes and sounds).

## 1. A theme folder

```
<configuration>\themes\<id>\
    theme.json          required
    theme.css           optional, 256 KB at most (larger: ignored)
    clic.ogg, fond.webm, ...   files named by theme.json
```

- `<id>` (the folder name): lower-case letters, digits and `-`, 40 characters at most. `salon` is reserved.
- Salon is built in (`themes/salon/theme.json`) and is never modified.
- **Settings › Theme › "Duplicate this theme…"** is the easiest start: it copies `theme.css` and every font, sound, image and video of the folder, gives the copy a name (1 to 40 characters) and empties `author`.
- An invalid theme (unreadable JSON, a value out of range, a missing or refused file) is reported as "Invalid theme" and Salon is shown instead. Fix `theme.json` and select the theme again.

## 2. `theme.json` fields

All fields are optional: a missing one takes its default, which is Salon's value. Names are camelCase; unknown fields are ignored. A color is `#rgb` or `#rrggbb`. A percentage is relative to the default size.

| Field | Type and allowed values | Default |
|---|---|---|
| `name` | text | `"Salon"` |
| `version` | text | `"1.0"` |
| `author` | text | `"GameUnite"` |
| `colors.background` | color | `"#0b0c10"` |
| `colors.surface` | color | `"#15171d"` |
| `colors.glass` | color | `"#2a2c36"` |
| `colors.glassOpacity` | number, 0 to 1 | `0.55` |
| `colors.text` | color | `"#f4f5f7"` |
| `colors.accent` | color | `"#f4f5f7"` |
| `colors.accentText` | color | `"#0b0c10"` |
| `colors.favorite` | color | `"#ff5a6e"` |
| `fonts.display` | `{ "family", "file" }` or `null`; font file (`woff2`, `woff`, `ttf`, `otf`) of the folder; family not empty, no `"`, `;`, `{`, `}`, `\` | `null` (Inter Tight) |
| `fonts.text` | same as `fonts.display` | `null` (Inter) |
| `sizes.tile` | integer %, 50 to 200 | `100` |
| `sizes.poster` | integer %, 50 to 200 | `100` |
| `sizes.system` | integer %, 50 to 200 | `100` |
| `shapes` | object: row type → `"poster"` or `"wide"`; row type among the 14 of `ROW_TYPES` (`continue`, `remote`, `favorites`, `because_you_played`, `systems`, `top_rated`, `collection`, `collections`, `never_played`, `random`, `filter`, `system`, `recently_added`, `cheevos_in_progress`) | `{}` |
| `radius` | integer %, 0 to 300 | `100` |
| `backdrop.blur` | integer px, 0 to 60 | `18` |
| `backdrop.dim` | number, 0 to 1 | `0.75` |
| `backdrop.lift` | number, 0 to 1: white veil over the background | `0` |
| `backdrop.layer` | `{ "file", "place", "opacity" }` or `null` (below) | `null` |
| `backdrop.layer.file` | image (`png`, `jpg`, `jpeg`, `webp`) or video (`webm`, `mp4`) of the folder; required | — |
| `backdrop.layer.place` | `"over"` (over the game's image and video, under the gradients) or `"replace"` (instead of them) | `"over"` |
| `backdrop.layer.opacity` | number, 0 to 1 | `1` |
| `anchor` | integer, 35 to 75: height of the focused row, in vh | `55` |
| `videos` | bool: video previews allowed | `true` |
| `animations` | `"normal"` or `"reduced"` (section 6) | `"normal"` |
| `layout` | `"rows"` (the only accepted value) | `"rows"` |
| `focus.scale` | integer %, 100 to 130: zoom of the focused tile | `110` |
| `focus.tilt` | bool: 3D tilt that follows the pointer | `true` |
| `focus.bounce` | bool: small bounce when a tile gets the focus | `false` |
| `focus.glow` | color or `null` | `null` |
| `focus.glowSize` | integer px, 0 to 60 (used only with `glow`) | `24` |
| `focus.outline` | integer px, 0 to 8, in the accent color | `0` |
| `focus.shadow` | number, 0 to 1: opacity of the drop shadow | `0.6` |
| `textOnImage` | `"theme"` (theme text color) or `"auto"` (the hero title and its secondary text, dark or light, from the background's brightness) | `"theme"` |
| `sounds` | object: key among `move`, `accept`, `back`, `tab`, `bump`, `open`, `toggle`, `launch`, `error` → file of the folder (`ogg`, `wav`, `mp3`) | `{}` |
| `accents` | object: system id → color, applied on that system's page and its games' pages | `{}` |
| `preview` | image file of the folder (`png`, `jpg`, `jpeg`, `webp`) or `null`; shown in the theme choice | `null` |

## 3. CSS variables

`css_vars()` sets these on `<html>` from `theme.json`, every time the theme is applied, so they always exist. The interface's own CSS (`ui/src/styles/salon.css`) reads them.

| Variable | From | Drives |
|---|---|---|
| `--ink` | `colors.background` | page background |
| `--ink-rgb` | `colors.background` as `r, g, b` | gradients over the background |
| `--ink-2` | `colors.surface` | tile background |
| `--glass` | `colors.glass` with `glassOpacity` | panels and the tab bar |
| `--fg` | `colors.text` | main text |
| `--fg-rgb` | `colors.text` as `r, g, b` | text tints |
| `--glass-hi` | text at 16 % | highlighted items |
| `--fg-dim` | text at 64 % | secondary text |
| `--fg-faint` | text at 38 % | labels |
| `--accent` | `colors.accent` | focus, selection (overridden per system by `accents`) |
| `--on-accent` | `colors.accentText` | text on the accent (overridden per system) |
| `--heart` | `colors.favorite` | favorite marker |
| `--k-tile`, `--k-poster`, `--k-sys` | `sizes.*` / 100 | tile, box art and system widths |
| `--rk` | `radius` / 100 | corner radii |
| `--bg-blur` | `backdrop.blur` px | blur of the background cover |
| `--bg-dim` | `backdrop.dim` | brightness of the background cover |
| `--bg-lift` | `backdrop.lift` | white veil over the background |
| `--anchor-base` | `anchor` vh | height of the focused row (`--anchor`) |
| `--focus-scale` | `focus.scale` / 100 | zoom of the focused tile |
| `--focus-tilt` | `focus.tilt`: `1` or `0` | strength of the tilt |
| `--focus-glow` | `focus.glow`, or `transparent` | glow color |
| `--focus-glow-size` | `focus.glowSize` px, `0px` without glow | glow size |
| `--focus-outline` | `focus.outline` px | outline in `--accent` |
| `--focus-shadow` | `focus.shadow` | drop shadow opacity |
| `--focus-anim` | `focus.bounce`: `gu-bounce .36s …` or `none` | animation of the focused tile |
| `--display` | `fonts.display.family`, only if set | display font |
| `--text` | `fonts.text.family`, only if set | text font |

`--on-image` and `--on-image-rgb` are not in `css_vars()`: with `textOnImage: "auto"` the interface sets them on `<html>` from the background's brightness; the hero title and its secondary text (meta line, chips, status, blurb) follow them.

The variables are inline styles on `<html>`: a `:root { --accent: … }` rule in `theme.css` does not override them. Change values in `theme.json`. The same goes for per-system accents (`accents`): they are inline styles on the system page's section and on a game page's `.scroller`, so `theme.css` cannot override `--accent` there either.

## 4. Attributes for `theme.css`

The interface sets these attributes; `theme.css` loads after the base CSS and can target them.

- `body[data-theme]`: the theme's folder id (`salon` for Salon).
- `body[data-layout]`: the layout, `rows`.
- `body[data-view]`: the current tab when no page is open: `home`, `systems`, `collections`, `favorites`, `search`. When a page is open, its kind: `game`, `system`, `collection`, `edit`, `scraper`, `emulators`, `emulator`, `settings`, `settings_sub`, `home_editor`, `systems_editor`, `roots`, `organise`, `import_frontend`, `players`, `downloads`, `setup`…
- `[data-system]`: the system id, on a system page (its page section) and on a game page (its `.scroller`, the scroll container; not the page root).

```css
/* body[data-theme]: a rule for this theme only */
body[data-theme="pastel"] .hero { text-shadow: none; }

/* body[data-layout]: rows home only */
body[data-layout="rows"] .track { padding-bottom: 20vh; }

/* body[data-view]: the favorites tab */
body[data-view="favorites"] .tile { filter: saturate(1.2); }

/* [data-system]: the focused tile, outlined in that system's accent */
[data-system="snes"] .tile.f { outline: 2px solid var(--accent); }
```

## 5. Files

| Kind | Extensions | Maximum size | Used by |
|---|---|---|---|
| Font | `woff2`, `woff`, `ttf`, `otf` | none checked | `fonts.display`, `fonts.text` |
| Sound | `ogg`, `wav`, `mp3` | 1 MB | `sounds` |
| Image | `png`, `jpg`, `jpeg`, `webp` | 8 MB | `backdrop.layer`, `preview` |
| Video | `webm`, `mp4` | 64 MB | `backdrop.layer` (looping, muted) |
| `theme.css` | `theme.css` | 256 KB (larger: ignored without an error) | the stylesheet |

- A file is a **plain name** in the folder: no folder part (`/`, `\`, `:`), no space, `%`, `#` or `?`, no leading dot. It must exist; a missing or oversized file (or a wrong extension) makes the theme invalid.
- Served by `gu://localhost/theme/<file>` (the active theme only) and previews by `gu://localhost/theme-preview/<id>` (any listed theme, its `preview` file only). Both are served with `Cache-Control: no-cache` (two themes may use the same file name) and support `Range` requests, so a large video layer is streamed.

## 6. Reduced animations

`"animations": "reduced"` adds the `reduced` class to `<body>`, which:
- cuts every transition and animation to 0.01 ms, including the focus bounce (`focus.bounce`);
- does not play a video layer (`backdrop.layer` with a video). With `place: "replace"`, the background color alone remains.

The video layer also stops while a game runs and when the operating system asks for reduced motion (`prefers-reduced-motion`).

## 7. What a theme cannot do

- Run JavaScript, or load anything from a remote URL: fonts, sounds, images and videos come from the theme's folder only.
- Use another layout than `rows`: `layout` accepts only `"rows"` today.
- Change the interface's structure: a theme styles what exists (see the classes in `ui/src/styles/salon.css`).

## 8. Minimal example

A light theme. Its `clic.ogg` must sit next to `theme.json`, otherwise the theme is refused.

```json
{
  "name": "Pastel",
  "version": "1.0",
  "author": "Your name",
  "colors": {
    "background": "#f6f1fb",
    "surface": "#ffffff",
    "glass": "#ffffff",
    "glassOpacity": 0.6,
    "text": "#3d3352",
    "accent": "#8e74d6",
    "accentText": "#ffffff",
    "favorite": "#e0607e"
  },
  "backdrop": { "blur": 18, "dim": 0.5, "lift": 0.5 },
  "focus": { "bounce": true },
  "sounds": { "move": "clic.ogg" }
}
```

Every value is within `check()`: the colors are 6-digit hex, `glassOpacity`, `dim` and `lift` are between 0 and 1, `blur` is below 60, `bounce` is a boolean, and `move` is a known sound key with an `.ogg` file.

## 9. A complete example: Néon

`themes/neon/` in the repository is a full theme to read or to start from: an 80s night, hot pink tubes around the focused tile, a cyan print offset, a striped sun and a scrolling grid behind the pages. It uses most of what this guide describes:

- `theme.json`: colors, a shipped display font (`fonts.display`), sharp corners (`radius: 0`), the focus glow and outline, one accent per system (`accents`) and a `preview`.
- `theme.css`: scanlines (`body::after`), the sun and the grid (`.veil::before`, `.veil::after`), capitals and text shadows on titles, the cyan offset (`box-shadow`) on focused items, and at the end the rules that stop every animation with reduced animations.
- `BarlowCondensed-ExtraBoldItalic.ttf` with its license (`OFL.txt`). A theme font ships in one cut: `body { font-synthesis: none; }` in `theme.css` keeps the browser from thickening or slanting it again where the interface asks for another weight.

To use it, copy the folder to `<configuration>\themes\neon\` and choose "Néon" in Settings › Theme. `e2e/tests/theme-neon.spec.ts` loads it as shipped; with `GU_THEME_SHOTS=<folder>` the same test writes screenshots of the theme (how `preview.jpg` was made).

## 10. Screen formats

GameUnite sets `data-format` on `<html>` from the viewport size (CSS px, first match wins):

| Format | Rule | Examples |
|---|---|---|
| `narrow` | width < 600 | phone upright |
| `pocket` | height < 480 | phone sideways |
| `salon` | otherwise | PC, TV, tablet, handheld, foldable unfolded |

A theme adjusts one format with a rule such as `:root[data-format="pocket"] .row { … }`. `salon` is the default look: write your theme for it, and add rules only for the smaller formats.

On a TV, GameUnite draws its pages for 1280 × 720 and shows them larger: `1rem` is 16 px there, 24 px in 1080p and 48 px in 4K. A size in `rem` in your `theme.css` follows the screen, a size in `px` does not. A low window has a smaller rem, down to 14 px. Phones, tablets and other touch screens keep 16 px.

On a screen wider than 21:9, `--side` is the room left on each side of the page. It is part of `--gl` and `--gr`, the page's margins.

`data-ring` is on `<html>` when the theme leaves `focus` as it is: the selected tile then has a ring in the accent color and does not grow. As soon as the theme changes one of its values (zoom, tilt, glow, outline, shadow, bounce), its own focus is drawn instead.
