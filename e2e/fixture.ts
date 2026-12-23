// A test library in ES-DE's layout, generated for each test: systems, games with metadata,
// covers, a custom collection, a manual and fake emulators (cmd.exe) that play, crash or are
// missing. Nothing here touches the user's own ES-DE or GameUnite.

import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { deflateSync } from "node:zlib";

export interface FixtureGame {
  file: string;
  name: string;
  genre: string;
  rating: number;
  players: number;
  year: number;
  developer: string;
  favorite?: boolean;
  playcount?: number;
  /** ES-DE date, `20261108T213000`. */
  lastplayed?: string;
  desc?: string;
  manual?: boolean;
  kidgame?: boolean;
}

export interface FixtureSystem {
  id: string;
  fullname: string;
  ext: string;
  commands: [label: string, command: string][];
  games: FixtureGame[];
}

const WINDOWS = process.platform === "win32";
/** ES-DE's folder of bundled systems for this platform (`resources/systems/<key>`). */
const PLATFORM = WINDOWS ? "windows" : process.platform === "darwin" ? "macos" : "linux";

/** The shell (cmd.exe, sh elsewhere) "plays" for `s` seconds; `OS-SHELL2` is another shell
 * (32-bit cmd.exe, bash on macOS, sh on Linux): the emulator choice lists one entry per program, so an
 * alternative must be another program. */
const play = (s: number, emu = "OS-SHELL") =>
  WINDOWS ? `%HIDEWINDOW% %EMULATOR_${emu}% /C ping -n ${s + 1} 127.0.0.1 >nul` : `%EMULATOR_${emu}% -c "sleep ${s}"`;
const SHELL2 = WINDOWS
  ? `<rule type="staticpath"><entry>${process.env.SystemRoot ?? "C:\\Windows"}\\SysWOW64\\cmd.exe</entry></rule>`
  : // GameUnite's own rules make OS-SHELL zsh on macOS (bash on Linux): another one here.
    `<rule type="systempath"><entry>${process.platform === "darwin" ? "bash" : "sh"}</entry></rule>`;
/** The shell ends at once with code 3. */
const crash = WINDOWS ? "%HIDEWINDOW% %EMULATOR_OS-SHELL% /C exit 3" : `%EMULATOR_OS-SHELL% -c "exit 3"`;

const GENRES = ["Plates-formes", "RPG", "Course", "Action", "Puzzle", "Sport"];
const DEVS = ["Nintendo", "Capcom", "Konami", "Sega", "Square"];

/** `n` games named `<prefix> <letter><i>`, spread over the alphabet. */
function games(prefix: string, n: number, extra: (i: number) => Partial<FixtureGame> = () => ({})): FixtureGame[] {
  const letters = "ABCDEFGHIJKLMNOPRSTVWZ";
  return Array.from({ length: n }, (_, i) => {
    const letter = letters[i % letters.length];
    const name = `${letter}${prefix} ${String(i + 1).padStart(2, "0")}`;
    return {
      file: `${name}.zip`,
      name,
      genre: GENRES[i % GENRES.length],
      rating: 0.4 + ((i * 7) % 6) / 10,
      players: (i % 4) + 1,
      year: 1988 + (i % 12),
      developer: DEVS[i % DEVS.length],
      desc: `${name} est un jeu de test numéro ${i + 1}, généré pour les essais de bout en bout de GameUnite.`,
      ...extra(i),
    };
  });
}

export const SYSTEMS: FixtureSystem[] = [
  {
    id: "snes",
    fullname: "Nintendo SNES (Super Nintendo)",
    ext: ".zip",
    commands: [
      ["Joue 5 s", play(5)],
      ["Joue 2 s", play(2, "OS-SHELL2")],
      ["Absent", "%EMULATOR_NOPE% %ROM%"],
    ],
    games: [
      {
        file: "ActRaiser (France).zip",
        name: "ActRaiser",
        genre: "Action / Plates-formes",
        rating: 0.82,
        players: 1,
        year: 1990,
        developer: "Quintet",
        favorite: true,
        playcount: 3,
        lastplayed: "20261108T213000",
        desc: "ActRaiser est un jeu de gestion et de plates-formes.",
        manual: true,
        kidgame: true,
      },
      {
        file: "Super Metroid (Europe).zip",
        name: "Super Metroid",
        genre: "Action / Aventure",
        rating: 0.96,
        players: 1,
        year: 1994,
        developer: "Nintendo",
        playcount: 1,
        lastplayed: "20261101T100000",
      },
      ...games("Snes", 28, (i) => ({ favorite: i % 9 === 0, kidgame: i % 2 === 0 })),
    ],
  },
  {
    id: "megadrive",
    fullname: "Sega Mega Drive",
    ext: ".zip",
    commands: [["Joue 5 s", play(5)]],
    games: games("Mega", 14, (i) => ({ favorite: i === 3 })),
  },
  {
    id: "n64",
    fullname: "Nintendo 64",
    ext: ".zip",
    // Closes at once with code 3: the launch error screen.
    commands: [
      ["Plante", crash],
      ["Joue 5 s", play(5, "OS-SHELL2")],
    ],
    games: games("Crash", 4),
  },
  {
    id: "psx",
    fullname: "Sony PlayStation",
    ext: ".zip",
    commands: [["Introuvable", "%EMULATOR_NOPE% %ROM%"]],
    games: games("Psx", 3),
  },
  {
    // Multi-disc: the .m3u is the game, its discs are not listed.
    id: "segacd",
    fullname: "Sega Mega-CD",
    ext: ".m3u .chd",
    commands: [["Joue 2 s", play(2)]],
    games: [
      {
        file: "Snatcher.m3u",
        name: "Snatcher",
        genre: "Aventure",
        rating: 0.9,
        players: 1,
        year: 1994,
        developer: "Konami",
      },
    ],
  },
  {
    id: "gb",
    fullname: "Nintendo Game Boy",
    ext: ".zip",
    commands: [["Joue 5 s", play(5)]],
    games: games("Boy", 8, (i) => ({ players: i < 4 ? 4 : 1 })),
  },
];

