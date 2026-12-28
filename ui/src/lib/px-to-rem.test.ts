import { describe, expect, it } from "vitest";
import { pxToRem, readable } from "../../px-to-rem";

describe("pxToRem", () => {
  it("writes every length in rem, 16 px each", () => {
    expect(pxToRem("44px")).toBe("2.75rem");
    expect(pxToRem("-8px -6px")).toBe("-0.5rem -0.375rem");
    expect(pxToRem("calc(84px + env(safe-area-inset-top, 0px))")).toBe("calc(5.25rem + env(safe-area-inset-top, 0px))");
    expect(pxToRem("0 0 .5px red")).toBe("0 0 0.03125rem red");
  });

  it("leaves names, strings, addresses and other units alone", () => {
    for (const v of ['"12px"', "url(icon-12px.png)", "var(--w-12px)", "1.5em 50vw", "#12px"])
      expect(pxToRem(v)).toBe(v);
  });
});

describe("readable", () => {
  const larger = (size: string) => `max(${size}, var(--type-min), var(--type-from) + var(--type-share) * ${size})`;

  it("lets the screen enlarge a text, before the player's own text size", () => {
    expect(readable("calc(15px * var(--fs))")).toBe(`calc(${larger("15px")} * var(--fs))`);
    expect(readable("calc(clamp(14px, 1.25vw, 16px) * var(--fs))")).toBe(
      `calc(${larger("clamp(14px, 1.25vw, 16px)")} * var(--fs))`,
    );
    expect(readable("700 calc(36px * var(--fs)) / 1.05 var(--display)")).toBe(
      `700 calc(${larger("36px")} * var(--fs)) / 1.05 var(--display)`,
    );
  });

  it("leaves a size that does not follow the player's text size", () => {
    for (const v of ["24px", "inherit", "calc(11px * min(var(--fs), 1.15))"]) expect(readable(v)).toBe(v);
  });
});
