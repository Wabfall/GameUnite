import { expect, test, type Gu } from "../app";

async function resize(gu: Gu, width: number, height: number, format: string): Promise<void> {
  await gu.page.setViewportSize({ width, height });
  await expect(gu.page.locator("html")).toHaveAttribute("data-format", format);
}

const px = (gu: Gu, sel: string, prop: string) =>
  gu.page
    .locator(sel)
    .first()
    .evaluate((el, p) => parseFloat(getComputedStyle(el).getPropertyValue(p)), prop);

/** The texts on screen smaller than `min` px, with their size. */
const smallTexts = (gu: Gu, min: number) =>
  gu.page.evaluate((min) => {
    const small: string[] = [];
    const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = texts.nextNode(); n; n = texts.nextNode()) {
      const el = n.parentElement!;
      if (!n.textContent!.trim() || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const size = parseFloat(getComputedStyle(el).fontSize);
      if (size < min - 0.1) small.push(`${size} px: ${n.textContent!.trim()}`);
    }
    return small;
  }, min);

/** The texts closer than 5 % to the sides of the screen. A row goes on past the right one, and the
 * letters of a long list are drawn in the margin. */
const textsAtTheEdge = (gu: Gu) =>
  gu.page.evaluate(() => {
    const [from, to] = [innerWidth * 0.05 - 1, innerWidth * 0.95 + 1];
    const cut: string[] = [];
    const texts = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = texts.nextNode(); n; n = texts.nextNode()) {
      const el = n.parentElement!;
      if (!n.textContent!.trim() || !el.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
      const range = document.createRange();
      range.selectNodeContents(n);
      const box = range.getBoundingClientRect();
      const row = el.closest(".lane");
      if (box.width > 1 && (box.left < from || (box.right > to && !row)))
        cut.push(`${Math.round(box.left)}-${Math.round(box.right)}: ${n.textContent!.trim()}`);
    }
    return cut;
  });

