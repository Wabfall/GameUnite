"""Prototype data: a selection of ~900 games from an ES-DE install, images grouped into binary packs loaded on demand.

The prototype UI is in French, so the generated row titles are too.
"""

import io
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

from PIL import Image

ES = Path.home() / "scoop/persist/es-de/ES-DE"
CANVAS = ES / "themes/canvas-es-de/_inc"
OUT = Path(sys.argv[1])
(OUT / "bin").mkdir(parents=True, exist_ok=True)

SYSTEMS = [  # folder, name, manufacturer, year
    ("switch", "Switch", "Nintendo", 2017),
    ("wiiu", "Wii U", "Nintendo", 2012),
    ("n3ds", "Nintendo 3DS", "Nintendo", 2011),
    ("wii", "Wii", "Nintendo", 2006),
    ("nds", "Nintendo DS", "Nintendo", 2004),
    ("gc", "GameCube", "Nintendo", 2001),
    ("gba", "Game Boy Advance", "Nintendo", 2001),
    ("n64", "Nintendo 64", "Nintendo", 1996),
    ("gbc", "Game Boy Color", "Nintendo", 1998),
    ("snes", "Super Nintendo", "Nintendo", 1990),
    ("gb", "Game Boy", "Nintendo", 1989),
    ("nes", "NES", "Nintendo", 1983),
    ("ps3", "PlayStation 3", "Sony", 2006),
    ("psp", "PSP", "Sony", 2004),
    ("ps2", "PlayStation 2", "Sony", 2000),
    ("psx", "PlayStation", "Sony", 1994),
    ("xbox360", "Xbox 360", "Microsoft", 2005),
    ("xbox", "Xbox", "Microsoft", 2001),
    ("windows", "PC", "Microsoft", 1995),
    ("dreamcast", "Dreamcast", "Sega", 1998),
    ("saturn", "Saturn", "Sega", 1994),
    ("segacd", "Mega-CD", "Sega", 1991),
    ("megadrive", "Mega Drive", "Sega", 1988),
    ("gamegear", "Game Gear", "Sega", 1990),
    ("mastersystem", "Master System", "Sega", 1985),
    ("neogeo", "Neo Geo", "SNK", 1990),
    ("arcade", "Arcade", "Arcade", 1980),
    ("pcenginecd", "PC Engine CD", "NEC", 1988),
    ("pcengine", "PC Engine", "NEC", 1987),
    ("atari2600", "Atari 2600", "Atari", 1977),
]
SYSNAME = {s[0]: s[1] for s in SYSTEMS}

# ---------- read gamelists and collections ----------
games = {}
for sysdir in (ES / "gamelists").iterdir():
    t = (sysdir / "gamelist.xml").read_text(encoding="utf-8")
    t = t[t.find("<gameList") :]
    for g in ET.fromstring(t).findall("game"):
        if g.findtext("hidden") == "true":
            continue
        fname = g.findtext("path", "").lstrip("./")
        games[f"{sysdir.name}/{fname}"] = g
sys_total = defaultdict(int)
for k in games:
    sys_total[k.split("/")[0]] += 1

order = [
    c.strip()
    for c in re.search(
        r'CollectionSystemsCustom" value="([^"]*)',
        (ES / "settings/es_settings.xml").read_text(encoding="utf-8"),
    )
    .group(1)
    .split(",")
]
collections = {}
for name in order:
    p = ES / "collections" / f"custom-{name}.cfg"
    if p.exists():
        collections[name] = [
            line.strip().replace("%ROMPATH%/", "")
            for line in p.read_text(encoding="utf-8").splitlines()
            if line.strip() and line.strip().replace("%ROMPATH%/", "") in games
        ]

_ok = {}


def readable(f):
    if f not in _ok:
        try:
            with Image.open(f) as im:
                im.verify()
                _ok[f] = True
        except Exception:
            _ok[f] = False
    return _ok[f]


def media(key, kind):
    sysname, fname = key.split("/", 1)
    stem = fname if fname.endswith((".ps3", ".wua")) or "." not in fname else os.path.splitext(fname)[0]
    base = ES / "downloaded_media" / sysname / kind
    for ext in (".png", ".jpg", ".webp"):
        f = base / (stem + ext)
        if f.exists() and readable(f):
            return f
    return None


def rating(k):
    return float(games[k].findtext("rating") or 0)


def fav(k):
    return games[k].findtext("favorite") == "true"


def played(k):
    return bool(games[k].findtext("lastplayed"))


# ---------- selection ----------
sel = set()
usable = {k for k in games if media(k, "covers")}
for k in usable:
    if fav(k) or played(k):
        sel.add(k)
for members in collections.values():
    m = sorted(
        (k for k in members if k in usable),
        key=lambda k: (fav(k), rating(k)),
        reverse=True,
    )
    sel.update(m[:40])
by_sys = defaultdict(list)
for k in usable:
    by_sys[k.split("/")[0]].append(k)
