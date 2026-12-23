import type { Nav } from "./bindings/Nav";
import type { Action } from "./glyphs";

/** The command a tapped hint sends: the one its button sends (forward for LB / RB pairs). */
export function navForAction(action: Action): Nav {
  switch (action) {
    case "tabs":
      return "tab_next";
    case "letters":
      return "page_next";
    case "adjust":
      return "right";
    default:
      return action;
  }
}

/** The hints left as buttons by touch: a tap opens, the Back gesture goes back, the bottom tabs
 * switch and ⋮ (or a long press) gives the options, so only a screen's own commands stay.
 * `setup`: the setup's own list (Back and Next) as it is; `special`: a screen whose hints are all
 * its own (editor, manual, scraper); `own`: the actions the screen gave labels for. */
export function touchHints(
  all: [Action, string][],
  ctx: { setup: boolean; special: boolean; own: Action[] },
): [Action, string][] {
  if (ctx.setup) return all;
  return all.filter(([a]) => a !== "accept" && a !== "back" && (ctx.special || ctx.own.includes(a)));
}

/** The kind of the last input: a finger or a stylus, a mouse, a key, a pad's button. */
export type LastInput = "touch" | "mouse" | "key" | "pad" | null;

/** Used with the fingers: nothing is selected, and hints become buttons without key or button
 * names. The last input decides, a pad plugged in or not (D48); before any input, a pad plugged in
 * then the primary pointer do. A pad that leaves takes its own last press with it. */
export function isTouchOnly(env: { coarse: boolean; pad: boolean; lastInput: LastInput }): boolean {
  if (env.lastInput && !(env.lastInput === "pad" && !env.pad)) return env.lastInput === "touch";
  return env.coarse && !env.pad;
}

/** What a finger or a pad finds first: the first of these boxes that is whole in the window's free
 * space (`top` and `bottom` leave the bars out), else the first one that shows at all. */
export function firstShown<T>(
  items: { item: T; box: { left: number; right: number; top: number; bottom: number } }[],
  free: { left: number; right: number; top: number; bottom: number },
): T | null {
  const whole = items.find(
    ({ box: b }) => b.top >= free.top && b.bottom <= free.bottom && b.left >= free.left && b.right <= free.right,
  );
  const part = items.find(
    ({ box: b }) => b.bottom > free.top && b.top < free.bottom && b.right > free.left && b.left < free.right,
  );
  return (whole ?? part)?.item ?? null;
}

/** Keys a phone sends by itself (back gesture, volume, power…): they do not mean a keyboard. */
const SYSTEM_KEYS = new Set(["Escape", "GoBack", "BrowserBack", "Unidentified", "Power", "Camera", "ContextMenu"]);

/** A key that shows a real keyboard is there (arrows, letters, Enter…). */
export function isKeyboardKey(key: string): boolean {
  if (SYSTEM_KEYS.has(key)) return false;
  return !/^(AudioVolume|Media|Brightness)/.test(key);
}
