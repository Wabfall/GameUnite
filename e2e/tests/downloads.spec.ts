import { expect, test } from "../app";

// The owned game the fixture lists (Steam Web API cache) and the manifest Steam would write.
const OWNED = JSON.stringify({
  response: {
    game_count: 1,
    games: [{ appid: 1145360, name: "Hades", playtime_forever: 0, rtime_last_played: 0 }],
  },
});

const MIDDLE = `"AppState"
{
	"appid"		"1145360"
	"name"		"Hades"
	"StateFlags"		"1042"
	"installdir"		"Hades"
	"BytesToDownload"		"7200000000"
	"BytesDownloaded"		"4500000000"
	"BytesToStage"		"7200000000"
	"BytesStaged"		"7200000000"
}
`;

const DONE = `"AppState"
{
	"appid"		"1145360"
	"name"		"Hades"
	"StateFlags"		"4"
	"installdir"		"Hades"
	"BytesToDownload"		"7200000000"
	"BytesDownloaded"		"7200000000"
	"BytesToStage"		"7200000000"
	"BytesStaged"		"7200000000"
}
`;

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
    // Steam's install folder: the game counts as installed once the manifest says so.
    "steam/steamapps/common/Hades/.keep": "",
  },
  env: { GU_TEST_NO_OPEN: "1" },
});

test("a Steam install is followed from Install to Play", async ({ gu }) => {
  const fs = await import("node:fs");
  const path = await import("node:path");
  const manifestPath = path.join(gu.fx.data, "steam", "steamapps", "appmanifest_1145360.acf");

  await gu.tab("systems");
  await gu.view.locator('.fx[data-sys="pcgames"]').click();
  await gu.view.locator('.grid .fx[data-name="Hades"]').click();
  await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "Hades");
  const install = gu.page.locator('[data-act="install"]');
  await expect(install).toContainText("Installer sur Steam");
  await install.click();
  await expect(gu.page.locator(".install-panel.downloading")).toBeVisible({ timeout: 15_000 });
  await expect(gu.page.locator(".install-panel.downloading")).toContainText("Confirme dans Steam");

  // Steam writes the manifest when the user confirms; the tracker reports the download.
  fs.mkdirSync(path.dirname(manifestPath), { recursive: true });
  fs.writeFileSync(manifestPath, MIDDLE);
  // The download's own bytes: 4.5 of 7.2 GB (not the download and the disk writing added up).
  await expect(gu.page.locator(".install-panel.downloading")).toContainText("4,5 / 7,2 Go", { timeout: 15_000 });

  // The Downloads screen is in the quick menu while the queue has items (X only mutes).
  await gu.tab("home");
  await gu.nav("menu");
  await gu.pick(/Téléchargements/);
  await expect(gu.page.locator(".downloads .dl-current")).toHaveAttribute("data-current", "steam:1145360");
  await expect(gu.page.locator(".downloads .dl-current")).toContainText("Hades");

  // On a phone, one line, and what can be done with it in its options.
  const size = gu.page.viewportSize()!;
  await gu.page.setViewportSize({ width: 384, height: 832 });
  const line = gu.page.locator('.downloads .dl-row[data-current="steam:1145360"]');
  await expect(line).toContainText("Hades");
  await expect(line).toContainText("4,5 / 7,2 Go");
  await line.click();
  await expect(gu.modal.locator('[data-opt="see"]')).toBeVisible();
  await expect(gu.modal.locator('[data-opt="remove"]')).toBeVisible();
  await gu.closeModals();
  await gu.page.setViewportSize(size);

  // The install finishes: the toast offers to play and the tile becomes a normal game.
  fs.writeFileSync(manifestPath, DONE);
  await expect(gu.page.locator(".toast.on")).toContainText("Prêt à jouer", { timeout: 20_000 });

  await gu.tab("systems");
  await gu.view.locator('.fx[data-sys="pcgames"]').click();
  const tile = gu.view.locator('.grid .fx[data-name="Hades"]');
  await expect(tile).not.toHaveClass(/uninstalled/, { timeout: 15_000 });
  await expect(tile).not.toHaveClass(/downloading/);
});
