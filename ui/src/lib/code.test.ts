import { describe, expect, it } from "vitest";
import { codeGlyph, CODE_KEYS, codeKeyOf, DIGITS, isCodeKey } from "./code";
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

  it("gives each digit one button, and each button one digit", () => {
    expect([...DIGITS].sort()).toEqual([...CODE_KEYS].sort());
    const pad = {
      kind: "xbox",
      labels: "xbox",
      actions: defaultActions("xbox", false),
      keys: keyMap(undefined),
    } as const;
    expect(DIGITS.map((k) => codeGlyph(k, pad))).toEqual(["LB", "↑", "RB", "←", "A", "→", "X", "↓", "Y"]);
  });

  it("reads the keyboard", () => {
    expect(codeKeyOf("Enter", false)).toBe("accept");
    expect(codeKeyOf("Tab", true)).toBe("tab_prev");
    expect(codeKeyOf("F", false)).toBe("favorite");
    expect(codeKeyOf("x", false)).toBeNull();
    expect(codeKeyOf("5", false)).toBe("accept");
    expect(codeKeyOf("0", false)).toBeNull();
    expect(isCodeKey("back")).toBe(false);
    expect(isCodeKey("sound")).toBe(true);
  });
});
