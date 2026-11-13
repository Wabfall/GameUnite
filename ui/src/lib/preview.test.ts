import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { PreviewPlayer } from "./preview";

beforeAll(() => {
  Object.defineProperty(HTMLMediaElement.prototype, "play", {
    configurable: true,
    value: vi.fn(() => Promise.resolve()),
  });
  Object.defineProperty(HTMLMediaElement.prototype, "pause", { configurable: true, value: vi.fn() });
  Object.defineProperty(HTMLMediaElement.prototype, "load", { configurable: true, value: vi.fn() });
});

describe("PreviewPlayer", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("starts after the delay, once per game", () => {
    const v = document.createElement("video");
    const states: boolean[] = [];
    const p = new PreviewPlayer(v, (on) => states.push(on));
    p.play(5, 1300, false);
    vi.advanceTimersByTime(1000);
    expect(v.getAttribute("src")).toBeNull();
    vi.advanceTimersByTime(400);
    expect(v.src).toContain("/5/video");
    expect(v.muted).toBe(true);
    p.play(5, 1300, false);
    vi.advanceTimersByTime(2000);
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledTimes(1);
    v.dispatchEvent(new Event("playing"));
    expect(states).toEqual([true]);
  });

  it("a new game cancels the pending one", () => {
    const v = document.createElement("video");
    const p = new PreviewPlayer(v, () => {});
    p.play(1, 1300, true);
    vi.advanceTimersByTime(500);
    p.play(2, 1300, true);
    vi.advanceTimersByTime(1300);
    expect(v.src).toContain("/2/video");
    expect(v.muted).toBe(false);
  });

  it("stop before the delay plays nothing", () => {
    const v = document.createElement("video");
    const p = new PreviewPlayer(v, () => {});
    p.play(3, 800, false);
    p.stop();
    vi.advanceTimersByTime(2000);
    expect(v.getAttribute("src")).toBeNull();
  });
});
