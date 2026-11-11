import { describe, expect, it } from "vitest";
import { menuEntries, type MenuCtx } from "./menu";

const base: MenuCtx = { mode: "full", collectionsTab: false, showHidden: false, hasCode: false };

describe("quick menu", () => {
  it("a game in a list, Full mode", () => {
    expect(menuEntries({ ...base, game: { id: 1, name: "Zelda", collections: 2 }, list: { sort: "name" } })).toEqual([
      "surprise", "filter", "letter", "add_to_collection", "emulator", "screensaver", "mode", "code", "quit",
    ]);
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
      "surprise", "group", "hide", "show_hidden", "screensaver", "mode", "code", "quit",
    ]);
    expect(
      menuEntries({ ...base, collection: { id: 2, kind: "custom", hidden: true }, collectionsTab: true, showHidden: true }),
    ).toEqual([
      "surprise", "rename", "delete", "move_up", "move_down", "group", "unhide", "hide_hidden", "screensaver", "mode", "code", "quit",
    ]);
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
