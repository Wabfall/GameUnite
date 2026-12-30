// What a screen reader, a magnifier and the high contrast colours get from the interface. The rules
// that hold for every screen (names, roles, structure) are checked by the gallery, with axe.
import { expect, test } from "../app";

test.describe("accessibility", () => {
  test("the system's focus follows the pad: a screen reader says the game, its console and its row", async ({ gu }) => {
    await gu.expectFocusName("ActRaiser");
    await expect(gu.focused).toBeFocused();
    await expect(gu.focused).toHaveAccessibleName(/^ActRaiser, .*Super Nintendo/);
    await expect(gu.page.locator('.row[data-k="continue"]')).toHaveAccessibleName(/.+/);
    await gu.nav("right");
    await expect(gu.focused).toBeFocused();
    await expect(gu.focused).toHaveAccessibleName(/^Super Metroid, /);
    // Another page, a dialog over it, and back: never lost on the way.
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await expect(gu.focused).toBeFocused();
    await expect(gu.view).toHaveAccessibleName("Super Metroid");
    await gu.nav("menu");
    await expect(gu.modal).toHaveAttribute("aria-modal", "true");
    await expect(gu.modal.locator(".fx.f")).toBeFocused();
    await gu.nav("back");
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await expect(gu.focused).toBeFocused();
  });

  test("the selection follows a focus that the system moved, but not one that comes back with the window", async ({
    gu,
  }) => {
    await gu.expectFocusName("ActRaiser");
    const metroid = gu.page.locator('.row[data-k="continue"] .fx[data-name="Super Metroid"]');
    await metroid.focus();
    await gu.expectFocusName("Super Metroid");
    // Its own click, for a button the selection does not go to.
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
    await gu.nav("back");
    await gu.expectFocusName("Super Metroid");
    // The mouse selected another game since: the window coming back does not undo it.
    const actraiser = gu.page.locator('.row[data-k="continue"] .fx[data-name="ActRaiser"]');
    const box = (await actraiser.boundingBox())!;
    await gu.page.mouse.move(box.x + 20, box.y + 20);
    await gu.page.mouse.move(box.x + 40, box.y + 40);
    await gu.expectFocusName("ActRaiser");
    await expect(metroid).toBeFocused();
    await gu.page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(actraiser).toBeFocused();
    await gu.expectFocusName("ActRaiser");
  });

  test("tabs, switches and choices say their state", async ({ gu }) => {
    await expect(gu.page.locator(".top [aria-current=page]")).toHaveAttribute("data-tab", "home");
    await gu.nav("tab_next");
    await expect(gu.page.locator(".top [aria-current=page]")).toHaveAttribute("data-tab", "systems");
    await gu.nav("tab_prev");
    await gu.page.locator('.top [data-act="settings"]').click();
    await gu.page.locator('.set-nav [data-sec="startup"]').click();
    await expect(gu.page.locator('.set-nav [aria-current="true"]')).toHaveAttribute("data-sec", "startup");
    const line = gu.view.getByRole("switch").first();
    const was = await line.getAttribute("aria-checked");
    await line.click();
    await expect(line).toHaveAttribute("aria-checked", was === "true" ? "false" : "true");
  });

  test("with the system's high contrast colours, what is selected and what is on still show", async ({ gu }) => {
    await gu.page.emulateMedia({ forcedColors: "active" });
    try {
      await gu.expectFocusName("ActRaiser");
      await expect(gu.focused).toHaveCSS("outline-style", "solid");
      await expect(gu.focused).toHaveCSS("outline-width", "3px");
      await expect(gu.page.locator(".top .tab.on")).toHaveCSS("outline-style", "dashed");
    } finally {
      await gu.page.emulateMedia({ forcedColors: null });
    }
  });

  test("with the system set to more contrast, the grey texts become nearly white", async ({ gu }) => {
    const greys = () =>
      gu.page.evaluate(() => {
        const css = getComputedStyle(document.documentElement);
        return ["--fg-dim", "--fg-faint"].map((g) => css.getPropertyValue(g));
      });
    expect(await greys()).toEqual(["rgba(244, 245, 247, .64)", "rgba(244, 245, 247, .38)"]);
    await gu.page.emulateMedia({ contrast: "more" });
    try {
      expect(await greys()).toEqual(["rgba(244, 245, 247, .92)", "rgba(244, 245, 247, .8)"]);
    } finally {
      await gu.page.emulateMedia({ contrast: null });
    }
  });

  test.describe("a clean PC", () => {
    test.use({ fresh: true });

    test("the first start: each new screen is said, with its title", async ({ gu }) => {
      const shell = gu.view.getByRole("region", { name: "Bienvenue dans GameUnite" });
      await expect(shell).toHaveAccessibleDescription(/^Deux ou trois questions/);
      await expect(shell.locator("[data-setup-next]")).toBeFocused();
      // The same button keeps the focus on the next screen: its title is announced instead.
      const said = gu.view.locator('[aria-live="polite"]', { has: gu.page.locator("h1") });
      await said.evaluate((el) => el.setAttribute("data-same", ""));
      await gu.nav("accept");
      await expect(said).toContainText("Comment tu joues ?");
      await expect(said).toHaveAttribute("data-same", "");
      await expect(gu.view.getByRole("region", { name: "Comment tu joues ?" })).toBeVisible();
    });
  });
});
