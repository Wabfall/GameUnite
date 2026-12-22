import { expect, test } from "../app";

/** A cached Steam answer: one owned game that is not installed. */
const OWNED = JSON.stringify({
  response: {
    game_count: 1,
    games: [{ appid: 1145360, name: "Hades", playtime_forever: 0, rtime_last_played: 0 }],
  },
});

test.use({
  settings: {
    pcGames: {
      steam: true,
      epic: false,
      ubisoft: false,
      gog: false,
      ea: false,
      battlenet: false,
      xbox: false,
      riot: false,
      ankama: false,
      minecraft: false,
      amazon: false,
      itch: false,
      rockstar: false,
      hoyoverse: false,
      wargaming: false,
      roblox: false,
      lutris: false,
      launchers: false,
      local: false,
      showOwned: true,
    },
  },
  files: {
    "cache/stores/steam-owned.json": OWNED,
    // One installed Steam game, so the Installed chip has a count.
    "steam/steamapps/appmanifest_10.acf": `"AppState"\n{\n\t"appid"\t\t"10"\n\t"name"\t\t"Counter-Strike"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"Counter-Strike"\n}\n`,
    "steam/steamapps/common/Counter-Strike/.keep": "",
  },
});

test.describe("owned games", () => {
  test("an uninstalled game is greyed with its badge and offers Install", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="pcgames"]').click();
    const tile = gu.view.locator('.grid .fx[data-name="Hades"]');
    await expect(tile).toHaveCount(1);
    await expect(tile).toHaveClass(/uninstalled/);
    await expect(tile.locator(".not-installed")).toHaveText("Non installé");
    await tile.click();
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Hades");
    await expect(gu.page.locator('[data-act="install"]')).toContainText("Installer sur Steam");
  });

  test("the Installed chip hides it", async ({ gu }) => {
    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="pcgames"]').click();
    const grid = gu.view.locator(".grid .fx");
    await expect(grid).toHaveCount(2);
    await gu.view.locator("button.chipb", { hasText: /^Installés/ }).click();
    await expect(grid).toHaveCount(1);
    await expect(gu.view.locator('.grid .fx[data-name="Hades"]')).toHaveCount(0);
  });

  test("Settings › Stores lists every store and the Steam account", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.set-sec[data-sec="stores"]').click();
    for (const id of ["steam", "steamAccount", "epic", "gog", "ubisoft", "ea", "battlenet", "xbox", "showOwned"]) {
      await expect(gu.view.locator(`.set-panel .set-item[data-item="${id}"]`)).toHaveCount(1);
    }
    await expect(gu.view.locator('.set-panel .set-item[data-item="steamAccount"]')).toContainText("Connecter Steam");
  });
});

test.describe("a game added by hand", () => {
  test("Settings › Stores › Add a game puts it in PC, then it can be removed", async ({ gu }) => {
    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.set-sec[data-sec="stores"]').click();
    await gu.view.locator('.set-panel .set-item[data-item="addGame"]').click();
    await gu.view.locator('[data-add="target"]').click();
    await gu.pick("Saisir un chemin ou un lien");
    await gu.typeText("zaap://app/dofus");
    await expect(gu.view.locator('[data-add="target"]')).toContainText("zaap://app/dofus");
    await gu.view.locator('[data-add="name"]').click();
    await gu.typeText("Dofus 3");
    await gu.view.locator('[data-add="save"]').click();
    const entry = gu.view.locator('.set-panel .set-item[data-item^="custom:"]');
    await expect(entry).toContainText("Dofus 3");

    await gu.tab("systems");
    await gu.view.locator('.fx[data-sys="pcgames"]').click();
    await expect(gu.view.locator('.grid .fx[data-name="Dofus 3"]')).toHaveCount(1);

    await gu.nav("menu");
    await gu.pick("Réglages…");
    await gu.view.locator('.set-sec[data-sec="stores"]').click();
    await gu.view.locator('.set-panel .set-item[data-item^="custom:"]').click();
    await gu.view.locator('[data-add="remove"]').click();
    await gu.pick("Retirer de la bibliothèque");
    await expect(gu.view.locator('.set-panel .set-item[data-item^="custom:"]')).toHaveCount(0);
  });
});
