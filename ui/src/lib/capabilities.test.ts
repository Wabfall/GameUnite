import { beforeEach, describe, expect, it } from "vitest";
import type { Capabilities } from "./bindings/Capabilities";
import { visibleLaunchSettings } from "./capabilities";
import { setLanguage } from "./i18n";

const android = {
  platform: "android",
  canKillGame: false,
  hasExitCombo: false,
  canWatchProcess: false,
  canInstallEmulators: false,
  canConfigureEmulators: false,
  launchesByIntent: true,
  canAutostart: true,
  canAddToSteam: false,
  hasHomeApp: true,
  hasUsageAccess: true,
  stores: [],
} as Capabilities;

const windows = {
  platform: "windows",
  canKillGame: true,
  hasExitCombo: true,
  canWatchProcess: true,
  canInstallEmulators: true,
  canConfigureEmulators: true,
  launchesByIntent: false,
  canAutostart: true,
  canAddToSteam: false,
  hasHomeApp: false,
  hasUsageAccess: false,
  stores: ["steam", "epic", "gog", "ubisoft", "ea", "battlenet", "xbox"],
} as Capabilities;

describe("platform capabilities", () => {
  beforeEach(() => setLanguage("fr"));

  it("hides what the platform cannot do", () => {
    const caps = { canKillGame: false, hasExitCombo: false } as Capabilities;
    expect(visibleLaunchSettings(caps)).not.toContain("pcKillAfterS");
    expect(visibleLaunchSettings(caps)).not.toContain("exitCombo");
  });

  it("keeps every launch line on Windows and drops the process ones on Android", () => {
    expect(visibleLaunchSettings(windows)).toEqual(
      expect.arrayContaining(["exitCombo", "killAfterS", "pcKillAfterS"]),
    );
    const ids = visibleLaunchSettings(android);
    expect(ids).not.toContain("exitCombo");
    expect(ids).not.toContain("pcKillAfterS");
    expect(ids).not.toContain("killAfterS");
    expect(ids).toContain("emulatorWindow");
  });
});
