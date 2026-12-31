import { chmodSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BRIDGE, expect, test, type Gu } from "../app";

// What the settings ask of the core and no other test follows to the disk: each command is called as
// the interface calls it, then its effect is read back from the library, the settings or the folders.

type Named = { id: number; name: string };
type Root = { id: string; path: string; watch: boolean; counts: Record<string, number> };

const roots = (gu: Gu) => gu.invoke<Root[]>("roots_list");
const games = (gu: Gu, system: string) =>
  gu.invoke<Named[]>("list_games", { query: { system, limit: 500 } }).catch(() => [] as Named[]);
const names = async (gu: Gu, system: string) => (await games(gu, system)).map((g) => g.name).join("|");

test.describe("folders", () => {
  test("a second folder: watched or not, put in order, put back, then taken away", async ({ gu }) => {
    const dir = join(gu.fx.root, "card");
    mkdirSync(join(dir, "Mixed"), { recursive: true });
    writeFileSync(join(dir, "Loose Quest.gba"), "test rom");
    writeFileSync(join(dir, "Mixed", "a.sfc"), "test rom");
    writeFileSync(join(dir, "Mixed", "b.gba"), "test rom");

    const id = await gu.invoke<string>("root_add", { path: dir, system: null });
    expect((await roots(gu)).map((r) => r.path)).toContain(dir);
    await gu.invoke("root_set_watch", { id, on: false });
    expect((await roots(gu)).find((r) => r.id === id)?.watch).toBe(false);

    // One game goes to its console's folder; a folder of two consoles is left alone, and said.
    const plan = await gu.invoke<{ moves: { from: string; to: string }[]; conflicts: string[]; unknown: string[] }>(
      "organise_plan",
      { rootId: id },
    );
    const there = join(dir, "gba", "Loose Quest.gba");
    expect(plan).toEqual({
      moves: [{ from: join(dir, "Loose Quest.gba"), to: there }],
      conflicts: [],
      unknown: [join(dir, "Mixed")],
    });
    await gu.invoke("organise_apply", { rootId: id });
    expect(existsSync(there)).toBe(true);
    await expect.poll(() => names(gu, "gba"), { timeout: 15_000 }).toContain("Loose Quest");

    expect(await gu.invoke("organise_undo", { rootId: id })).toBe(true);
    expect(existsSync(there)).toBe(false);
    expect(existsSync(join(dir, "Loose Quest.gba"))).toBe(true);
    expect(await gu.invoke("organise_undo", { rootId: id })).toBe(false);

    await gu.invoke("root_remove", { id });
    expect((await roots(gu)).map((r) => r.path)).not.toContain(dir);
    await expect.poll(() => names(gu, "gba"), { timeout: 15_000 }).not.toContain("Loose Quest");
    expect(existsSync(join(dir, "Loose Quest.gba")), "the files stay").toBe(true);
    await expect(gu.invoke("organise_plan", { rootId: id })).rejects.toContain("unknown root");
  });

  test("an unknown folder can be left out for good", async ({ gu }) => {
    const odd = join(gu.fx.roms, "Divers");
    mkdirSync(odd, { recursive: true });
    writeFileSync(join(odd, "Mystery.zip"), "test rom");
    await gu.invoke("reimport");
    const unknown = () => gu.invoke<{ path: string }[]>("unrecognised_list");
    await expect.poll(async () => (await unknown()).map((u) => u.path), { timeout: 15_000 }).toEqual([odd]);
    await gu.invoke("unrecognised_ignore", { path: odd });
    await expect.poll(unknown, { timeout: 15_000 }).toEqual([]);
    expect((gu.settings().library as { ignored: string[] }).ignored).toEqual([odd]);
  });

  test("the pickers show folders, and only the files that start a game", async ({ gu }) => {
    const dir = join(gu.fx.root, "pick");
    mkdirSync(join(dir, "beta"), { recursive: true });
    mkdirSync(join(dir, "Alpha"));
    for (const f of ["notes.txt", "game.exe", "tool"]) writeFileSync(join(dir, f), "");
    if (BRIDGE) chmodSync(join(dir, "tool"), 0o755);
    const list = async (cmd: string) => (await gu.invoke<{ name: string }[]>(cmd, { path: dir })).map((d) => d.name);
    expect(await list("list_dirs")).toEqual(["Alpha", "beta"]);
    expect(await list("list_files")).toEqual(BRIDGE ? ["game.exe", "tool"] : ["game.exe"]);
    expect(await gu.invoke("list_dirs", { path: join(dir, "nowhere") })).toEqual([]);
    expect((await gu.invoke<unknown[]>("list_dirs", { path: null })).length).toBeGreaterThan(0);
  });
});

