import { describe, expect, it } from "vitest";
import type { BiosLine } from "./bindings/BiosLine";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import { preflight } from "./preflight";

const choice = (current: string | null, options: [string, boolean][]): EmulatorChoice => ({
  current,
  chosen: null,
  fallback: null,
  options: options.map(([label, available]) => ({ label, available, detail: "" })),
});
const line = (system: string, state: string, required = true, folder: string | null = "/bios"): BiosLine => ({
  system,
  systemName: system,
  name: "scph1001.bin",
  state,
  folder,
  purposeFr: "",
  purposeEn: "",
  required,
});

describe("preflight", () => {
  it("nothing to say when the emulator is there and the files too", () => {
    expect(preflight("psx", choice("DuckStation", [["DuckStation", true]]), [line("psx", "ok")])).toEqual({
      emulatorMissing: null,
      biosMissing: false,
    });
  });

  it("the emulator used is not installed", () => {
    expect(
      preflight(
        "psx",
        choice("DuckStation", [
          ["DuckStation", false],
          ["Beetle PSX", true],
        ]),
        [],
      ).emulatorMissing,
    ).toBe("DuckStation");
  });

  it("no emulator chosen and none available: the first one is named", () => {
    expect(preflight("ps2", choice(null, [["PCSX2", false]]), []).emulatorMissing).toBe("PCSX2");
    expect(preflight("ps2", choice(null, [["PCSX2", true]]), []).emulatorMissing).toBeNull();
  });

  it("a PC game (no choice) never warns about an emulator", () => {
    expect(preflight("pcgames", null, []).emulatorMissing).toBeNull();
  });

  it("only a required, missing file of this console counts", () => {
    expect(preflight("psx", null, [line("psx", "missing")]).biosMissing).toBe(true);
    expect(preflight("psx", null, [line("psx", "missing", false)]).biosMissing).toBe(false);
    expect(preflight("psx", null, [line("ps2", "missing")]).biosMissing).toBe(false);
    expect(preflight("psx", null, [line("psx", "unknown")]).biosMissing).toBe(false);
    // No folder: the emulator is missing, which the other warning says.
    expect(preflight("psx", null, [line("psx", "missing", false, null)]).biosMissing).toBe(false);
  });
});
