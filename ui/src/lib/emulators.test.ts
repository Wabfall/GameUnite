import { describe, expect, it } from "vitest";
import type { EmulatorRow } from "./bindings/EmulatorRow";
import { rowState, sheetActions, sortRows } from "./emulators";

const row = (p: Partial<EmulatorRow>): EmulatorRow => ({
  id: "x", name: "X", policy: "direct", policyNote: "", license: "GPL-2.0-only", licenseUrl: "https://l",
  homepage: "https://h", donateUrl: null, installed: null, update: null, found: null, systems: [],
  pads: false, quality: false, cheevos: false, ...p,
});

describe("emulators view model", () => {
  it("states", () => {
    expect(rowState(row({ installed: "1.0" }))).toBe("installed");
    expect(rowState(row({ installed: "1.0", update: "1.1" }))).toBe("update");
    expect(rowState(row({ found: "C:\\x.exe" }))).toBe("found");
    expect(rowState(row({}))).toBe("absent");
    expect(rowState(row({ policy: "configure-only" }))).toBe("configure_only");
  });

  it("needed emulators first, then by name", () => {
    const list = sortRows([row({ id: "b", name: "B" }), row({ id: "a", name: "A" }), row({ id: "c", name: "C", systems: ["ps2"] })]);
    expect(list.map((r) => r.id)).toEqual(["c", "a", "b"]);
  });

  it("actions follow the policy", () => {
    expect(sheetActions(row({}))).toEqual(["install"]);
    expect(sheetActions(row({ policy: "guided" }))).toEqual(["guided"]);
    expect(sheetActions(row({ policy: "configure-only" }))).toEqual([]);
    expect(sheetActions(row({ installed: "1", update: "2" }))).toEqual(["update", "uninstall", "uninstall_all"]);
    expect(sheetActions(row({ found: "C:\\x.exe" }))).toEqual(["install"]);
  });
});
