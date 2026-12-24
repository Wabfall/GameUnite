import { describe, expect, it } from "vitest";
import type { ThemeView } from "./bindings/ThemeView";
import {
  applyTheme,
  averageLuminance,
  fontFaces,
  hasRing,
  onImage,
  onImageRgb,
  systemAccent,
  textOn,
  themeFile,
} from "./theme";

const view = (over: Partial<ThemeView> = {}): ThemeView =>
  ({
    id: "bleu",
    name: "Bleu",
    builtin: false,
    vars: { "--accent": "#4da3ff", "--k-tile": "1.15" },
    fonts: [{ family: "Titre", file: "titre.woff2" }],
    css: ".tile { outline: 0; }",
    videos: true,
    reducedMotion: false,
    theme: {} as ThemeView["theme"],
    warning: null,
    ...over,
  }) as ThemeView;

describe("theme", () => {
  it("writes font faces served by the media protocol", () => {
    expect(fontFaces(view(), "http://gu.localhost/")).toBe(
      '@font-face { font-family: "Titre"; src: url("http://gu.localhost/theme/titre.woff2"); font-display: swap; }',
    );
  });

  it("applies variables, fonts and CSS, and removes the previous theme's", () => {
    applyTheme(view());
    const root = document.documentElement;
    expect(root.style.getPropertyValue("--accent")).toBe("#4da3ff");
    expect(document.getElementById("gu-theme-css")?.textContent).toContain("outline");
    expect(document.getElementById("gu-theme-fonts")?.textContent).toContain("Titre");
    applyTheme(view({ vars: { "--accent": "#fff" }, fonts: [], css: null, reducedMotion: true }));
    expect(root.style.getPropertyValue("--k-tile")).toBe("");
    expect(document.getElementById("gu-theme-css")?.textContent).toBe("");
    expect(document.body.classList.contains("reduced")).toBe(true);
  });

  it("the ring is for a theme that draws no focus of its own", () => {
    expect(hasRing({ "--accent": "#fff" })).toBe(true);
    expect(hasRing({ "--focus-glow": "#ff00ff" })).toBe(false);
    applyTheme(view({ vars: {} }));
    expect(document.documentElement.hasAttribute("data-ring")).toBe(true);
    applyTheme(view({ vars: { "--focus-anim": "gu-bounce" } }));
    expect(document.documentElement.hasAttribute("data-ring")).toBe(false);
  });

  it("text on an accent: dark on light colors, white on dark ones", () => {
    expect(textOn("#f4f5f7")).toBe("#0b0c10");
    expect(textOn("#ffd23f")).toBe("#0b0c10");
    expect(textOn("#4d2aa0")).toBe("#ffffff");
  });

  it("marks the body with the theme and its layout", () => {
    applyTheme(view({ id: "neon", theme: { layout: "rows" } as ThemeView["theme"] }));
    expect(document.body.dataset.theme).toBe("neon");
    expect(document.body.dataset.layout).toBe("rows");
  });

  it("theme files are served from the active theme's folder", () => {
    expect(themeFile("clic.ogg", "http://gu.localhost/")).toBe("http://gu.localhost/theme/clic.ogg");
  });

  it("systemAccent marks the system and sets its accent", () => {
    const el = document.createElement("div");
    const a = systemAccent(el, { system: "snes", accents: { snes: "#7b5cff" } });
    expect(el.dataset.system).toBe("snes");
    expect(el.style.getPropertyValue("--accent")).toBe("#7b5cff");
    expect(el.style.getPropertyValue("--on-accent")).toBe("#ffffff");
    a.update({ system: "nes", accents: { snes: "#7b5cff" } });
    expect(el.dataset.system).toBe("nes");
    expect(el.style.getPropertyValue("--accent")).toBe("");
    a.update({ system: null, accents: {} });
    expect(el.dataset.system).toBeUndefined();
  });

  it("average luminance of RGBA pixels, and the text color over it", () => {
    const white = new Uint8ClampedArray([255, 255, 255, 255, 255, 255, 255, 255]);
    const black = new Uint8ClampedArray([0, 0, 0, 255, 0, 0, 0, 255]);
    expect(averageLuminance(white)).toBeCloseTo(1);
    expect(averageLuminance(black)).toBe(0);
    expect(onImage(0.8)).toBe("#0b0c10");
    expect(onImage(0.2)).toBe("#ffffff");
    expect(onImageRgb(0.8)).toBe("11, 12, 16");
    expect(onImageRgb(0.2)).toBe("255, 255, 255");
  });
});
