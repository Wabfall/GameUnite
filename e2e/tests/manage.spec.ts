import { expect, test, type Gu, type Nav } from "../app";
import { ALL_GAMES } from "../fixture";

const CODE: Nav[] = ["up", "up", "favorite", "accept"];

async function code(gu: Gu, keys: Nav[] = CODE): Promise<void> {
  await expect(gu.page.locator("#modal .panel")).toBeVisible();
  await gu.nav(...keys);
}

async function menu(gu: Gu, entry: string | RegExp): Promise<void> {
  await gu.nav("menu");
  await gu.pick(entry);
}

/** Into Kiosk or Kid mode the first time: the code is chosen twice. */
async function enterMode(gu: Gu, label: "Kiosque" | "Enfant"): Promise<void> {
  await menu(gu, "Mode…");
  await gu.pick(label);
  await code(gu);
  await expect(gu.modal).toContainText("Saisis-le une seconde fois");
  await code(gu);
  await expect(gu.toast).toContainText(`Mode ${label} activé`);
  await expect(gu.modal).toHaveCount(0);
}

test.describe("éditeur de fiche", () => {
  test("renommer : verrou ✎, nom réécrit dans le gamelist, X rétablit", async ({ gu }) => {
    await menu(gu, "Modifier la fiche…");
    const name = gu.page.locator('.editor .mi[data-field="name"]');
    await expect(name).toContainText("ActRaiser");
    await name.click();
    await gu.typeText("ActRaiser VF");
    await expect(name).toContainText("ActRaiser VF");
    await expect(name).toHaveClass(/\blocked\b/);
    await expect.poll(() => gu.gamelist("snes"), { timeout: 10_000 }).toContain("<name>ActRaiser VF</name>");
    // Un réimport ne touche pas un champ verrouillé.
    await gu.invoke("reimport");
    await gu.page.waitForTimeout(1500);
    await expect(name).toContainText("ActRaiser VF");
    await name.hover();
    await gu.nav("sound");
    await expect(gu.toast).toContainText("« Nom » rétabli");
    await expect(name).toContainText("ActRaiser");
    await expect(name).not.toHaveClass(/\blocked\b/);
  });

  test("adapté aux enfants : la bascule s'enregistre", async ({ gu }) => {
    await gu.nav("right");
    await menu(gu, "Modifier la fiche…");
    const kid = gu.page.locator('.editor .mi[data-field="kid_friendly"] .toggle');
    await expect(kid).not.toHaveClass(/\bon\b/);
    await kid.click();
    await expect(kid).toHaveClass(/\bon\b/);
    await expect.poll(() => gu.gamelist("snes"), { timeout: 10_000 }).toMatch(/Super Metroid \(Europe\)[\s\S]*?<kidgame>true<\/kidgame>/);
  });
});

test.describe("jeux masqués", () => {
  test("masquer depuis le menu rapide, puis afficher les jeux masqués", async ({ gu }) => {
    await gu.nav("right");
    await menu(gu, "Masquer ce jeu");
    await expect(gu.toast).toContainText("« Super Metroid » masqué");
    await gu.tab("search");
    await gu.key("m", "e", "t", "r");
    await expect(gu.view).toContainText("Aucun jeu ne correspond");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(29);
    await menu(gu, "Afficher les jeux masqués");
    await expect(gu.view.locator(".grid .fx")).toHaveCount(30);
  });
});

test.describe("modes", () => {
  test("Kiosque : plus d'édition ; en sortir demande le code", async ({ gu }) => {
    await enterMode(gu, "Kiosque");
    await gu.nav("menu");
    await expect(gu.modal).not.toContainText("Modifier la fiche…");
    await expect(gu.modal).not.toContainText("Réglages…");
    await gu.closeModals();
    const err = await gu.invoke("edit_game", { id: 1, field: "name", value: { kind: "text", value: "x" } }).catch((e) => String(e));
    expect(err).toContain("mode_locked");
    await menu(gu, "Mode…");
    await gu.pick("Complet");
    await expect(gu.modal).toContainText("Saisis le code pour changer de mode");
    await code(gu);
    await expect(gu.toast).toContainText("Mode Complet");
  });

  test("trois codes faux bloquent la saisie", async ({ gu }) => {
    await enterMode(gu, "Kiosque");
    await menu(gu, "Mode…");
    await gu.pick("Complet");
    const wrong: Nav[] = ["down", "down", "down", "down"];
    await expect(gu.modal).toContainText("Saisis le code pour changer de mode");
    await code(gu, wrong);
    await expect(gu.modal).toContainText("Code incorrect · essais restants : 2");
    await code(gu, wrong);
    await expect(gu.modal).toContainText("essais restants : 1");
    await code(gu, wrong);
    await expect(gu.toast).toContainText("Trop d'erreurs : réessaie dans");
    expect((gu.settings().interface as { mode: string }).mode).toBe("kiosk");
  });

  test("Enfant : seuls les jeux adaptés aux enfants", async ({ gu }) => {
    await enterMode(gu, "Enfant");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const kid = ALL_GAMES.filter((g) => g.system === "snes" && g.kidgame).length;
    await expect(gu.view.locator(".grid .fx")).toHaveCount(kid);
    const shown = await gu.view.locator(".grid .fx").evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.name));
    expect(shown).not.toContain("Super Metroid");
  });
});

test.describe("écran de veille", () => {
  test("lancé depuis le menu : un jeu s'affiche, un bouton revient", async ({ gu }) => {
    await menu(gu, "Écran de veille");
    await expect(gu.page.locator(".saver .saver-name")).toBeVisible();
    await gu.nav("down");
    await expect(gu.page.locator(".saver")).toHaveCount(0);
    await gu.expectFocusName("ActRaiser");
  });

  test("A lance le jeu affiché", async ({ gu }) => {
    await menu(gu, "Écran de veille");
    const name = await gu.page.locator(".saver .saver-name").textContent();
    await gu.nav("accept");
    await expect(gu.toast).toContainText(`Lancement de ${name}`);
  });
});
