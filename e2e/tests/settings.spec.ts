import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test, type Gu } from "../app";

async function openSettings(gu: Gu, section?: string): Promise<void> {
  await gu.nav("menu");
  await gu.pick("Réglages…");
  await expect(gu.view.locator(".settings")).toBeVisible();
  if (section) {
    await gu.view.locator(`.set-sec[data-sec="${section}"]`).click();
    await expect(gu.view.locator(`.set-sec[data-sec="${section}"]`)).toHaveClass(/\bon\b/);
  }
}

const item = (gu: Gu, id: string) => gu.view.locator(`.set-panel .set-item[data-item="${id}"]`).first();

test.describe("settings", () => {
  test("LB / RB switch sections, B goes back", async ({ gu }) => {
    await openSettings(gu);
    const on = gu.view.locator(".set-sec.on");
    await expect(on).toHaveAttribute("data-sec", "emulators");
    await gu.nav("tab_next");
    await expect(on).toHaveAttribute("data-sec", "quality");
    await gu.nav("tab_prev", "tab_prev");
    await expect(on).toHaveAttribute("data-sec", "about");
    await gu.nav("back");
    await expect(gu.view.locator(".settings")).toHaveCount(0);
  });

  test("the top bar opens Settings, in Full mode only", async ({ gu }) => {
    await gu.page.locator('.top [data-act="settings"]').click();
    await expect(gu.view.locator(".settings")).toBeVisible();
    await expect(gu.view.locator(".set-sec.on")).toHaveAttribute("data-sec", "emulators");
    await expect(gu.view.locator(".set-group").first()).toHaveText("Jeux et émulation");
  });

  test("a choice is saved to settings.json: forced-kill delay", async ({ gu }) => {
    await openSettings(gu, "advanced");
    await item(gu, "killAfterS").click();
    await gu.pick("10 s");
    await expect(item(gu, "killAfterS")).toContainText("10 s");
    expect((gu.settings().launch as { killAfterS: number }).killAfterS).toBe(10);
  });

  test("the shared consoles and an empty list open and close", async ({ gu }) => {
    await openSettings(gu, "host");
    await item(gu, "remoteSystems").click();
    await expect(gu.modal).toContainText("Jeux PC");
    await expect(gu.modal.locator(".opt").filter({ hasText: "Jeux PC" })).toHaveCount(1);
    await gu.nav("back");
    await expect(gu.modal).toHaveCount(0);
    await gu.view.locator('.set-sec[data-sec="stores"]').click();
    await item(gu, "exclude").click();
    await expect(gu.modal).toContainText("Aucun");
    await expect(gu.focused).toHaveText("Fermer");
    await gu.nav("accept");
    await expect(gu.modal).toHaveCount(0);
  });

  test("English: the UI reloads in English", async ({ gu }) => {
    await openSettings(gu, "interface");
    await item(gu, "language").click();
    await gu.pick("English");
    await expect(gu.page.locator('.top [data-tab="home"]')).toHaveText("Home", { timeout: 15_000 });
    expect(gu.settings().language).toBe("en");
  });

  test("text size: the --fs variable follows", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "textScale").click();
    await gu.pick("130 %");
    await expect
      .poll(() => gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--fs").trim()))
      .toBe("1.3");
  });
});

test.describe("composable home screen", () => {
  test("add a System row, then delete it; home.json follows", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "rows").click();
    await expect(gu.view.locator(".home-editor")).toBeVisible();
    const rows = gu.view.locator(".home-editor [data-row]");
    await expect(rows).not.toHaveCount(0); // they are read when the editor opens
    const before = await rows.count();
    await gu.view.locator('.home-editor [data-item="add"]').click();
    await gu.pick("Une console");
    await gu.pick(/Mega Drive/);
    await expect(rows).toHaveCount(before + 1);
    const home = () =>
      JSON.parse(readFileSync(join(gu.fx.data, "home.json"), "utf8")) as { rows: { type: string; system?: string }[] };
    expect(home().rows.at(-1)).toMatchObject({ type: "system", system: "megadrive" });
    // Delete: Y on the row, then confirm.
    await rows.last().hover();
    await gu.nav("favorite");
    await gu.pick("Supprimer");
    await expect(rows).toHaveCount(before);
    expect(home().rows.some((r) => r.type === "system")).toBe(false);
  });

  test("the added row appears on the home screen", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "rows").click();
    await gu.view.locator('.home-editor [data-item="add"]').click();
    await gu.pick("Une console");
    await gu.pick(/Game Boy/);
    await gu.tab("home");
    await expect(gu.page.locator('.home .row[data-k="system"] h2')).toHaveText("Game Boy");
  });
});

