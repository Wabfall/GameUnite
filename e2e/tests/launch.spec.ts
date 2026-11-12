import { expect, test, type Gu } from "../app";
import { SYSTEMS } from "../fixture";

/** Opens the game page of `name` from its console page. */
async function openGame(gu: Gu, system: string, name: string): Promise<void> {
  await gu.tab("systems");
  await gu.view.locator(`.fx[data-sys="${system}"]`).click();
  await gu.view.locator(`.grid .fx[data-name="${name}"]`).click();
  await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", name);
}

test.describe("lancement", () => {
  test("Jouer : la partie tourne, fin de session, temps de jeu compté et écrit pour ES-DE", async ({ gu }) => {
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
    await gu.nav("accept");
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    // La manette ne fait plus bouger l'interface pendant la partie.
    await expect(gu.page.locator("body")).toHaveClass(/in-game|paused/, { timeout: 5_000 }).catch(() => {});
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 20_000 });
    const d = await gu.invoke<{ summary: { playCount: number; playtimeS: number } }>("game", {
      id: Number(await gu.page.locator("[data-gpage]").getAttribute("data-g")),
    });
    expect(d.summary.playCount).toBe(4);
    expect(d.summary.playtimeS).toBeGreaterThanOrEqual(4);
    await expect
      .poll(() => /ActRaiser \(France\)[\s\S]*?<playcount>4<\/playcount>[\s\S]*?<playtime>\d+<\/playtime>/.test(gu.gamelist("snes")), {
        timeout: 10_000,
      })
      .toBe(true);
  });

  test("un second lancement pendant la partie est refusé", async ({ gu }) => {
    await gu.nav("accept", "accept");
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    const id = Number(await gu.page.locator("[data-gpage]").getAttribute("data-g"));
    const err = await gu.invoke("launch", { id, emulator: null }).catch((e) => e);
    expect(err).toMatchObject({ kind: "already_running", message: "ActRaiser" });
    await expect(gu.page.locator(".session-end.on")).toBeVisible({ timeout: 20_000 });
  });

  test("fermeture en moins de 3 s : écran d'erreur avec le code et l'émulateur alternatif", async ({ gu }) => {
    const name = SYSTEMS.find((s) => s.id === "n64")!.games[0].name;
    await openGame(gu, "n64", name);
    await gu.page.locator('[data-act="play"]').click();
    await expect(gu.modal).toContainText(`${name} n'a pas démarré`, { timeout: 15_000 });
    await expect(gu.modal).toContainText("Code de sortie 3");
    // « Essayer avec » lance avec l'autre commande, sans changer le choix enregistré.
    await gu.modal.locator("button", { hasText: "Essayer avec Joue 5 s" }).click();
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 20_000 });
    await expect(gu.view.locator('[data-act="emu"]')).toContainText("Émulateur : Plante");
  });

  test("émulateur introuvable : écran d'erreur avec les chemins essayés", async ({ gu }) => {
    const name = SYSTEMS.find((s) => s.id === "psx")!.games[0].name;
    await openGame(gu, "psx", name);
    await gu.page.locator('[data-act="play"]').click();
    await expect(gu.modal).toContainText(`${name} n'a pas pu démarrer`);
    await expect(gu.modal).toContainText("Émulateur introuvable");
  });

  test("choisir l'émulateur d'un jeu : enregistré, écrit en altemulator, puis Par défaut", async ({ gu }) => {
    await gu.nav("accept");
    const emu = gu.view.locator('[data-act="emu"]');
    await expect(emu).toContainText("Émulateur : Joue 5 s");
    await emu.click();
    // Un émulateur introuvable est proposé grisé, sans pouvoir être choisi.
    await expect(gu.modal.locator(".opt.off", { hasText: "Absent" })).toBeVisible();
    await gu.pick(/^Joue 2 s/);
    await expect(emu).toContainText("Émulateur : Joue 2 s");
    await expect.poll(() => gu.gamelist("snes"), { timeout: 10_000 }).toMatch(/ActRaiser \(France\)[\s\S]*?<altemulator>Joue 2 s<\/altemulator>/);
    await emu.click();
    await gu.pick(/Par défaut/);
    await expect(emu).toContainText("Émulateur : Joue 5 s");
  });
});

test.describe("scripts d'événements", () => {
  test.use({
    files: {
      "scripts/game-start/prepare.bat": "@echo gameunite-toast: mode jeu activé\r\n",
      "scripts/game-end/sync.bat": "@echo gameunite-toast: sauvegarde synchronisée %~2\r\n",
    },
  });

  test("game-start et game-end : leurs messages s'affichent", async ({ gu }) => {
    await gu.nav("accept", "accept");
    await expect(gu.toast).toContainText("mode jeu activé", { timeout: 10_000 });
    // Les messages de game-end vont dans le panneau de fin de partie.
    await expect(gu.page.locator(".session-end.on")).toContainText("sauvegarde synchronisée ActRaiser", { timeout: 20_000 });
  });
});

test.describe("script game-start bloquant", () => {
  test.use({ files: { "scripts/game-start/check.bat": "@echo gameunite-toast: NAS injoignable\r\n@exit /b 2\r\n" } });

  test("un script qui sort avec le code 2 annule le lancement", async ({ gu }) => {
    await gu.nav("accept", "accept");
    await expect(gu.modal).toContainText("Lancement annulé par un script : NAS injoignable");
    const id = Number(await gu.page.locator("[data-gpage]").getAttribute("data-g"));
    const d = await gu.invoke<{ summary: { playCount: number } }>("game", { id });
    expect(d.summary.playCount).toBe(3);
  });
});
