import type { Capabilities } from "./bindings/Capabilities";
import type { Settings } from "./bindings/Settings";
import type { Actions } from "./settings/actions";
import { emptyContext, sectionItems } from "./settings/sections";

/**
 * Ids of the launch lines this platform keeps. One filter for every screen: a line carrying
 * `needs` disappears when the capability is false.
 */
export function visibleLaunchSettings(caps: Capabilities): string[] {
  const settings = { launch: { selfExitEmulators: [] } } as unknown as Settings;
  return sectionItems("launch", settings, emptyContext(), {} as Actions, caps).map((i) => i.id);
}
