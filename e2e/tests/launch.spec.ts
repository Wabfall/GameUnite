import { expect, test, type Gu } from "../app";
import { SCRIPT_EXT, SYSTEMS } from "../fixture";

const WINDOWS = process.platform === "win32";

/** Opens the game page of `name` from its console page. */
async function openGame(gu: Gu, system: string, name: string): Promise<void> {
  await gu.tab("systems");
  await gu.view.locator(`.fx[data-sys="${system}"]`).click();
  await gu.view.locator(`.grid .fx[data-name="${name}"]`).click();
  await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", name);
}

test.describe("launching", () => {
  test("Play: the game runs, the session ends, play time is counted and written for ES-DE", async ({ gu }) => {
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
    await gu.play();
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    // The game has the screen: the controller no longer moves the menus.
    const screen = gu.page.locator(".game-screen");
    await expect(screen).toContainText("Partie en cours");
    await gu.nav("back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(1);
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 20_000 });
    await expect(screen).toHaveCount(0);
    const d = await gu.invoke<{ summary: { playCount: number; playtimeS: number } }>("game", {
      id: Number(await gu.page.locator("[data-gpage]").getAttribute("data-g")),
    });
    expect(d.summary.playCount).toBe(4);
    expect(d.summary.playtimeS).toBeGreaterThanOrEqual(4);
    await expect
      .poll(
        () =>
          /ActRaiser \(France\)[\s\S]*?<playcount>4<\/playcount>[\s\S]*?<playtime>\d+<\/playtime>/.test(
            gu.gamelist("snes"),
          ),
        {
          timeout: 10_000,
        },
      )
      .toBe(true);
  });

  test("the game screen closes the game, after a question", async ({ gu }) => {
    await gu.play();
    const screen = gu.page.locator(".game-screen");
    await expect(screen).toContainText("Partie en cours");
    await gu.nav("accept");
    await expect(gu.modal).toContainText("Fermer le jeu : ActRaiser");
    await gu.modal.locator("button", { hasText: /^Fermer le jeu$/ }).click();
    await expect(screen).toHaveCount(0, { timeout: 15_000 });
    await expect(gu.modal).toHaveCount(0);
  });

  test("a second launch during a game is refused", async ({ gu }) => {
    await gu.play();
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    const id = Number(await gu.page.locator("[data-gpage]").getAttribute("data-g"));
    const err = await gu.invoke("launch", { id, emulator: null }).catch((e) => e);
    expect(err).toMatchObject({ kind: "already_running", message: "ActRaiser" });
    await expect(gu.page.locator(".session-end.on")).toBeVisible({ timeout: 20_000 });
  });

  test("closing within 3 s: error screen with the exit code and the alternative emulator", async ({ gu }) => {
    const name = SYSTEMS.find((s) => s.id === "n64")!.games[0].name;
    await openGame(gu, "n64", name);
    await gu.view.locator('[data-act="play"]').click();
    await expect(gu.modal).toContainText(`${name} n'a pas démarré`, { timeout: 15_000 });
    await expect(gu.modal).toContainText("Code de sortie 3");
    // "Try with" launches with the other command, without changing the saved choice.
    await gu.modal.locator("button", { hasText: "Essayer avec Joue 5 s" }).click();
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 20_000 });
    await gu.view.locator('[data-act="options"]').click();
    await expect(gu.modal.locator('[data-opt="emulator"]')).toContainText("Plante");
  });

  test("missing emulator: what is wrong, in one line", async ({ gu }) => {
    const name = SYSTEMS.find((s) => s.id === "psx")!.games[0].name;
    await openGame(gu, "psx", name);
    await gu.view.locator('[data-act="play"]').click();
    await expect(gu.modal).toContainText(`${name} n'a pas pu démarrer`);
    await expect(gu.modal).toContainText(/ne le trouve pas|est introuvable/);
    // Nothing more to say of it: no button that would open nothing.
    await expect(gu.modal.locator('[data-launch-action="details"]')).toHaveCount(0);
  });

  test("a game that closes at once: the end of its log is shown, and folds away", async ({ gu }) => {
    await gu.nav("accept");
    const page = gu.page.locator("[data-gpage]");
    await expect(page).toBeVisible();
    await gu.emit("game_ended", {
      id: Number(await page.getAttribute("data-g")),
      name: "ActRaiser",
      emulator: "Snes9x",
      durationS: 1,
      playtimeS: 1,
      exitCode: 3,
      quickExit: true,
      logTail: ["Device loss detected"],
      logPath: null,
      messages: [],
      alternatives: [],
    });
    const log = gu.modal.locator("pre");
    await expect(log).toContainText("Device loss detected");
    const details = gu.modal.locator('[data-launch-action="details"]');
    await details.click();
    await expect(log).toHaveCount(0);
    await details.click();
    await expect(log).toBeVisible();
  });

  test("choosing a game's emulator: saved, written as altemulator, then Default", async ({ gu }) => {
    await gu.nav("accept");
    // The one in use is in the options of the game.
    const options = gu.view.locator('[data-act="options"]');
    const emu = gu.modal.locator('[data-opt="emulator"]');
    await options.click();
    await expect(emu).toContainText("Joue 5 s");
    await emu.click();
    // One entry per installed program: the missing emulator is not offered (since 14/11).
    await expect(gu.modal.locator("button.opt", { hasText: /^Joue 2 s/ })).toBeVisible();
    await expect(gu.modal.locator("button.opt", { hasText: "Absent" })).toHaveCount(0);
    await gu.pick(/^Joue 2 s/);
    await expect(gu.modal).toHaveCount(0);
    await options.click();
    await expect(emu).toContainText("Joue 2 s");
    await gu.closeModals();
    await expect
      .poll(() => gu.gamelist("snes"), { timeout: 10_000 })
      .toMatch(/ActRaiser \(France\)[\s\S]*?<altemulator>Joue 2 s<\/altemulator>/);
    await options.click();
    await emu.click();
    await gu.pick(/Par défaut/);
    await expect(gu.modal).toHaveCount(0);
    await options.click();
    await expect(emu).toContainText("Joue 5 s");
  });

  test("the options open the game's quality dialog and follow it", async ({ gu }) => {
    await gu.nav("accept");
    const options = gu.view.locator('[data-act="options"]');
    const quality = gu.modal.locator('[data-opt="game_quality"]');
    await options.click();
    await expect(quality).toContainText("Automatique");
    await quality.click();
    await gu.pick(/^Qualité/);
    await gu.pick("Plus fluide");
    await gu.closeModals();
    await options.click();
    await expect(quality).toContainText("Plus fluide");
  });
});

