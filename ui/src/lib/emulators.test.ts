import { describe, expect, it } from "vitest";
import type { CandidateRow } from "./bindings/CandidateRow";
import type { EmulatorRow } from "./bindings/EmulatorRow";
import {
  androidChannels,
  candidateOrder,
  missingEmulators,
  uncoveredSystems,
  rowState,
  sheetActions,
  sortRows,
  statusLine,
  withUpdates,
} from "./emulators";

const cand = (p: Partial<CandidateRow>): CandidateRow => ({
  exe: "C:\\x.exe",
  version: null,
  source: "folder",
  portable: false,
  chosen: false,
  recommended: false,
  ...p,
});

const row = (p: Partial<EmulatorRow>): EmulatorRow => ({
  id: "x",
  name: "X",
  policy: "direct",
  policyNote: "",
  license: "GPL-2.0-only",
  licenseUrl: "https://l",
  homepage: "https://h",
  donateUrl: null,
  installed: null,
  update: null,
  found: null,
  translated: null,
  broken: false,
  candidates: [],
  userChoice: null,
  systems: [],
  android: null,
  androidConfig: null,
  pads: false,
  quality: false,
  cheevos: false,
  ...p,
});

describe("emulators view model", () => {
  it("states", () => {
    expect(rowState(row({ installed: "1.0" }))).toBe("installed");
    expect(rowState(row({ installed: "1.0", update: "1.1" }))).toBe("update");
    expect(rowState(row({ found: "C:\\x.exe" }))).toBe("found");
    expect(rowState(row({}))).toBe("absent");
    expect(rowState(row({ found: "/x.app", broken: true }))).toBe("broken");
    expect(rowState(row({ policy: "configure-only" }))).toBe("configure_only");
  });

  it("needed emulators first, then by name", () => {
    const list = sortRows([
      row({ id: "b", name: "B" }),
      row({ id: "a", name: "A" }),
      row({ id: "c", name: "C", systems: ["ps2"] }),
    ]);
    expect(list.map((r) => r.id)).toEqual(["c", "a", "b"]);
  });

  it("actions follow the policy", () => {
    expect(sheetActions(row({}))).toEqual(["install"]);
    expect(sheetActions(row({ policy: "guided" }))).toEqual(["guided"]);
    expect(sheetActions(row({ policy: "configure-only" }))).toEqual([]);
    expect(sheetActions(row({ installed: "1", update: "2" }))).toEqual(["update", "uninstall", "uninstall_all"]);
    expect(sheetActions(row({ found: "C:\\x.exe" }))).toEqual(["install"]);
  });

  it("says when a program is built for another processor", () => {
    const intel = row({ found: "/x.app", candidates: [cand({ exe: "/x.app", chosen: true })], translated: "Intel" });
    expect(statusLine(intel)).toContain("Intel version (slower)");
    expect(statusLine(row({ found: "/x.app", broken: true }))).toContain("install the version for this processor");
  });

  it("status lines", () => {
    expect(statusLine(row({ installed: "2.2.0" }))).toBe("Installed by GameUnite · 2.2.0");
    expect(statusLine(row({ installed: "2.2.0", update: "2.3.0" }))).toBe(
      "Installed by GameUnite · 2.2.0 · Update available · 2.3.0",
    );
    expect(
      withUpdates([
        row({ id: "a", installed: "1", update: "2" }),
        row({ id: "b", installed: "1" }),
        row({ id: "c" }),
      ]).map((r) => r.id),
    ).toEqual(["a"]);
    const pcsx2 = cand({ exe: "D:\\Emulation\\PCSX2\\pcsx2-qt.exe", version: "2.2.0", portable: true, chosen: true });
    expect(statusLine(row({ found: pcsx2.exe, candidates: [pcsx2] }))).toBe(
      "Found: D:\\Emulation\\PCSX2\\pcsx2-qt.exe · 2.2.0 · portable",
    );
    expect(
      statusLine(
        row({ found: "A\\pcsx2.exe", candidates: [cand({ exe: "A\\pcsx2.exe" }), cand({ exe: "B\\pcsx2.exe" })] }),
      ),
    ).toBe("Found twice: choose");
  });

  it("offers only emulators for systems nothing here covers", () => {
    const rows = [
      row({ id: "retroarch", found: "com.retroarch", systems: ["gba", "nds"] }),
      row({ id: "melonds", systems: ["nds"] }),
      row({ id: "dolphin", systems: ["gc"] }),
      row({ id: "cemu", systems: [] }),
      row({ id: "ryujinx", policy: "guided", systems: ["switch"] }),
    ];
    expect(missingEmulators(rows).map((r) => r.id)).toEqual(["dolphin"]);
  });

  it("offers on Android what has an official Android channel, and counts consoles", () => {
    const channel = { package: "p", playStore: true, fdroid: null, apk: null };
    const rows = [
      row({ id: "duckstation", policy: "guided", systems: ["psx"], android: channel }),
      row({ id: "ppsspp", systems: ["psp"], android: channel }),
      row({ id: "other-psp", systems: ["psp"], android: { ...channel, playStore: false } }),
    ];
    expect(missingEmulators(rows, true).map((r) => r.id)).toEqual(["duckstation", "ppsspp"]);
    expect(uncoveredSystems(rows)).toEqual(["psx", "psp"]);
  });

  it("android channels follow the catalogue", () => {
    expect(androidChannels(row({}))).toEqual([]);
    expect(
      androidChannels(
        row({
          android: { package: "com.flycast.emulator", playStore: true, fdroid: "com.flycast", apk: "2.7" },
        }),
      ),
    ).toEqual([
      { channel: "playStore", version: null },
      { channel: "fdroid", version: null },
      { channel: "apk", version: "2.7" },
    ]);
    expect(
      androidChannels(row({ android: { package: "org.example", playStore: false, fdroid: null, apk: null } })),
    ).toEqual([]);
  });

  it("recommended install first, then the newest", () => {
    const list = [
      cand({ exe: "B\\pcsx2.exe", version: "1.6.0" }),
      cand({ exe: "A\\pcsx2.exe", version: "2.2.0" }),
      cand({ exe: "R\\pcsx2.exe", version: "1.0.0", recommended: true }),
    ];
    expect(candidateOrder(list).map((c) => c.exe)).toEqual(["R\\pcsx2.exe", "A\\pcsx2.exe", "B\\pcsx2.exe"]);
  });
});
