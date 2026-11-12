import { describe, expect, it } from "vitest";
import type { ThemeView } from "./bindings/ThemeView";
import { applyTheme, fontFaces } from "./theme";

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
});