test.describe("landscape formats", () => {
  test("pocket (phone sideways): small tabs and covers", async ({ gu }) => {
    await resize(gu, 832, 384, "pocket");
    expect(await px(gu, ".top .tab", "font-size")).toBeLessThanOrEqual(12.5);
    expect(await px(gu, ".lane .poster", "width")).toBeLessThanOrEqual(96);
  });

  test("a low window (laptop, handheld) shows the page of a TV, a little smaller", async ({ gu }) => {
    await resize(gu, 1280, 720, "salon");
    await expect(gu.page.locator("html")).toHaveCSS("font-size", "16px");
    await resize(gu, 960, 540, "salon");
    await expect(gu.page.locator("html")).toHaveCSS("font-size", "14px");
    // The logo of the game stays under the tabs, and Play over the first row.
    const box = async (sel: string) => (await gu.page.locator(sel).first().boundingBox())!;
    const tabs = await box(".tabs");
    const logo = await box(".home .hero :is(.hero-logo.ld, .hero-name:visible)");
    const play = await box(".home .hero .nact .btn");
    const lane = await box(".home .row.cur .lane .tile");
    expect(logo.y).toBeGreaterThanOrEqual(tabs.y + tabs.height);
    expect(play.y + play.height).toBeLessThan(lane.y);
  });

  test("on a 32:9 screen the page stays in the middle, on a 21:9 one it takes the whole width", async ({ gu }) => {
    await resize(gu, 5120, 1440, "salon");
    // 1 rem is 32 px: a page of 1720 points is 3440 px wide, 840 px from each side.
    await expect.poll(async () => (await gu.page.locator(".home .hero").boundingBox())!.x).toBe(840 + 128);
    const clock = (await gu.page.locator(".top .clock").boundingBox())!;
    expect(clock.x + clock.width).toBeCloseTo(5120 - 840 - 128, 0);
    await resize(gu, 3440, 1440, "salon");
    await expect.poll(async () => (await gu.page.locator(".home .hero").boundingBox())!.x).toBe(128);
  });

  test("a game's console is in a box, on the home and on its page", async ({ gu }) => {
    const home = gu.view.locator(".hero .sys-box");
    await expect(home).toHaveCSS("border-top-style", "solid");
    const name = await home.textContent();
    await gu.view.locator(".lane .tile.f").click();
    await expect(gu.view.locator(".pg-line .sys-box")).toHaveText(name!);
  });

  test("the settings: the page's name and Back stay while the list of sections scrolls", async ({ gu }) => {
    await resize(gu, 960, 540, "salon");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    const last = gu.view.locator(".set-nav .set-sec").last();
    for (let i = 0; i < 20 && !(await last.evaluate((el) => el.classList.contains("f"))); i++) await gu.nav("down");
    await expect(last).toBeInViewport({ ratio: 1 });
    await expect(gu.view.locator(".p-head h1")).toBeInViewport({ ratio: 1 });
  });

  test("a TV shows the page drawn for 1280 × 720, larger: the same part of the screen in 4K", async ({ gu }) => {
    const html = gu.page.locator("html");
    const share = async (width: number, height: number) => {
      await gu.page.setViewportSize({ width, height });
      await expect(html).toHaveCSS("font-size", `${(16 * height) / 720}px`);
      const tile = (await gu.view.locator(".lane .tile").first().boundingBox())!;
      return { tab: (await px(gu, ".top .tab", "font-size")) / height, tile: tile.width / width };
    };
    await expect(html).toHaveAttribute("data-format", "salon");
    const tv = await share(1600, 900);
    expect(tv.tab).toBeCloseTo(19.5 / 720, 4); // 15 as drawn, larger to be read from a couch
    const big = await share(3840, 2160);
    expect(big.tab).toBeCloseTo(tv.tab, 4);
    expect(big.tile).toBeCloseTo(tv.tile, 3);
  });

  test("a tablet keeps its sizes, whatever its screen", async ({ gu }) => {
    const cdp = await gu.page.context().newCDPSession(gu.page);
    await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 2 });
    await gu.page.setViewportSize({ width: 1600, height: 1000 });
    await expect(gu.page.locator("html")).toHaveAttribute("data-tablet", "");
    await expect(gu.page.locator("html")).toHaveCSS("font-size", "16px");
    await expect(gu.page.locator(".top .tab").first()).toHaveCSS("font-size", "15px");
  });

  test("on a 1080p TV no text is under 24 px, and most are 29", async ({ gu }) => {
    await gu.page.setViewportSize({ width: 1920, height: 1080 });
    await expect(gu.page.locator("html")).toHaveCSS("font-size", "24px");
    expect(await smallTexts(gu, 24), "home").toEqual([]);
    expect(await px(gu, ".hero .blurb", "font-size")).toBeCloseTo(29.25, 1);
    await gu.view.locator(".lane .tile.f").click();
    await expect(gu.view.locator(".pg-line .sys-box")).toBeVisible();
    expect(await smallTexts(gu, 24), "a game").toEqual([]);
    await gu.nav("menu");
    await expect(gu.page.locator(".modal-wrap .opt").first()).toBeVisible();
    expect(await smallTexts(gu, 24), "its options").toEqual([]);
    await gu.nav("back");
    await gu.nav("back");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    expect(await smallTexts(gu, 24), "the settings").toEqual([]);
  });

  test("on a TV no text is in the outer 5 % of the sides, which some crop", async ({ gu }) => {
    await gu.page.setViewportSize({ width: 1920, height: 1080 });
    await expect(gu.page.locator("html")).toHaveCSS("font-size", "24px");
    expect(await textsAtTheEdge(gu), "home").toEqual([]);
    await gu.view.locator(".lane .tile.f").click();
    await expect(gu.view.locator(".pg-line .sys-box")).toBeVisible();
    expect(await textsAtTheEdge(gu), "a game").toEqual([]);
    await gu.nav("menu");
    await expect(gu.page.locator(".modal-wrap .opt").first()).toBeVisible();
    expect(await textsAtTheEdge(gu), "its options").toEqual([]);
    await gu.nav("back");
    await gu.nav("back");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await expect(gu.view.locator(".settings")).toBeVisible();
    expect(await textsAtTheEdge(gu), "the settings").toEqual([]);
    await gu.nav("back");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await expect(gu.view.locator(".grid .fx").first()).toBeVisible();
    expect(await textsAtTheEdge(gu), "a console").toEqual([]);
    const tops = await gu.view
      .locator(".chips.line .chipb")
      .evaluateAll((all) => all.map((c) => c.getBoundingClientRect().top));
    expect(new Set(tops).size, "its choices are on one line").toBe(1);
    await expect(gu.page.locator(".ruler span").first()).toBeVisible();
    const columns = await gu.view
      .locator(".grid.posters")
      .evaluate((g) => getComputedStyle(g).gridTemplateColumns.split(" ").length);
    expect(columns, "covers in a row").toBe(10);
  });

  test("with the system's animations reduced, the page takes its new scale at once", async ({ gu }) => {
    await gu.page.emulateMedia({ reducedMotion: "reduce" });
    const size = await gu.page.evaluate(() => {
      const root = document.documentElement;
      const before = root.style.fontSize;
      root.style.fontSize = "31px";
      const now = getComputedStyle(root).fontSize;
      root.style.fontSize = before;
      return now;
    });
    expect(size).toBe("31px");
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

  test("a system page is a 4-column grid", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator('.bnav [data-tab="systems"]').click();
    await gu.view.locator('.fx[data-sys="snes"]').click();
    // The open view's grid, polled: read once from the whole page, it could be another view's
    // grid, or this one before its layout settled (CI saw 1 column, the screenshot all).
    const grid = gu.view.locator(".grid.posters");
    await expect(grid).toBeVisible();
    await expect.poll(() => grid.evaluate((el) => getComputedStyle(el).gridTemplateColumns.split(" ").length)).toBe(4);
  });

  test("the game page stacks: cover, then a full-width Play", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.page.locator(".nfeature .ncover-btn").click();
    await expect(gu.page.locator("[data-gpage]")).toBeVisible();
    const play = gu.page.locator('[data-gpage] [data-act="play"], [data-gpage] [data-act="continue"]').first();
    const box = await play.boundingBox();
    expect(box!.width).toBeGreaterThan(150);
  });

  test("settings: the list of sections, then a section on its own page", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await gu.nav("menu");
    await gu.pick("Réglages…");
    const list = gu.view.locator(".ps-list");
    await expect(list).toBeVisible();
    // What a section is set to shows without opening it.
    await expect(list.locator('[data-sec="interface"] small')).toHaveText("Français");
    await expect(gu.view.locator(".ps-pan")).toBeHidden();
    await list.locator('[data-sec="interface"]').click();
    await expect(list).toBeHidden();
    await expect(gu.view.locator(".ps-pan h2")).toHaveText("Langue et sons");
    await gu.nav("back");
    await expect(list).toBeVisible();
    await expect(gu.focused).toHaveAttribute("data-sec", "interface");
    await gu.nav("back");
    await expect(gu.view.locator(".ps")).toHaveCount(0);
  });
});

