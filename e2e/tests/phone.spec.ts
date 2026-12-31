// A phone, with the fingers and with a pad (decision D48): real touches, sent through the DevTools
// protocol, so that scrolling, taps and swipes are the browser's own.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import type { CDPSession } from "@playwright/test";
import { expect, test, type Gu } from "../app";
import { pdf } from "../fixture";

type At = [x: number, y: number];

class Hand {
  private constructor(
    private readonly gu: Gu,
    private readonly cdp: CDPSession,
  ) {}

  /** A phone held upright or sideways, or a tablet, and the hand that uses it. */
  static async on(gu: Gu, format: "narrow" | "pocket" | "salon"): Promise<Hand> {
    const [width, height] = { narrow: [384, 832], pocket: [832, 384], salon: [1280, 800] }[format];
    await gu.page.setViewportSize({ width, height });
    await expect(gu.page.locator("html")).toHaveAttribute("data-format", format);
    const cdp = await gu.page.context().newCDPSession(gu.page);
    await cdp.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 2 });
    return new Hand(gu, cdp);
  }

  /** `at`: when it happened (seconds since 1970), for a gesture whose speed counts; else now. */
  private send(type: "touchStart" | "touchMove" | "touchEnd", points: At[], at?: number): Promise<unknown> {
    return this.cdp.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id })),
      timestamp: at,
    });
  }

  async tap(sel: string): Promise<void> {
    const el = this.gu.page.locator(sel).first();
    await expect(el).toBeVisible();
    // A sheet slides up under the finger: aimed at while it moves, another line would be pressed.
    let b = (await el.boundingBox())!;
    for (let i = 0; i < 50; i++) {
      await this.gu.page.waitForTimeout(40);
      const now = await el.boundingBox({ timeout: 2000 }).catch(() => null);
      if (!now) throw new Error(`${sel} went away before the tap`);
      const still = now.x === b.x && now.y === b.y;
      b = now;
      if (still) break;
    }
    await this.tapAt([b.x + b.width / 2, b.y + b.height / 2]);
  }

  async tapAt(p: At): Promise<void> {
    await this.send("touchStart", [p]);
    await this.send("touchEnd", []);
  }

  /** Two quick taps, on their own clock like `drag`. */
  async tapTwiceAt(p: At): Promise<void> {
    const began = Date.now();
    for (const ms of [0, 150]) {
      await this.send("touchStart", [p], (began + ms) / 1000);
      await this.send("touchEnd", [], (began + ms + 40) / 1000);
    }
  }

  /**
   * One finger from a point to another; `hold` keeps it still at the end, so that nothing is flung.
   * The gesture carries its own clock, a move every 16 ms: a busy machine takes up to 2 s to send
   * what a hand does in 0.13 s, which the app would rightly not take for a swipe.
   */
  async drag(from: At, to: At, hold = 0): Promise<void> {
    const began = Date.now();
    const at = (ms: number) => (began + ms) / 1000;
    await this.send("touchStart", [from], at(0));
    for (let i = 1; i <= 8; i++) {
      const point: At = [from[0] + ((to[0] - from[0]) * i) / 8, from[1] + ((to[1] - from[1]) * i) / 8];
      await this.send("touchMove", [point], at(16 * i));
      await this.gu.page.waitForTimeout(16);
    }
    if (hold) await this.gu.page.waitForTimeout(hold);
    await this.send("touchEnd", [], at(16 * 9 + hold));
  }

  /** One finger along a path, and what is on screen while it is still down. */
  async slide(path: At[], during: () => Promise<void>): Promise<void> {
    await this.send("touchStart", [path[0]]);
    for (const p of path.slice(1)) await this.send("touchMove", [p]);
    await during();
    await this.send("touchEnd", []);
  }

  /** Two fingers around a point, from one gap to another. */
  async pinch([x, y]: At, from: number, to: number): Promise<void> {
    const two = (gap: number): At[] => [
      [x - gap / 2, y],
      [x + gap / 2, y],
    ];
    await this.send("touchStart", two(from));
    for (let i = 1; i <= 8; i++) {
      await this.send("touchMove", two(from + ((to - from) * i) / 8));
      await this.gu.page.waitForTimeout(16);
    }
    await this.send("touchEnd", []);
  }
}

const root = (gu: Gu) => gu.page.locator("html");
const scrollTop = (gu: Gu, sel: string) =>
  gu.view
    .locator(sel)
    .first()
    .evaluate((el) => Math.round(el.scrollTop));

