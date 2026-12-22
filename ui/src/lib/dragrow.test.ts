import { describe, expect, it } from "vitest";
import { edgeSpeed, stepsTo } from "./dragrow";

describe("reordering with a finger", () => {
  it("goes one step at a time to where the finger is", () => {
    expect(stepsTo(1, 4)).toEqual([1, 1, 1]);
    expect(stepsTo(3, 1)).toEqual([-1, -1]);
    expect(stepsTo(2, 2)).toEqual([]);
  });

  it("scrolls the page only near its edges", () => {
    expect(edgeSpeed(400, 800)).toBe(0);
    expect(edgeSpeed(30, 800)).toBeLessThan(0);
    expect(edgeSpeed(780, 800)).toBeGreaterThan(0);
  });
});
