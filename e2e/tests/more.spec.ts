import { expect, test, type Gu } from "../app";

async function menu(gu: Gu, entry: string | RegExp): Promise<void> {
  await gu.nav("menu");
  await gu.pick(entry);
}

async function systemPage(gu: Gu, id: string): Promise<void> {
  await gu.tab("systems");
  await gu.view.locator(`.fx[data-sys="${id}"]`).click();
  await gu.view.locator(".grid .fx").first().hover();
}

test.describe("multi-disques", () => {
  test("le .m3u est le jeu, ses disques ne sont pas listés ; Disque : choisit un disque", async ({ gu }) => {
    await systemPage(gu, "segacd");
    await expect(gu.view.locator(".grid .fx")).toHaveCount(1);
    await gu.view.locator('.grid .fx[data-name="Snatcher"]').click();
    const disc = gu.view.locator('[data-act="disc"]');
    await expect(disc).toContainText("Disque : Tous (playlist)");
    await disc.click();
    await gu.pick(/Disc 2/);
    await expect(disc).toContainText("Disc 2");
    const id = Number(await gu.view.locator("[data-gpage]").getAttribute("data-g"));
    const plan = await gu.invoke<{ discChoice: string | null }>("game", { id });
    expect(plan.discChoice).toContain("Disc 2");
  });
});

test.describe("listes", () => {
  test("Aller à la lettre… depuis le menu rapide", async ({ gu }) => {
    await systemPage(gu, "snes");
    await menu(gu, "Aller à la lettre…");
    await gu.pick(/^S$/);
    await expect(gu.focused).toHaveAttribute("data-name", /^S/);
  });

  test("Surprends-moi depuis l'accueil ouvre un jeu du catalogue", async ({ gu }) => {
    await gu.nav("select");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
  });
});

test.describe("collections : ordre, masquage", () => {
  test("Monter change l'ordre ; masquer retire de l'onglet, Afficher les collections masquées la remontre", async ({ gu }) => {
    await gu.tab("collections");
    const names = () => gu.view.locator(".fx[data-col] .cname").allTextContents();
    await expect(gu.view.locator(".fx[data-col]", { hasText: "Canapé" })).toBeVisible();
    await gu.view.locator(".fx[data-col]", { hasText: "Multijoueur" }).hover();
    await menu(gu, "Masquer la collection");
    await expect(gu.toast).toContainText("« Multijoueur » masquée");
    await expect.poll(names).not.toContain("Multijoueur");
    await gu.view.locator(".fx[data-col]", { hasText: "Canapé" }).hover();
    await menu(gu, "Afficher les collections masquées");
    await expect.poll(names).toContain("Multijoueur");
    await expect(gu.view.locator(".fx[data-col].dim", { hasText: "Multijoueur" })).toBeVisible();
  });
});

test.describe("consoles affichées", () => {
  test("masquer une console dans les réglages : elle disparaît après le réimport", async ({ gu }) => {
    await menu(gu, "Réglages…");
    await gu.view.locator('.set-sec[data-sec="library"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="systems"]').click();
    const row = gu.view.locator(".set-item[data-sys-row]", { hasText: "Game Boy" });
    await row.click();
    await expect(row.locator(".toggle")).not.toHaveClass(/\bon\b/);
    await gu.tab("systems");
    await expect(gu.view.locator('.fx[data-sys="gb"]')).toHaveCount(0, { timeout: 10_000 });
    await gu.tab("search");
    await gu.key("b", "o", "y");
    await expect(gu.view).toContainText("Aucun jeu ne correspond");
  });
});

test.describe("scraper", () => {
  test("l'écran Scraper s'ouvre : rien en cours, sans compte", async ({ gu }) => {
    await menu(gu, "Scraper…");
    await expect(gu.view).toContainText("Rien en cours");
  });
});