test.describe("fingers or pad: the last one used decides", () => {
  test("a pad's first press shows the selection, the next one acts; a tap takes it away", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await gu.plugPad();
    await hand.tap('.bnav [data-tab="home"]');
    await expect(root(gu)).toHaveAttribute("data-touch", "");
    await expect(gu.focused).toHaveCount(0);
    await expect(gu.page.locator(".hints")).toBeHidden();

    await gu.nav("accept");
    await expect(root(gu)).toHaveAttribute("data-pad", "");
    await expect(root(gu)).not.toHaveAttribute("data-touch", "");
    await expect(gu.focused).toHaveCount(1);
    await expect(gu.page.locator(".hints")).toBeVisible();
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);

    // Where emulators are missing (Windows' runners), the notice about them comes first.
    for (let i = 0; i < 3 && !(await gu.focused.getAttribute("data-g")); i++) await gu.nav("down");
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
    await hand.tapAt([190, 700]);
    await expect(root(gu)).toHaveAttribute("data-touch", "");
    await expect(gu.focused).toHaveCount(0);
  });

  test("the bar's tab touched after the pad opens that tab, not the game behind it", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await gu.plugPad();
    await expect(root(gu)).toHaveAttribute("data-pad", "");
    // Its top edge: what the bar leaves uncovered when it moves down for the fingers.
    const b = (await gu.page.locator('.bnav [data-tab="systems"]').boundingBox())!;
    await hand.tapAt([b.x + b.width / 2, b.y + 4]);
    await expect(root(gu)).toHaveAttribute("data-touch", "");
    await expect(gu.page.locator('.bnav [data-tab="systems"]')).toHaveClass(/\bon\b/);
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
  });

  test("the pad starts from what the finger scrolled to, and nothing moves", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await gu.plugPad();
    await hand.drag([190, 650], [190, 250], 120);
    await expect.poll(() => scrollTop(gu, ".paged-home")).toBeGreaterThan(200);
    await gu.page.waitForTimeout(300);
    const at = await scrollTop(gu, ".paged-home");
    await gu.nav("down");
    await expect(gu.focused).toHaveCount(1);
    // Long enough for a smooth scroll to show.
    await gu.page.waitForTimeout(500);
    const b = (await gu.focused.boundingBox())!;
    expect(b.y).toBeGreaterThan(0);
    expect(b.y + b.height).toBeLessThan(832);
    expect(Math.abs((await scrollTop(gu, ".paged-home")) - at)).toBeLessThanOrEqual(2);
  });

  test("Android's Back gesture goes back at once, a pad plugged in or not", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await gu.plugPad();
    await hand.tap(".nfeature .ncover-btn");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
    await gu.emit("system-back", null);
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
  });
});

test.describe("home", () => {
  test("sideways, the rows follow the finger and the game at the top stays the same", async ({ gu }) => {
    const hand = await Hand.on(gu, "pocket");
    const name = gu.view.locator(".nfeature .hero-name, .nfeature img").first();
    await expect(name).toBeVisible();
    const title = await gu.view.locator('.nfeature [data-act="play"]').getAttribute("data-name");
    await hand.drag([400, 340], [400, 140], 120);
    await expect.poll(() => scrollTop(gu, ".paged-home")).toBeGreaterThan(100);
    // A row longer than the screen, whichever it is.
    const lanes = gu.view.locator(".paged-home .lane");
    const long = await lanes.evaluateAll((all) => all.findIndex((el) => el.scrollWidth > el.clientWidth + 150));
    const lane = lanes.nth(long);
    await lane.evaluate((el) => el.scrollIntoView({ block: "center" }));
    const b = (await lane.boundingBox())!;
    await hand.drag([600, b.y + b.height / 2], [250, b.y + b.height / 2], 120);
    await expect.poll(() => lane.evaluate((el) => el.scrollLeft)).toBeGreaterThan(100);
    await expect(gu.view.locator('.nfeature [data-act="play"]')).toHaveAttribute("data-name", title ?? "");
  });

  test("with a pad: up from the first row reaches Play, A starts the game", async ({ gu }) => {
    await Hand.on(gu, "pocket");
    await gu.plugPad();
    // Where emulators are missing (Windows' runners), the notice about them is on the way.
    const down = async (to: RegExp) => {
      for (let i = 0; i < 4 && !to.test((await gu.focused.getAttribute("class")) ?? ""); i++) await gu.nav("down");
      await expect(gu.focused).toHaveClass(to);
    };
    await down(/\btile\b/);
    for (let i = 0; i < 3 && (await gu.focused.getAttribute("data-act")) !== "play"; i++) await gu.nav("up");
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await expect(gu.page.locator('.hints [data-hint="accept"]')).toContainText("Jouer");
    await down(/\btile\b/);
  });

  test("the title of a row opens all of what it shows a part of", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    const all = gu.view.locator('.nrow[data-k="systems"] .row-all');
    await all.evaluate((el) => el.scrollIntoView({ block: "center" }));
    await hand.tap('.view:not([hidden]) .nrow[data-k="systems"] .row-all');
    await expect(gu.page.locator('.bnav [data-tab="systems"]')).toHaveClass(/\bon\b/);
  });

  test("the gear opens the settings", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await hand.tap(".top .top-ib");
    await expect(gu.view.locator(".ps-list")).toBeVisible();
  });
});