for ks in by_sys.values():
    sel.update(sorted(ks, key=rating, reverse=True)[:18])
print("selected", len(sel))


# ---------- binary packs ----------
class Bin:
    def __init__(self, name):
        self.name, self.buf = name, io.BytesIO()

    def add(self, data):
        off = self.buf.tell()
        self.buf.write(data)
        return [self.name, off, len(data)]

    def save(self):
        (OUT / "bin" / f"{self.name}.bin").write_bytes(self.buf.getvalue())
        return self.buf.tell()


def webp(src, width, q, crop=None, square=False):
    im = Image.open(src)
    im = im.convert("RGBA" if im.mode in ("RGBA", "LA", "P") else "RGB")
    if crop:
        im = im.crop(crop)
    if im.width > width:
        im = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    b = io.BytesIO()
    im.save(b, "WEBP", quality=q, method=4)
    return b.getvalue()


sys_order = [s[0] for s in SYSTEMS]
keys = sorted(
    sel,
    key=lambda k: (
        sys_order.index(k.split("/")[0]) if k.split("/")[0] in sys_order else 99,
        -rating(k),
    ),
)
gid = {k: i for i, k in enumerate(keys)}
coll_names = list(collections)

out_games = []
cov_bins, art_bins = {}, {}
cov_count, art_count = defaultdict(int), defaultdict(int)
for k in keys:
    g = games[k]
    s = k.split("/")[0]
    cb = f"c-{s}-{cov_count[s] // 80}"
    cov_count[s] += 1
    ab = f"a-{s}-{art_count[s] // 18}"
    art_count[s] += 1
    cov_bins.setdefault(cb, Bin(cb))
    art_bins.setdefault(ab, Bin(ab))
    fan, shot, title, logo = (
        media(k, "fanart"),
        media(k, "screenshots"),
        media(k, "titlescreens"),
        media(k, "marquees"),
    )
    art_src = fan or shot or title or media(k, "covers")
    d = g.findtext("releasedate", "")
    out_games.append(
        {
            "n": g.findtext("name", ""),
            "s": s,
            "y": d[:4],
            "dev": g.findtext("developer", ""),
            "pub": g.findtext("publisher", ""),
            "ge": g.findtext("genre", ""),
            "p": g.findtext("players", ""),
            "r": round(rating(k), 2),
            "d": (g.findtext("desc", "") or "").strip()[:1400],
            "f": fav(k),
            "pc": int(g.findtext("playcount") or 0),
            "pt": int(g.findtext("playtime") or 0),
            "lp": g.findtext("lastplayed", ""),
            "col": [i for i, c in enumerate(coll_names) if k in collections[c]],
            "c": cov_bins[cb].add(webp(media(k, "covers"), 240, 72)),
            "a": art_bins[ab].add(webp(art_src, 1280 if fan else 960, 60)),
            "sh": 0 if fan else 1,
            "l": art_bins[ab].add(webp(logo, 520, 82)) if logo else None,
        }
    )


# ---------- computed rows ----------
def art_ok(k):
    return media(k, "fanart") is not None


lastp = sorted(
    (k for k in keys if played(k)),
    key=lambda k: games[k].findtext("lastplayed"),
    reverse=True,
)


def genres(k):
    return {x.strip().lower() for x in re.split(r"[/,]", games[k].findtext("genre", "")) if x.strip()}


def similar(base, n=14):
    gb = genres(base)
    cb = {c for c in coll_names if base in collections[c]}
    cand = []
    for k in keys:
        if k == base or played(k):
            continue
        sc = (
            2 * len(gb & genres(k))
            + 3 * sum(1 for c in cb if k in collections[c])
            + rating(k) * 2
            + (1 if art_ok(k) else 0)
        )
        if gb & genres(k) or any(k in collections[c] for c in cb):
            cand.append((sc, k))
    return [k for _, k in sorted(cand, reverse=True)[:n]]


def diverse(ks, n, per_sys=2):
    out, cnt = [], defaultdict(int)
    for k in ks:
        s = k.split("/")[0]
        if cnt[s] < per_sys:
            out.append(k)
            cnt[s] += 1
        if len(out) >= n:
            break
    return out


top = diverse(sorted((k for k in keys if art_ok(k)), key=rating, reverse=True), 16)
pepites = diverse(
    sorted(
        (
            k
            for k in keys
            if not played(k)
            and art_ok(k)
            and rating(k) >= 0.8
            and (
                fav(k)
                or any(
                    k in collections[c]
                    for c in (
                        "Pépites rétro",
                        "RPG",
                        "Plateforme",
                        "Aventure et Action",
                    )
                )
            )
        ),
        key=rating,
        reverse=True,
    ),
    14,
    3,
)
canape = [k for k in collections.get("Canapé", []) if k in gid][:16]
bases = []
for k in lastp:
    if games[k].findtext("genre") and not any(genres(k) == genres(b) for b in bases):
        bases.append(k)
    if len(bases) == 2:
        break

