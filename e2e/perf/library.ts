// A large test library for the performance bench: by default 3,000 games over 30 systems
// (one system of 1,000, like a full arcade set), with media at real sizes: 640×900 covers,
// 640×480 screenshots, 1920×1080 fanart and 640×480 preview videos. Same ES-DE layout and
// settings as the end-to-end fixture, so the core imports it the same way.

import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, linkSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Fixture } from "../fixture";

const WINDOWS = process.platform === "win32";
const PLATFORM = WINDOWS ? "windows" : process.platform === "darwin" ? "macos" : "linux";
const ASSETS = join(__dirname, "assets");

/** The 30 systems: the first one holds a third of the games. */
const SYSTEM_IDS = [
  "arcade",
  "snes",
  "nes",
  "megadrive",
  "n64",
  "psx",
  "ps2",
  "gba",
  "gb",
  "gbc",
  "nds",
  "n3ds",
  "gc",
  "wii",
  "switch",
  "psp",
  "segacd",
  "saturn",
  "dreamcast",
  "mastersystem",
  "gamegear",
  "pcengine",
  "neogeo",
  "atari2600",
  "atari7800",
  "lynx",
  "ngpc",
  "wonderswan",
  "32x",
  "c64",
];

const WORDS = [
  "Super",
  "Mega",
  "Dragon",
  "Quest",
  "Legend",
  "Star",
  "Fighter",
  "Racing",
  "Dungeon",
  "Shadow",
  "Metal",
  "Soul",
  "Night",
  "Ninja",
  "Space",
  "Castle",
  "Hero",
  "World",
  "Tales",
  "Force",
  "Battle",
  "Turbo",
  "Crystal",
  "Thunder",
  "Puzzle",
  "Golf",
  "Kart",
  "Rally",
  "Blade",
  "Ghost",
];
const GENRES = ["Plates-formes", "RPG", "Course", "Action", "Puzzle", "Sport", "Combat", "Shoot'em up", "Aventure"];
const DEVS = ["Nintendo", "Capcom", "Konami", "Sega", "Square", "Namco", "SNK", "Taito", "Hudson", "Irem"];

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** A deterministic pseudo-random sequence: the same library on every run. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s * 1664525 + 1013904223) >>> 0;
    return s / 2 ** 32;
  };
}

/** A 640×480, 30 s H.264 preview (ffmpeg when present), else the e2e suite's small one. */
function previewVideo(dir: string): string {
  const out = join(dir, "preview-640.mp4");
  if (existsSync(out)) return out;
  try {
    execFileSync(
      "ffmpeg",
      [
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=640x480:rate=30",
        "-t",
        "30",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-b:v",
        "1200k",
        out,
      ],
      { stdio: "ignore" },
    );
    return out;
  } catch {
    return join(__dirname, "..", "assets", "preview.mp4");
  }
}

/** Same file under another name: a hard link when possible (3,000 copies stay cheap). */
function place(src: string, dst: string): void {
  try {
    linkSync(src, dst);
  } catch {
    copyFileSync(src, dst);
  }
}

export interface BigLibrary extends Fixture {
  games: number;
  systems: { id: string; games: number }[];
}

