import { describe, expect, it } from "vitest";
import { rootSize, screenFormat } from "./screen";

describe("screenFormat", () => {
  it("devices of the mockups", () => {
    expect(screenFormat(384, 832)).toBe("narrow"); // S24 Ultra upright
    expect(screenFormat(360, 780)).toBe("narrow"); // S24 upright
    expect(screenFormat(370, 900)).toBe("narrow"); // Fold cover upright
    expect(screenFormat(832, 384)).toBe("pocket"); // S24 Ultra sideways
    expect(screenFormat(900, 370)).toBe("pocket"); // Fold cover sideways
    expect(screenFormat(960, 540)).toBe("medium"); // handheld
    expect(screenFormat(824, 708)).toBe("medium"); // Fold unfolded sideways
    expect(screenFormat(708, 824)).toBe("salon"); // Fold unfolded upright
    expect(screenFormat(1280, 800)).toBe("salon"); // tablet
    expect(screenFormat(800, 1280)).toBe("salon"); // tablet upright
    expect(screenFormat(1600, 900)).toBe("salon"); // PC, e2e
  });

  it("a touched screen is a tablet a little sooner", () => {
    expect(screenFormat(1205, 753, true)).toBe("salon"); // 11-inch tablet
    expect(screenFormat(1205, 753)).toBe("medium"); // a window that low on a PC
    expect(screenFormat(824, 708, true)).toBe("medium"); // Fold unfolded sideways
    expect(screenFormat(960, 540, true)).toBe("medium"); // handheld with a touch screen
    expect(screenFormat(384, 832, true)).toBe("narrow");
  });

  it("boundaries: width 600, height 480 and 760", () => {
    expect(screenFormat(599, 1000)).toBe("narrow");
    expect(screenFormat(600, 1000)).toBe("salon");
    expect(screenFormat(1000, 479)).toBe("pocket");
    expect(screenFormat(1000, 480)).toBe("medium");
    expect(screenFormat(1000, 759)).toBe("medium");
    expect(screenFormat(1000, 760)).toBe("salon");
  });
});

describe("rootSize", () => {
  it("a TV shows the page of 1280 × 720 larger, whatever its size", () => {
    expect(rootSize(1280, 760, true)).toBe(16);
    expect(rootSize(1600, 900, true)).toBe(20);
    expect(rootSize(1920, 1080, true)).toBe(24);
    expect(rootSize(3840, 2160, true)).toBe(48);
  });

  it("the shorter side decides, and nothing gets smaller than drawn", () => {
    expect(rootSize(3440, 1440, true)).toBe(32); // very wide screen
    expect(rootSize(1000, 1600, true)).toBe(16); // window upright
  });

  it("what is held in the hands keeps its size", () => {
    expect(rootSize(1280, 800, false)).toBe(16);
    expect(rootSize(2560, 1600, false)).toBe(16);
  });
});
