// Installs the emulators with GameUnite and starts a free game in each, on a computer that has
// none of them (.github/workflows/play.yml): the archive, the program's name, the launch line and
// the settings GameUnite writes are then all the real ones.
//
//   node scripts/play-emulators.mjs --cli target/debug/gameunite-cli --out target/play \
//     [--only mgba,ares] [--part 1/3] [--roms /mnt/games] [--mesa <folder>]
//
// For each: `<id>-<system>.png`, the screen while the game runs, to be looked at. The run fails when
// GameUnite cannot install the emulator, or when the game closes by itself.
//
// `--roms`: where the games are, out of the home folder like a Steam Deck's card. `--mesa`: Windows
// computers without a graphics card have no OpenGL; its DLLs, put beside each emulator, draw on the
// processor.
import { spawn, spawnSync } from "node:child_process";
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

/** How long a game must run. */
const PLAY_MS = 20_000;

const gh = (repo, tag, file) => `https://github.com/${repo}/releases/download/${tag}/${file}`;

/** An Atari 2600 cartridge of our own: one color per line. */
export function atari2600() {
  const rom = Buffer.alloc(4096, 0xea);
  // sei, cld, then the page zero is cleared; 3 lines of VSYNC; 255 lines; again.
  const start = [0x78, 0xd8, 0xa2, 0x00, 0x8a, 0x95, 0x00, 0xca, 0xd0, 0xfb];
  const sync = [0xa9, 0x02, 0x85, 0x02, 0x85, 0x00, 0x85, 0x02, 0x85, 0x02, 0x85, 0x02, 0xa9, 0x00, 0x85, 0x00, 0x85, 0x01];
  const lines = [0xa2, 0xff, 0x85, 0x02, 0x86, 0x09, 0xca, 0xd0, 0xf9];
  const again = [0x4c, 0x0a, 0xf0];
  Buffer.from([...start, ...sync, ...lines, ...again]).copy(rom);
  rom.writeUInt16LE(0xf000, 0xffc);
  rom.writeUInt16LE(0xf000, 0xffe);
  return rom;
}

/** An MSX cartridge of our own: it writes one line, then waits. */
export function msx(text = "GAMEUNITE STARTS THIS MSX CARTRIDGE") {
  const rom = Buffer.alloc(16384, 0);
  rom.write("AB", 0);
  rom.writeUInt16LE(0x4010, 2);
  // CHGMOD(0); then CHPUT for each letter; then a loop on itself.
  const code = [0xaf, 0xcd, 0x5f, 0x00, 0x21, 0x40, 0x40, 0x7e, 0xb7, 0x28, 0xfe, 0xcd, 0xa2, 0x00, 0x23, 0x18, 0xf6];
  Buffer.from(code).copy(rom, 0x10);
  rom.write(`${text}\0`, 0x40, "latin1");
  return rom;
}

/** Free games and programs, each from its author's page. `path`: the file in the archive. */
const GAMES = {
  atari2600: { file: "lines.a26", bytes: atari2600 },
  gb: { file: "libbet.gb", url: gh("pinobatch/libbet", "v0.08", "libbet.gb") },
  gba: { file: "240pee.gba", url: gh("pinobatch/240p-test-mini", "v0.23", "240pee_mb.gba") },
  gc: { file: "swiss.dol", url: gh("emukidid/swiss-gc", "v0.7.1", "swiss_r2191.tar.xz"), path: /swiss_r2191\.dol$/ },
  mame: { file: "robby.zip", url: "https://www.mamedev.org/roms/robby/robby.zip" },
  msx1: { file: "line.rom", bytes: msx },
  n3ds: { file: "ftpd.3dsx", url: gh("mtheall/ftpd", "v3.2.1", "ftpd.3dsx") },
  nds: { file: "GodMode9i.nds", url: gh("DS-Homebrew/GodMode9i", "v3.10.0", "GodMode9i.nds") },
  nes: { file: "240pee.nes", url: gh("pinobatch/240p-test-mini", "v0.23", "240pee.nes") },
  psp: {
    file: "CMFileManager.pbp",
    url: gh("joel16/CMFileManager-PSP", "v4.12", "CMFileManager-PSP.zip"),
    path: /EBOOT\.PBP$/i,
  },
  scummvm: {
    file: "sky/sky.scummvm",
    url: "https://downloads.scummvm.org/frs/extras/Beneath%20a%20Steel%20Sky/BASS-Floppy-1.3.zip",
    path: /sky\.dnr$/i,
    folder: true,
  },
  wiiu: { file: "appstore.wuhb", url: gh("ForTheUsers/hb-appstore", "v2.3.2", "appstore.wuhb") },
};

