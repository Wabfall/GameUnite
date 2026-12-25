import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "../app";
import { SYSTEMS } from "../fixture";

test.describe("favorites", () => {
  test("Y adds a favorite: notification, heart, ES-DE gamelist rewritten", async ({ gu }) => {
    await gu.nav("right");
    await gu.expectFocusName("Super Metroid");
    await gu.nav("favorite");
    await expect(gu.toast).toContainText("Super Metroid ajouté aux favoris");
    await expect(gu.focused).toHaveClass(/\bfav\b/);
    // Written to ES-DE's gamelist by the write-back thread (0.5 s after the change).
    await expect
      .poll(
        () =>
          /<path>\.\/Super Metroid \(Europe\)\.zip<\/path>[\s\S]*?<favorite>true<\/favorite>/.test(gu.gamelist("snes")),
        {
          timeout: 10_000,
        },
      )
      .toBe(true);
    await expect(gu.page.locator(".lane .fx.f")).toHaveCount(1);
    await gu.nav("favorite");
    await expect(gu.toast).toContainText("Super Metroid retiré des favoris");
  });

  test("Favorites tab: all favorites, filter by system", async ({ gu }) => {
    await gu.tab("favorites");
    const grid = gu.view.locator(".grid .fx");
    await expect(grid).toHaveCount(6);
    await gu.view.locator("button.chipb", { hasText: "Mega Drive" }).click();
    await expect(grid).toHaveCount(1);
    await expect(grid.first()).toHaveAttribute("data-name", /Mega/);
  });

  test("the game page's Favorite button toggles and survives a reload", async ({ gu }) => {
    await gu.nav("right", "accept");
    const fav = gu.view.locator('[data-act="fav"]');
    await expect(fav).toHaveAccessibleName("Favori");
    await expect(fav).toHaveAttribute("aria-pressed", "false");
    await fav.click();
    await expect(fav).toHaveAttribute("aria-pressed", "true");
    await gu.page.reload();
    await expect(gu.page.locator(".track > .row").first()).toBeVisible();
    await expect(gu.page.locator('.row[data-k="favorites"] .fx[data-name="Super Metroid"]')).toHaveCount(1);
  });
});