test.describe("settings", () => {
  test("by touch: a section, its volume with a slider, then back to the list", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await hand.tap(".top .top-ib");
    await hand.tap('.ps-list [data-sec="interface"]');
    const slider = gu.view.locator('.set-item[data-item="uiSoundVolume"] input[type="range"]');
    await expect(slider).toBeVisible();
    const b = (await slider.boundingBox())!;
    await hand.tapAt([b.x + b.width * 0.25, b.y + b.height / 2]);
    await expect(slider).toHaveValue("25");
    await expect.poll(() => (gu.settings().interface as { uiSoundVolume?: number })?.uiSoundVolume).toBe(25);
    await hand.tap(".ps-pan .hd-back");
    await expect(gu.view.locator(".ps-list")).toBeVisible();
    await hand.tap(".ps-col .hd-back");
    await expect(gu.view.locator(".ps")).toHaveCount(0);
  });

  test("with a pad: ◀ ▶ turn a volume up and down, LB / RB change section", async ({ gu }) => {
    await Hand.on(gu, "pocket");
    await gu.plugPad();
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.ps-list [data-sec="interface"]').click();
    await gu.nav("down");
    const vol = gu.view.locator('.set-item[data-item="uiSoundVolume"]');
    for (let i = 0; i < 10 && !(await vol.evaluate((e) => e.classList.contains("f"))); i++) await gu.nav("down");
    await expect(vol).toHaveClass(/\bf\b/);
    const value = async () => parseInt((await vol.locator("small").innerText()).replace(/\D/g, ""), 10);
    const before = await value();
    await gu.nav("left");
    await expect.poll(value).toBeLessThan(before);
    await gu.nav("right");
    await expect.poll(value).toBe(before);
    await expect(gu.page.locator(".hints")).toContainText("Régler");
    await gu.nav("tab_next");
    await expect(gu.view.locator(".ps-pan h2")).toHaveText("Thème et accueil");
  });
});

test.describe("a game's page", () => {
  test("pulling the options down by their top closes them; a small pull does not", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await hand.tap(".nfeature .ncover-btn");
    await hand.tap('[data-gpage] [data-act="options"]');
    await expect(gu.modal).toBeVisible();
    await gu.page.waitForTimeout(250);
    const top = (await gu.modal.boundingBox())!.y + 20;
    await hand.drag([190, top], [190, top + 40]);
    await expect.poll(async () => Math.round((await gu.modal.boundingBox())!.y + 20)).toBe(Math.round(top));
    await hand.drag([190, top], [190, top + 200]);
    await expect(gu.modal).toHaveCount(0);
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
  });

  test("the options hold the manual, and say the emulator and quality in use", async ({ gu }) => {
    const hand = await Hand.on(gu, "narrow");
    await hand.tap(".nfeature .ncover-btn");
    await hand.tap('[data-gpage] [data-act="options"]');
    await expect(gu.modal.locator(".opt", { hasText: "Émulateur" }).locator("small")).toHaveText("Joue 5 s");
    await expect(gu.modal.locator(".opt", { hasText: "Qualité" }).locator("small")).toHaveText("Automatique");
    await gu.pick("Manuel");
    await expect(gu.page.locator(".manual-bar")).toHaveText("Page 1 sur 1", { timeout: 15_000 });
  });

  test("an empty file: what is wrong and how to go on, instead of a Play that would fail", async ({ gu }) => {
    const rom = join(gu.fx.roms, "snes", "ActRaiser (France).zip");
    writeFileSync(rom, "");
    const hand = await Hand.on(gu, "narrow");
    await hand.tap(".nfeature .ncover-btn");
    const page = gu.page.locator("[data-gpage]");
    await expect(page.locator(".pg-err")).toContainText("Le fichier de ce jeu est vide");
    await expect(page.locator('[data-act="play"]')).toHaveCount(0);
    writeFileSync(rom, "copied again");
    // The page also reads the game again by itself after a scan: Play may be back before the tap.
    await hand.tap('[data-gpage] [data-act="check"]').catch(async (e) => {
      if (!(await page.locator('[data-act="play"]').count())) throw e;
    });
    await expect(page.locator('[data-act="play"]')).toBeVisible();
    await expect(page.locator(".pg-err")).toHaveCount(0);
  });

  test("where to play is kept for each game", async ({ gu }) => {
    const id = Number(await gu.focused.getAttribute("data-g"));
    const from = async () => (await gu.invoke<{ playFrom: string | null }>("game", { id })).playFrom;
    expect(await from()).toBeNull();
    await gu.invoke("set_play_from", { id, location: "remote" });
    expect(await from()).toBe("remote");
    await gu.invoke("set_play_from", { id, location: "local" });
    expect(await from()).toBe("local");
  });
});

