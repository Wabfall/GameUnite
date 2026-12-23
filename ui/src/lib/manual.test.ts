import { describe, expect, it } from "vitest";
import { CLOSER, keepUnder, ManualNav, MAX_ZOOM, swipe, ZOOMS } from "./manual";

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

  it("on a phone the page has a margin, two fingers go closer, a new page starts whole", () => {
    const n = new ManualNav(3);
    n.phone = "upright";
    const whole = n.scale(595, 842, 384, 768);
    expect(whole).toBeCloseTo(360 / 595);
    n.zoomTo(2.6);
    expect(n.scale(595, 842, 384, 768)).toBeCloseTo(whole * 2.6);
    n.zoomTo(9);
    expect(n.factor).toBe(MAX_ZOOM);
    n.go(1);
    expect(n.factor).toBe(1);
    // A: closer, then whole again.
    n.toggleFit();
    expect(n.factor).toBe(CLOSER);
    n.toggleFit();
    expect(n.factor).toBe(1);
    // Held sideways: a column to read, that scrolls down.
    n.phone = "sideways";
    expect(n.scale(595, 842, 832, 332) * 595).toBe(640);
  });

  it("a sweep across turns the page; a scroll, a slow drag or a tap does not", () => {
    expect(swipe(-120, 10, 200)).toBe(1);
    expect(swipe(120, -10, 200)).toBe(-1);
    expect(swipe(-60, 90, 200)).toBe(0);
    expect(swipe(-120, 0, 1500)).toBe(0);
    expect(swipe(3, 2, 80)).toBe(0);
  });

  it("what is under the fingers stays there", () => {
    expect(keepUnder(0, 100, 2)).toBe(100);
    expect(keepUnder(100, 100, 0.5)).toBe(0);
  });
});
