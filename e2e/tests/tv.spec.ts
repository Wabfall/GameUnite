// The TV (decision D56): the tablet's pages drawn larger, the home that follows the selection.
import { expect, test } from "../app";

test.describe("home on a TV", () => {
  test("up from the first row reaches Play, and A starts the game", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    const name = (await gu.focused.getAttribute("data-name"))!;
    await expect(gu.view.locator(".hero")).toHaveAttribute("data-of", name);
    await gu.nav("up");
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await gu.nav("accept");
    await expect.poll(() => gu.log(), { timeout: 15_000 }).toContain(`game started: ${name}`);
  });

  test("the game at the top is the one selected; from a lower row, up goes to the row above", async ({ gu }) => {
    await gu.expectFocusName(/.+/);
    await gu.nav("right");
    const second = (await gu.focused.getAttribute("data-name"))!;
    await expect(gu.view.locator(".hero")).toHaveAttribute("data-of", second);
    await gu.nav("down", "down");
    const rows = gu.view.locator(".track > .row");
    await expect(rows.nth(2).locator(".fx.f")).toHaveCount(1);
    await gu.nav("up");
    await expect(rows.nth(1).locator(".fx.f")).toHaveCount(1);
    await gu.nav("up");
    await expect(rows.nth(0).locator(".fx.f")).toHaveCount(1);
  });

  test("the selected game has a ring and does not move", async ({ gu }) => {
    await expect(gu.page.locator("html")).toHaveAttribute("data-ring", "");
    const tile = gu.page.locator(".tile.f").first();
    await expect(tile).toHaveCSS("outline-style", "solid");
    await expect(tile).toHaveCSS("transform", "none");
  });
});

test.describe("pages on a TV", () => {
  test("the filter: a pad starts on the sort, and Clear is up from there", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await expect(gu.view.locator(".grid .fx").first()).toBeVisible();
    await gu.nav("menu");
    await gu.pick(/Filtrer/);
    const filter = gu.page.locator(".filter-modal");
    await expect(filter).toBeVisible();
    await expect(filter.locator("section").first().locator(".fx.f")).toHaveCount(1);
    await gu.nav("up");
    await expect(filter.locator('[data-act="clear"]')).toHaveClass(/\bf\b/);
  });

  test("the emulators: the selection starts on the first one", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.set-sec[data-sec="emulators"]').click();
    await gu.view.locator('.set-item[data-item="list"]').click();
    await expect(gu.view.locator(".set-items [data-emu]").first()).toHaveClass(/\bf\b/);
  });
});
