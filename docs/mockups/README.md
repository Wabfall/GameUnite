# Mockups

The first ones, kept as they were. What the app looks like today is in the gallery ([`docs/reference/`](../reference/README.md)); mockups of screens under discussion are made outside this repository and archived once the app has them.

Design references made before v1 was built. They show the **French** UI (GameUnite ships in French and English); the real interface lives in `ui/`.

## `screens-v1.html`

A board of the 12 v1 screens: home, game page, filtered list with jump to letter, quick menu, settings, home editor, screensaver, modes and code, metadata editor, scraper, launch error and back from game. Illustrations are neutral gradients. Open it directly in a browser.

## `prototype/`

The interactive prototype validated on 11 November 2026 (home, systems, collections, favorites, search, game page, video previews, controller and keyboard). The repository only contains the code: the data (metadata, box art, videos) comes from an ES-DE install and is not versioned (publishers' rights).

To regenerate it on a machine with ES-DE (set the install path at the top of `generate_data.py`; the script also expects that install's collections):

```
python generate_data.py out           # game selection, images in WebP packs, out/data.json
python generate_videos.py out         # 15 s video clips (ffmpeg), 150 MB budget
python -c "t=open('salon.template.html',encoding='utf-8').read(); d=open('out/data.json',encoding='utf-8').read().replace('</','<\\/'); open('out/index.html','w',encoding='utf-8').write(t.replace('__DATA__',d))"
```

Then serve `out/` over HTTP (`python -m http.server -d out`): the page loads its `bin/*.webp` and `vid/*.mp4` packs with relative URLs.

This code is a mockup: the real UI (`ui/`) reuses its focus engine, views and theme, rewritten in Svelte and wired to the Rust core.
