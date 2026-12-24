import { expect, it } from "vitest";
import { opaqueInset } from "./logo";

/** `rows`: one character a pixel, `#` opaque. */
function pixels(rows: string[]): [Uint8ClampedArray, number, number] {
  const flat = rows.join("");
  const data = new Uint8ClampedArray(flat.length * 4);
  [...flat].forEach((c, i) => (data[i * 4 + 3] = c === "#" ? 255 : 0));
  return [data, rows[0].length, rows.length];
}

it("the empty border of a logo is left out", () => {
  expect(opaqueInset(...pixels(["....", "..#.", ".##.", "...."]))).toBe("inset(25% 25% 25% 25%)");
  expect(opaqueInset(...pixels(["#...", "...."]))).toBe("inset(0% 75% 50% 0%)");
  expect(opaqueInset(...pixels(["#.", ".#"]))).toBeNull();
  expect(opaqueInset(...pixels(["..", ".."]))).toBeNull();
});
