// The library of the README screenshots: made-up games (no real title, cover or logo) with art
// drawn here by Chromium, in the same ES-DE layout as the end-to-end fixture, so the core imports
// it the same way. `npm run readme:shots` uses it (readme.spec.ts).
import type { Browser } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Fixture } from "../fixture";

const WINDOWS = process.platform === "win32";
const PLATFORM = WINDOWS ? "windows" : process.platform === "darwin" ? "macos" : "linux";

interface Game {
  name: string;
  genre: string;
  year: number;
  developer: string;
  players: number;
  rating: number;
  desc: string;
  favorite?: boolean;
  /** Days ago, for the Continue row. */
  playedDaysAgo?: number;
}

const DEVS = ["Lumen Works", "Small Moon", "Northwind", "Kite & Key", "Atelier Ondes", "Bright Hollow"];
const GENRES = ["Platform", "Racing", "Puzzle", "Adventure", "Action RPG", "Shoot'em up", "Sports", "Fighting"];

/** Every title is made up for these screenshots. */
const TITLES: Record<string, string[]> = {
  snes: [
    "Lantern Valley",
    "Copper Comet",
    "Moss & Mortar",
    "Sky Orchard",
    "Rune Sprint",
    "Hollow Bell",
    "Velvet Circuit",
    "Paper Planets",
  ],
  megadrive: [
    "Neon Harbor",
    "Dust Riders",
    "Tidebreaker",
    "Crimson Kite",
    "Ironwood Keep",
    "Quiet Thunder",
    "Orbit Café",
    "Mirage Market",
  ],
  psx: [
    "Echo Forge",
    "Glass Meridian",
    "Ember Coast",
    "Clockwork Garden",
    "Starfall Rally",
    "Nova Brigade",
    "Little Lighthouse",
    "Polar Signal",
  ],
  gba: [
    "Pixel Pilgrims",
    "Sunset Drift",
    "Pocket Comets",
    "Maple Wizards",
    "Tin Soldiers",
    "Bramble Run",
    "Lucky Lagoon",
    "Foxglove",
  ],
  n64: [
    "Cloud Courier",
    "Granite Cup",
    "Wild Static",
    "Marble Kings",
    "Harbor Lights",
    "Sprout Squad",
    "Tumble Town",
    "Violet Peak",
  ],
  arcade: [
    "Meteor Lane",
    "Brass Fury",
    "Chrome Dragon",
    "Night Patrol",
    "Bubble Siege",
    "Turbo Owl",
    "Laser Lotus",
    "Iron Hare",
  ],
};
/** The label of each system's command, as ES-DE names its emulators (the command only waits). */
const EMULATORS: Record<string, string> = {
  snes: "Snes9x",
  megadrive: "Genesis Plus GX",
  psx: "DuckStation",
  gba: "mGBA",
  n64: "Mupen64Plus",
  arcade: "MAME",
};
const FULLNAMES: Record<string, string> = {
  snes: "Super Nintendo",
  megadrive: "Mega Drive",
  psx: "PlayStation",
  gba: "Game Boy Advance",
  n64: "Nintendo 64",
  arcade: "Arcade",
};

function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

function games(system: string, r: () => number): Game[] {
  return TITLES[system].map((name, i) => ({
    name,
    genre: GENRES[Math.floor(r() * GENRES.length)],
    year: 1990 + Math.floor(r() * 12),
    developer: DEVS[Math.floor(r() * DEVS.length)],
    players: 1 + Math.floor(r() * 4),
    rating: 0.6 + r() * 0.4,
    desc:
      `${name} is a made-up game for GameUnite's screenshots. ` +
      `Explore hand-drawn worlds, find every secret and race your friends to the end, ` +
      `on the couch, with a controller in hand.`,
    favorite: i === 2 || (system === "psx" && i === 0),
    playedDaysAgo: i === 0 ? Math.floor(r() * 6) : undefined,
  }));
}

/** An HTML page of `w`×`h` for one picture: cover (title on it), fanart or screenshot. */
function artHtml(kind: "cover" | "fanart" | "screenshot", title: string, system: string, r: () => number): string {
  const h1 = Math.floor(r() * 360);
  const h2 = (h1 + 40 + Math.floor(r() * 80)) % 360;
  const shapes = Array.from({ length: 7 }, () => {
    const s = 20 + r() * 60;
    return `<div style="position:absolute;left:${r() * 100}%;top:${r() * 100}%;width:${s}%;aspect-ratio:1;border-radius:${r() < 0.5 ? "50%" : "18%"};background:hsla(${(h1 + r() * 120) % 360},90%,${55 + r() * 25}%,${0.18 + r() * 0.3});transform:translate(-50%,-50%) rotate(${r() * 90}deg)"></div>`;
  }).join("");
  const text =
    kind === "cover"
      ? `<div style="position:absolute;inset:auto 8% 9% 8%;font:800 76px/0.95 'Avenir Next','Segoe UI',Helvetica,sans-serif;color:#fff;letter-spacing:-1px;text-shadow:0 4px 24px rgba(0,0,0,.35)">${esc(title)}</div>
         <div style="position:absolute;top:6%;left:8%;font:700 24px 'Avenir Next','Segoe UI',Helvetica,sans-serif;color:rgba(255,255,255,.85);letter-spacing:4px;text-transform:uppercase">${esc(FULLNAMES[system])}</div>`
      : kind === "screenshot"
        ? `<div style="position:absolute;left:0;right:0;bottom:0;height:22%;background:repeating-linear-gradient(90deg,hsl(${h2},60%,30%) 0 32px,hsl(${h2},60%,24%) 32px 64px)"></div>`
        : "";
  return `<!doctype html><html><body style="margin:0"><div id="art" style="position:relative;overflow:hidden;width:100vw;height:100vh;background:linear-gradient(${Math.floor(r() * 360)}deg,hsl(${h1},70%,${kind === "fanart" ? 22 : 38}%),hsl(${h2},80%,${kind === "fanart" ? 12 : 22}%))">${shapes}${text}</div></body></html>`;
}

