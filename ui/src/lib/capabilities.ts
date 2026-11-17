import type { Capabilities } from "./bindings/Capabilities";
import type { Settings } from "./bindings/Settings";
import type { Actions } from "./settings/actions";
import { emptyContext, sectionItems } from "./settings/sections";

/**
 * Ids of the launch lines this platform keeps: Launching, and the forced-quit delays that
 * live in Advanced. One filter for every screen: a line carrying `needs` disappears when the
 * capability is false.
 */
export function visibleLaunchSettings(caps: Capabilities): string[] {
  const settings = {
    launch: { selfExitEmulators: [] },
    updates: { enabled: false, endpoint: "" },
    esdeDataDir: null,
    esdeInstallDir: null,
    romDir: null,
  } as unknown as Settings;
  return (["launch", "advanced"] as const).flatMap((sec) =>
    sectionItems(sec, settings, emptyContext(), {} as Actions, caps).map((i) => i.id),
  );
}
