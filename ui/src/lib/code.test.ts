import { describe, expect, it } from "vitest";
import { codeGlyph, codeKeyOf, isCodeKey } from "./code";

describe("code", () => {
  it("shows each key with the pad's glyph", () => {
    expect(codeGlyph("up", "xbox", true)).toBe("↑");
    expect(codeGlyph("accept", "playstation", true)).toBe("✕");
    expect(codeGlyph("tab_next", "nintendo", true)).toBe("R");
    expect(codeGlyph("tab_prev", "keyboard", true)).toBe("⇧Tab");
  });

  it("reads the keyboard", () => {
    expect(codeKeyOf("Enter", false)).toBe("accept");
    expect(codeKeyOf("Tab", true)).toBe("tab_prev");
    expect(codeKeyOf("F", false)).toBe("favorite");
    expect(codeKeyOf("x", false)).toBeNull();
    expect(isCodeKey("back")).toBe(false);
    expect(isCodeKey("sound")).toBe(true);
  });
});
