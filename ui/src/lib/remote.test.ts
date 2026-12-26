import { describe, expect, it } from "vitest";
import type { ClientHostView } from "./bindings/ClientHostView";
import type { FoundHostView } from "./bindings/FoundHostView";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { RemoteDownload } from "./bindings/RemoteDownload";
import { setLanguage } from "./i18n";
import { hasFinished, hostLabel, hostState, unpairedHosts } from "./remote";

const found = (id: string): FoundHostView => ({ id, name: id.toUpperCase(), addr: "10.0.0.2:47800", fingerprint: "f" });
const paired = (id: string, state: ClientHostView["state"]): ClientHostView => ({
  id,
  name: id.toUpperCase(),
  addr: "10.0.0.2:47800",
  state,
  macs: [],
});

describe("remote hosts", () => {
  it("offers only hosts that are not paired yet", () => {
    const left = unpairedHosts([found("a"), found("b")], [paired("a", "online")]);
    expect(left.map((h) => h.id)).toEqual(["b"]);
  });

  it("says what a paired host answered, and never that a silent one is asleep", () => {
    setLanguage("en");
    expect(hostState(paired("a", "online"))).toBe("Online");
    expect(hostState(paired("a", "no_answer"))).toBe("Not answering");
    expect(hostState(paired("a", "away"))).toBe("Not on this network");
  });

  it("shows the address only when it differs from the name", () => {
    expect(hostLabel({ name: "PC", addr: "10.0.0.2:47800" })).toBe("PC (10.0.0.2:47800)");
    expect(hostLabel({ name: "10.0.0.2:47800", addr: "10.0.0.2:47800" })).toBe("10.0.0.2:47800");
  });
});

const dl = (key: string): RemoteDownload => ({
  key,
  name: key,
  backend: "steam",
  state: { kind: "running" },
  progress: { done: 0, total: null, speedBps: null, etaS: null },
  addedAt: 0,
  finishedAt: null,
  update: false,
  game: null,
});

const view = (items: RemoteDownload[], completed: RemoteDownload[]): HostDownloadsView => ({
  host: "h1",
  name: "Salon",
  online: true,
  downloads: { items, completed },
});

describe("host download transitions", () => {
  it("sees an item move from running to completed", () => {
    expect(hasFinished([view([dl("steam:1")], [])], [view([], [dl("steam:1")])])).toBe(true);
  });

  it("ignores completed entries already there on the first load", () => {
    expect(hasFinished([], [view([], [dl("steam:1")])])).toBe(false);
  });

  it("says nothing finished when the item is still running", () => {
    expect(hasFinished([view([dl("steam:1")], [])], [view([dl("steam:1")], [])])).toBe(false);
  });
});
