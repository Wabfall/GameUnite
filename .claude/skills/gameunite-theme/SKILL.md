---
name: gameunite-theme
description: Make a new GameUnite theme (Pastel, Console, Game Boy, Arcade CRT…) in three steps the owner approves one by one — 1) a single mock-up page that sets the style, 2) every page, 3) the real theme in the repository. Use it whenever Wabfall asks for a theme, a mood or a skin for GameUnite.
---

# A new GameUnite theme

Three steps. **After step 1 and after step 2, stop and wait for Wabfall's go-ahead**: he wants to see where the theme is going before everything is written. Never run two steps in the same turn, even when the next one looks obvious. Reply to him in French, short; code, commits and repository docs stay in English (`AGENTS.md`).

First read `docs/themes.md` (the `theme.json` fields, CSS variables, attributes and limits) and `docs/themes-idees.md` (the theme may already be described there). `themes/neon/` is the complete example to follow; its mock-up is https://claude.ai/artifact/W6UFRLS3iWfK9Va6uoRECJ.

Take inspiration from a game or a console, never copy its logo, font, visuals, sounds or names.

## Step 1 — one page: the style

Goal: Wabfall judges the mood on one screen, quickly.

1. `Artifact` with `action: "quickstart"`, `intent: "design"`, then create the canvas from the `type_url` it gives, `title: "GameUnite — thème <Name>"`, `auto_open: "after_first_write"`. Follow the type's instructions (`project/canvas.json`, then `project/Main.dc.html`, in the scratchpad folder).
2. **One artboard only**: `Main.dc.html`, the **home** at 1600×900, true to GameUnite's real structure (`ui/src/styles/salon.css`): centered tab bar (Accueil, Consoles, Collections, Favoris, Recherche), clock top right, the selected game's presentation (title, system chip, year, genre, players, favorite, blurb), a "Continuer" row with the focused tile, the next row cut by the bottom edge, gamepad hints bottom right. Interface text in French, real game names from Wabfall's library (Pokémon, Mario, Animal Crossing, Level-5…), images replaced by flat colors or gradients in the theme's colors.
3. The whole style is defined there: palette (background, surface, glass, text, accent, text on accent, favorite), fonts (display / text; Google Fonts in the mock-up, and the theme's own font must be under a free license, OFL preferably), corners, the focused state of tiles, tabs and buttons, background and effects. Two or three tweaks (`data-props`) at most: accent color, one effect toggle.
4. Publish, then tell Wabfall: the link, the mood in one sentence, the strong choices (palette, font, focus, effects) and what the current engine can or cannot do (a `theme.json` field or `theme.css`). **Stop.**

To change course at this step, edit `Main.dc.html` and republish to the same canvas; never start a second canvas.

## Step 2 — every page

Only once Wabfall has approved step 1 (or asked for changes: make them first).

Add to the same canvas (update `canvas.json`: `boards`, `order`, a `title1` note above the row), one file per publish:
- `Fiche.dc.html`: game page (big title, Jouer / Favoris / Manuel buttons, blurb, cover and facts on the right, "Voir aussi"), in its system's color if the theme has one per system;
- `Consoles.dc.html`: the Consoles tab, groups by maker, one focused system, the background of pages without a game image;
- `Menu.dc.html`: the Options menu open over a system page (panel, list, focused line) and a glimpse of Settings;
- `Charte.dc.html`: palette with hex values, typography, the focused tile explained, buttons and tabs in their states, effects and what reduced animations turn off, one color per system if planned.

Publish, send the link and two lines on what changed since step 1. **Stop.**

## Step 3 — the real theme

Only after the go-ahead on step 2.

1. **Worktree**: `git fetch origin`, then `git worktree add ../GameUnite-theme-<id> -b theme-<id> origin/main` (never in the main checkout), `npm ci` inside it.
2. **`themes/<id>/`**:
   - `theme.json`: everything the fields can do (colors, `fonts.display`/`text`, `radius`, `backdrop`, `focus`, `accents`, `textOnImage`, `animations`, `preview`); nothing a field can do goes in the CSS. The variables are inline styles on `<html>`: a `:root { --accent }` rule in `theme.css` does not override them.
   - `theme.css`: the rest, targeting the classes of `salon.css` and `body[data-theme="<id>"]`, `body[data-view]`, `[data-system]`. At the end of the file, everything that moves stops under `body.reduced` and `prefers-reduced-motion`. No fast flashing.
   - Font: download the file from `github.com/google/fonts` (raw) with its `OFL.txt`, one weight only; add `body { font-synthesis: none; }`. Credit it in `THIRD-PARTY.md`.
3. **End-to-end test** `e2e/tests/theme-<id>.spec.ts`, modelled on `theme-neon.spec.ts`: copies the folder through the fixture's `files`, selects the theme, checks variables, the loaded font, a few `theme.css` rules, one system accent and reduced animations; writes screenshots when `GU_THEME_SHOTS` is set.
   - `GU_EXE` must be a recent `gameunite.exe` from `tauri build --debug` (`ls -la ../GameUnite-*/target/debug/gameunite.exe`; a dev build that looks for `localhost` fails with "ERR_CONNECTION_REFUSED"), otherwise `npm run e2e:build`.
   - Filter with `"theme-<id>\.spec"`: the worktree's folder name contains "theme-<id>", so a shorter filter runs the whole suite.
   - Also run `"theme-look\.spec"`: Salon must stay identical to the pixel.
4. **Iterate on real screenshots** (`GU_THEME_SHOTS=<scratchpad>/shots`, then read them): overlaps, legibility, contrast, effects too strong. Fix until it is clean.
5. `preview.jpg` (960×540, with `ffmpeg`, from the best screenshot); a section in `docs/themes.md` only if the theme shows something new; update the theme's entry in `docs/themes-idees.md` (done / not done).
6. To change a file that contains `\` (Windows paths), use the Edit tool, not a Python script: `\t` and `\n` are interpreted there.
7. Commit with Conventional Commits (`feat(themes): <Name> theme`), then copy `themes/<id>/` to `%APPDATA%\GameUnite\themes\<id>\` so Wabfall can try it (Réglages › Thème).
8. Add a `Captures.dc.html` artboard to the canvas with 4 real screenshots (uploaded as assets), publish.
9. Final message in French: canvas link, branch and commit, test results, how to try it, what is not done. Ask before pushing or opening the PR.
