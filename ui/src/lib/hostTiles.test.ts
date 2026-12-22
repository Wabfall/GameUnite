import { describe, expect, it } from "vitest";
import type { ApolloStatus } from "./bindings/ApolloStatus";
import { hostTiles } from "./hostTiles";

const base: ApolloStatus = {
  installed: false,
  name: null,
  service: null,
  serviceRunning: false,
  appsPath: null,
  appPresent: false,
  firewallOpen: false,
  ready: false,
  canInstall: true,
};

describe("hostTiles", () => {
  it("on a bare Windows PC, everything is left for Prepare this PC", () => {
    const tiles = hostTiles(base);
    expect(tiles.map((x) => x.id)).toEqual(["stream", "app", "firewall", "wake"]);
    expect(tiles.filter((x) => x.todo)).toHaveLength(4);
  });

  it("a Sunshine the player installed is kept, and a ready PC has nothing left", () => {
    const found = hostTiles({ ...base, installed: true, name: "Sunshine" });
    expect(found[0]).toMatchObject({ id: "stream", state: "ok", todo: false });
    expect(found.filter((x) => x.todo).map((x) => x.id)).toEqual(["app", "firewall", "wake"]);
    const ready = hostTiles({ ...base, installed: true, appPresent: true, firewallOpen: true, ready: true });
    expect(ready.every((x) => x.state === "ok" && !x.todo)).toBe(true);
  });

  it("without a firewall to read (Linux), no firewall or wake tile, and no install offered", () => {
    const tiles = hostTiles({ ...base, firewallOpen: null, canInstall: false });
    expect(tiles.map((x) => x.id)).toEqual(["stream", "app"]);
    expect(tiles[0].state).toBe("warn");
    expect(tiles.some((x) => x.todo)).toBe(false);
  });
});
