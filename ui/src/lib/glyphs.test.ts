import { expect, it } from "vitest";
import { glyph } from "./glyphs";

it("labels buttons by pad", () => {
  expect(glyph("xbox", "accept")).toBe("A");
  expect(glyph("playstation", "accept")).toBe("✕");
  expect(glyph("playstation", "favorite")).toBe("△");
  expect(glyph("nintendo", "accept")).toBe("A");
  expect(glyph("nintendo", "back")).toBe("B");
  expect(glyph("nintendo", "accept", false)).toBe("B");
  expect(glyph("nintendo", "back", false)).toBe("A");
  expect(glyph("keyboard", "back")).toBe("Esc");
});
