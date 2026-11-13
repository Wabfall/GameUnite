import { describe, expect, it } from "vitest";
import { menuEntries, type MenuCtx } from "./menu";

const base: MenuCtx = { mode: "full", collectionsTab: false, showHidden: false, hasCode: false };

describe("quick menu", () => {
  it("a game in a list, Full mode", () => {
    expect(menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 2 }, list: { sort: "name" } })).toEqual([
      "surprise",
      "filter",
      "letter",
      "add_to_collection",
      "emulator",
      "edit",
      "scrape_game",
      "hide_game",
      "show_hidden_games",
      "scraper",
      "settings",
      "screensaver",
      "mode",
      "code",
      "quit",
    ]);
  });

  it("a game running: closing it comes first, in every mode", () => {
    expect(menuEntries({ ...base, playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries({ ...base, mode: "kid", playing: "Zelda" })[0]).toBe("stop_game");
    expect(menuEntries(base)).not.toContain("stop_game");
  });

  it("a PC game can be excluded", () => {
    const e = menuEntries({ ...base, game: { id: 1, name: "Hades", collections: 0, pc: "steam:1145360" } });
    expect(e.slice(0, 4)).toEqual(["surprise", "add_to_collection", "emulator", "exclude_pc"]);
    expect(
      menuEntries({ ...base, mode: "kiosk", game: { id: 1, name: "Hades", collections: 0, pc: "steam:1" } }),
    ).not.toContain("exclude_pc");
  });

  it("a game on its custom collection's page", () => {
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 1 },
      inCollection: { id: 3, name: "RPG" },
      list: { sort: "position" },
    });
    expect(e).toContain("remove_from_collection");
  });

  it("collections", () => {
    expect(menuEntries({ ...base, collection: { id: 1, kind: "auto", hidden: false }, collectionsTab: true })).toEqual([
      "surprise",
      "group",
      "hide",
      "show_hidden",
      "show_hidden_games",
      "scraper",
      "settings",
      "screensaver",
      "mode",
      "code",
      "quit",
    ]);
    expect(
      menuEntries({
        ...base,
        collection: { id: 2, kind: "custom", hidden: true },
        collectionsTab: true,
        showHidden: true,
      }),
    ).toEqual([
      "surprise",
      "rename",
      "delete",
      "move_up",
      "move_down",
      "group",
      "unhide",
      "hide_hidden",
      "show_hidden_games",
      "scraper",
      "settings",
      "screensaver",
      "mode",
      "code",
      "quit",
    ]);
  });

  it("offers the sheet, the scraper and hidden games in Full mode only", () => {
    const base = { mode: "full" as const, collectionsTab: false, showHidden: false, hasCode: true };
    const e = menuEntries({
      ...base,
      game: { id: 1, name: "Zelda", collections: 0, hidden: true },
      system: { id: "snes", name: "Super Nintendo" },
    });
    expect(e.slice(e.indexOf("emulator"), e.indexOf("emulator") + 4)).toEqual([
      "emulator",
      "edit",
      "scrape_game",
      "unhide_game",
    ]);
    expect(e).toContain("scrape_system");
    expect(e.slice(e.indexOf("show_hidden_games"))).toEqual([
      "show_hidden_games",
      "scraper",
      "settings",
      "screensaver",
      "mode",
      "code",
      "quit",
    ]);
    expect(menuEntries({ ...base, showHiddenGames: true })).toContain("hide_hidden_games");
    const kid = menuEntries({ ...base, mode: "kid", game: { id: 1, name: "Zelda", collections: 0 } });
    for (const a of ["edit", "scrape_game", "hide_game", "scraper", "show_hidden_games"]) expect(kid).not.toContain(a);
  });

  it("Kiosk and Kid modes keep only what changes nothing", () => {
    for (const mode of ["kid", "kiosk"] as const) {
      expect(
        menuEntries({
          ...base,
          mode,
          game: { id: 1, name: "Zelda", collections: 0 },
          collection: { id: 2, kind: "custom", hidden: false },
          list: { sort: "name" },
          collectionsTab: true,
        }),
      ).toEqual(["surprise", "filter", "letter", "screensaver", "mode", "quit"]);
    }
  });
});
