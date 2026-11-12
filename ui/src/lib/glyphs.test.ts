import { expect, it } from "vitest";
import type { PadKind } from "./bindings/PadKind";
import { defaultActions, glyph, type GlyphCtx } from "./glyphs";
import { keyMap } from "./keymap";

const ctx = (kind: PadKind | "keyboard", over: Partial<GlyphCtx> = {}): GlyphCtx => ({
  kind,
  labels: kind === "keyboard" ? "xbox" : kind,
  actions: kind === "keyboard" ? {} : defaultActions(kind, true),
  keys: keyMap(undefined),
  ...over,
});

it("labels buttons by pad", () => {
  expect(glyph(ctx("xbox"), "accept")).toBe("A");
  expect(glyph(ctx("playstation"), "accept")).toBe("✕");
  expect(glyph(ctx("playstation"), "favorite")).toBe("△");
  expect(glyph(ctx("nintendo"), "accept")).toBe("A");
  expect(glyph(ctx("nintendo"), "back")).toBe("B");
  expect(glyph(ctx("nintendo", { actions: defaultActions("nintendo", false) }), "accept")).toBe("B");
  expect(glyph(ctx("keyboard"), "back")).toBe("Esc");
  expect(glyph(ctx("xbox"), "tabs")).toBe("LB RB");
  expect(glyph(ctx("keyboard"), "letters")).toBe("PgUp PgDn");
});

it("follows remapping and the glyph style", () => {
  expect(glyph(ctx("xbox", { actions: { ...defaultActions("xbox", true), favorite: "west" } }), "favorite")).toBe("X");
  expect(glyph(ctx("xbox", { labels: "playstation" }), "accept")).toBe("✕");
  expect(glyph(ctx("keyboard", { keys: { ...keyMap(undefined), favorite: ["G"] } }), "favorite")).toBe("G");
});
