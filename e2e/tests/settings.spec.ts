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

test.describe("réglages", () => {
  test("LB / RB passent d'une rubrique à l'autre, B revient", async ({ gu }) => {
    await openSettings(gu);
    const on = gu.view.locator(".set-sec.on");
    await expect(on).toHaveAttribute("data-sec", "interface");
    await gu.nav("tab_next");
    await expect(on).toHaveAttribute("data-sec", "home");
    await gu.nav("tab_prev", "tab_prev");
    await expect(on).toHaveAttribute("data-sec", "about");
    await gu.nav("back");
    await expect(gu.view.locator(".settings")).toHaveCount(0);
  });

  test("un choix s'enregistre dans settings.json : délai d'arrêt forcé", async ({ gu }) => {
    await openSettings(gu, "launch");
    await item(gu, "killAfterS").click();
    await gu.pick("10 s");
    await expect(item(gu, "killAfterS")).toContainText("10 s");
    expect((gu.settings().launch as { killAfterS: number }).killAfterS).toBe(10);
  });

  test("langue anglaise : l'interface se recharge en anglais", async ({ gu }) => {
    await openSettings(gu, "interface");
    await item(gu, "language").click();
    await gu.pick("English");
    await expect(gu.page.locator('.top [data-tab="home"]')).toHaveText("Home", { timeout: 15_000 });
    expect(gu.settings().language).toBe("en");
  });

  test("taille du texte : la variable --fs suit", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "textScale").click();
    await gu.pick("130 %");
    await expect
      .poll(() => gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--fs").trim()))
      .toBe("1.3");
  });
});

test.describe("accueil composable", () => {
  test("ajouter une rangée Console, puis la supprimer ; home.json suit", async ({ gu }) => {
    await openSettings(gu, "home");
    await item(gu, "rows").click();
    await expect(gu.view.locator(".home-editor")).toBeVisible();
    const rows = gu.view.locator(".home-editor [data-row]");
    const before = await rows.count();
    await gu.view.locator('.home-editor [data-item="add"]').click();
    await gu.pick("Une console");
    await gu.pick(/Mega Drive/);
    await expect(rows).toHaveCount(before + 1);
    const home = () => JSON.parse(readFileSync(join(gu.fx.data, "home.json"), "utf8")) as { rows: { type: string; system?: string }[] };
    expect(home().rows.at(-1)).toMatchObject({ type: "system", system: "megadrive" });
    // Supprimer : Y sur la rangée, puis confirmer.
    await rows.last().hover();
    await gu.nav("favorite");
    await gu.pick("Supprimer");
    await expect(rows).toHaveCount(before);
    expect(home().rows.some((r) => r.type === "system")).toBe(false);
  });

  test("la rangée ajoutée apparaît sur l'accueil", async ({ gu }) => {
    await openSettings(gu, "home");
    await item(gu, "rows").click();
    await gu.view.locator('.home-editor [data-item="add"]').click();
    await gu.pick("Une console");
    await gu.pick(/Game Boy/);
    await gu.tab("home");
    await expect(gu.page.locator('.home .row[data-k="system"] h2')).toHaveText("Game Boy");
  });
});

test.describe("thèmes", () => {
  test("dupliquer Salon puis changer l'accent : la couleur s'applique", async ({ gu }) => {
    await openSettings(gu, "theme");
    await item(gu, "duplicate").click();
    await gu.typeText("Mon thème");
    await expect(item(gu, "theme")).toContainText("Mon thème");
    await item(gu, "accent").click();
    await gu.pick("Bleu");
    await expect
      .poll(() => gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim()))
      .not.toBe("");
    const accent = await gu.page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim());
    const theme = JSON.parse(readFileSync(join(gu.fx.data, "themes", "mon-theme", "theme.json"), "utf8"));
    expect(theme.colors.accent.toLowerCase()).toBe(accent.toLowerCase());
  });
});

test.describe("commandes", () => {
  test("clavier : G fait Favori à la place de F", async ({ gu }) => {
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

  test("manette : Favori sur X (bouton de gauche), échangé avec Son", async ({ gu }) => {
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

  test("glyphes : ceux de la manette branchée", async ({ gu }) => {
    const hints = gu.page.locator(".hints");
    await gu.emit("pad_changed", { kind: "playstation", name: "DualShock 4", connected: true });
    await expect(gu.page.locator(".pad")).toContainText("DualShock 4");
    await expect(hints.locator("span", { hasText: "Ouvrir" }).locator("b")).toHaveText("✕");
    await expect(hints.locator("span", { hasText: "Retour" }).locator("b")).toHaveText("○");
    await gu.emit("pad_changed", { kind: "nintendo", name: "Pro Controller", connected: true });
    // Nintendo : A (à droite) valide par défaut.
    await expect(hints.locator("span", { hasText: "Ouvrir" }).locator("b")).toHaveText("A");
    await gu.emit("pad_changed", { kind: "xbox", name: "Xbox", connected: false });
    await expect(gu.page.locator(".pad")).not.toContainText("Pro Controller");
  });
});

test.describe("manuel", () => {
  test("le manuel PDF s'ouvre depuis la fiche et se ferme avec B", async ({ gu }) => {
    await gu.nav("accept");
    await gu.view.locator('[data-act="manual"]').click();
    await expect(gu.page.locator(".manual-bar")).toHaveText("Page 1 / 1", { timeout: 15_000 });
    const drawn = await gu.page.locator(".manual canvas").evaluate((c) => (c as HTMLCanvasElement).width);
    expect(drawn).toBeGreaterThan(0);
    await gu.nav("back");
    await expect(gu.page.locator(".manual")).toHaveCount(0);
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
  });
});
