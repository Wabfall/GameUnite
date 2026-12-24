import { mkdirSync, readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { expect, test, type Gu } from "../app";

// The Néon example theme (`themes/neon`) must load exactly as it is shipped: copied to the data
// folder and selected, it is applied and not replaced by Salon.
const DIR = resolve(__dirname, "..", "..", "themes", "neon");
const files = Object.fromEntries(readdirSync(DIR).map((f) => [`themes/neon/${f}`, readFileSync(join(DIR, f))]));

// `GU_THEME_SHOTS=<folder>`: the test also writes screenshots of the theme there (to look at it,
// or to refresh `themes/neon/preview.jpg`).
const SHOTS = process.env.GU_THEME_SHOTS;

async function shot(gu: Gu, name: string): Promise<void> {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  await gu.page.screenshot({ path: join(SHOTS, `${name}.jpg`), type: "jpeg", quality: 86 });
}

const cssVar = (gu: Gu, name: string) =>
  gu.page.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n).trim(), name);

test.describe("néon theme", () => {
  test.use({ settings: { display: { theme: "neon" }, interface: { previews: false, uiSounds: false } }, files });

  test("loads as shipped: values, font and stylesheet", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await expect(gu.page.locator("body")).toHaveAttribute("data-theme", "neon");
    await expect.poll(() => cssVar(gu, "--accent")).toBe("#ff2a9d");
    expect(await cssVar(gu, "--rk")).toBe("0");
    expect(await cssVar(gu, "--focus-glow")).toBe("#ff2a9d");
    expect(await cssVar(gu, "--display")).toContain("Barlow Condensed");
    // The font file is served and used.
    await expect
      .poll(() =>
        gu.page.evaluate(() => document.fonts.ready.then(() => document.fonts.check('800 20px "Barlow Condensed"'))),
      )
      .toBe(true);
    // theme.css is applied: capitals on the row titles, a cyan offset under the focused tile.
    await expect(gu.page.locator(".row h2").first()).toHaveCSS("text-transform", "uppercase");
    await expect(gu.page.locator(".tile.f").first()).toHaveCSS(
      "box-shadow",
      /rgba\(25, 230, 255, 0\.95\) 6px 6px 0px 3px/,
    );
    await gu.page.waitForTimeout(1500);
    await shot(gu, "home");

    await gu.nav("accept");
    await expect(gu.view).toHaveClass(/\bgame\b/);
    await gu.page.waitForTimeout(2500);
    await shot(gu, "game");
  });

  test("pages: the grid behind the systems, and a system's own accent", async ({ gu }) => {
    await gu.tab("systems");
    await expect(gu.page.locator(".veil")).toHaveClass(/\bon\b/);
    await expect
      .poll(() => gu.page.evaluate(() => getComputedStyle(document.querySelector(".veil")!, "::after").animationName))
      .toBe("neon-floor");
    await gu.page.waitForTimeout(1200);
    await shot(gu, "systems");

    await gu.view.locator('.fx[data-sys="snes"]').click();
    await expect(gu.view).toHaveAttribute("data-system", "snes");
    await expect
      .poll(() => gu.view.evaluate((el) => getComputedStyle(el).getPropertyValue("--accent").trim()))
      .toBe("#c79bff");
    await gu.page.waitForTimeout(1500);
    await shot(gu, "system");

    await gu.nav("menu");
    await expect(gu.modal).toBeVisible();
    await gu.page.waitForTimeout(600);
    await shot(gu, "menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    await gu.page.waitForTimeout(800);
    await shot(gu, "settings");
  });

  test("reduced animations stop the grid and the flicker", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await gu.page.evaluate(() => document.body.classList.add("reduced"));
    await expect(gu.page.locator(".row.cur h2").first()).toHaveCSS("animation-name", "none");
    expect(
      await gu.page.evaluate(() => getComputedStyle(document.querySelector(".veil")!, "::after").animationName),
    ).toBe("none");
    expect(
      await gu.page.evaluate(() => getComputedStyle(document.querySelector(".tile.f")!, "::after").animationName),
    ).toBe("none");
  });
});