test.describe("themes", () => {
  test("duplicate Salon then change the accent: the color applies", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "duplicate").click();
    await gu.typeText("Mon thème");
    await expect(item(gu, "theme")).toContainText("Mon thème");
    await item(gu, "accent").click();
    const before = await gu.page.evaluate(() =>
      getComputedStyle(document.documentElement).getPropertyValue("--accent").trim(),
    );
    await gu.pick("Bleu");
    // The new color, not the one still applied a moment after the pick.
    const accent = () =>
      gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim());
    await expect.poll(accent).not.toBe(before);
    const theme = () => JSON.parse(readFileSync(join(gu.fx.data, "themes", "mon-theme", "theme.json"), "utf8"));
    await expect.poll(async () => theme().colors.accent.toLowerCase()).toBe((await accent()).toLowerCase());
  });
});

test.describe("controls", () => {
  test("keyboard: G does Favorite instead of F", async ({ gu }) => {
    await openSettings(gu, "controls");
    await item(gu, "keyboard").click();
    await gu.view.locator('.set-item[data-item="key:favorite"]').click();
    await expect(gu.page.locator(".capture-modal")).toBeVisible();
    await gu.key("g");
    await expect(gu.view.locator('.set-item[data-item="key:favorite"]')).toContainText("G");
    await gu.tab("home");
    await gu.key("g");
    await expect(gu.toast).toContainText("ActRaiser retiré des favoris");
    await gu.key("f");
    await expect(gu.toast).toContainText("ActRaiser retiré des favoris");
  });

  test("controller: Favorite on X (left button), swapped with Sound", async ({ gu }) => {
    await gu.emit("pad_changed", { kind: "xbox", name: "Xbox Controller", connected: true });
    await openSettings(gu, "controls");
    await item(gu, "pad:xbox").click();
    await gu.view.locator('.set-item[data-item="act:favorite"]').click();
    await expect(gu.page.locator(".capture-modal")).toBeVisible();
    await gu.emit("pad_button", { btn: "west", kind: "xbox" });
    await expect(gu.view.locator('.set-item[data-item="act:favorite"]')).toContainText("X");
    await expect(gu.view.locator('.set-item[data-item="act:sound"]')).toContainText("Y");
    const map = await gu.invoke<{ profiles: Record<string, Record<string, string>> }>("input_map");
    expect(map.profiles.xbox).toMatchObject({ favorite: "west", sound: "north" });
  });

  test("glyphs: those of the connected controller", async ({ gu }) => {
    const hints = gu.page.locator(".hints");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.emit("pad_changed", { kind: "playstation", name: "DualShock 4", connected: true });
    await expect(hints.locator(".hint", { hasText: "Ouvrir" }).locator("b")).toHaveText("✕");
    await expect(hints.locator(".hint", { hasText: "Retour" }).locator("b")).toHaveText("○");
    await gu.emit("pad_changed", { kind: "nintendo", name: "Pro Controller", connected: true });
    // Nintendo: A (right) confirms by default.
    await expect(hints.locator(".hint", { hasText: "Ouvrir" }).locator("b")).toHaveText("A");
    // A handheld also says its name, a TV does not.
    await expect(gu.page.locator(".pad")).toHaveCount(0);
    await gu.page.setViewportSize({ width: 960, height: 540 });
    await expect(gu.page.locator(".pad")).toContainText("Pro Controller");
    await gu.emit("pad_changed", { kind: "xbox", name: "Xbox", connected: false });
    await expect(gu.page.locator(".pad")).not.toContainText("Pro Controller");
  });
});

test.describe("third-party licenses", () => {
  test("About opens the license texts, the pad scrolls them, B closes", async ({ gu }) => {
    await openSettings(gu, "about");
    await item(gu, "licenses").click();
    const text = gu.page.locator(".licenses-text");
    await expect(text).toContainText("GameUnite: third-party software", { timeout: 15_000 });
    await expect(text).toContainText("Rust crates");
    // Its own hints: LB / RB a screen at a time, B closes; no "Open".
    await expect(gu.page.locator(".hints .hint")).toHaveText(["Page", "Fermer"].map((h) => new RegExp(h)));
    const scroller = gu.page.locator(".licenses-scroll");
    await gu.nav("down", "down");
    await expect.poll(() => scroller.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
    await gu.nav("back");
    await expect(gu.page.locator(".licenses")).toHaveCount(0);
    await expect(item(gu, "licenses")).toBeVisible();
  });
});

test.describe("manual", () => {
  test("the PDF manual opens from the game page and closes with B", async ({ gu }) => {
    await gu.nav("accept");
    await gu.view.locator('[data-act="options"]').click();
    await gu.modal.locator('[data-opt="manual"]').click();
    await expect(gu.page.locator(".manual-bar")).toHaveText("Page 1 sur 1", { timeout: 15_000 });
    const drawn = await gu.page.locator(".manual canvas").evaluate((c) => (c as HTMLCanvasElement).width);
    expect(drawn).toBeGreaterThan(0);
    await gu.nav("back");
    await expect(gu.page.locator(".manual")).toHaveCount(0);
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
  });
});
