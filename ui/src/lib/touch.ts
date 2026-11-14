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

/** A phone or tablet used with the fingers: hints become buttons, without key or button names. */
export function isTouchOnly(env: { coarse: boolean; fine: boolean; pad: boolean; keyUsed: boolean }): boolean {
  return env.coarse && !env.fine && !env.pad && !env.keyUsed;
}
