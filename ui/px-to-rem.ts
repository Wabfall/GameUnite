import type { Plugin } from "postcss";

/** One rem is 16 px on phones, tablets and handhelds, and more on a TV (`rootSize` in `screen.ts`). */
const REM = 16;

/** `px` in a value as `rem`. Names, strings and `url()` stay; so does 0, without a unit to lose. */
export function pxToRem(value: string): string {
  return value.replace(
    /"[^"]*"|'[^']*'|url\([^)]*\)|(?<![\w#.-])(-?)(\d*\.?\d+)px\b/g,
    (all: string, sign?: string, n?: string) => {
      if (n === undefined) return all;
      const rem = Number(n) / REM;
      return rem === 0 ? "0px" : `${sign}${Number(rem.toFixed(5))}rem`;
    },
  );
}

/** A text's size, `calc(15px * var(--fs))`, as large as the screen asks: `--type-min`, `--type-from`
 * and `--type-share` are neutral in salon.css and enlarge the small ones on a TV (paged.css). */
export function readable(value: string): string {
  const end = " * var(--fs))";
  const start = value.indexOf("calc(");
  const stop = value.indexOf(end);
  if (start < 0 || stop < 0) return value;
  const size = value.slice(start + 5, stop);
  return `${value.slice(0, start)}calc(max(${size}, var(--type-min), var(--type-from) + var(--type-share) * ${size})${end}${value.slice(stop + end.length)}`;
}

/** The styles are written in the pixels of the drawings, for a page 1280 × 720 or smaller. Built in
 * rem, the same page fills a TV of any size (decision D56). Media queries keep their pixels. */
export function scaleWithTheScreen(): Plugin {
  return {
    postcssPlugin: "gameunite-px-to-rem",
    Declaration(decl) {
      if (decl.value.includes("px")) {
        const value = pxToRem(decl.prop.startsWith("font") ? readable(decl.value) : decl.value);
        if (value !== decl.value) decl.value = value;
      }
    },
  };
}
