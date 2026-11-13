import { expect, test, type Gu } from "../app";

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