/** What is played. `game: null`: a console that starts nothing without files of its maker, which
 * GameUnite never looks for; the emulator is installed and found only. */
export const RUNS = [
  { id: "ares", game: "nes", with: "ares (Standalone)" },
  { id: "ares", game: "gb", with: "ares (Standalone)" },
  { id: "mgba", game: "gba", with: "mGBA (Standalone)" },
  { id: "mgba", game: "gb", with: "mGBA (Standalone)" },
  { id: "sameboy", game: "gb", with: "SameBoy (Standalone)" },
  { id: "stella", game: "atari2600", with: "Stella (Standalone)" },
  { id: "openmsx", game: "msx1", with: "openMSX No Machine (Standalone)" },
  { id: "scummvm", game: "scummvm", with: "ScummVM (Standalone)" },
  { id: "melonds", game: "nds", with: "melonDS (Standalone)" },
  { id: "azahar", game: "n3ds", with: "Azahar (Standalone)" },
  { id: "dolphin", game: "gc", with: "Dolphin (Standalone)" },
  { id: "ppsspp", game: "psp", with: "PPSSPP (Standalone)" },
  { id: "cemu", game: "wiiu", with: "Cemu (Standalone)" },
  { id: "mame", game: "mame", with: "MAME (Standalone)" },
  { id: "flycast", game: null },
  { id: "duckstation", game: null },
  { id: "pcsx2", game: null },
  { id: "rpcs3", game: null },
  { id: "vita3k", game: null },
  { id: "shadps4", game: null },
  { id: "xemu", game: null },
  { id: "xenia", game: null },
];

/** The runs of one machine out of `count`, with one emulator's runs kept together. */
export function partOf(runs, part) {
  if (!part) return runs;
  const [n, count] = part.split("/").map(Number);
  const ids = [...new Set(runs.map((r) => r.id))];
  return runs.filter((r) => ids.indexOf(r.id) % count === n - 1);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function find(dir, pattern) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => join(f.parentPath, f.name))
    .find((f) => pattern.test(f));
}

async function putGame(system, roms, tmp) {
  const g = GAMES[system];
  const target = join(roms, system, g.file);
  mkdirSync(join(target, ".."), { recursive: true });
  if (g.bytes) return void writeFileSync(target, g.bytes());
  const answer = await fetch(g.url);
  if (!answer.ok) throw new Error(`${g.url}: ${answer.status}`);
  const bytes = Buffer.from(await answer.arrayBuffer());
  if (!g.path) return void writeFileSync(target, bytes);
  const dir = mkdtempSync(join(tmp, "game-"));
  writeFileSync(join(dir, "archive"), bytes);
  mkdirSync(join(dir, "in"));
  // The system's `tar` reads zips too on Windows and macOS, not the one of Git; Linux has `unzip`.
  const zip = g.url.endsWith(".zip") && process.platform === "linux";
  const tar = process.platform === "win32" ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
  const [cmd, args] = zip ? ["unzip", ["-q", "archive", "-d", "in"]] : [tar, ["-xf", "archive", "-C", "in"]];
  const r = spawnSync(cmd, args, { cwd: dir, encoding: "utf8" });
  const found = find(join(dir, "in"), g.path);
  if (!found) throw new Error(`${g.url}: no ${g.path} in it\n${r.stderr}`);
  if (!g.folder) return cpSync(found, target);
  // ScummVM: the folder of the game, and an empty file named like the game it is.
  cpSync(join(found, ".."), join(target, ".."), { recursive: true });
  writeFileSync(target, "");
}

function screenshot(file) {
  const [cmd, args] = {
    darwin: ["screencapture", ["-x", file]],
    linux: ["import", ["-window", "root", file]],
    win32: [
      "powershell",
      [
        "-NoProfile",
        "-Command",
        `Add-Type -AssemblyName System.Windows.Forms,System.Drawing;
         $b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;
         $i=New-Object System.Drawing.Bitmap $b.Width,$b.Height;
         [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size);
         $i.Save('${file}')`,
      ],
    ],
  }[process.platform];
  const r = spawnSync(cmd, args, { encoding: "utf8", timeout: 30_000 });
  if (r.status !== 0) console.log(`  no picture of the screen: ${r.stderr || r.error}`);
}

/** Closes the game and GameUnite, and nothing else: this process's children. */
function close(child, id) {
  if (process.platform === "win32") spawnSync("taskkill", ["/pid", String(child.pid), "/t", "/f"]);
  else {
    try {
      process.kill(-child.pid, "SIGKILL");
    } catch {
      // Already closed.
    }
    // A Mac app and a Flatpak do not belong to who started them.
    if (process.env.CI) spawnSync("pkill", ["-9", "-i", "-f", `emulators/${id}/`]);
    if (process.env.CI && process.platform === "linux")
      for (const line of spawnSync("flatpak", ["ps", "--columns=instance"], { encoding: "utf8" }).stdout?.split("\n") ?? [])
        if (line.trim()) spawnSync("flatpak", ["kill", line.trim()]);
  }
}

