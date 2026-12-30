import { describe, expect, it } from "vitest";
import salon from "../styles/salon.css?raw";
import setup from "../views/Setup.svelte?raw";

/** WCAG 2.2, on the colours of the themes GameUnite ships: 4.5 for a text, 3 for a ring or an icon. */
interface Theme {
  name: string;
  colors: Record<string, string>;
  accents?: Record<string, string>;
}
const themes = Object.values(
  import.meta.glob<Theme>("../../../themes/*/theme.json", { eager: true, import: "default" }),
);

type Rgb = [number, number, number];
const rgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
const over = (top: Rgb, alpha: number, under: Rgb) => top.map((c, i) => c * alpha + under[i] * (1 - alpha)) as Rgb;
function light(c: Rgb): number {
  const [r, g, b] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
function contrast(a: Rgb, b: Rgb): number {
  const [hi, lo] = [light(a), light(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}
/** The opacities a grey is given in a file, all of them (the page's, the hero's). */
const alphas = (css: string, grey: string) =>
  [...css.matchAll(new RegExp(`--fg-${grey}: rgba\\(.*, ([\\d.]+)\\);`, "g"))].map((m) => Number(m[1]));
const GREYS = ["dim", "faint"].flatMap((g) => [...alphas(salon, g), ...alphas(setup, g)]);

it("finds the greys of the themes and of the first start", () => expect(GREYS).toHaveLength(8));

describe.each(themes)("contrast of $name", ({ colors, accents }) => {
  const text = rgb(colors.text);
  it.each(["background", "surface"])("the texts, bright and grey, on the %s", (name) => {
    const under = rgb(colors[name]);
    expect(contrast(text, under)).toBeGreaterThanOrEqual(7);
    for (const grey of GREYS) expect(contrast(over(text, grey, under), under), `${grey}`).toBeGreaterThanOrEqual(4.5);
  });
  it("the text of a selected button, and the ring around what is selected", () => {
    expect(contrast(rgb(colors.accentText), rgb(colors.accent))).toBeGreaterThanOrEqual(4.5);
    for (const c of [colors.accent, ...Object.values(accents ?? {})])
      expect(contrast(rgb(c), rgb(colors.background)), c).toBeGreaterThanOrEqual(3);
  });
});
