import type { Nav } from "./bindings/Nav";

/** Same list as the core (`gu_app::settings::KEY_ACTIONS`). */
export const KEY_ACTIONS = [
  "accept",
  "back",
  "favorite",
  "sound",
  "tab_prev",
  "tab_next",
  "page_prev",
  "page_next",
  "menu",
  "select",
  "fullscreen",
] as const;
export type KeyAction = (typeof KEY_ACTIONS)[number];
export type KeyMap = Record<KeyAction, string[]>;

export const DEFAULT_KEYS: KeyMap = {
  accept: ["Enter", "Space"],
  back: ["Escape", "Backspace"],
  favorite: ["F"],
  sound: ["M"],
  tab_prev: ["Shift+Tab"],
  tab_next: ["Tab"],
  page_prev: ["PageUp"],
  page_next: ["PageDown"],
  menu: ["F10", "ContextMenu"],
  select: ["R"],
  fullscreen: ["F11"],
};

/** Always active whatever the settings: the dialogs and the lists rely on them. */
export const FIXED: Record<string, Nav> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Enter: "accept",
  Escape: "back",
};

/** `F`, `Space`, `Shift+Tab`, `F10`… (letters in capitals; Shift counts only with Tab). */
export function keyName(e: { key: string; shiftKey: boolean }): string {
  const k = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
  return e.shiftKey && k === "Tab" ? "Shift+Tab" : k;
}

/** The settings' keys (`input.keyboard`, whole map once changed) over the defaults. */
export function keyMap(stored: { [k in string]?: string[] } | undefined): KeyMap {
  const m = { ...DEFAULT_KEYS };
  for (const a of KEY_ACTIONS) {
    const s = stored?.[a];
    if (s) m[a] = s;
  }
  return m;
}

export function actionOf(map: KeyMap, name: string): KeyAction | null {
  return KEY_ACTIONS.find((a) => map[a].includes(name)) ?? null;
}

/** `key` now does `action` alone; returns the whole map to store in `input.keyboard`. */
export function assignKey(current: KeyMap, action: KeyAction, key: string): KeyMap {
  const out = {} as KeyMap;
  for (const a of KEY_ACTIONS) out[a] = a === action ? [key] : current[a].filter((k) => k !== key);
  return out;
}

const PRETTY: Record<string, string> = {
  Enter: "⏎",
  Escape: "Esc",
  "Shift+Tab": "⇧Tab",
  PageUp: "PgUp",
  PageDown: "PgDn",
  Space: "␣",
  ContextMenu: "☰",
  Backspace: "⌫",
};

export const prettyKey = (k: string): string => PRETTY[k] ?? k;