test.describe("systems and lists", () => {
  test("Systems tab: one tile per system, its page lists its games", async ({ gu }) => {
    await gu.tab("systems");
    await expect(gu.view.locator(".fx[data-sys]")).toHaveCount(SYSTEMS.length);
    await gu.view.locator('.fx[data-sys="megadrive"]').click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(14);
    await expect(gu.view.locator(".p-head")).toContainText("De A à Z");
  });

  test("a search suggestion leads to its first answer", async ({ gu }) => {
    await gu.tab("search");
    // Collections and consoles, with their pictures: one leads to its games.
    const browse = gu.view.locator(".browse");
    await expect(browse.locator(".fx[data-sys]").first()).toBeVisible();
    await browse.locator(".fx").last().click();
    await expect(gu.view).toHaveClass(/\bsub\b/);
    await expect(gu.view.locator(".grid .fx[data-g]").first()).toBeVisible();
  });

  test("chips: Top rated, Favorites, sort", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const grid = gu.view.locator(".grid .fx");
    await expect(grid).toHaveCount(30);
    await gu.view.locator("button.chipb", { hasText: /^Favoris/ }).click();
    await expect(grid).toHaveCount(5);
    await gu.view.locator("button.chipb", { hasText: /^Tous/ }).click();
    await expect(grid).toHaveCount(30);
    // The sort moves to the next one: the first tile changes.
    const first = await grid.first().getAttribute("data-name");
    await gu.view.locator("button.chipb", { hasText: /^Tri :/ }).click();
    await expect(gu.view.locator(".p-head")).not.toContainText("De A à Z");
    await expect(grid.first()).not.toHaveAttribute("data-name", first!);
  });

  test("grid: the controller moves through the rows, the page opens and B comes back to the same game", async ({
    gu,
  }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.point(gu.view.locator(".grid .fx").first());
    await gu.nav("down", "right");
    const name = await gu.focused.getAttribute("data-name");
    expect(name).toBeTruthy();
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", name!);
    await gu.nav("back");
    await gu.expectFocusName(name!);
  });

  test("a library change (a scan that ends) keeps the focused game on a list", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    const tile = gu.view.locator(".grid .fx").nth(4);
    await gu.point(tile);
    const name = await tile.getAttribute("data-name");
    await gu.emit("library_changed", { ok: true, added: 0, updated: 0, removed: 0, error: null });
    // Long enough for the list to be fetched again and shown.
    await gu.page.waitForTimeout(1_000);
    await gu.expectFocusName(name!);
  });

  test("LT / RT jump from letter to letter in a list sorted by name", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="snes"]').click();
    await gu.point(gu.view.locator(".grid .fx").first());
    const firstLetter = (await gu.focused.getAttribute("data-name"))![0];
    // The big letter shows for 800 ms only: the page notes each one it shows, so a slow runner
    // that looks after it is gone still sees it was there.
    await gu.page.evaluate(() => {
      const seen: string[] = ((window as unknown as { __bigLetters: string[] }).__bigLetters = []);
      new MutationObserver(() => {
        const t = document.querySelector(".bigletter")?.textContent;
        if (t && seen.at(-1) !== t) seen.push(t);
      }).observe(document.body, { subtree: true, childList: true, characterData: true });
    });
    await gu.nav("page_next");
    const next = (await gu.focused.getAttribute("data-name"))![0];
    expect(next > firstLetter).toBe(true);
    await expect
      .poll(() => gu.page.evaluate(() => (window as unknown as { __bigLetters: string[] }).__bigLetters))
      .toContain(next);
    await gu.nav("page_prev");
    expect((await gu.focused.getAttribute("data-name"))![0]).toBe(firstLetter);
  });

  test("Select (Surprise me) opens the page of a game from the displayed list", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="megadrive"]').click();
    await gu.point(gu.view.locator(".grid .fx").first());
    await gu.nav("select");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", /Mega/);
  });

  test("Filter…: genre, then save as a custom filter in the collections", async ({ gu }) => {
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

test("the filter says how many games it leaves, and is cleared in one press", async ({ gu }) => {
  await gu.tab("systems");
  await gu.view.locator('.fx[data-sys="snes"]').click();
  const grid = gu.view.locator(".grid .fx");
  await expect(grid).toHaveCount(30);
  await gu.view.locator("button.chipb", { hasText: "Filtrer…" }).click();
  const show = gu.modal.locator('[data-act="show"]');
  await expect(show).toHaveText("Voir 30 jeux");
  await gu.modal.locator("button.chipb", { hasText: /^RPG/ }).click();
  await expect(show).not.toHaveText("Voir 30 jeux");
  const n = Number((await show.innerText()).replace(/\D/g, ""));
  await gu.modal.locator('[data-act="clear"]').click();
  await expect(show).toHaveText("Voir 30 jeux");
  await gu.modal.locator("button.chipb", { hasText: /^RPG/ }).click();
  await expect(show).toHaveText(new RegExp(`^Voir ${n} jeu`));
  await show.click();
  await expect(gu.modal).toHaveCount(0);
  await expect(grid).toHaveCount(n);
});

test.describe("search", () => {
  test("typed text: games found, then no result", async ({ gu }) => {
    await gu.tab("search");
    // By word prefix, on the name, the studio, the genre and the system.
    await gu.key("m", "e", "t", "r");
    await expect(gu.view.locator(".fx[data-g]")).toHaveCount(1);
    await expect(gu.view.locator(".fx[data-g]")).toHaveAttribute("data-name", "Super Metroid");
    await gu.key("z", "z", "z");
    await expect(gu.view).toContainText("Aucun jeu ne correspond à « metrzzz »");
  });

  test("without a pad, the system keyboard types in a search field", async ({ gu }) => {
    await gu.tab("search");
    await expect(gu.view.locator(".kbd")).toHaveCount(0);
    await gu.view.locator("input.query").fill("act");
    await expect(gu.view.locator('.fx[data-name="ActRaiser"]')).toBeVisible();
  });

  test("on-screen keyboard usable with a controller", async ({ gu }) => {
    await gu.plugPad();
    await gu.tab("search");
    await gu.view.locator('.key[data-key="a"]').click();
    await gu.view.locator('.key[data-key="c"]').click();
    await gu.view.locator('.key[data-key="t"]').click();
    await expect(gu.view.locator('.fx[data-name="ActRaiser"]')).toBeVisible();
    await gu.view.locator('.key[data-key="clear"]').click();
    await expect(gu.view.locator('.fx[data-name="ActRaiser"]')).toHaveCount(0);
  });

  test("a controller erases a letter: X, or the Delete key reached with the pad", async ({ gu }) => {
    await gu.plugPad();
    await gu.tab("search");
    const query = gu.view.locator(".query");
    for (const k of ["a", "c", "t"]) await gu.view.locator(`.key[data-key="${k}"]`).click();
    await expect(query).toHaveText("act");
    await gu.nav("sound");
    await expect(query).toHaveText("ac");
    await gu.nav("down", "down");
    await expect(gu.focused).toHaveAttribute("data-key", "⌫");
    await gu.nav("accept");
    await expect(query).toHaveText("a");
    // Empty: X still does nothing else (it does not switch the sound).
    await gu.nav("sound", "sound");
    await expect(query).not.toHaveText("a");
    await expect(gu.page.locator(".toast")).not.toContainText(/\bson\b/i);
  });
});

test.describe("collections", () => {
  test("Collections tab: automatic ones and ES-DE's Canapé; Canapé has its 3 games", async ({ gu }) => {
    await gu.tab("collections");
    for (const name of ["Tous les jeux", "Favoris", "Derniers joués", "Multijoueur", "Canapé"]) {
      await expect(gu.view.locator(".fx[data-col]", { hasText: name }).first()).toBeVisible();
    }
    await gu.view.locator(".fx[data-col]", { hasText: "Canapé" }).click();
    await expect(gu.view.locator(".grid .fx")).toHaveCount(3);
  });

  test("quick menu: new collection, the game is in it, ES-DE's .cfg is written", async ({ gu }) => {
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

  test("B pressed as soon as the collection is made: its list does not come back", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Ajouter à une collection…");
    await gu.pick("Nouvelle collection…");
    // Escape in the very moment the notification shows, before the list has been read again.
    await gu.page.evaluate(() => {
      const seen = new MutationObserver(() => {
        if (!document.querySelector(".toast.on")?.textContent?.includes("Soirées")) return;
        seen.disconnect();
        const key = { key: "Escape", bubbles: true, cancelable: true };
        document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", key));
        document.activeElement!.dispatchEvent(new KeyboardEvent("keyup", key));
      });
      seen.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
    });
    await gu.typeText("Soirées");
    await expect(gu.toast).toContainText("ajouté à Soirées");
    await gu.page.waitForTimeout(700);
    await expect(gu.modal).toHaveCount(0);
  });

  test("AltGr types a character (@ on a French keyboard) in a name", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Ajouter à une collection…");
    await gu.pick("Nouvelle collection…");
    await gu.char("a");
    await gu.altGr("@");
    await gu.char("b");
    await expect(gu.page.locator(".text-modal input.query")).toHaveValue("a@b");
  });

  test("rename then delete a collection from the quick menu", async ({ gu }) => {
    await gu.tab("collections");
    const tile = gu.view.locator(".fx[data-col]", { hasText: "Canapé" });
    await tile.hover();
    await gu.nav("menu");
    await gu.pick("Renommer…");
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
