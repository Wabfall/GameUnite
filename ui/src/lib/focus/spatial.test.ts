import { describe, expect, it } from "vitest";
import { best, score, type Box } from "./spatial";

const box = (left: number, top: number, w = 100, h = 100): Box => ({ left, top, right: left + w, bottom: top + h });

describe("spatial", () => {
  const from = box(200, 200);

  it("ignores what is not in the direction", () => {
    expect(score(from, box(0, 200), "right")).toBeNull();
    expect(score(from, box(200, 0), "down")).toBeNull();
    expect(score(from, box(400, 200), "right")).toBe(100);
  });

  it("weights the cross axis more horizontally than vertically", () => {
    expect(score(from, box(400, 260), "right")).toBe(100 + 60 * 4);
    expect(score(from, box(260, 400), "down")).toBe(100 * 1.2 + 60 * 0.6);
  });

  it("picks the nearest aligned candidate", () => {
    const cands = [
      { item: "far", box: box(700, 200) },
      { item: "near", box: box(320, 200) },
      { item: "below", box: box(320, 330) },
    ];
    expect(best(from, cands, "right")).toBe("near");
    expect(best(from, cands, "down")).toBe("below");
    expect(best(from, cands, "left")).toBeNull();
  });

  it("goes from a wide tile to the poster under its centre", () => {
    const wide = box(140, 0, 380, 214);
    const posters = [0, 1, 2, 3].map((i) => ({ item: i, box: box(i * 200, 300, 180, 270) }));
    expect(best(wide, posters, "down")).toBe(1);
  });
});
