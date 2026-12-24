import { describe, expect, it } from "vitest";
import { menuEntries, menuGroups, type MenuCtx } from "./menu";

const base: MenuCtx = { mode: "full", collectionsTab: false, showHidden: false };
const APP = ["settings", "screensaver", "mode", "quit"];

describe("quick menu", () => {
  it("a phone's game page: this game only, its manual and disc with it", () => {
    const game = { id: 1, name: "Zelda", collections: 0, quality: true, phone: { manual: true, discs: true } };
    expect(menuEntries({ ...base, game })).toEqual([
      "manual",
      "emulator",
      "disc",
      "game_quality",
      "add_to_collection",
      "edit",
      "scrape_game",
      "hide_game",
    ]);
    const plain = menuEntries({ ...base, game: { ...game, phone: { manual: false, discs: false } } });
    expect(plain).not.toContain("manual");
    expect(plain).not.toContain("disc");
    // Another mode keeps its short list.
    expect(menuEntries({ ...base, mode: "kid", game })).not.toContain("edit");
  });

  it("a game in a system list, Full mode: grouped, GameUnite last", () => {
    const groups = menuGroups({
      ...base,
      game: { id: 1, name: "Zelda", collections: 2, quality: true },
      system: { id: "snes", name: "Super Nintendo" },
      list: { sort: "name" },
    });
    expect(groups.map((g) => g.id)).toEqual(["top", "list", "game", "system", "app"]);
    expect(groups.find((g) => g.id === "game")?.entries).toEqual([
      "add_to_collection",
      "emulator",
      "game_quality",
      "edit",
      "scrape_game",
      "hide_game",
    ]);
    expect(groups.at(-1)?.entries).toEqual(APP);
  });

  it("a phone's console page: its emulator is there, since the page does not show it", () => {
    const system = { id: "snes", name: "Super Nintendo", emulator: true };
    expect(menuGroups({ ...base, system }).find((g) => g.id === "system")?.entries).toEqual([
      "system_emulator",
      "scrape_system",
    ]);
    expect(menuEntries({ ...base, system: { ...system, emulator: false } })).not.toContain("system_emulator");
  });

  it("no entry has two homes: scraper, hidden games and code are gone", () => {
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 0, quality: true },
      list: { sort: "name" },
    });
    for (const gone of ["scraper", "show_hidden_games", "hide_hidden_games", "code"]) expect(e).not.toContain(gone);
    expect(new Set(e).size).toBe(e.length);
  });

  it("a game running: closing it comes first, in every mode", () => {
    expect(menuEntries({ ...base, playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries({ ...base, mode: "kid", playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries(base)).not.toContain("stop_game");
  });

  it("a PC game: excluded last in its group, no quality", () => {
    const g = menuGroups({ ...base, game: { id: 1, name: "Hades", collections: 0, pc: "steam:1145360" } }).find(
      (x) => x.id === "game",
    );
    expect(g?.entries).toEqual(["add_to_collection", "emulator", "edit", "scrape_game", "hide_game", "exclude_pc"]);
    expect(
      menuEntries({ ...base, mode: "kiosk", game: { id: 1, name: "Hades", collections: 0, pc: "steam:1" } }),
    ).not.toContain("exclude_pc");
  });

  it("a game on its custom collection's page can leave it", () => {
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 1 },
      inCollection: { id: 3, name: "RPG" },
      list: { sort: "position" },
    });
    expect(e.slice(e.indexOf("add_to_collection"), e.indexOf("add_to_collection") + 2)).toEqual([
      "add_to_collection",
      "remove_from_collection",
    ]);
  });

  it("a hidden game can be shown again", () => {
    expect(menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 0, hidden: true } })).toContain(
      "unhide_game",
    );
  });

  it("collections: their own group", () => {
    expect(menuGroups({ ...base, collection: { id: 1, kind: "auto", hidden: false }, collectionsTab: true })).toEqual([
      { id: "top", entries: ["surprise"] },
      { id: "collection", entries: ["group", "hide", "show_hidden"] },
      { id: "app", entries: APP },
    ]);
    // A smart collection's group is its kind: hide only.
    expect(
      menuGroups({ ...base, collection: { id: 3, kind: "auto", hidden: false, name: "smart:genre:RPG" } }),
    ).toContainEqual({ id: "collection", entries: ["hide"] });
    expect(
      menuGroups({
        ...base,
        collection: { id: 2, kind: "custom", hidden: true },
        collectionsTab: true,
        showHidden: true,
      }).find((g) => g.id === "collection")?.entries,
    ).toEqual(["rename", "delete", "move_up", "move_down", "group", "unhide", "hide_hidden"]);
  });

  it("downloads queued: their page sits with GameUnite's entries", () => {
    expect(menuGroups({ ...base, downloads: true }).at(-1)?.entries).toEqual([
      "settings",
      "downloads",
      "screensaver",
      "mode",
      "quit",
    ]);
    expect(menuEntries({ ...base, mode: "kid", downloads: true })).toContain("downloads");
    expect(menuEntries(base)).not.toContain("downloads");
  });

  it("Kiosk and Kid modes keep only what changes nothing", () => {
    for (const mode of ["kid", "kiosk"] as const) {
      expect(
        menuEntries({
          ...base,
          mode,
          game: { id: 1, name: "Zelda", collections: 0, quality: true },
          system: { id: "snes", name: "Super Nintendo" },
          collection: { id: 2, kind: "custom", hidden: false },
          list: { sort: "name" },
          collectionsTab: true,
        }),
      ).toEqual(["surprise", "filter", "letter", "screensaver", "mode", "quit"]);
    }
  });
});