/** The left edges of the consoles: as many as there are columns. */
const columns = async (gu: Gu) => {
  await expect(gu.view.locator('.fx[data-sys="snes"]')).toBeVisible();
  const lefts = await gu.view
    .locator(".fx[data-sys]")
    .evaluateAll((all) => all.map((el) => el.getBoundingClientRect().left));
  expect(lefts.length).toBeGreaterThan(1);
  return { columns: new Set(lefts.map(Math.round)).size, consoles: lefts.length };
};

test("a phone's consoles: one grid, without a heading for each maker", async ({ gu }) => {
  const hand = await Hand.on(gu, "narrow");
  await hand.tap('.bnav [data-tab="systems"]');
  const c = await columns(gu);
  expect(c.columns).toBe(Math.min(3, c.consoles));
});

test("a tablet's consoles: the same grid, wider", async ({ gu }) => {
  const hand = await Hand.on(gu, "salon");
  await hand.tap('.top [data-tab="systems"]');
  const c = await columns(gu);
  expect(c.columns).toBe(Math.min(6, c.consoles));
});

test("the search opens on pictures; the games found come before the places, unless a console is asked for", async ({
  gu,
}) => {
  const hand = await Hand.on(gu, "narrow");
  await hand.tap('.bnav [data-tab="search"]');
  const tiles = gu.view.locator(".browse .fx");
  await expect(tiles.first()).toBeVisible();
  await expect(gu.view.locator(".browse .fx[data-sys]").first()).toBeVisible();
  const field = gu.view.locator("input.query");
  const first = gu.view.locator(".sect").first();
  await field.fill("super");
  await expect(gu.view.locator('.fx[data-sys="snes"]')).toBeVisible();
  await expect(first.locator(".fx[data-g]").first()).toBeVisible();
  await field.fill("snes");
  await expect(first.locator('.fx[data-sys="snes"]')).toBeVisible();
  await field.fill("");
  await hand.tap(".view:not([hidden]) .browse .fx[data-sys]");
  await expect(gu.view.locator(".page-opts, .grid.posters").first()).toBeVisible();
});

test("an emulator that is missing installs from its line, by touch and with a pad", async ({ gu }) => {
  const hand = await Hand.on(gu, "narrow");
  await gu.plugPad();
  await hand.tap(".top .top-ib");
  await hand.tap('.ps-list [data-sec="emulators"]');
  await hand.tap('.view:not([hidden]) .set-item[data-item="list"]');
  const line = gu.view.locator(".set-row", { has: gu.page.locator("[data-emu-install]") }).first();
  await expect(line).toBeVisible();
  const id = (await line.locator("[data-emu]").getAttribute("data-emu"))!;
  // The line opens the emulator's page, its button is beside it.
  // The first press shows the selection, the next ones move it.
  await gu.nav("down");
  await expect(gu.focused).toHaveCount(1);
  for (let i = 0; i < 60 && (await gu.focused.getAttribute("data-emu")) !== id; i++) await gu.nav("down");
  await expect(gu.focused).toHaveAttribute("data-emu", id);
  await gu.nav("right");
  await expect(gu.focused).toHaveAttribute("data-emu-install", id);
  await gu.nav("left");
  await expect(gu.focused).toHaveAttribute("data-emu", id);
  await gu.nav("accept");
  await expect(gu.view.locator('[data-emu-action="install"], [data-emu-action="guided"]').first()).toBeVisible();
});