/** Custom collection written as ES-DE's `custom-Canapé.cfg`. */
export const COUCH: [system: string, file: string][] = [
  ["snes", "ActRaiser (France).zip"],
  ["snes", "Super Metroid (Europe).zip"],
  ["megadrive", SYSTEMS[1].games[0].file],
];

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** A plain colored PNG. */
export function png(w: number, h: number, [r, g, b]: [number, number, number]): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (buf: Buffer) => {
    let c = 0xffffffff;
    for (const x of buf) c = crcTable[(c ^ x) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const c = Buffer.alloc(4);
    c.writeUInt32BE(crc(td));
    return Buffer.concat([len, td, c]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0);
  ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  const row = Buffer.alloc(1 + w * 3);
  for (let x = 0; x < w; x++) row.set([r, g, b], 1 + x * 3);
  const raw = Buffer.concat(Array.from({ length: h }, () => row));
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** A PDF with a title, of one page or of the same one several times. */
export function pdf(title: string, pages = 1): string {
  const objs = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    `<< /Type /Pages /Kids [${["3 0 R", ...Array.from({ length: pages - 1 }, (_, i) => `${i + 6} 0 R`)].join(" ")}] /Count ${pages} >>`,
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 400] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    null,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  for (let i = 1; i < pages; i++) objs.push(objs[2]);
  const stream = `BT /F1 18 Tf 30 350 Td (${title}) Tj ET`;
  objs[3] = `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`;
  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  objs.forEach((o, i) => {
    offsets.push(out.length);
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
  out += offsets.map((o) => `${String(o).padStart(10, "0")} 00000 n \n`).join("");
  out += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return out;
}

export interface Fixture {
  root: string;
  /** GameUnite's data folder (`GAMEUNITE_DATA_DIR`). */
  data: string;
  esdeData: string;
  roms: string;
}

const COLORS: [number, number, number][] = [
  [200, 60, 60],
  [60, 140, 200],
  [70, 170, 90],
  [190, 150, 50],
  [140, 80, 180],
];

/** Writes the whole library under `root`; `settings` is merged into GameUnite's settings.json;
 * `videos` (`snes/ActRaiser (France)`) get the test preview video. */
/** Event scripts: `.bat` on Windows, Python elsewhere (the only kind macOS and Linux run). */
export const SCRIPT_EXT = WINDOWS ? "bat" : "py";

export function makeFixture(root: string, settings: Record<string, unknown> = {}, videos: string[] = []): Fixture {
  const app = join(root, "esde-app");
  const esdeData = join(root, "ES-DE");
  const roms = join(root, "roms");
  const data = join(root, "gameunite");
  const sysDir = join(app, "resources", "systems", PLATFORM);
  for (const d of [sysDir, join(esdeData, "settings"), join(esdeData, "collections"), data])
    mkdirSync(d, { recursive: true });
  writeFileSync(join(app, "ES-DE.exe"), "");

  const systems = SYSTEMS.map(
    (s) => `  <system>
    <name>${s.id}</name>
    <fullname>${esc(s.fullname)}</fullname>
    <path>%ROMPATH%${WINDOWS ? "\\" : "/"}${s.id}</path>
    <extension>${s.ext} ${s.ext.toUpperCase()}</extension>
${s.commands.map(([l, c]) => `    <command label="${esc(l)}">${esc(c)}</command>`).join("\n")}
    <platform>${s.id}</platform>
    <theme>${s.id}</theme>
  </system>`,
  ).join("\n");
  writeFileSync(join(sysDir, "es_systems.xml"), `<?xml version="1.0"?>\n<systemList>\n${systems}\n</systemList>\n`);
  writeFileSync(
    join(sysDir, "es_find_rules.xml"),
    `<?xml version="1.0"?>\n<ruleList>\n  <emulator name="OS-SHELL">\n    <rule type="systempath"><entry>${WINDOWS ? "cmd.exe" : "sh"}</entry></rule>\n  </emulator>\n  <emulator name="OS-SHELL2">\n    ${SHELL2}\n  </emulator>\n</ruleList>\n`,
  );
  writeFileSync(
    join(esdeData, "settings", "es_settings.xml"),
    `<?xml version="1.0"?>\n<string name="CollectionSystemsCustom" value="Canapé" />\n<string name="MediaDirectory" value="" />\n<string name="ROMDirectory" value="${esc(roms)}" />\n`,
  );

  SYSTEMS.forEach((s, si) => {
    const dir = join(roms, s.id);
    const gl = join(esdeData, "gamelists", s.id);
    const covers = join(esdeData, "downloaded_media", s.id, "covers");
    const manuals = join(esdeData, "downloaded_media", s.id, "manuals");
    const shots = join(esdeData, "downloaded_media", s.id, "screenshots");
    for (const d of [dir, gl, covers, manuals, shots]) mkdirSync(d, { recursive: true });
    const entries = s.games.map((g, gi) => {
      if (g.file.endsWith(".m3u")) {
        const stem = g.file.slice(0, -4);
        const discs = [1, 2].map((n) => `${stem} (Disc ${n}).chd`);
        mkdirSync(join(dir, "discs"), { recursive: true });
        for (const d of discs) writeFileSync(join(dir, "discs", d), `disc ${d}`);
        writeFileSync(join(dir, g.file), discs.map((d) => `discs/${d}`).join("\n") + "\n");
      } else writeFileSync(join(dir, g.file), `test rom ${g.name}`);
      const stem = g.file.replace(/\.[^.]+$/, "");
      const c = COLORS[(si + gi) % COLORS.length];
      writeFileSync(join(covers, `${stem}.png`), png(30, 40, c));
      // A screenshot for one game in three: illustrations of the home and the screensaver.
      if (gi % 3 === 0) writeFileSync(join(shots, `${stem}.png`), png(64, 36, COLORS[(si + gi + 2) % COLORS.length]));
      if (g.manual) writeFileSync(join(manuals, `${stem}.pdf`), pdf(`Manuel ${g.name}`));
      const f = (tag: string, v: unknown) =>
        v === undefined || v === false ? "" : `\t\t<${tag}>${esc(String(v))}</${tag}>\n`;
      return (
        `\t<game>\n\t\t<path>./${esc(g.file)}</path>\n` +
        f("name", g.name) +
        f("desc", g.desc) +
        f("releasedate", `${g.year}0615T000000`) +
        f("developer", g.developer) +
        f("publisher", g.developer) +
        f("genre", g.genre) +
        f("players", g.players) +
        f("rating", g.rating.toFixed(2)) +
        f("favorite", g.favorite ? "true" : undefined) +
        f("kidgame", g.kidgame ? "true" : undefined) +
        f("playcount", g.playcount) +
        f("lastplayed", g.lastplayed) +
        `\t</game>\n`
      );
    });
    writeFileSync(join(gl, "gamelist.xml"), `<?xml version="1.0"?>\n<gameList>\n${entries.join("")}</gameList>\n`);
  });
  for (const v of videos) {
    const [sys, stem] = v.split("/");
    const dir = join(esdeData, "downloaded_media", sys, "videos");
    mkdirSync(dir, { recursive: true });
    copyFileSync(join(__dirname, "assets", "preview.mp4"), join(dir, `${stem}.mp4`));
  }

  writeFileSync(
    join(esdeData, "collections", "custom-Canapé.cfg"),
    COUCH.map(([s, f]) => `%ROMPATH%/${s}/${f}`).join("\n") + "\n",
  );

  const base = {
    esdeDataDir: esdeData,
    esdeInstallDir: app,
    romDir: roms,
    // The suite asserts the French UI strings (the UI ships in French and English).
    language: "fr",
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
  writeFileSync(join(data, "settings.json"), JSON.stringify(deepMerge(base, settings), null, 2));
  return { root, data, esdeData, roms };
}

function deepMerge(a: Record<string, unknown>, b: Record<string, unknown>): Record<string, unknown> {
  const out: Record<string, unknown> = { ...a };
  for (const [k, v] of Object.entries(b)) {
    const cur = out[k];
    out[k] =
      v && typeof v === "object" && !Array.isArray(v) && cur && typeof cur === "object" && !Array.isArray(cur)
        ? deepMerge(cur as Record<string, unknown>, v as Record<string, unknown>)
        : v;
  }
  return out;
}

/** All games, flat, with their system. */
export const ALL_GAMES = SYSTEMS.flatMap((s) => s.games.map((g) => ({ ...g, system: s.id })));
