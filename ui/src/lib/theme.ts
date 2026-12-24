import type { ThemeView } from "./bindings/ThemeView";
import { MEDIA_BASE } from "./media";

/** URL of a file of the active theme (`gu://localhost/theme/<file>`). */
export function themeFile(name: string, base = MEDIA_BASE): string {
  return `${base}theme/${name}`;
}

/** `@font-face` rules of the theme's fonts, served from the active theme's folder. */
export function fontFaces(view: Pick<ThemeView, "fonts">, base = MEDIA_BASE): string {
  return view.fonts
    .map(
      (f) => `@font-face { font-family: "${f.family}"; src: url("${themeFile(f.file, base)}"); font-display: swap; }`,
    )
    .join("\n");
}

let applied: string[] = [];

/** The focus of a theme that says nothing of it: Salon's, a ring around what is selected. */
const RING: Record<string, string> = {
  "--focus-scale": "1.1",
  "--focus-tilt": "1",
  "--focus-glow": "transparent",
  "--focus-outline": "0px",
  "--focus-shadow": "0.6",
  "--focus-anim": "none",
};

/** False when the theme draws its own focus (zoom, glow, outline, bounce): it keeps it. */
export function hasRing(vars: ThemeView["vars"]): boolean {
  return Object.entries(RING).every(([k, v]) => (vars[k] ?? v) === v);
}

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
  root.toggleAttribute("data-ring", hasRing(view.vars));
  doc.body.classList.toggle("reduced", view.reducedMotion);
  doc.body.dataset.theme = view.id;
  doc.body.dataset.layout = view.theme.layout ?? "rows";
}

/** Color of a text written on `hex`: dark on light colors, white on dark ones. */
export function textOn(hex: string): string {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? [...h].map((c) => c + c).join("") : h;
  const [r, g, b] = [0, 2, 4].map((i) => parseInt(full.slice(i, i + 2), 16) / 255);
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.5 ? "#0b0c10" : "#ffffff";
}

export type AccentParam = { system: string | null | undefined; accents: { [k in string]?: string } | undefined };

/** Svelte action: `data-system` on the element, and the theme's accent for that system. */
export function systemAccent(node: HTMLElement, p: AccentParam): { update: (p: AccentParam) => void } {
  const apply = ({ system, accents }: AccentParam) => {
    if (system) node.dataset.system = system;
    else delete node.dataset.system;
    const c = system ? accents?.[system] : undefined;
    if (c) {
      node.style.setProperty("--accent", c);
      node.style.setProperty("--on-accent", textOn(c));
    } else {
      node.style.removeProperty("--accent");
      node.style.removeProperty("--on-accent");
    }
  };
  apply(p);
  return { update: apply };
}

/** Mean relative luminance (0 to 1) of RGBA pixels. */
export function averageLuminance(px: Uint8ClampedArray): number {
  let sum = 0;
  const n = px.length / 4;
  for (let i = 0; i < px.length; i += 4) sum += (0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2]) / 255;
  return n ? sum / n : 0;
}

/** Text color over an image of that luminance. */
export function onImage(lum: number): string {
  return lum > 0.55 ? "#0b0c10" : "#ffffff";
}

/** Same choice as `onImage`, as an "r, g, b" triplet. */
export function onImageRgb(lum: number): string {
  return lum > 0.55 ? "11, 12, 16" : "255, 255, 255";
}

/** Luminance of a loaded image, from a 16×16 copy; null if the canvas is not readable. */
export function imageLuminance(img: HTMLImageElement): number | null {
  try {
    const c = document.createElement("canvas");
    c.width = c.height = 16;
    const ctx = c.getContext("2d");
    if (!ctx) return null;
    ctx.drawImage(img, 0, 0, 16, 16);
    return averageLuminance(ctx.getImageData(0, 0, 16, 16).data);
  } catch {
    return null;
  }
}
