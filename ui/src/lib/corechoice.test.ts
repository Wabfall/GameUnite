import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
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

const launch = vi.spyOn(ui, "launch");
const allowed = vi.spyOn(api, "retroarchAllowed");
const install = vi.spyOn(api, "retroarchInstallCores");

function options(): string[] {
  if (ui.modal?.kind !== "choice") throw new Error("no choice on screen");
  return ui.modal.options.map((o) => o.id);
}

async function pick(id: string): Promise<void> {
  if (ui.modal?.kind !== "choice") throw new Error("no choice on screen");
  await ui.modal.pick(id);
}

describe("a core RetroArch lacks", () => {
  beforeEach(() => {
    launch.mockReset().mockResolvedValue(undefined);
    allowed.mockReset().mockResolvedValue(false);
    install.mockReset().mockResolvedValue(true);
  });
  afterEach(() => {
    ui.modal = null;
  });

  it("is installed without a question once RetroArch's folder is open, then the game starts", async () => {
    allowed.mockResolvedValue(true);
    await ui.launchFailed(failure, "Gambatte");
    expect(allowed).toHaveBeenCalledWith(false);
    expect(install).toHaveBeenCalledWith("gambatte");
    expect(launch).toHaveBeenCalledWith(62, "GU Stripes", "Gambatte");
    expect(ui.modal).toBeNull();
  });

  it("asks once for the folder, then does the rest", async () => {
    await ui.launchFailed(failure);
    expect(options()).toEqual(["install", "with:mGBA"]);
    expect(install).not.toHaveBeenCalled();
    allowed.mockResolvedValue(true);
    await pick("install");
    expect(allowed).toHaveBeenLastCalledWith(true);
    expect(launch).toHaveBeenCalledWith(62, "GU Stripes", null);
    expect(ui.modal).toBeNull();
  });

  it("keeps the question when the folder is refused", async () => {
    await ui.launchFailed(failure);
    await pick("install");
    expect(install).not.toHaveBeenCalled();
    expect(options()).toEqual(["install", "with:mGBA"]);
  });

  it("closes when another emulator is tried", async () => {
    await ui.launchFailed(failure);
    await pick("with:mGBA");
    expect(launch).toHaveBeenCalledWith(62, "GU Stripes", "mGBA");
    expect(ui.modal).toBeNull();
  });

  it("falls back on RetroArch's own menu when the download fails, without trying again by itself", async () => {
    allowed.mockResolvedValue(true);
    install.mockResolvedValue(false);
    await ui.launchFailed(failure);
    expect(install).toHaveBeenCalledTimes(1);
    expect(launch).not.toHaveBeenCalled();
    expect(options()).toEqual(["open", "ready", "with:mGBA"]);
    vi.spyOn(api, "androidOpenRetroarch").mockResolvedValue(undefined);
    await pick("open");
    // Still there on the way back from RetroArch.
    expect(ui.modal?.kind).toBe("choice");
    const ready = vi.spyOn(api, "retroarchCoreReady").mockResolvedValue(undefined);
    await pick("ready");
    expect(ready).toHaveBeenCalledWith("gambatte");
    expect(ui.modal).toBeNull();
  });
});