async function draw(browser: Browser, file: string, w: number, h: number, html: string): Promise<void> {
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  await page.setContent(html);
  await page.screenshot({ path: file, type: "jpeg", quality: 88 });
  await page.close();
}

/** Writes the library under `root` and returns it as a fixture for `start()`. */
export async function makeReadmeLibrary(root: string, browser: Browser): Promise<Fixture> {
  const app = join(root, "esde-app");
  const esdeData = join(root, "ES-DE");
  const roms = join(root, "roms");
  const data = join(root, "gameunite");
  const sysDir = join(app, "resources", "systems", PLATFORM);
  for (const d of [sysDir, join(esdeData, "settings"), join(esdeData, "collections"), data])
    mkdirSync(d, { recursive: true });
  writeFileSync(join(app, "ES-DE.exe"), "");

  const ids = Object.keys(TITLES);
  const play = WINDOWS
    ? "%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 6 127.0.0.1 >nul"
    : `%EMULATOR_OS-SHELL% -c "sleep 5"`;
  const systems = ids
    .map(
      (id) => `  <system>
    <name>${id}</name>
    <fullname>${esc(FULLNAMES[id])}</fullname>
    <path>%ROMPATH%${WINDOWS ? "\\" : "/"}${id}</path>
    <extension>.zip .ZIP</extension>
    <command label="${EMULATORS[id]}">${esc(play)}</command>
    <platform>${id}</platform>
    <theme>${id}</theme>
  </system>`,
    )
    .join("\n");
  writeFileSync(join(sysDir, "es_systems.xml"), `<?xml version="1.0"?>\n<systemList>\n${systems}\n</systemList>\n`);
  writeFileSync(
    join(sysDir, "es_find_rules.xml"),
    `<?xml version="1.0"?>\n<ruleList>\n  <emulator name="OS-SHELL">\n    <rule type="systempath"><entry>${WINDOWS ? "cmd.exe" : "sh"}</entry></rule>\n  </emulator>\n</ruleList>\n`,
  );
  writeFileSync(
    join(esdeData, "settings", "es_settings.xml"),
    `<?xml version="1.0"?>\n<string name="CollectionSystemsCustom" value="" />\n<string name="MediaDirectory" value="" />\n<string name="ROMDirectory" value="${esc(roms)}" />\n`,
  );

  const r = rng(7);
  const now = Date.now();
  for (const id of ids) {
    const media = (k: string) => join(esdeData, "downloaded_media", id, k);
    const gl = join(esdeData, "gamelists", id);
    for (const d of [join(roms, id), gl, media("covers"), media("screenshots"), media("fanart")])
      mkdirSync(d, { recursive: true });
    const entries: string[] = [];
    for (const g of games(id, r)) {
      const stem = `${g.name} (Europe)`;
      writeFileSync(join(roms, id, `${stem}.zip`), g.name);
      await draw(browser, join(media("covers"), `${stem}.jpg`), 640, 900, artHtml("cover", g.name, id, r));
      await draw(browser, join(media("fanart"), `${stem}.jpg`), 1920, 1080, artHtml("fanart", g.name, id, r));
      await draw(browser, join(media("screenshots"), `${stem}.jpg`), 640, 480, artHtml("screenshot", g.name, id, r));
      const played =
        g.playedDaysAgo === undefined ? undefined : new Date(now - g.playedDaysAgo * 86_400_000 - 3_600_000);
      const es = (d: Date) => d.toISOString().replace(/[-:]/g, "").slice(0, 15);
      const f = (tag: string, v: unknown) => (v === undefined ? "" : `\t\t<${tag}>${esc(String(v))}</${tag}>\n`);
      entries.push(
        `\t<game>\n\t\t<path>./${esc(stem)}.zip</path>\n` +
          f("name", g.name) +
          f("desc", g.desc) +
          f("releasedate", `${g.year}0615T000000`) +
          f("developer", g.developer) +
          f("publisher", g.developer) +
          f("genre", g.genre) +
          f("players", g.players) +
          f("rating", g.rating.toFixed(2)) +
          f("favorite", g.favorite ? "true" : undefined) +
          f("playcount", played ? 3 : undefined) +
          f("lastplayed", played ? es(played) : undefined) +
          `\t</game>\n`,
      );
    }
    writeFileSync(join(gl, "gamelist.xml"), `<?xml version="1.0"?>\n<gameList>\n${entries.join("")}</gameList>\n`);
  }

  const settings = {
    esdeDataDir: esdeData,
    esdeInstallDir: app,
    romDir: roms,
    language: "en",
    pcGames: {
      steam: false,
      epic: false,
      ubisoft: false,
      gog: false,
      ea: false,
      battlenet: false,
      xbox: false,
      showOwned: false,
    },
    screensaver: { delayMin: 0 },
    launch: { minimizeOnLaunch: false, returnToFront: false },
    scraper: { sources: [] },
  };
  writeFileSync(join(data, "settings.json"), JSON.stringify(settings, null, 2));
  return { root, data, esdeData, roms };
}
