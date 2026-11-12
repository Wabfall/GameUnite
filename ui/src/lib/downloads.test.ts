import { describe, expect, it } from "vitest";
import type { Download } from "./bindings/Download";
import { overall, ringDash, statusLine, tileState } from "./downloads";

describe("downloads display", () => {
  const running: Download = {
    key: "steam:1",
    name: "Silksong",
    backend: "steam",
    state: { kind: "running" },
    progress: { done: 4.5e9, total: 7.2e9, speedBps: 38e6, etaS: 70 },
    addedAt: 0,
    finishedAt: null,
    update: false,
  };

  it("maps a game to its tile state", () => {
    expect(tileState({ installed: false }, undefined)).toBe("notInstalled");
    expect(tileState({ installed: false }, { ...running, state: { kind: "queued" } })).toBe("queued");
    expect(tileState({ installed: false }, running)).toBe("downloading");
    expect(tileState({ installed: true }, undefined)).toBe("installed");
  });

  it("draws the ring", () => {
    expect(ringDash(0.625, 33)).toEqual([130, 207]);
  });

  it("writes the status line in French", () => {
    expect(statusLine(running, "fr")).toBe("4,5 / 7,2 Go · 38 Mo/s · 1 min");
    expect(
      statusLine(
        {
          ...running,
          progress: { done: 0, total: null, speedBps: null, etaS: null },
          state: { kind: "waitingForClient" },
        },
        "fr",
      ),
    ).toBe("Confirme dans Steam");
  });

  it("computes the top bar ring over every running download", () => {
    expect(
      overall([
        running,
        {
          ...running,
          key: "epic:A",
          progress: { done: 0, total: 1e9, speedBps: null, etaS: null },
        },
      ]),
    ).toBeCloseTo(4.5e9 / 8.2e9);
  });
});
