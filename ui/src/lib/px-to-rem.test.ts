import { describe, expect, it } from "vitest";
import { pxToRem } from "../../px-to-rem";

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