test("narrow top bar: title and a menu button that opens the quick menu", async ({ gu }) => {
  await resize(gu, 384, 832, "narrow");
  // Not on the home, where the picture of the last game played goes up to the top.
  await expect(gu.page.locator(".top .ttl")).toBeHidden();
  await gu.page.locator('.bnav [data-tab="systems"]').click();
  await expect(gu.page.locator(".top .ttl")).toBeVisible();
  await gu.page.locator('.top [data-act="menu"]').click();
  await expect(gu.modal).toContainText("Réglages…");
});

test("a format change on another tab keeps the tab and does not jump to a home game", async ({ gu }) => {
  await resize(gu, 832, 384, "pocket");
  await gu.page.locator('.top [data-tab="systems"]').click();
  await gu.nav("down");
  await expect(gu.view.locator(".fx.f[data-sys]")).toHaveCount(1);
  const sys = await gu.focused.getAttribute("data-sys");
  await resize(gu, 384, 832, "narrow");
  await expect(gu.focused).toHaveAttribute("data-sys", sys!);
  await resize(gu, 832, 384, "pocket");
  await expect(gu.focused).toHaveAttribute("data-sys", sys!);
  await expect(gu.page.locator('.top [data-tab="systems"]')).toHaveClass("fx tab on");
  await expect(gu.page.locator(".home .fx.f[data-g]")).toHaveCount(0);
});

