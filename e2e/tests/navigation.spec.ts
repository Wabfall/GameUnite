import { expect, test } from "../app";

test.describe("home and navigation", () => {
  test("focus starts on the last game played, right and left stay in the row", async ({ gu }) => {
    await gu.expectFocusName("ActRaiser");
    await expect(gu.page.locator(".row.cur")).toHaveAttribute("data-k", "continue");
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    // End of the "Continue" row: nothing moves (it used to jump to the row below).
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("left");
    await gu.expectFocusName("ActRaiser");
    await gu.nav("left");
    await gu.expectFocusName("ActRaiser");
  });

  test("down changes rows, the row above fades out, up finds the tile left behind", async ({ gu }) => {
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("down");
    await expect(gu.page.locator(".row.cur")).not.toHaveAttribute("data-k", "continue");
    await expect(gu.page.locator('.row[data-k="continue"]')).toHaveClass(/\babove\b/);
    await gu.nav("right", "right");
    const second = await gu.focused.getAttribute("data-name");
    await gu.nav("up");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("down");
    await gu.expectFocusName(second!);
  });

  test("up then down at once comes back, while the rows still slide", async ({ gu }) => {
    await gu.nav("right", "down", "right");
    const from = (await gu.focused.getAttribute("data-name"))!;
    await expect(gu.focused).toHaveClass(/\btile\b/);
    await gu.page.waitForTimeout(700);
    await gu.emit("nav", "up");
    await gu.emit("nav", "down");
    await gu.page.waitForTimeout(700);
    await gu.expectFocusName(from);
    await expect(gu.focused).toHaveClass(/\btile\b/);
  });

  test("the presentation follows the focused game", async ({ gu }) => {
    await expect(gu.page.locator(".hero")).toContainText("ActRaiser est un jeu de gestion");
    await gu.nav("right");
    await expect(gu.page.locator(".hero")).toContainText("Super Metroid");
  });

  test("LB / RB cycle through the tabs", async ({ gu }) => {
    const on = gu.page.locator(".top .tab.on");
    await gu.nav("tab_next");
    await expect(on).toHaveAttribute("data-tab", "systems");
    await gu.nav("tab_next", "tab_next", "tab_next");
    await expect(on).toHaveAttribute("data-tab", "search");
    await gu.nav("tab_next");
    await expect(on).toHaveAttribute("data-tab", "home");
    await gu.nav("tab_prev");
    await expect(on).toHaveAttribute("data-tab", "search");
  });

  test("B from a tab goes to the tab bar, then to Home", async ({ gu }) => {
    // The banner of the missing emulators, between the tabs and the games, depends on the programs
    // of the machine, and shows whenever they have been looked for.
    await gu.page.evaluate(() => localStorage.setItem("gu.emu.assistant", "1"));
    await gu.page.reload();
    await gu.expectFocusName("ActRaiser");
    await gu.listening();
    await gu.nav("tab_next");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "systems");
    await expect(gu.focused).toHaveAttribute("data-sys", /.+/);
    await gu.nav("back");
    await expect(gu.focused).toHaveAttribute("data-tab", "systems");
    await gu.nav("back");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "home");
    await expect(gu.focused).toHaveAttribute("data-tab", "home");
    await gu.nav("down");
    await gu.expectFocusName("ActRaiser");
  });

  test("A opens the game page, B comes back to the same tile", async ({ gu }) => {
    await gu.nav("right", "accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Super Metroid");
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await gu.nav("back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
    await gu.expectFocusName("Super Metroid");
  });

  test("the keyboard does the same: arrows, Enter, Esc", async ({ gu }) => {
    await gu.key("ArrowRight");
    await gu.expectFocusName("Super Metroid");
    await gu.key("Enter");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Super Metroid");
    await gu.key("Escape");
    await gu.expectFocusName("Super Metroid");
    await gu.key("Tab");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "systems");
    await gu.key("Shift+Tab");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "home");
  });

  test("typing a letter on the home screen opens search", async ({ gu }) => {
    // Typed at once: the letters after the first must reach the search while it opens.
    await gu.page.keyboard.type("sup");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "search");
    // The text of the on-screen keyboard's line with a pad, the value of the search field without.
    const query = gu.view.locator(".query");
    await expect
      .poll(() => query.evaluate((e) => (e instanceof HTMLInputElement ? e.value : e.textContent)))
      .toBe("sup");
    await expect(gu.view.locator('.fx[data-name="Super Metroid"]')).toBeVisible();
  });

  test("the page moving under a still cursor (full screen) does not take the focus", async ({ gu }) => {
    await gu.nav("right");
    const name = (await gu.focused.getAttribute("data-name"))!;
    await gu.page.evaluate(() => {
      const move = (el: Element, clientY: number) =>
        el.dispatchEvent(
          new PointerEvent("pointermove", { bubbles: true, clientX: 9, clientY, screenX: 9, screenY: 40 }),
        );
      // Where the cursor is, on nothing; then a tab slides under it.
      move(document.body, 5);
      move(document.querySelector(".top .tab")!, 40);
    });
    await gu.page.waitForTimeout(200);
    await gu.expectFocusName(name);
  });

  test("a mouse event without movement (still cursor) does not take the focus", async ({ gu }) => {
    const tile = gu.page.locator('.row[data-k="continue"] .fx[data-name="Super Metroid"]');
    const b = (await tile.boundingBox())!;
    // The cursor was already there when the window opened: an event at the same spot changes nothing.
    await gu.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await gu.expectFocusName("Super Metroid");
    await gu.nav("left");
    await gu.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await gu.page.waitForTimeout(200);
    await gu.expectFocusName("ActRaiser");
    // A real movement does give the focus.
    await gu.page.mouse.move(b.x + b.width / 2 + 20, b.y + b.height / 2, { steps: 3 });
    await gu.expectFocusName("Super Metroid");
  });

  test("mouse: hover gives the focus, click opens", async ({ gu }) => {
    const tile = gu.page.locator('.row[data-k="continue"] .fx[data-name="Super Metroid"]');
    await tile.hover();
    await gu.expectFocusName("Super Metroid");
    await tile.click();
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Super Metroid");
  });

  test("nothing blurs the whole screen again at every frame while a list scrolls", async ({ gu }) => {
    // docs/performance.md: one backdrop-filter behind the pages took the grid from 60 to 37 frames
    // a second on a computer without a graphics card.
    const wide = () =>
      gu.page.evaluate(() =>
        [...document.querySelectorAll<HTMLElement>("body *")]
          .filter((e) => {
            const b = e.getBoundingClientRect();
            const c = getComputedStyle(e);
            const seen = c.opacity !== "0" && c.visibility === "visible";
            return seen && c.backdropFilter !== "none" && b.width * b.height > (innerWidth * innerHeight) / 2;
          })
          .map((e) => e.className),
      );
    for (const tab of ["systems", "search", "home"]) {
      await gu.page.locator(`.top [data-tab="${tab}"]`).click();
      expect(await wide(), tab).toEqual([]);
    }
    await gu.page.locator('.top [data-tab="systems"]').click();
    await expect(gu.page.locator(".stage")).toHaveClass(/veiled/);
    await gu.view.locator('[data-sys="snes"]').first().click();
    await expect(gu.view.locator(".grid.posters .poster").first()).toBeVisible();
    expect(await wide(), "a console").toEqual([]);
  });
});
