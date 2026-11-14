import type { Nav } from "./bindings/Nav";
import type { Action } from "./glyphs";

/** The command a tapped hint sends: the one its button sends (forward for LB / RB pairs). */
export function navForAction(action: Action): Nav {
  switch (action) {
    case "tabs":
      return "tab_next";
    case "letters":
      return "page_next";
    default:
      return action;
  }
}

/** The kind of the last input: a finger or a stylus, a mouse, a key. */
export type LastInput = "touch" | "mouse" | "key" | null;

/** Used with the fingers: hints become buttons, without key or button names. The last input
 * decides (a phone with a stylus reports a fine pointer too); before any input, the primary
 * pointer does. A pad plugged in always shows its buttons. */
export function isTouchOnly(env: { coarse: boolean; pad: boolean; lastInput: LastInput }): boolean {
  if (env.pad) return false;
  if (env.lastInput) return env.lastInput === "touch";
  return env.coarse;
}

/** Keys a phone sends by itself (back gesture, volume, power…): they do not mean a keyboard. */
const SYSTEM_KEYS = new Set(["Escape", "GoBack", "BrowserBack", "Unidentified", "Power", "Camera", "ContextMenu"]);

/** A key that shows a real keyboard is there (arrows, letters, Enter…). */
export function isKeyboardKey(key: string): boolean {
  if (SYSTEM_KEYS.has(key)) return false;
  return !/^(AudioVolume|Media|Brightness)/.test(key);
}