test("turning the phone keeps the focused game", async ({ gu }) => {
  await resize(gu, 832, 384, "pocket");
  // Past the title and Play, a game of a row.
  await gu.nav("down");
  for (let i = 0; i < 4 && !(await gu.focused.getAttribute("class"))?.includes("tile"); i++) await gu.nav("down");
  await gu.nav("right");
  await expect(gu.focused).toHaveClass(/\btile\b/);
  const name = await gu.focused.getAttribute("data-name");
  expect(name).toBeTruthy();
  await resize(gu, 384, 832, "narrow");
  await resize(gu, 832, 384, "pocket");
  await expect(gu.focused).toHaveAttribute("data-name", name ?? "");
});

/** A finger on `el` (pointer events of type touch, as Android's WebView sends them). */
async function finger(gu: Gu, sel: string, holdMs = 0): Promise<void> {
  const el = gu.page.locator(sel).first();
  const box = (await el.boundingBox())!;
  const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await el.evaluate((node, p) => {
    const o = {
      bubbles: true,
      cancelable: true,
      composed: true,
      pointerType: "touch",
      isPrimary: true,
      clientX: p.x,
      clientY: p.y,
    };
    node.dispatchEvent(new PointerEvent("pointerdown", o));
  }, at);
  if (holdMs) await gu.page.waitForTimeout(holdMs);
  await el.evaluate((node, p) => {
    const o = {
      bubbles: true,
      cancelable: true,
      composed: true,
      pointerType: "touch",
      isPrimary: true,
      clientX: p.x,
      clientY: p.y,
    };
    node.dispatchEvent(new PointerEvent("pointerup", o));
    // The click that may follow the finger lifting (after a long press too).
    node.dispatchEvent(
      new MouseEvent("click", {
        bubbles: true,
        cancelable: true,
        composed: true,
        detail: 1,
        clientX: p.x,
        clientY: p.y,
      }),
    );
  }, at);
}

test.describe("by touch (Android)", () => {
  test("no Open / Back / Options / Tabs buttons at the bottom", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await finger(gu, '.bnav [data-tab="systems"]');
    await expect(gu.page.locator("html")).toHaveAttribute("data-touch", "");
    await expect(gu.page.locator(".hints .hint")).toHaveCount(0);
    await expect(gu.page.locator(".bottom-shade")).toHaveCount(0);
  });

  test("⋮ opens the options as a bottom sheet; a tap beside it closes it", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await finger(gu, '.bnav [data-tab="systems"]');
    const dots = gu.page.locator('.top [data-act="menu"]');
    await expect(dots).toBeVisible();
    await finger(gu, '.top [data-act="menu"]');
    await expect(gu.modal).toContainText("Réglages…");
    // At the bottom, a little off the edge, once its slide-in is over.
    const vh = gu.page.viewportSize()!.height;
    await expect
      .poll(async () => {
        const b = (await gu.modal.boundingBox())!;
        return Math.round(b.y + b.height);
      })
      .toBe(vh - 8);
    await gu.page.mouse.click(10, 10);
    await expect(gu.modal).toHaveCount(0);
  });

  test("sideways, the options open at the right: the page stays in sight", async ({ gu }) => {
    await resize(gu, 832, 384, "pocket");
    await finger(gu, '.top [data-tab="systems"]');
    await finger(gu, '.top [data-act="menu"]');
    await expect(gu.modal).toContainText("Réglages…");
    const b = (await gu.modal.boundingBox())!;
    expect(b.width).toBeLessThan(400);
    expect(Math.round(b.x + b.width)).toBeGreaterThan(832 - 20);
    await gu.page.mouse.click(10, 200);
    await expect(gu.modal).toHaveCount(0);
  });

  test("a long press on a game gives its options, without opening it", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await finger(gu, '.bnav [data-tab="home"]');
    const tile = ".nrow .fx[data-g]";
    const name = await gu.page.locator(tile).first().getAttribute("data-name");
    await finger(gu, tile, 650);
    await expect(gu.modal.locator("h2")).toHaveText(name ?? "");
    await gu.page.waitForTimeout(300);
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
  });

  test("the game page has an Options button by touch", async ({ gu }) => {
    await resize(gu, 384, 832, "narrow");
    await finger(gu, ".nfeature .ncover-btn");
    await expect(gu.page.locator("[data-gpage]")).toBeVisible();
    await finger(gu, '[data-gpage] [data-act="options"]');
    await expect(gu.modal).toBeVisible();
  });
});
