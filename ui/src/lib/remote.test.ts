import { describe, expect, it } from "vitest";
import type { ClientHostView } from "./bindings/ClientHostView";
import type { FoundHostView } from "./bindings/FoundHostView";
import { hostLabel, hostState, unpairedHosts } from "./remote";

const found = (id: string): FoundHostView => ({ id, name: id.toUpperCase(), addr: "10.0.0.2:47800", fingerprint: "f" });
const paired = (id: string, online: boolean): ClientHostView => ({
  id,
  name: id.toUpperCase(),
  addr: "10.0.0.2:47800",
  online,
  macs: [],
});

describe("remote hosts", () => {
  it("offers only hosts that are not paired yet", () => {
    const left = unpairedHosts([found("a"), found("b")], [paired("a", true)]);
    expect(left.map((h) => h.id)).toEqual(["b"]);
  });

  it("says whether a paired host is online", () => {
    expect(hostState(paired("a", true))).toBe("online");
    expect(hostState(paired("a", false))).toBe("asleep");
  });

  it("shows the address only when it differs from the name", () => {
    expect(hostLabel({ name: "PC", addr: "10.0.0.2:47800" })).toBe("PC (10.0.0.2:47800)");
    expect(hostLabel({ name: "10.0.0.2:47800", addr: "10.0.0.2:47800" })).toBe("10.0.0.2:47800");
  });
});
