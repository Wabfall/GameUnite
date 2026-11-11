import type { SortBy } from "./bindings/SortBy";

export type Mode = "full" | "kiosk" | "kid";

export type MenuAction =
  | "surprise"
  | "filter"
  | "letter"
  | "add_to_collection"
  | "remove_from_collection"
  | "emulator"
  | "rename"
  | "delete"
  | "move_up"
  | "move_down"
  | "group"
  | "hide"
  | "unhide"
  | "show_hidden"
  | "hide_hidden"
  | "screensaver"
  | "mode"
  | "code"
  | "quit";

/** What the quick menu is about. */
export type MenuCtx = {
  mode: Mode;
  game?: { id: number; name: string; collections: number };
  /** Custom collection whose page is shown and holds `game`. */
  inCollection?: { id: number; name: string };
  collection?: { id: number; kind: string; hidden: boolean };
  /** A filterable list is shown. */
  list?: { sort: SortBy };
  collectionsTab: boolean;
  showHidden: boolean;
  hasCode: boolean;
};

/** Entries in order; Kiosk and Kid modes keep only those that change nothing (spec §8). */
export function menuEntries(c: MenuCtx): MenuAction[] {
  const full = c.mode === "full";
  const out: MenuAction[] = ["surprise"];
  if (c.list) out.push("filter", "letter");
  if (full && c.game) {
    out.push("add_to_collection");
    if (c.inCollection) out.push("remove_from_collection");
    out.push("emulator");
  }
  if (full && c.collection) {
    if (c.collection.kind !== "auto") out.push("rename", "delete", "move_up", "move_down");
    out.push("group", c.collection.hidden ? "unhide" : "hide");
  }
  if (full && c.collectionsTab) out.push(c.showHidden ? "hide_hidden" : "show_hidden");
  out.push("screensaver", "mode");
  if (full) out.push("code");
  out.push("quit");
  return out;
}
