import { describe, expect, it } from "vitest";
import { Idle, shouldStart } from "./screensaver";

describe("screensaver", () => {
  it("starts after the delay, never while a game runs", () => {
    let now = 0;
    const idle = new Idle(() => now);
    const at = (o: Partial<Parameters<typeof shouldStart>[0]> = {}) =>
      shouldStart({ idleMs: idle.idleMs(), delayMin: 10, playing: false, visible: true, running: false, ...o });
    now = 9 * 60_000;
    expect(at()).toBe(false);
    now = 10 * 60_000;
    expect(at()).toBe(true);
    expect(at({ playing: true })).toBe(false);
    expect(at({ visible: false })).toBe(false);
    expect(at({ running: true })).toBe(false);
    expect(at({ delayMin: 0 })).toBe(false);
    idle.touch();
    expect(idle.idleMs()).toBe(0);
  });
});
