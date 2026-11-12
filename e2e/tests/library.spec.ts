import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "../app";

test.describe("favoris", () => {
  test("Y ajoute un favori : notification, cœur, gamelist ES-DE réécrit", async ({ gu }) => {
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("favorite");
    await expect(gu.toast).toContainText("Super Metroid ajouté aux favoris");
    await expect(gu.focused).toHaveClass(/\bfav\b/);
    // Écrit dans le gamelist d'ES-DE par le fil de réécriture (0,5 s après le changement).
    await expect
      .poll(() => /<path>\.\/Super Metroid \(Europe\)\.zip<\/path>[\s\S]*?<favorite>true<\/favorite>/.test(gu.gamelist("snes")), {
        timeout: 10_000,
      })
      .toBe(true);
    await expect(gu.page.locator(".lane .fx.f")).toHaveCount(1);
    await gu.nav("favorite");
    await expect(gu.toast).toContainText("Super Metroid retiré des favoris");
  });

  test("onglet Favoris : tous les favoris, filtre par console", async ({ gu }) => {
    await gu.tab("favorites");
    const grid = gu.view.locator(".grid .fx");
    await expect(grid).toHaveCount(6);
    await gu.view.locator("button.chipb", { hasText: "Mega Drive" }).click();
    await expect(grid).toHaveCount(1);
    await expect(grid.first()).toHaveAttribute("data-name", /Mega/);
  });

  test("le bouton Favori de la fiche bascule et reste après rechargement", async ({ gu }) => {
    await gu.nav("right", "accept");
    const fav = gu.page.locator('[data-act="fav"]');
    await expect(fav).toContainText("Ajouter aux favoris");
    await fav.click();
    await expect(fav).toContainText("Dans tes favoris");
    await gu.page.reload();
    await expect(gu.page.locator(".track > .row").first()).toBeVisible();
    await expect(gu.page.locator('.row[data-k="favorites"] .fx[data-name="Super Metroid"]')).toHaveCount(1);
  });
});

test.describe("consoles et listes", () => {
  test("onglet Consoles : une tuile par console, sa page liste ses jeux", async ({ gu }) => {
    await gu.tab("systems");
    await expect(gu.view.locator(".fx[data-sys]")).toHaveCount(5);
    await gu.view.locator('.fx[data-sys="megadrive"]').click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(14);
    await expect(gu.view.locator(".p-head")).toContainText("De A à Z");
  });

  test("pastilles : Mieux notés, Favoris, tri", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const grid = gu.view.locator(".grid .fx");
    await expect(grid).toHaveCount(30);
    await gu.view.locator("button.chipb", { hasText: /^Favoris/ }).click();
    await expect(grid).toHaveCount(5);
    await gu.view.locator("button.chipb", { hasText: /^Tous/ }).click();
    await expect(grid).toHaveCount(30);
    // Le tri passe au suivant : la première vignette change.
    const first = await grid.first().getAttribute("data-name");
    await gu.view.locator("button.chipb", { hasText: /^Tri :/ }).click();
    await expect(gu.view.locator(".p-head")).not.toContainText("De A à Z");
    await expect(grid.first()).not.toHaveAttribute("data-name", first!);
  });

  test("grille : la manette parcourt les lignes, la fiche s'ouvre et B revient au même jeu", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.view.locator(".grid .fx").first().hover();
    await gu.nav("down", "right");
    const name = await gu.focused.getAttribute("data-name");
    expect(name).toBeTruthy();
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", name!);
    await gu.nav("back");
    await gu.expectFocusName(name!);
  });

  test("LT / RT sautent d'une lettre à l'autre dans une liste triée par nom", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.view.locator(".grid .fx").first().hover();
    const firstLetter = (await gu.focused.getAttribute("data-name"))![0];
    await gu.nav("page_next");
    const next = (await gu.focused.getAttribute("data-name"))![0];
    expect(next > firstLetter).toBe(true);
    await expect(gu.view.locator(".bigletter")).toHaveText(next);
    await gu.nav("page_prev");
    expect((await gu.focused.getAttribute("data-name"))![0]).toBe(firstLetter);
  });

  test("Select (Surprends-moi) ouvre la fiche d'un jeu de la liste affichée", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="megadrive"]').click();
    await gu.view.locator(".grid .fx").first().hover();
    await gu.nav("select");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", /Mega/);
  });

  test("Filtrer… : genre, puis enregistrer en filtre perso dans les collections", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.view.locator("button.chipb", { hasText: "Filtrer…" }).click();
    await expect(gu.page.locator(".filter-modal")).toBeVisible();
    await gu.page.locator(".filter-modal button.chipb", { hasText: /^RPG/ }).click();
    await gu.page.locator(".filter-modal button", { hasText: "Enregistrer en filtre perso…" }).click();
    await gu.typeText("RPG Super Nintendo");
    await expect(gu.toast).toContainText("Filtre « RPG Super Nintendo » ajouté aux collections");
    await gu.closeModals();
    await expect(gu.view.locator("button.chipb.on", { hasText: "Filtre perso" })).toBeVisible();
    const n = await gu.view.locator(".grid .fx").count();
    expect(n).toBeGreaterThan(0);
    expect(n).toBeLessThan(30);
    await gu.tab("collections");
    await expect(gu.view.locator(".fx[data-col]", { hasText: "RPG Super Nintendo" })).toBeVisible();
  });
});

