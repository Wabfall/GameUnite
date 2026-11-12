import type { SortBy } from "./bindings/SortBy";

export type Mode = "full" | "kiosk" | "kid";

export type MenuAction =
  | "surprise"
  | "filter"
  | "letter"
  | "add_to_collection"
  | "remove_from_collection"
  | "emulator"
  | "edit"
  | "scrape_game"
  | "hide_game"
  | "unhide_game"
  | "scrape_system"
  | "scraper"
  | "show_hidden_games"
  | "hide_hidden_games"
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
  | "mode"
  | "code"
  | "stop_game"
  | "quit";

/** What the quick menu is about. */
export type MenuCtx = {
  mode: Mode;
  game?: { id: number; name: string; collections: number; hidden?: boolean; pc?: string };
  /** System page shown. */
  system?: { id: string; name: string };
  /** Custom collection whose page is shown and holds `game`. */
  inCollection?: { id: number; name: string };
  collection?: { id: number; kind: string; hidden: boolean };
  /** A filterable list is shown. */
  list?: { sort: SortBy };
  collectionsTab: boolean;
  showHidden: boolean;
  showHiddenGames?: boolean;
  hasCode: boolean;
  /** Name of the game running (GameUnite brought in front during a game). */
  playing?: string;
};

/** Entries in order; Kiosk and Kid modes keep only those that change nothing (spec §8). */
export function menuEntries(c: MenuCtx): MenuAction[] {
  const full = c.mode === "full";
  const out: MenuAction[] = c.playing ? ["stop_game", "surprise"] : ["surprise"];
  if (c.list) out.push("filter", "letter");
  if (full && c.game) {
    out.push("add_to_collection");
    if (c.inCollection) out.push("remove_from_collection");
    out.push("emulator");
    if (c.game.pc) out.push("exclude_pc");
    out.push("edit", "scrape_game", c.game.hidden ? "unhide_game" : "hide_game");
  }
  if (full && c.system) out.push("scrape_system");
  if (full && c.collection) {
    if (c.collection.kind !== "auto") out.push("rename", "delete", "move_up", "move_down");
    out.push("group", c.collection.hidden ? "unhide" : "hide");
  }
  if (full && c.collectionsTab) out.push(c.showHidden ? "hide_hidden" : "show_hidden");
  if (full) out.push(c.showHiddenGames ? "hide_hidden_games" : "show_hidden_games", "scraper");
  if (full) out.push("settings");
  out.push("screensaver", "mode");
  if (full) out.push("code");
  out.push("quit");
  return out;
}
