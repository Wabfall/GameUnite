import type { Density } from "./bindings/Density";
import type { DisplaySettings } from "./bindings/DisplaySettings";

const SCALE: Record<Exclude<Density, "auto">, number> = { compact: 0.9, normal: 1, large: 1.15 };

/** Tile size factor; `auto`: compact under 820 px of height (spec §10.3). */
export function densityScale(d: Density, height: number): number {
  if (d === "auto") return height < 820 ? SCALE.compact : SCALE.normal;
  return SCALE[d];
}

export function displayVars(d: DisplaySettings, w: number, h: number): Record<string, string> {
  const os = Math.max(0, Math.min(5, d.overscan)) / 100;
  return {
    "--k": String(densityScale(d.density, h)),
    // Phones and tablets have sizes of their own: only a density the player chose changes them.
    "--k-page": String(d.density === "auto" ? 1 : SCALE[d.density]),
    "--fs": String(d.textScale / 100),
    "--os-x": `${Math.round(w * os)}px`,
    "--os-y": `${Math.round(h * os)}px`,
  };
}

export function applyDisplay(d: DisplaySettings, win: Window = window): void {
  const doc = win.document;
  for (const [k, v] of Object.entries(displayVars(d, win.innerWidth, win.innerHeight))) {
    doc.documentElement.style.setProperty(k, v);
  }
  doc.body.classList.toggle("overscan", d.overscan > 0);
}