test("a console on a phone: its emulator is in the options, one button away", async ({ gu }) => {
  const hand = await Hand.on(gu, "narrow");
  await hand.tap('.bnav [data-tab="systems"]');
  await hand.tap('.view:not([hidden]) .fx[data-sys="snes"]');
  await expect(gu.view.locator('[data-act="emu"]')).toHaveCount(0);
  await hand.tap(".page-opts");
  const line = gu.modal.locator('[data-opt="system_emulator"]');
  await expect(line).toContainText("Joue 5 s");
  await gu.page.waitForTimeout(300);
  await hand.tap('#modal [data-opt="system_emulator"]');
  await expect(gu.modal.locator("h2")).toContainText("Super Nintendo");
});

test.describe("a tablet", () => {
  test("the home says more of the last game played, over rows that scroll with the page", async ({ gu }) => {
    const hand = await Hand.on(gu, "salon");
    await expect(root(gu)).toHaveAttribute("data-tablet", "");
    const top = gu.view.locator(".nfeature");
    await expect(top.locator(".nstats")).toBeVisible();
    await expect(top.locator('[data-act="play"]')).toBeVisible();
    const name = await top.locator(".ncover-btn").getAttribute("data-name");
    await hand.drag([700, 700], [700, 400], 120);
    await expect.poll(() => scrollTop(gu, ".paged-home")).toBeGreaterThan(100);
    await expect(top.locator(".ncover-btn")).toHaveAttribute("data-name", name ?? "");
  });

  test("the home read again while it is scrolled stays where the finger left it", async ({ gu }) => {
    const hand = await Hand.on(gu, "salon");
    await expect(root(gu)).toHaveAttribute("data-tablet", "");
    await expect(gu.view.locator(".nstats")).toBeVisible();
    await hand.drag([700, 700], [700, 300], 120);
    await expect.poll(() => scrollTop(gu, ".paged-home")).toBeGreaterThan(300);
    const at = await scrollTop(gu, ".paged-home");
    // An import ends: the rows are read again, and what was selected is gone.
    await gu.emit("home_changed", null);
    await gu.page.waitForTimeout(800);
    expect(await scrollTop(gu, ".paged-home")).toBe(at);
  });

  test("a game's page has the other games of its console, and its options", async ({ gu }) => {
    const hand = await Hand.on(gu, "salon");
    await hand.tap(".nfeature .ncover-btn");
    const page = gu.page.locator("[data-gpage]");
    await expect(page.locator('[data-act="play"]')).toBeVisible();
    await expect(page.locator("h2", { hasText: "Autres jeux" })).toBeVisible();
    await hand.tap('[data-gpage] [data-act="options"]');
    await expect(gu.modal.locator(".opt", { hasText: "Émulateur" })).toBeVisible();
    // A menu in the corner of its button, over a page that stays in sight.
    const b = (await gu.modal.boundingBox())!;
    expect(b.width).toBeLessThan(400);
    expect(b.x).toBeGreaterThan(640);
  });

  test("the filter is a sheet in the middle, not across the whole screen", async ({ gu }) => {
    const hand = await Hand.on(gu, "salon");
    // The home has a card of this console too: aim only once the consoles are there. A tap in the very
    // moment the window changes size is lost on a busy machine: it is made again.
    const consoles = gu.page.locator('.tabs [data-tab="systems"][aria-current]');
    await expect(async () => {
      await hand.tap('.tabs [data-tab="systems"]');
      await expect(consoles).toBeVisible({ timeout: 2000 });
    }).toPass();
    await hand.tap('.view:not([hidden]) .fx[data-sys="snes"]');
    // The counted filters come in front of this one, and move it.
    await expect(gu.view.locator("button.chipb", { hasText: "Jamais lancés" })).toBeVisible();
    await hand.tap('.view:not([hidden]) button.chipb:has-text("Filtrer…")');
    await expect(gu.modal).toBeVisible();
    const b = (await gu.modal.boundingBox())!;
    expect(b.width).toBeLessThanOrEqual(640);
    expect(Math.abs(b.x + b.width / 2 - 640)).toBeLessThan(2);
  });
});

