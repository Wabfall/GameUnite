// The library of the README screenshots: made-up games (no real title, cover or logo) with art
// drawn here by Chromium (art.ts: a poster scene, a logo and a pixel-art screen per game), in the same ES-DE layout as the end-to-end fixture, so the core imports
// it the same way. `npm run readme:shots` uses it (readme.spec.ts).
import type { Browser } from "@playwright/test";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Fixture } from "../fixture";
import { coverHtml, fanartHtml, logoHtml, screenshotHtml } from "./art";
import { LOOKS } from "./games";
import { gameTexts } from "./i18n";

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

function games(system: string, r: () => number, lang: string): Game[] {
  return TITLES[system].map((name, i) => ({
    name,
    ...gameTexts(lang, name, LOOKS[name].genre),
    year: 1990 + Math.floor(r() * 12),
    developer: DEVS[Math.floor(r() * DEVS.length)],
    players: 1 + Math.floor(r() * 4),
    rating: 0.6 + r() * 0.4,
    favorite: i === 2 || (system === "psx" && i === 0),
    playedDaysAgo: i === 0 ? Math.floor(r() * 6) : undefined,
  }));
}

async function draw(browser: Browser, file: string, w: number, h: number, html: string): Promise<void> {
  const page = await browser.newPage({ viewport: { width: w, height: h } });
  await page.setContent(html);
  const png = file.endsWith(".png");
  await page.screenshot({ path: file, type: png ? "png" : "jpeg", quality: png ? undefined : 90, omitBackground: png });
  await page.close();
}

/** Writes the library under `root` and returns it as a fixture for `start()`. The games' genres and
 *  descriptions are in `lang` (i18n.ts; English for the README), the dates before `now`. */
export async function makeReadmeLibrary(
  root: string,
  browser: Browser,
  lang = "en",
  now = Date.now(),
): Promise<Fixture> {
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
  for (const id of ids) {
    const media = (k: string) => join(esdeData, "downloaded_media", id, k);
    const gl = join(esdeData, "gamelists", id);
    for (const d of [join(roms, id), gl, media("covers"), media("screenshots"), media("fanart"), media("marquees")])
      mkdirSync(d, { recursive: true });
    const entries: string[] = [];
    for (const g of games(id, r, lang)) {
      const stem = `${g.name} (Europe)`;
      writeFileSync(join(roms, id, `${stem}.zip`), g.name);
      const look = LOOKS[g.name];
      await draw(
        browser,
        join(media("covers"), `${stem}.jpg`),
        640,
        900,
        coverHtml(g.name, look, id, FULLNAMES[id], 640, 900),
      );
      await draw(browser, join(media("fanart"), `${stem}.jpg`), 1920, 1080, fanartHtml(g.name, look, 1920, 1080));
      await draw(browser, join(media("screenshots"), `${stem}.jpg`), 640, 480, screenshotHtml(g.name, look, 640, 480));
      await draw(browser, join(media("marquees"), `${stem}.png`), 1000, 400, logoHtml(g.name, look, 1000, 400));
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
    // Every store off: the games really installed on this machine stay out of the pictures.
    pcGames: {
      steam: false,
      epic: false,
      ubisoft: false,
      gog: false,
      ea: false,
      battlenet: false,
      xbox: false,
      riot: false,
      ankama: false,
      minecraft: false,
      amazon: false,
      itch: false,
      rockstar: false,
      hoyoverse: false,
      wargaming: false,
      roblox: false,
      lutris: false,
      launchers: false,
      local: false,
      showOwned: false,
    },
    screensaver: { delayMin: 0 },
    launch: { minimizeOnLaunch: false, returnToFront: false },
    scraper: { sources: [] },
  };
  writeFileSync(join(data, "settings.json"), JSON.stringify(settings, null, 2));
  return { root, data, esdeData, roms };
}
