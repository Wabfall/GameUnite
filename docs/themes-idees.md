# Theme ideas

A notebook of ideas, no mockups. Nothing is decided: we write things down and sort them later. The engine work these themes need is specified in `docs/superpowers/specs/2026-11-13-themes-extension-design.md`.

What the engine does today (`themes/<name>/theme.json`, design §10.2): colors (background, surface, glass + opacity, text, accent, favorite), two shipped fonts (display, text), sizes (tile, box art, system), shapes per row type, corner radius, background blur and dimming, row anchor, videos on/off, normal/reduced animations, and a free `theme.css` for the rest. What a theme would still need is noted at the end of each entry ("Needs").

## Salon (existing)

The classic, Apple TV style: dark, frosted glass, white accent, the game's blurred image as background. The reference and the fallback theme.

## Pastel

Mood: soft, bright, cosy. A living room on a Sunday morning. Made for Animal Crossing, Kirby, Pokémon, Yoshi.

- Light background (cream, very pale lavender), no black. First light theme: check text over images stays readable.
- Colors: powder pink, mint, peach, sky blue, lilac; one accent color per system or collection?
- Glass: milky frosted rather than smoked; the game's background blurred and strongly lightened instead of darkened.
- Shapes: very round corners, "candy" tiles, soft colored shadows rather than black ones.
- Font: round and bold for titles (Nunito / Baloo / Fredoka type, shipped with the theme), plain text font.
- Motion: small bounces on focus, the focused tile "inflates" slightly.
- Details: discreet background patterns (dots, clouds), favorite as a heart.
- Needs: a "lighten" background setting (today `dim` only darkens); automatic text color over images.

## Neon (retro-futuristic, 80s spirit)

A first version exists: `themes/neon/` (see `docs/themes.md`, section 9). Not done yet: sounds, chromatic aberration, camera shake.

Mood: tropical night, VHS, synthwave, the colorful violence of Hotline Miami. Take inspiration from the aesthetic, never copy a game (no logo, font or visual from Hotline Miami).

- Very dark purple-black background, perspective grid or striped sun on the horizon.
- Colors: magenta, cyan, acid yellow, orange; an accent that slowly shifts hue.
- Neon: glowing outlines on the focused tile, glowing text, slight flicker.
- Effects: chromatic aberration on focus, discreet scanlines / VHS grain, small camera shakes on confirm.
- Font: bold geometric capitals, slanted italics; titles sliding in diagonally.
- Shapes: sharp corners (radius 0), tiles tilted a few degrees?
- Sounds: synth blips, cassette "whoosh".
- Accessibility: every effect (flicker, shake, aberration) off with reduced animations; no fast flashing.
- Needs: interface sounds per theme; an animated background (looping video shipped by the theme); focus style variables (glow, color, thickness) exposed to the theme rather than all in CSS.

## Console (PlayStation spirit)

Mood: a living-room console menu, sober and "hardware". Evoke console menus (XMB, PS5 home) without taking Sony's logos, icons, sounds or brands.

- "XMB" variant: a horizontal bar of categories (systems) crossed by a vertical list of games; slow glowing waves in the background whose color follows the hour or month.
- "Modern home" variant: the game's big image full screen, a row of small square icons at the top, a big "Play" button, information bottom left.
- Colors: night-blue gradient, white, light-blue accent; thin reflections.
- Font: thin, geometric, wide letter spacing.
- Motion: slow fluid transitions, a breathing background.
- Sounds: soft low clicks.
- Needs: other layouts (a vertical list crossed by a horizontal bar is not a row of tiles): layouts chosen by the theme, not only colors; animated background and color by time of day.

## Other leads

- **Cartridge / Game Boy**: 4 shades of green, pixels, bitmap font.
- **Arcade CRT**: cabinet frame, screen curvature, attract mode.
- **Magazine**: editorial layout, big type, box art like covers.
- **Seasons**: the theme follows the calendar (snow in December…).
- **Per system**: each console has its color and textures within one theme.

## What these themes ask of the engine

1. Interface sounds shipped by the theme (move, confirm, back, launch).
2. An animated background shipped by the theme (looping video), over or instead of the game's image.
3. A lightened background (light themes) and text color matched to the image.
4. Exposed focus style (glow, color, thickness, scale, bounce).
5. Other layouts chosen by the theme (rows, XMB, full-screen home).
6. Accent color per system / collection, and changes by time or date.
7. A clean "reduced effects" mode that turns off everything that flickers or moves.
8. Theme previews in the settings (image shipped by the theme).
