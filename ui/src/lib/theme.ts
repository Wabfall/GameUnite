import type { ThemeView } from "./bindings/ThemeView";
import { MEDIA_BASE } from "./media";

/** `@font-face` rules of the theme's fonts, served from the active theme's folder. */
export function fontFaces(view: Pick<ThemeView, "fonts">, base = MEDIA_BASE): string {
  return view.fonts
    .map((f) => `@font-face { font-family: "${f.family}"; src: url("${base}theme/${f.file}"); font-display: swap; }`)
    .join("\n");
}

let applied: string[] = [];

function style(doc: Document, id: string, text: string): void {
  let el = doc.getElementById(id) as HTMLStyleElement | null;
  if (!el) {
    el = doc.createElement("style");
    el.id = id;
    doc.head.appendChild(el);
  }
  el.textContent = text;
}

/** Variables on `:root`, then the fonts, then `theme.css` (after the base CSS); the previous
 * theme's variables are removed first. */
export function applyTheme(view: ThemeView, doc: Document = document): void {
  const root = doc.documentElement;
  for (const k of applied) root.style.removeProperty(k);
  applied = [];
  for (const [k, v] of Object.entries(view.vars)) {
    if (v === undefined) continue;
    root.style.setProperty(k, v);
    applied.push(k);
  }
  style(doc, "gu-theme-fonts", fontFaces(view));
  style(doc, "gu-theme-css", view.css ?? "");
  doc.body.classList.toggle("reduced", view.reducedMotion);
}

/** Color of a text written on `hex`: dark on light colors, white on dark ones. */
export function textOn(hex: string): string {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? [...h].map((c) => c + c).join("") : h;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.5 ? "#0b0c10" : "#ffffff";
}
