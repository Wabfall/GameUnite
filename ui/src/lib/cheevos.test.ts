import { describe, expect, it } from "vitest";
import { ordered, summary } from "./cheevos";

const a = (id: number, earned: string | null, order: number) => ({
  id,
  title: `A${id}`,
  description: "",
  points: 5,
  badgeUrl: "",
  earned,
  order,
});

describe("achievements block", () => {
  it("summary", () => {
    expect(
      summary({ raId: 1, title: "", earned: 3, total: 10, pointsEarned: 15, pointsTotal: 50, achievements: [] }),
    ).toBe("3 / 10 · 15 / 50 points");
  });
  it("earned first, most recent first, then locked in display order", () => {
    const list = ordered([
      a(1, null, 1),
      a(2, "2026-11-01 10:00:00", 2),
      a(3, "2026-11-05 10:00:00", 3),
      a(4, null, 0),
    ]);
    expect(list.map((x) => x.id)).toEqual([3, 2, 4, 1]);
  });
});