test.describe("event scripts", () => {
  test.use({
    files: WINDOWS
      ? {
          "scripts/game-start/prepare.bat": "@echo gameunite-toast: mode jeu activé\r\n",
          "scripts/game-end/sync.bat": "@echo gameunite-toast: sauvegarde synchronisée %~2\r\n",
        }
      : {
          [`scripts/game-start/prepare.${SCRIPT_EXT}`]: 'print("gameunite-toast: mode jeu activé")\n',
          [`scripts/game-end/sync.${SCRIPT_EXT}`]:
            'import sys\nprint("gameunite-toast: sauvegarde synchronisée " + sys.argv[2])\n',
        },
  });

  test("game-start and game-end: their messages are shown", async ({ gu }) => {
    await gu.play();
    await expect(gu.toast).toContainText("mode jeu activé", { timeout: 10_000 });
    // game-end messages go to the end-of-game panel.
    await expect(gu.page.locator(".session-end.on")).toContainText("sauvegarde synchronisée ActRaiser", {
      timeout: 20_000,
    });
  });
});

test.describe("blocking game-start script", () => {
  test.use({
    files: WINDOWS
      ? { "scripts/game-start/check.bat": "@echo gameunite-toast: NAS injoignable\r\n@exit /b 2\r\n" }
      : {
          [`scripts/game-start/check.${SCRIPT_EXT}`]:
            'import sys\nprint("gameunite-toast: NAS injoignable")\nsys.exit(2)\n',
        },
  });

  test("a script that exits with code 2 cancels the launch", async ({ gu }) => {
    await gu.play();
    await expect(gu.modal).toContainText("Lancement annulé par un script : NAS injoignable");
    const id = Number(await gu.page.locator("[data-gpage]").getAttribute("data-g"));
    const d = await gu.invoke<{ summary: { playCount: number } }>("game", { id });
    expect(d.summary.playCount).toBe(3);
  });
});
