import { describe, expect, it } from "vitest";
import { moveItem, systemOrder } from "./reorder";

describe("reorder", () => {
  it("moves one step, never out of the list", () => {
    expect(moveItem(["a", "b", "c"], 0, 1)).toEqual(["b", "a", "c"]);
    expect(moveItem(["a", "b", "c"], 2, 1)).toEqual(["a", "b", "c"]);
    expect(moveItem(["a", "b", "c"], 0, -1)).toEqual(["a", "b", "c"]);
  });

  it("the console order stored is the shown consoles in their new order", () => {
    expect(systemOrder(["md", "snes", "nes"], ["nes"])).toEqual(["md", "snes"]);
  });
});
