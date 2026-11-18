"""Adds video clips (20 s, 960 px, with sound) to the most visible games of the prototype."""

import json
import os
import subprocess
import sys
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ES = Path.home() / "scoop/persist/es-de/ES-DE"
V2 = Path(sys.argv[1])
OUT = V2 / "vid"
OUT.mkdir(exist_ok=True)
BUDGET = 150e6
data = json.loads((V2 / "data.json").read_text(encoding="utf-8"))
G = data["games"]

paths = {}
for sysdir in (ES / "gamelists").iterdir():
    t = (sysdir / "gamelist.xml").read_text(encoding="utf-8")
    t = t[t.find("<gameList") :]
    for g in ET.fromstring(t).findall("game"):
        if g.findtext("hidden") != "true":
            paths.setdefault(
                (sysdir.name, g.findtext("name", "")),
                g.findtext("path", "").lstrip("./"),
            )


def video(g):
    f = paths.get((g["s"], g["n"]))
    if not f:
        return None
    stem = f if f.endswith((".ps3", ".wua")) or "." not in f else os.path.splitext(f)[0]
    p = ES / "downloaded_media" / g["s"] / "videos" / (stem + ".mp4")
    return p if p.exists() and p.stat().st_size > 50_000 else None


# priority: home rows, then favorites, played, best rated
order = []
for r in data["home"]:
    order += r.get("g", [])
order += sorted((i for i, g in enumerate(G) if g["f"] or g["lp"]), key=lambda i: -G[i]["r"])
order += sorted(range(len(G)), key=lambda i: -G[i]["r"])
seen, todo = set(), []
for i in order:
    if i in seen:
        continue
    seen.add(i)
    v = video(G[i])
    if v:
        todo.append((i, v))


def enc(item):
    i, src = item
    dst = OUT / f"v{i}.mp4"
    if not dst.exists():
        subprocess.run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-y",
                "-ss",
                "1",
                "-t",
                "15",
                "-i",
                str(src),
                "-vf",
                "scale='min(854,iw)':-2",
                "-c:v",
                "libx264",
                "-preset",
                "slow",
                "-crf",
                "33",
                "-profile:v",
                "main",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-c:a",
                "aac",
                "-b:a",
                "48k",
                "-ac",
                "2",
                str(dst),
            ],
            check=False,
        )
    return i, dst


total, kept = 0, []
with ThreadPoolExecutor(6) as ex:
    batch = 0
    while total < BUDGET and batch * 24 < len(todo):
        for i, dst in ex.map(enc, todo[batch * 24 : (batch + 1) * 24]):
            if dst.exists() and dst.stat().st_size > 10_000 and total + dst.stat().st_size < BUDGET:
                total += dst.stat().st_size
                kept.append(i)
            elif dst.exists():
                dst.unlink()
        batch += 1
for f in OUT.iterdir():
    if int(f.stem[1:]) not in kept:
        f.unlink()
for i in kept:
    G[i]["v"] = f"vid/v{i}.mp4"
(V2 / "data.json").write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
print(len(kept), "videos", round(total / 1e6), "MB out of", len(todo), "available")
