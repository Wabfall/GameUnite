import { describe, expect, it } from "vitest";
import { memo } from "./players";

describe("hotkeys memo", () => {
  it("lists the shortcuts with the modifier", () => {
    const { held, keys } = memo(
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
    expect(held).toBe("BACK");
    expect(keys[0]).toEqual(["RB", "Save"]);
    expect(keys[2][0]).toBe("←");
    expect(keys).toHaveLength(9);
  });
});