/** What GameUnite installs by itself on this system: for the others, it opens their page. */
function installedHere() {
  const catalog = JSON.parse(readFileSync(new URL("../catalog/emulators.json", import.meta.url), "utf8"));
  const key = { win32: "windows-x64", darwin: `macos-${process.arch}`, linux: "linux-x64" }[process.platform];
  return (id) => {
    const e = catalog.emulators.find((e) => e.id === id);
    return key === "linux-x64" ? !!e[key] : e.policy === "direct" && !!e[key];
  };
}

async function main() {
  const string = { type: "string" };
  const { values } = parseArgs({
    options: { cli: string, out: string, only: string, part: string, roms: string, mesa: string },
  });
  const cli = resolve(values.cli ?? "target/debug/gameunite-cli");
  const out = resolve(values.out ?? "target/play");
  mkdirSync(out, { recursive: true });
  const only = values.only?.split(",").filter(Boolean);
  const direct = installedHere();
  const runs = partOf(RUNS, values.part).filter((r) => !only?.length || only.includes(r.id));
  const tmp = mkdtempSync(join(tmpdir(), "gu-play-"));
  const installed = new Map();
  const failures = [];
  for (const run of runs) {
    if (!direct(run.id)) {
      console.log(`--   ${run.id}: not installed by GameUnite on this system`);
      continue;
    }
    const name = `${run.id}${run.game ? `-${run.game}` : ""}`;
    // A data folder for each emulator: the only one GameUnite finds is the one it installed.
    const root = join(tmp, run.id);
    const data = join(root, "data");
    const roms = join(values.roms ?? join(root, "roms"), run.id);
    const env = { ...process.env, GAMEUNITE_DATA_DIR: data };
    const call = (...args) => spawnSync(cli, args, { encoding: "utf8", env, timeout: 600_000 });
    try {
      if (!installed.has(run.id)) {
        mkdirSync(data, { recursive: true });
        mkdirSync(roms, { recursive: true });
        const settings = { romDir: roms, language: "en", scraper: { sources: [] } };
        writeFileSync(join(data, "settings.json"), JSON.stringify(settings));
        const from = Date.now();
        const r = call("install", run.id);
        installed.set(run.id, r.status === 0);
        if (r.status !== 0) throw new Error(`not installed: ${r.stderr || r.error}`);
        console.log(`ok   ${run.id}: installed in ${Math.round((Date.now() - from) / 1000)} s`);
        const exe = values.mesa && find(join(data, "emulators", run.id), /\.exe$/i);
        if (exe) for (const f of readdirSync(values.mesa)) copyFileSync(join(values.mesa, f), join(exe, "..", f));
      }
      if (!installed.get(run.id) || !run.game) continue;
      await putGame(run.game, roms, tmp);
      const read = call("import");
      if (read.status !== 0) throw new Error(`games not read: ${read.stderr}`);
      const game = `${run.game}/${GAMES[run.game].file}`;
      const written = call("prepare", game);
      console.log(`     settings: ${(written.stdout || written.stderr).trim().replaceAll("\n", "\n       ")}`);
      let said = "";
      let ended = false;
      const child = spawn(cli, ["launch", game, "--with", run.with], {
        env,
        detached: process.platform !== "win32",
        stdio: ["ignore", "pipe", "pipe"],
      });
      child.stdout.on("data", (d) => (said += d));
      child.stderr.on("data", (d) => (said += d));
      child.on("exit", () => (ended = true));
      const end = Date.now() + PLAY_MS;
      while (Date.now() < end && !ended) await sleep(500);
      screenshot(join(out, `${name}.png`));
      if (ended) throw new Error(`the game closed by itself:\n${said}`);
      close(child, run.id);
      await sleep(1000);
      console.log(`ok   ${name}: played for ${PLAY_MS / 1000} s`);
    } catch (e) {
      failures.push(name);
      console.log(`FAIL ${name}: ${e.message}`);
      const logs = join(data, "logs");
      if (existsSync(logs))
        for (const f of readdirSync(logs)) console.log(`--- ${basename(f)}\n${readFileSync(join(logs, f), "utf8").slice(-3000)}`);
    }
  }
  rmSync(tmp, { recursive: true, force: true, maxRetries: 5 });
  if (failures.length) {
    console.error(`${failures.length} of ${runs.length} failed: ${failures.join(", ")}`);
    process.exitCode = 1;
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