test.describe("recherche", () => {
  test("texte tapé : jeux trouvés, puis aucun résultat", async ({ gu }) => {
    await gu.tab("search");
    await gu.key("m", "e", "g", "a");
    await expect(gu.view.locator(".fx[data-g]").first()).toHaveAttribute("data-name", /Mega/);
    const names = await gu.view.locator(".fx[data-g]").evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.name));
    expect(names.every((n) => n!.includes("Mega"))).toBe(true);
    await gu.key("z", "z", "z");
    await expect(gu.view).toContainText("Aucun jeu ne correspond à « megazzz »");
  });

  test("clavier à l'écran utilisable à la manette", async ({ gu }) => {
    await gu.tab("search");
    await gu.view.locator('.key[data-key="a"]').click();
    await gu.view.locator('.key[data-key="c"]').click();
    await gu.view.locator('.key[data-key="t"]').click();
    await expect(gu.view.locator('.fx[data-name="ActRaiser"]')).toBeVisible();
    await gu.view.locator('.key[data-key="clear"]').click();
    await expect(gu.view.locator('.fx[data-name="ActRaiser"]')).toHaveCount(0);
  });
});

test.describe("collections", () => {
  test("onglet Collections : automatiques et Canapé d'ES-DE ; Canapé a ses 3 jeux", async ({ gu }) => {
    await gu.tab("collections");
    for (const name of ["Tous les jeux", "Favoris", "Derniers joués", "Multijoueur", "Canapé"]) {
      await expect(gu.view.locator(".fx[data-col]", { hasText: name }).first()).toBeVisible();
    }
    await gu.view.locator(".fx[data-col]", { hasText: "Canapé" }).click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(3);
  });

  test("menu rapide : nouvelle collection, le jeu y est, le .cfg d'ES-DE est écrit", async ({ gu }) => {
    await gu.nav("right");
    await gu.nav("menu");
    await expect(gu.modal).toContainText("Super Metroid");
    await gu.pick("Ajouter à une collection…");
    await gu.pick("Nouvelle collection…");
    await gu.typeText("Soirées");
    await expect(gu.toast).toContainText("Super Metroid ajouté à Soirées");
    await gu.closeModals();
    const cfg = join(gu.fx.esdeData, "collections", "custom-Soirées.cfg");
    await expect.poll(() => readSafe(cfg), { timeout: 10_000 }).toContain("snes/Super Metroid (Europe).zip");
    await gu.tab("collections");
    await gu.view.locator(".fx[data-col]", { hasText: "Soirées" }).click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(1);
  });

  test("AltGr tape un caractère (@ d'un clavier français) dans un nom", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Ajouter à une collection…");
    await gu.pick("Nouvelle collection…");
    await gu.char("a");
    await gu.altGr("@");
    await gu.char("b");
    await expect(gu.page.locator(".text-modal .query")).toContainText("a@b");
  });

  test("renommer puis supprimer une collection depuis le menu rapide", async ({ gu }) => {
    await gu.tab("collections");
    const tile = gu.view.locator(".fx[data-col]", { hasText: "Canapé" });
    await tile.hover();
    await gu.nav("menu");
    await gu.pick("Renommer…");
    await gu.page.locator(".text-modal .key[data-key='clear']").click();
    await gu.typeText("Salon");
    await expect(gu.toast).toContainText("Collection renommée : Salon");
    await expect(gu.view.locator(".fx[data-col]", { hasText: "Salon" })).toBeVisible();
    await gu.view.locator(".fx[data-col]", { hasText: "Salon" }).hover();
    await gu.nav("menu");
    await gu.pick("Supprimer…");
    await gu.pick("Supprimer");
    await expect(gu.toast).toContainText("Collection « Salon » supprimée");
    await expect(gu.view.locator(".fx[data-col]", { hasText: "Salon" })).toHaveCount(0);
  });
});

function readSafe(p: string): string {
  try {
    return readFileSync(p, "utf8");
  } catch {
    return "";
  }
}
