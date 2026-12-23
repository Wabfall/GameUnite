import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "./api";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import { ui } from "./ui.svelte";

const failure: LaunchFailure = {
  kind: "core_unknown",
  id: 62,
  name: "GU Stripes",
  message: "Gambatte",
  tried: ["gambatte"],
  alternatives: ["mGBA"],
  arch: null,
  remote: null,
  install: null,
};

async function pick(id: string): Promise<void> {
  await ui.launchFailed(failure);
  if (ui.modal?.kind !== "choice") throw new Error("no choice on screen");
  await ui.modal.pick(id);
}

describe("a RetroArch core GameUnite cannot see", () => {
  afterEach(() => {
    ui.modal = null;
    vi.restoreAllMocks();
  });

  it("closes once the player says it is installed: the game is not covered on the way back", async () => {
    const ready = vi.spyOn(api, "retroarchCoreReady").mockResolvedValue(undefined);
    const launch = vi.spyOn(ui, "launch").mockResolvedValue(undefined);
    await pick("ready");
    expect(ready).toHaveBeenCalledWith("gambatte");
    expect(launch).toHaveBeenCalledWith(62, "GU Stripes");
    expect(ui.modal).toBeNull();
  });

  it("closes when another emulator is tried", async () => {
    const launch = vi.spyOn(ui, "launch").mockResolvedValue(undefined);
    await pick("with:mGBA");
    expect(launch).toHaveBeenCalledWith(62, "GU Stripes", "mGBA");
    expect(ui.modal).toBeNull();
  });

  it("stays while RetroArch is open: the next step is still there", async () => {
    vi.spyOn(api, "androidOpenRetroarch").mockResolvedValue(undefined);
    await pick("open");
    expect(ui.modal?.kind).toBe("choice");
  });
});