test("the letters follow the finger along the edge of a long list", async ({ gu }) => {
  const hand = await Hand.on(gu, "narrow");
  await hand.tap('.bnav [data-tab="systems"]');
  await hand.tap('.view:not([hidden]) .fx[data-sys="snes"]');
  const ruler = gu.page.locator(".ruler");
  await expect(ruler.locator("span")).toHaveCount(26);
  const b = (await ruler.boundingBox())!;
  expect(b.width).toBeGreaterThanOrEqual(44);
  const x = b.x + b.width / 2;
  const big = gu.page.locator(".bigletter.held");
  await hand.slide(
    [
      [x, b.y + 10],
      [x, b.y + b.height / 2],
      [x, b.y + b.height - 10],
    ],
    async () => {
      await expect(big).toBeVisible();
      const last = await ruler.locator("span:not(.none)").last().textContent();
      await expect(big).toHaveText(last!);
      await expect(ruler.locator("span.on")).toHaveText(last!);
    },
  );
  await expect(big).toHaveCount(0);
  // The finger slid: no game was opened.
  await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
});

test("the code: the digits by touch are the buttons of the pad", async ({ gu }) => {
  const hand = await Hand.on(gu, "narrow");
  await gu.plugPad();
  await hand.tap('.bnav [data-tab="home"]');
  await hand.tap(".top-menu");
  for (const entry of ["Mode…", "Kiosque"]) {
    const line = `#modal .opt:has-text("${entry}")`;
    await expect(gu.page.locator(line)).toBeVisible();
    // The sheet has slid up to its place.
    await gu.page.waitForTimeout(300);
    await hand.tap(line);
  }
  const pad = gu.page.locator(".code-pad button");
  await expect(pad).toHaveCount(9);
  await expect(pad.first()).toHaveText("1");
  // 2, a mistake taken back, 2, 9, 5.
  for (const n of [2, 7]) await hand.tap(`.code-pad button:nth-child(${n})`);
  await hand.tap("[data-code-erase]");
  await expect(gu.page.locator(".code-modal .slot.on")).toHaveCount(1);
  for (const n of [2, 9, 5]) await hand.tap(`.code-pad button:nth-child(${n})`);
  await expect(gu.modal).toContainText("Saisis-le une seconde fois");
  // The same with the pad: ↑ is 2, Y is 9, A is 5.
  await gu.nav("up");
  await expect(pad.first()).toHaveText(/1\s*LB/);
  if ((await gu.page.locator(".code-modal .slot.on").count()) === 0) await gu.nav("up");
  await gu.nav("up", "favorite", "accept");
  await expect(gu.toast).toContainText("Mode Kiosque activé");
});

test("the manual: a swipe turns the page, two fingers or two taps bring it closer", async ({ gu }) => {
  writeFileSync(
    join(gu.fx.esdeData, "downloaded_media", "snes", "manuals", "ActRaiser (France).pdf"),
    pdf("Manuel ActRaiser", 3),
  );
  const hand = await Hand.on(gu, "narrow");
  await hand.tap(".nfeature .ncover-btn");
  await hand.tap('[data-gpage] [data-act="options"]');
  await hand.tap('#modal [data-opt="manual"]');
  const bar = gu.page.locator(".manual-bar");
  await expect(bar).toHaveText("Page 1 sur 3", { timeout: 15_000 });
  await expect(gu.page.locator(".hints .hint")).toHaveCount(0);
  await hand.drag([320, 400], [80, 405]);
  await expect(bar).toHaveText("Page 2 sur 3");
  await hand.drag([80, 400], [320, 405]);
  await expect(bar).toHaveText("Page 1 sur 3");

  const width = () => gu.page.locator(".manual canvas").evaluate((c) => c.clientWidth);
  const whole = await width();
  await gu.page.waitForTimeout(350);
  await hand.tapTwiceAt([190, 400]);
  await expect.poll(width).toBeGreaterThan(whole * 1.8);
  await gu.page.waitForTimeout(350);
  await hand.tapTwiceAt([190, 400]);
  await expect.poll(width).toBe(whole);
  await hand.pinch([190, 400], 80, 200);
  await expect.poll(width).toBeGreaterThan(whole * 1.5);
  // Closer, one finger moves the page and does not turn it.
  await hand.drag([320, 400], [80, 405]);
  await expect(bar).toHaveText("Page 1 sur 3");
});
