import { expect, test, type Gu } from "../app";
import { png } from "../fixture";

// Salon must look exactly as it did before the theme extension work (spec 2026-11-13 §5).
// The reference images change only with a look changed on purpose; never update them to make a
// test pass.
const SHOT = { animations: "disabled" as const, maxDiffPixelRatio: 0.002 };

// Text that depends on today's date: the top bar clock and "Joué il y a 5 jours" style lines.
const dated = (gu: Gu) => [gu.page.locator(".clock"), gu.page.getByText(/^Joué /)];

test.describe("salon look", () => {
  test.use({ settings: { interface: { previews: false, uiSounds: false } } });

  test("home", async ({ gu }) => {
    // The banner of the missing emulators depends on the programs of the machine.
    await gu.page.evaluate(() => localStorage.setItem("gu.emu.assistant", "1"));
    await gu.page.reload();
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
    // "down" goes from the tab into the consoles: they must be there first.
    await expect(gu.view.locator(".fx[data-sys]").first()).toBeVisible();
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
    await expect
      .poll(() =>
        gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--focus-scale").trim()),
      )
      .toBe("1.2");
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
    await expect
      .poll(() => gu.view.evaluate((el) => getComputedStyle(el).getPropertyValue("--accent").trim()))
      .toBe("#7b5cff");
    await expect(gu.page.locator("body")).toHaveAttribute("data-view", "system");
  });

  test("system accent on the game page", async ({ gu }) => {
    await gu.tab("systems");
    await gu.nav("down", "accept");
    await expect(gu.view).toHaveAttribute("data-system", "snes");
    await gu.nav("down", "accept");
    const scroller = gu.view.locator(".scroller");
    await expect(scroller).toHaveAttribute("data-system", "snes");
    await expect
      .poll(() => scroller.evaluate((el) => getComputedStyle(el).getPropertyValue("--accent").trim()))
      .toBe("#7b5cff");
  });

  test("the theme choice shows the preview image", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.set-sec[data-sec="theme"]').click();
    // The list of themes loads after the section opens: until then the choice has no options.
    const img = gu.page.locator('button.opt:has-text("Essai") .opt-img');
    await expect(async () => {
      await gu.view.locator('.set-panel .set-item[data-item="theme"]').first().click();
      try {
        await expect(img).toBeVisible({ timeout: 1000 });
      } catch (e) {
        await gu.page.keyboard.press("Escape");
        throw e;
      }
    }).toPass({ timeout: 20_000 });
  });
});

test.describe("backdrop layer that replaces the background", () => {
  test.use({
    settings: { display: { theme: "essai" }, interface: { previews: false, uiSounds: false } },
    files: {
      "themes/essai/theme.json": JSON.stringify({
        ...ESSAI,
        backdrop: { ...ESSAI.backdrop, layer: { file: "fond.png", place: "replace", opacity: 1 } },
      }),
      "themes/essai/fond.png": png(64, 36, [40, 200, 120]),
    },
  });

  test("the game backdrop is hidden", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await expect(gu.page.locator(".stage")).toHaveClass(/replace/);
    await expect(gu.page.locator(".stage > img:not(.layer)").first()).toBeHidden();
  });
});
