import { describe, expect, it } from "vitest";
import { memoLines } from "./players";

describe("hotkeys memo", () => {
  it("lists the shortcuts with the modifier", () => {
    const lines = memoLines(
      {
        modifier: "back",
        menu: "north",
        save: "rb",
        load: "lb",
        slotPrev: "left",
        slotNext: "right",
        fastForward: "rt",
        rewind: "lt",
        pause: "west",
        screenshot: "east",
      },
      (b) => b.toUpperCase(),
    );
    expect(lines[0]).toBe("BACK + RB · Sauvegarder");
    expect(lines).toHaveLength(9);
  });
});