home = [
    {
        "t": "Continuer",
        "k": "continue",
        "st": "wide",
        "g": [gid[k] for k in lastp[:12]],
    },
    {"t": "Tes favoris", "k": "fav", "st": "poster"},
    {
        "t": f"Parce que tu as joué à {games[bases[0]].findtext('name')}",
        "st": "poster",
        "g": [gid[k] for k in similar(bases[0])],
    },
    {"t": "Consoles", "k": "systems", "st": "system"},
    {"t": "Les mieux notés", "st": "wide", "g": [gid[k] for k in top]},
    {"t": "À plusieurs sur le canapé", "st": "wide", "g": [gid[k] for k in canape]},
    {"t": "Collections", "k": "collections", "st": "collection"},
    {"t": "Pépites jamais lancées", "st": "wide", "g": [gid[k] for k in pepites]},
]
if len(bases) > 1:
    home.append(
        {
            "t": f"Parce que tu as joué à {games[bases[1]].findtext('name')}",
            "st": "poster",
            "g": [gid[k] for k in similar(bases[1])],
        }
    )
for c in ("Pokémon", "Mario", "Zelda"):
    if c in collections:
        ms = sorted(
            (k for k in collections[c] if k in gid),
            key=lambda k: games[k].findtext("releasedate", ""),
            reverse=True,
        )
        home.append(
            {
                "t": c,
                "st": "poster",
                "g": [gid[k] for k in ms[:16]],
                "coll": coll_names.index(c),
            }
        )

# wide thumbnails for "wide" rows: pack loaded at start-up
home_bin = Bin("home")
wide = {i for r in home if r["st"] == "wide" for i in r["g"]}
for i in wide:
    k = keys[i]
    src = media(k, "fanart") or media(k, "screenshots") or media(k, "covers")
    out_games[i]["t"] = home_bin.add(webp(src, 560, 62))
    lg = media(k, "marquees")
    if lg:
        out_games[i]["tl"] = home_bin.add(webp(lg, 360, 80))

# collections: artwork = best-rated game with fanart (favorites first)
GROUPES = {
    "Séries": [
        "Pokémon",
        "Mario",
        "Zelda",
        "Kirby",
        "Donkey Kong",
        "Metroid",
        "Animal Crossing",
        "Sonic",
        "Mega Man",
        "Final Fantasy",
        "Dragon Ball",
        "Harry Potter",
        "Super-héros",
        "Mascottes PlayStation",
    ],
    "Genres": [
        "Aventure et Action",
        "Plateforme",
        "RPG",
        "Baston",
        "Beat'em up et Coop",
        "Course et Glisse",
        "Sport",
        "Football",
        "Shoot'em up",
        "Stratégie et Tactique",
        "Frissons",
    ],
    "À plusieurs": ["Canapé", "Multi Casual"],
    "Studios": ["Level-5", "Rockstar"],
    "Pour toi": ["En cours", "Nouveautés", "Pépites rétro"],
}
out_cols = []
for i, c in enumerate(coll_names):
    ms = [k for k in collections[c] if k in gid]
    if not ms:
        continue
    best = max(ms, key=lambda k: (art_ok(k), fav(k), rating(k)))
    src = media(best, "fanart") or media(best, "screenshots") or media(best, "covers")
    grp = next((gname for gname, lst in GROUPES.items() if c in lst), "Autres")
    out_cols.append(
        {
            "i": i,
            "n": c,
            "grp": grp,
            "total": len(collections[c]),
            "img": home_bin.add(webp(src, 640, 62)),
            "sh": 0 if art_ok(best) else 1,
        }
    )

out_sys = []
for s, name, maker, year in SYSTEMS:
    if not sys_total.get(s):
        continue
    art = CANVAS / "carousel-icons-art/dark" / f"{s}.webp"
    svg = CANVAS / "system-logo" / f"{s}.svg"
    out_sys.append(
        {
            "id": s,
            "n": name,
            "mk": maker,
            "yr": year,
            "total": sys_total[s],
            "img": home_bin.add(webp(art, 460, 70, crop=(52, 55, 748, 751))) if art.exists() else None,
            "svg": svg.read_text(encoding="utf-8") if svg.exists() else None,
        }
    )

sizes = {b.name: b.save() for b in [home_bin, *cov_bins.values(), *art_bins.values()]}
data = {
    "games": out_games,
    "home": home,
    "cols": out_cols,
    "colNames": coll_names,
    "systems": out_sys,
}
(OUT / "data.json").write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print(
    len(out_games),
    "games",
    len(sizes),
    "packs",
    sum(sizes.values()) // 1024 // 1024,
    "MB; home",
    sizes["home"] // 1024,
    "KB",
)
print("data.json", (OUT / "data.json").stat().st_size // 1024, "KB")
for r in home:
    print(r["t"], len(r.get("g", [])))
