import { expect, test, type Gu } from "../app";
import { png } from "../fixture";

// Salon must look exactly as it did before the theme extension work (spec 2026-11-13 §5).
// The reference images were taken on unchanged code; never update them to make a test pass.
const SHOT = { animations: "disabled" as const, maxDiffPixelRatio: 0.002 };

// Text that depends on today's date: the top bar clock and "Joué il y a 5 jours" style lines.
const dated = (gu: Gu) => [gu.page.locator(".clock"), gu.page.getByText(/^Joué /)];

test.describe("salon look", () => {
  test.use({ settings: { interface: { previews: false, uiSounds: false } } });

  test("home", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await gu.page.waitForTimeout(1500);
    await expect(gu.page).toHaveScreenshot("salon-home.png", { ...SHOT, mask: dated(gu) });
  });

  test("game page", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await gu.nav("accept");
    await expect(gu.view).toHaveClass(/\bgame\b/);
    await gu.page.waitForTimeout(2500);
    await expect(gu.page).toHaveScreenshot("salon-game.png", { ...SHOT, mask: dated(gu) });
  });

  test("system page", async ({ gu }) => {
    await gu.tab("systems");
    await gu.nav("down", "accept");
    await expect(gu.view).toHaveClass(/\bsub\b/);
    await gu.page.waitForTimeout(1500);
    await expect(gu.page).toHaveScreenshot("salon-system.png", { ...SHOT, mask: dated(gu) });
  });

  test("settings", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    await gu.page.waitForTimeout(800);
    await expect(gu.page).toHaveScreenshot("salon-settings.png", { ...SHOT, mask: dated(gu) });
  });
});

const ESSAI = {
  name: "Essai",
  layout: "rows",
  focus: { scale: 120, tilt: false, bounce: true, glow: "#ff00ff", glowSize: 30, outline: 2, shadow: 0.2 },
  backdrop: { blur: 18, dim: 0.75, lift: 0.3, layer: { file: "fond.png", place: "over", opacity: 0.5 } },
  textOnImage: "theme",
  accents: { snes: "#7b5cff" },
  preview: "fond.png",
};

test.describe("theme extension points", () => {
  test.use({
    settings: { display: { theme: "essai" }, interface: { previews: false, uiSounds: false } },
    files: { "themes/essai/theme.json": JSON.stringify(ESSAI), "themes/essai/fond.png": png(64, 36, [40, 200, 120]) },
  });

  test("variables, layer, veil and attributes", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    const body = gu.page.locator("body");
    await expect.poll(() => gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--focus-scale").trim())).toBe("1.2");
    await expect(body).toHaveAttribute("data-theme", "essai");
    await expect(body).toHaveAttribute("data-layout", "rows");
    await expect(body).toHaveAttribute("data-view", "home");
    await expect(gu.page.locator(".stage img.layer")).toHaveCSS("opacity", "0.5");
    await expect(gu.page.locator(".stage .lift")).toHaveCSS("background-color", "rgba(255, 255, 255, 0.3)");
    await expect(gu.page.locator(".tile.f").first()).toHaveCSS("animation-name", "gu-bounce");
  });

  test("system accent on the system page", async ({ gu }) => {
    await gu.tab("systems");
    await gu.nav("down", "accept");
    await expect(gu.view).toHaveAttribute("data-system", "snes");
    await expect.poll(() => gu.view.evaluate((el) => getComputedStyle(el).getPropertyValue("--accent").trim())).toBe("#7b5cff");
    await expect(gu.page.locator("body")).toHaveAttribute("data-view", "system");
  });
});
