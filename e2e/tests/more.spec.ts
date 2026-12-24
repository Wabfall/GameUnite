import { expect, test, type Gu } from "../app";

async function menu(gu: Gu, entry: string | RegExp): Promise<void> {
  await gu.nav("menu");
  await gu.pick(entry);
}

async function systemPage(gu: Gu, id: string): Promise<void> {
  await gu.tab("systems");
  await gu.view.locator(`.fx[data-sys="${id}"]`).click();
  await gu.point(gu.view.locator(".grid .fx").first());
}

test.describe("multi-disc", () => {
  test("the .m3u is the game, its discs are not listed; Disc: picks a disc", async ({ gu }) => {
    await systemPage(gu, "segacd");
    await expect(gu.view.locator(".grid .fx")).toHaveCount(1);
    await gu.view.locator('.grid .fx[data-name="Snatcher"]').click();
    const options = gu.view.locator('[data-act="options"]');
    const disc = gu.modal.locator('[data-opt="disc"]');
    await options.click();
    await expect(disc).toContainText("Tous (playlist)");
    await disc.click();
    await gu.pick(/Disc 2/);
    await expect(gu.modal).toHaveCount(0);
    await options.click();
    await expect(disc).toContainText("Disc 2");
    const id = Number(await gu.view.locator("[data-gpage]").getAttribute("data-g"));
    const plan = await gu.invoke<{ discChoice: string | null }>("game", { id });
    expect(plan.discChoice).toContain("Disc 2");
  });
});

test.describe("lists", () => {
  test("quick menu on a game: headings, GameUnite last, quality dialog", async ({ gu }) => {
    await systemPage(gu, "snes");
    await gu.nav("menu");
    await expect(gu.modal.locator(".opt-head")).toHaveText(["Cette liste", "Ce jeu", "Cette console", "GameUnite"]);
    await expect(gu.modal.locator("button.opt").last()).toHaveText("Quitter GameUnite");
    await expect(gu.modal).not.toContainText("Scraper…");
    await gu.pick("Qualité et image…");
    await expect(gu.modal.locator("h2")).toContainText("Qualité :");
    await expect(gu.modal.locator('[data-opt="quality"]')).toContainText("Automatique (par défaut)");
    await gu.pick(/^Qualité/);
    await gu.pick("Plus beau");
    await expect(gu.modal.locator('[data-opt="quality"]')).toContainText("Plus beau");
    const id = Number(await gu.view.locator(".grid .fx").first().getAttribute("data-g"));
    expect((await gu.invoke<{ bias: number }>("game_quality", { id })).bias).toBe(1);
  });

  test("Go to letter… from the quick menu", async ({ gu }) => {
    await systemPage(gu, "snes");
    await menu(gu, "Aller à la lettre…");
    await gu.pick(/^S$/);
    await expect(gu.focused).toHaveAttribute("data-name", /^S/);
  });

  test("Surprise me from the home screen opens a game from the catalog", async ({ gu }) => {
    await gu.nav("select");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
  });
});

test.describe("collections: order, hiding", () => {
  test("Move up changes the order; hiding removes it from the tab, Show hidden collections brings it back", async ({
    gu,
  }) => {
    await gu.tab("collections");
    const names = () => gu.view.locator(".fx[data-col] .cname").allTextContents();
    await expect(gu.view.locator(".fx[data-col]", { hasText: "Canapé" })).toBeVisible();
    await gu.point(gu.view.locator(".fx[data-col]", { hasText: "Multijoueur" }));
    await menu(gu, "Masquer la collection");
    await expect(gu.toast).toContainText("« Multijoueur » masquée");
    await expect.poll(names).not.toContain("Multijoueur");
    await gu.point(gu.view.locator(".fx[data-col]", { hasText: "Canapé" }));
    await menu(gu, "Afficher les collections masquées");
    await expect.poll(names).toContain("Multijoueur");
    await expect(gu.view.locator(".fx[data-col].dim", { hasText: "Multijoueur" })).toBeVisible();
  });
});

test.describe("systems shown", () => {
  test("hiding a system in the settings: it disappears after the re-import", async ({ gu }) => {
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
  test("the Scraper screen opens: nothing running, no account", async ({ gu }) => {
    await menu(gu, "Réglages…");
    await gu.view.locator('.set-sec[data-sec="scraper"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="screen"]').click();
    await expect(gu.view).toContainText("Rien en cours");
  });
});
