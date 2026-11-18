import { describe, expect, it } from "vitest";
import { codeGlyph, codeKeyOf, isCodeKey } from "./code";
import { defaultActions } from "./glyphs";
import { keyMap } from "./keymap";

describe("code", () => {
  it("shows each key with the pad's glyph", () => {
    const pad = (kind: "xbox" | "playstation" | "nintendo") => ({
      kind,
      labels: kind,
      actions: defaultActions(kind, true),
      keys: keyMap(undefined),
    });
    expect(codeGlyph("up", pad("xbox"))).toBe("↑");
    expect(codeGlyph("accept", pad("playstation"))).toBe("✕");
    expect(codeGlyph("tab_next", pad("nintendo"))).toBe("R");
    expect(codeGlyph("tab_prev", { kind: "keyboard", labels: "xbox", actions: {}, keys: keyMap(undefined) })).toBe(
      "⇧Tab",
    );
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
