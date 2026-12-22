import { expect, test, type Gu, type Nav } from "../app";
import { ALL_GAMES } from "../fixture";

const CODE: Nav[] = ["up", "up", "favorite", "accept"];

async function code(gu: Gu, keys: Nav[] = CODE): Promise<void> {
  // The list of modes stays on screen until the core has answered: wait for the code itself.
  await expect(gu.page.locator("#modal .code-modal")).toBeVisible();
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

test.describe("metadata editor", () => {
  test("rename: ✎ lock, name rewritten in the gamelist, X restores", async ({ gu }) => {
    await menu(gu, "Modifier la fiche…");
    const name = gu.page.locator('.editor .mi[data-field="name"]');
    await expect(name).toContainText("ActRaiser");
    await name.click();
    await gu.typeText("ActRaiser VF");
    await expect(name).toContainText("ActRaiser VF");
    await expect(name).toHaveClass(/\blocked\b/);
    await expect.poll(() => gu.gamelist("snes"), { timeout: 10_000 }).toContain("<name>ActRaiser VF</name>");
    // A re-import does not touch a locked field.
    await gu.invoke("reimport");
    await gu.page.waitForTimeout(1500);
    await expect(name).toContainText("ActRaiser VF");
    await name.hover();
    await gu.nav("sound");
    await expect(gu.toast).toContainText("« Nom » rétabli");
    await expect(name).toContainText("ActRaiser");
    await expect(name).not.toHaveClass(/\blocked\b/);
  });

  test("kid-friendly: the toggle is saved", async ({ gu }) => {
    await gu.nav("right");
    await menu(gu, "Modifier la fiche…");
    const kid = gu.page.locator('.editor .mi[data-field="kid_friendly"] .toggle');
    await expect(kid).not.toHaveClass(/\bon\b/);
    await kid.click();
    await expect(kid).toHaveClass(/\bon\b/);
    await expect
      .poll(() => gu.gamelist("snes"), { timeout: 10_000 })
      .toMatch(/Super Metroid \(Europe\)[\s\S]*?<kidgame>true<\/kidgame>/);
  });
});

test.describe("hidden games", () => {
  test("hide from the quick menu, then show hidden games", async ({ gu }) => {
    await gu.nav("right");
    await menu(gu, "Masquer ce jeu");
    await expect(gu.toast).toContainText("« Super Metroid » masqué");
    await gu.tab("search");
    await gu.key("m", "e", "t", "r");
    await expect(gu.view).toContainText("Aucun jeu ne correspond");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(29);
    await menu(gu, "Réglages…");
    await gu.view.locator('.set-sec[data-sec="library"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="showHidden"]').click();
    // B: back to the section list, then out of Settings.
    await gu.nav("back", "back");
    await expect(gu.view.locator(".grid .fx")).toHaveCount(30);
  });
});

test.describe("modes", () => {
  test("Kiosk: no more editing; leaving asks for the code", async ({ gu }) => {
    await enterMode(gu, "Kiosque");
    await gu.nav("menu");
    await expect(gu.modal).not.toContainText("Modifier la fiche…");
    await expect(gu.modal).not.toContainText("Réglages…");
    await gu.closeModals();
    const err = await gu
      .invoke("edit_game", { id: 1, field: "name", value: { kind: "text", value: "x" } })
      .catch((e) => String(e));
    expect(err).toContain("mode_locked");
    await menu(gu, "Mode…");
    await gu.pick("Complet");
    await expect(gu.modal).toContainText("Saisis le code pour changer de mode");
    await code(gu);
    await expect(gu.toast).toContainText("Mode Complet");
  });

  test("three wrong codes lock the input", async ({ gu }) => {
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

  test("Kid: kid-friendly games only", async ({ gu }) => {
    await enterMode(gu, "Enfant");
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const kid = ALL_GAMES.filter((g) => g.system === "snes" && g.kidgame).length;
    await expect(gu.view.locator(".grid .fx")).toHaveCount(kid);
    const shown = await gu.view
      .locator(".grid .fx")
      .evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.name));
    expect(shown).not.toContain("Super Metroid");
  });
});

test.describe("screensaver", () => {
  test("started from the menu: a game is shown, a button goes back", async ({ gu }) => {
    await menu(gu, "Écran de veille");
    await expect(gu.page.locator(".saver .saver-name")).toBeVisible();
    await gu.nav("down");
    await expect(gu.page.locator(".saver")).toHaveCount(0);
    await gu.expectFocusName("ActRaiser");
  });

  test("A launches the game shown", async ({ gu }) => {
    await menu(gu, "Écran de veille");
    const shown = gu.page.locator(".saver .saver-name");
    await expect(shown).toBeVisible();
    const name = await shown.textContent();
    await gu.nav("accept");
    await expect(gu.toast).toContainText(`Lancement de ${name}`);
  });
});
