import type { SortBy } from "./bindings/SortBy";

export type Mode = "full" | "kiosk" | "kid";

export type MenuAction =
  | "surprise"
  | "manual"
  | "disc"
  | "filter"
  | "letter"
  | "add_to_collection"
  | "remove_from_collection"
  | "emulator"
  | "game_quality"
  | "edit"
  | "scrape_game"
  | "hide_game"
  | "unhide_game"
  | "scrape_system"
  | "system_emulator"
  | "rename"
  | "delete"
  | "move_up"
  | "move_down"
  | "group"
  | "hide"
  | "unhide"
  | "show_hidden"
  | "hide_hidden"
  | "settings"
  | "exclude_pc"
  | "screensaver"
  | "downloads"
  | "mode"
  | "stop_game"
  | "quit";

/** What the quick menu is about. */
export type MenuCtx = {
  mode: Mode;
  game?: {
    id: number;
    name: string;
    collections: number;
    hidden?: boolean;
    pc?: string;
    /** The game has quality settings (not a PC game). */
    quality?: boolean;
    /** Shown on its page on a phone or a tablet: what that page leaves to its options. */
    phone?: { manual: boolean; discs: boolean };
  };
  /** System page shown. */
  system?: { id: string; name: string; emulator?: boolean };
  /** Custom collection whose page is shown and holds `game`. */
  inCollection?: { id: number; name: string };
  collection?: { id: number; kind: string; hidden: boolean; name?: string };
  /** A filterable list is shown. */
  list?: { sort: SortBy };
  collectionsTab: boolean;
  showHidden: boolean;
  /** Name of the game running (GameUnite brought in front during a game). */
  playing?: string;
  /** Downloads are queued or running: their page is one entry away. */
  downloads?: boolean;
};

export type MenuGroupId = "top" | "list" | "game" | "system" | "collection" | "app";
/** Entries under one heading of the quick menu (`top` has none). */
export type MenuGroup = { id: MenuGroupId; entries: MenuAction[] };

/** The quick menu: what has the focus first, GameUnite's own entries last; Kiosk and Kid
 * modes keep only those that change nothing (spec §8). Empty groups are dropped. */
export function menuGroups(c: MenuCtx): MenuGroup[] {
  const full = c.mode === "full";
  if (full && c.game?.phone) return phoneGame(c.game, c.game.phone, c);
  const groups: MenuGroup[] = [
    { id: "top", entries: c.playing ? ["stop_game", "surprise"] : ["surprise"] },
    { id: "list", entries: c.list ? ["filter", "letter"] : [] },
  ];
  if (full && c.game) {
    const g: MenuAction[] = ["add_to_collection"];
    if (c.inCollection) g.push("remove_from_collection");
    g.push("emulator");
    if (c.game.quality) g.push("game_quality");
    g.push("edit", "scrape_game", c.game.hidden ? "unhide_game" : "hide_game");
    if (c.game.pc) g.push("exclude_pc");
    groups.push({ id: "game", entries: g });
  }
  if (full && c.system) {
    groups.push({
      id: "system",
      entries: c.system.emulator ? ["system_emulator", "scrape_system"] : ["scrape_system"],
    });
  }
  if (full && (c.collection || c.collectionsTab)) {
    const col: MenuAction[] = [];
    if (c.collection) {
      if (c.collection.kind !== "auto") col.push("rename", "delete", "move_up", "move_down");
      // A smart collection's group comes from its kind (genres, decades…).
      if (!c.collection.name?.startsWith("smart:")) col.push("group");
      col.push(c.collection.hidden ? "unhide" : "hide");
    }
    if (c.collectionsTab) col.push(c.showHidden ? "hide_hidden" : "show_hidden");
    groups.push({ id: "collection", entries: col });
  }
  const app: MenuAction[] = full ? ["settings"] : [];
  if (c.downloads) app.push("downloads");
  app.push("screensaver", "mode", "quit");
  groups.push({ id: "app", entries: app });
  return groups.filter((g) => g.entries.length);
}

/** A game's page on a phone or a tablet: this game only, GameUnite's own entries are in its settings. */
function phoneGame(
  game: NonNullable<MenuCtx["game"]>,
  has: { manual: boolean; discs: boolean },
  c: MenuCtx,
): MenuGroup[] {
  const g: MenuAction[] = [];
  if (c.playing) g.push("stop_game");
  if (has.manual) g.push("manual");
  g.push("emulator");
  if (has.discs) g.push("disc");
  if (game.quality) g.push("game_quality");
  g.push("add_to_collection");
  if (c.inCollection) g.push("remove_from_collection");
  g.push("edit", "scrape_game", game.hidden ? "unhide_game" : "hide_game");
  if (game.pc) g.push("exclude_pc");
  return [{ id: "top", entries: g }];
}

/** The entries in order, without the groups. */
export function menuEntries(c: MenuCtx): MenuAction[] {
  return menuGroups(c).flatMap((g) => g.entries);
}