test("collections: their order, their group, then one is deleted and its games stay", async ({ gu }) => {
  const mine = async () =>
    (await gu.invoke<(Named & { kind?: string })[]>("collections", { includeHidden: true })).filter((c) =>
      c.name.startsWith("Essai"),
    );
  const first = await gu.invoke<number>("create_collection", { name: "Essai 1" });
  const second = await gu.invoke<number>("create_collection", { name: "Essai 2" });
  const [game] = await games(gu, "snes");
  await gu.invoke("set_in_collection", { collection: first, game: game.id, on: true });
  const before = (await mine()).map((c) => c.id);
  await gu.invoke("move_collection", { id: second, delta: -1 });
  expect((await mine()).map((c) => c.id)).toEqual(before.reverse());

  await gu.invoke("set_collection_group", { id: first, group: "Soirées" });
  expect(await gu.invoke("collection_groups")).toContain("Soirées");
  await gu.invoke("delete_collection", { id: first });
  expect((await mine()).map((c) => c.id)).toEqual([second]);
  expect(await names(gu, "snes")).toContain(game.name);
});

test("emulators: a folder more, a program chosen by hand, and what GameUnite may set", async ({ gu }) => {
  const dir = join(gu.fx.root, "emus");
  mkdirSync(dir);
  const exe = join(dir, "mgba");
  writeFileSync(exe, "");
  await gu.invoke("add_emulator_dir", { path: dir });
  await expect(gu.invoke("add_emulator_dir", { path: join(dir, "nowhere") })).rejects.toContain("not a folder");
  await gu.invoke("choose_emulator_path", { id: "mgba", path: exe });
  const saved = () => gu.settings().emulators as { extraDirs: string[]; paths: Record<string, string> };
  expect(saved().extraDirs).toEqual([dir]);
  expect(saved().paths).toEqual({ mgba: exe });
  await gu.invoke("choose_emulator_path", { id: "mgba", path: null });
  expect(saved().paths).toEqual({});

  await gu.invoke("set_emulator_domain", { id: "mgba", domain: "pads", on: false });
  await expect(gu.invoke("set_emulator_domain", { id: "mgba", domain: "colour", on: true })).rejects.toContain(
    "unknown domain",
  );
  await expect(gu.invoke("release_emulator", { id: "nothing" })).rejects.toContain("was not found");
  // A folder without any system file gives nothing, and says so.
  expect(await gu.invoke("import_system_files", { from: dir })).toEqual([]);
});

const owned = [
  { appid: 1145360, name: "Hades" },
  { appid: 413150, name: "Stardew Valley" },
].map((g) => ({ ...g, playtime_forever: 0, rtime_last_played: 0 }));

test.describe("downloads", () => {
  test.use({
    settings: { pcGames: { steam: true, showOwned: true } },
    files: {
      "cache/stores/steam-owned.json": JSON.stringify({ response: { game_count: 2, games: owned } }),
      "steam/steamapps/common/.keep": "",
    },
  });

  test("the queue is put in order, paused, taken up again and emptied, and is kept", async ({ gu }) => {
    type Queue = { items: { key: string }[] };
    const keys = (q: Queue) => q.items.map((d) => d.key);
    await expect.poll(() => names(gu, "pcgames"), { timeout: 15_000 }).toContain("Hades");
    const pc = await games(gu, "pcgames");
    const id = (name: string) => pc.find((g) => g.name === name)!.id;
    const [hades, stardew] = ["steam:1145360", "steam:413150"];

    const where = await gu.invoke<{ folder: string; free: number }>("install_target", { id: id("Hades") });
    expect(where.folder).toContain("steam");
    expect(where.free).toBeGreaterThan(0);
    await gu.invoke("install_game", { id: id("Hades") });
    expect(keys(await gu.invoke("install_game", { id: id("Stardew Valley") }))).toEqual([hades, stardew]);
    // Asked twice, a game is queued once.
    expect(keys(await gu.invoke("install_game", { id: id("Hades") }))).toEqual([hades, stardew]);
    expect(keys(await gu.invoke("download_move_to_front", { key: stardew }))).toEqual([stardew, hades]);
    await gu.invoke("download_pause", { key: stardew });
    await gu.invoke("download_resume", { key: stardew });
    await gu.invoke("manage_download", { key: stardew });
    await expect(gu.invoke("manage_download", { key: "steam:1" })).rejects.toContain("unknown download");
    await expect(gu.invoke("update_game", { id: id("Hades") })).rejects.toContain("its own store");
    expect(keys(await gu.invoke("download_remove", { key: stardew }))).toEqual([hades]);
    expect(keys(await gu.invoke("downloads"))).toEqual([hades]);

    const gog = join(gu.fx.root, "gog");
    await gu.invoke("set_library_dir", { store: "gog", folder: gog });
    expect(existsSync(gog)).toBe(true);
    expect(JSON.stringify((gu.settings().pcGames as Record<string, unknown>).libraryDirs)).toContain("gog");
    await expect(gu.invoke("set_library_dir", { store: "uplay", folder: gog })).rejects.toContain("unknown store");
  });
});
