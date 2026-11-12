import { expect, test } from "../app";

test.describe("accueil et navigation", () => {
  test("le focus part du dernier jeu joué, droite et gauche restent dans la rangée", async ({ gu }) => {
    await gu.expectFocusName("ActRaiser");
    await expect(gu.page.locator(".row.cur")).toHaveAttribute("data-k", "continue");
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    // Bout de la rangée « Continuer » : rien ne bouge (avant : saut dans la rangée du dessous).
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("left");
    await gu.expectFocusName("ActRaiser");
    await gu.nav("left");
    await gu.expectFocusName("ActRaiser");
  });

  test("bas change de rangée, la rangée du dessus s'efface, haut retrouve la vignette quittée", async ({ gu }) => {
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

  test("la présentation suit le jeu qui a le focus", async ({ gu }) => {
    await expect(gu.page.locator(".hero")).toContainText("ActRaiser est un jeu de gestion");
    await gu.nav("right");
    await expect(gu.page.locator(".hero")).toContainText("Super Metroid");
  });

  test("LB / RB changent d'onglet en boucle", async ({ gu }) => {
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

  test("B depuis un onglet va aux onglets puis à l'accueil", async ({ gu }) => {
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

  test("A ouvre la fiche, B revient sur la même vignette", async ({ gu }) => {
    await gu.nav("right", "accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Super Metroid");
    await expect(gu.focused).toHaveAttribute("data-act", "play");
    await gu.nav("back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
    await gu.expectFocusName("Super Metroid");
  });

  test("le clavier fait la même chose : flèches, Entrée, Échap", async ({ gu }) => {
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

  test("une lettre tapée depuis l'accueil ouvre la recherche", async ({ gu }) => {
    await gu.key("s", "u", "p");
    await expect(gu.page.locator(".top .tab.on")).toHaveAttribute("data-tab", "search");
    await expect(gu.view).toContainText("sup");
    await expect(gu.view.locator('.fx[data-name="Super Metroid"]')).toBeVisible();
  });

  test("un événement de souris sans déplacement (curseur immobile) ne prend pas le focus", async ({ gu }) => {
    const tile = gu.page.locator('.row[data-k="continue"] .fx[data-name="Super Metroid"]');
    const b = (await tile.boundingBox())!;
    // Le curseur était déjà là à l'ouverture : un événement au même endroit ne change rien.
    await gu.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await gu.expectFocusName("Super Metroid");
    await gu.nav("left");
    await gu.page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await gu.page.waitForTimeout(200);
    await gu.expectFocusName("ActRaiser");
    // Un vrai déplacement, lui, donne le focus.
    await gu.page.mouse.move(b.x + b.width / 2 + 20, b.y + b.height / 2, { steps: 3 });
    await gu.expectFocusName("Super Metroid");
  });

  test("souris : le survol donne le focus, le clic ouvre", async ({ gu }) => {
    const tile = gu.page.locator('.row[data-k="continue"] .fx[data-name="Super Metroid"]');
    await tile.hover();
    await gu.expectFocusName("Super Metroid");
    await tile.click();
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Super Metroid");
  });
});