export function makeBigLibrary(root: string, total = 3000, settings: Record<string, unknown> = {}): BigLibrary {
  const app = join(root, "esde-app");
  const esdeData = join(root, "ES-DE");
  const roms = join(root, "roms");
  const data = join(root, "gameunite");
  const sysDir = join(app, "resources", "systems", PLATFORM);
  for (const d of [sysDir, join(esdeData, "settings"), join(esdeData, "collections"), data])
    mkdirSync(d, { recursive: true });
  writeFileSync(join(app, "ES-DE.exe"), "");
  const video = previewVideo(root);

  // A third in the first system, the rest spread evenly.
  const first = Math.round(total / 3);
  const rest = SYSTEM_IDS.length - 1;
  const counts = SYSTEM_IDS.map((_, i) =>
    i === 0 ? first : Math.floor((total - first) / rest) + (i - 1 < (total - first) % rest ? 1 : 0),
  );

  const play = WINDOWS
    ? "%HIDEWINDOW% %EMULATOR_OS-SHELL% /C ping -n 6 127.0.0.1 >nul"
    : `%EMULATOR_OS-SHELL% -c "sleep 5"`;
  const systems = SYSTEM_IDS.map(
    (id) => `  <system>
    <name>${id}</name>
    <fullname>${id}</fullname>
    <path>%ROMPATH%${WINDOWS ? "\\" : "/"}${id}</path>
    <extension>.zip .ZIP</extension>
    <command label="Joue 5 s">${esc(play)}</command>
    <platform>${id}</platform>
    <theme>${id}</theme>
  </system>`,
  ).join("\n");
  writeFileSync(join(sysDir, "es_systems.xml"), `<?xml version="1.0"?>\n<systemList>\n${systems}\n</systemList>\n`);
  writeFileSync(
    join(sysDir, "es_find_rules.xml"),
    `<?xml version="1.0"?>\n<ruleList>\n  <emulator name="OS-SHELL">\n    <rule type="systempath"><entry>${WINDOWS ? "cmd.exe" : "sh"}</entry></rule>\n  </emulator>\n</ruleList>\n`,
  );
  writeFileSync(
    join(esdeData, "settings", "es_settings.xml"),
    `<?xml version="1.0"?>\n<string name="CollectionSystemsCustom" value="" />\n<string name="MediaDirectory" value="" />\n<string name="ROMDirectory" value="${esc(roms)}" />\n`,
  );

  const r = rng(42);
  let n = 0;
  SYSTEM_IDS.forEach((id, si) => {
    const dir = join(roms, id);
    const gl = join(esdeData, "gamelists", id);
    const media = (k: string) => join(esdeData, "downloaded_media", id, k);
    for (const d of [dir, gl, media("covers"), media("screenshots"), media("fanart"), media("videos")])
      mkdirSync(d, { recursive: true });
    const entries: string[] = [];
    const names = new Set<string>();
    for (let gi = 0; gi < counts[si]; gi++) {
      n++;
      let name = "";
      do {
        const w = () => WORDS[Math.floor(r() * WORDS.length)];
        name = `${w()} ${w()}${r() < 0.5 ? ` ${Math.floor(r() * 4) + 2}` : ""}`;
      } while (names.has(name));
      names.add(name);
      const file = `${name} (Europe).zip`;
      const stem = file.slice(0, -4);
      writeFileSync(join(dir, file), `rom ${n}`);
      if (r() < 0.95) place(join(ASSETS, "cover.jpg"), join(media("covers"), `${stem}.jpg`));
      if (r() < 0.6) place(join(ASSETS, "screenshot.jpg"), join(media("screenshots"), `${stem}.jpg`));
      if (r() < 0.25) place(join(ASSETS, "fanart.jpg"), join(media("fanart"), `${stem}.jpg`));
      if (r() < 0.08) place(video, join(media("videos"), `${stem}.mp4`));
      const played = r() < 0.05;
      const f = (tag: string, v: unknown) => (v === undefined ? "" : `\t\t<${tag}>${esc(String(v))}</${tag}>\n`);
      entries.push(
        `\t<game>\n\t\t<path>./${esc(file)}</path>\n` +
          f("name", name) +
          f("desc", `${name} est un jeu de test (${n}), généré pour le banc de performance de GameUnite. `.repeat(3)) +
          f("releasedate", `${1985 + Math.floor(r() * 30)}0615T000000`) +
          f("developer", DEVS[Math.floor(r() * DEVS.length)]) +
          f("publisher", DEVS[Math.floor(r() * DEVS.length)]) +
          f("genre", GENRES[Math.floor(r() * GENRES.length)]) +
          f("players", 1 + Math.floor(r() * 4)) +
          f("rating", (0.3 + r() * 0.7).toFixed(2)) +
          f("favorite", r() < 0.03 ? "true" : undefined) +
          f("playcount", played ? 1 + Math.floor(r() * 20) : undefined) +
          f(
            "lastplayed",
            played
              ? `202611${String(1 + Math.floor(r() * 16)).padStart(2, "0")}T2${Math.floor(r() * 4)}0000`
              : undefined,
          ) +
          `\t</game>\n`,
      );
    }
    writeFileSync(join(gl, "gamelist.xml"), `<?xml version="1.0"?>\n<gameList>\n${entries.join("")}</gameList>\n`);
  });

  const base = {
    esdeDataDir: esdeData,
    esdeInstallDir: app,
    romDir: roms,
    language: "fr",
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
    ...settings,
  };
  writeFileSync(join(data, "settings.json"), JSON.stringify(base, null, 2));
  return { root, data, esdeData, roms, games: n, systems: SYSTEM_IDS.map((id, i) => ({ id, games: counts[i] })) };
}
