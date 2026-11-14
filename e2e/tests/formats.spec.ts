import { expect, test, type Gu } from "../app";

async function resize(gu: Gu, width: number, height: number, format: string): Promise<void> {
  await gu.page.setViewportSize({ width, height });
  await expect(gu.page.locator("html")).toHaveAttribute("data-format", format);
}

const px = (gu: Gu, sel: string, prop: string) =>
  gu.page.locator(sel).first().evaluate((el, p) => parseFloat(getComputedStyle(el).getPropertyValue(p)), prop);

test.describe("landscape formats", () => {
  test("pocket (phone sideways): small tabs and covers", async ({ gu }) => {
    await resize(gu, 832, 384, "pocket");
    expect(await px(gu, ".top .tab", "font-size")).toBeLessThanOrEqual(12.5);
    expect(await px(gu, ".lane .poster", "width")).toBeLessThanOrEqual(76);
  });

  test("medium (handheld): between pocket and salon", async ({ gu }) => {
    await resize(gu, 960, 540, "medium");
    const tab = await px(gu, ".top .tab", "font-size");
    expect(tab).toBeGreaterThan(12.5);
    expect(tab).toBeLessThan(15);
  });

  test("salon is unchanged at 1600 × 900", async ({ gu }) => {
    await expect(gu.page.locator("html")).toHaveAttribute("data-format", "salon");
    expect(await px(gu, ".top .tab", "font-size")).toBe(15);
  });
});

test.describe("narrow (phone upright)", () => {
  test("bottom tab bar instead of the top tabs; a tap switches tab", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await expect(gu.page.locator(".bnav")).toBeVisible();
    await expect(gu.page.locator(".top .tabs")).toBeHidden();
    await gu.page.locator('.bnav [data-tab="systems"]').click();
    await expect(gu.page.locator('.bnav [data-tab="systems"]')).toHaveClass(/\bon\b/);
    await expect(gu.view.locator('.fx[data-sys="snes"]')).toBeVisible();
  });

  test("back from a tab reaches the bottom bar with the pad", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.nav("back");
    await expect(gu.page.locator(".bnav .fx.f")).toHaveCount(1);
  });

  test("home: a Continue card with Play, then rows of covers", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    const card = gu.view.locator(".nfeature");
    await expect(card).toBeVisible();
    await expect(card.locator('[data-act="play"]')).toBeVisible();
    expect(await gu.view.locator(".nrow").count()).toBeGreaterThan(1);
  });

  test("a system page is a 3-column grid", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator('.bnav [data-tab="systems"]').click();
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const cols = await gu.page.locator(".grid.posters").first().evaluate((el) => getComputedStyle(el).gridTemplateColumns.split(" ").length);
    expect(cols).toBe(3);
  });

  test("the game page stacks: cover, then a full-width Play", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator(".nfeature .ncover").click();
    await expect(gu.page.locator("[data-gpage]")).toBeVisible();
    const play = gu.page.locator('[data-gpage] [data-act="play"], [data-gpage] [data-act="continue"]').first();
    const box = await play.boundingBox();
    expect(box!.width).toBeGreaterThan(150);
  });

  test("settings: sections in a row above the items", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    const nav = await gu.page.locator(".set-nav").evaluate((el) => getComputedStyle(el).flexDirection);
    expect(nav).toBe("row");
  });
});

test("narrow top bar: title and a menu button that opens the quick menu", async ({ gu }) => {
  await resize(gu, 384, 832, "narrow");
  await expect(gu.page.locator(".top .ttl")).toBeVisible();
  await gu.page.locator('.top [data-act="menu"]').click();
  await expect(gu.modal).toContainText("Réglages…");
});

test("a format change on another tab keeps the tab and does not jump to a home game", async ({ gu }) => {
  await resize(gu, 832, 384, "pocket");
  await gu.page.locator('.top [data-tab="systems"]').click();
  await gu.nav("down");
  await expect(gu.view.locator(".fx.f[data-sys]")).toHaveCount(1);
  await resize(gu, 384, 832, "narrow");
  await resize(gu, 832, 384, "pocket");
  await expect(gu.page.locator('.top [data-tab="systems"]')).toHaveClass("fx tab on");
  await expect(gu.page.locator('.home .fx.f[data-g]')).toHaveCount(0);
});

test("turning the phone keeps the focused game", async ({ gu }) => {
  await resize(gu, 832, 384, "pocket");
  await gu.nav("down", "right");
  const name = await gu.focused.getAttribute("data-name");
  await resize(gu, 384, 832, "narrow");
  await resize(gu, 832, 384, "pocket");
  await expect(gu.focused).toHaveAttribute("data-name", name ?? "");
});
