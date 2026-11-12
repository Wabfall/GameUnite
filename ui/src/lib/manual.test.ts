import { describe, expect, it } from "vitest";
import { ManualNav, ZOOMS } from "./manual";

describe("manual reader", () => {
  it("turns pages within the document", () => {
    const n = new ManualNav(3);
    expect(n.go(-1)).toBe(false);
    expect(n.go(1)).toBe(true);
    expect(n.go(5)).toBe(true);
    expect(n.page).toBe(3);
    expect(n.go(1)).toBe(false);
  });

  it("zooms and fits", () => {
    const n = new ManualNav(1);
    // A4 portrait page on a 1600 × 900 view.
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo(900 / 842);
    expect(n.scrolls).toBe(false);
    expect(n.zoomBy(1)).toBe(true);
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo((900 / 842) * ZOOMS[1]);
    expect(n.scrolls).toBe(true);
    n.zoomBy(-5);
    expect(n.zoom).toBe(0);
    n.toggleFit();
    expect(n.fit).toBe("width");
    expect(n.scale(595, 842, 1600, 900)).toBeCloseTo(1600 / 595);
    expect(n.scrolls).toBe(true);
  });
});
