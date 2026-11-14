// First-run setup on a clean PC: A (Enter) all the way with the controller, or Y at every step.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test, type Gu, type Nav } from "../app";

test.use({ fresh: true });
test.describe.configure({ timeout: 90_000 });

async function pressUntilSummary(gu: Gu, nav: Nav): Promise<void> {
  // The first information probes the ROM folders: wait for the first step to be on screen.
  await expect(gu.view.locator(".p-head h1")).toHaveText(/\S/, { timeout: 20_000 });
  for (let i = 0; i < 200; i++) {
    if ((await gu.view.locator("[data-summary]").count()) > 0) return;
    await gu.nav(nav);
  }
  await expect(gu.view.locator("[data-summary]")).toBeVisible();
}

test.describe("première installation", () => {
  test("A jusqu'au bout installe la collection et ouvre le jeu", async ({ gu }) => {
    await expect(gu.view.locator(".setup")).toBeVisible();
    await pressUntilSummary(gu, "accept");
    await expect(gu.view.locator('[data-summary="roms"]')).toBeVisible();

    // "Let's play": the setup closes, the import runs in the background.
    await gu.nav("accept");
    await expect(gu.view).toHaveClass(/\bhome\b/, { timeout: 20_000 });
    await expect
      .poll(
        async () => {
          const rows = await gu.invoke<{ id: string; gameCount: number }[]>("systems");
          return rows.filter((s) => (s.id === "snes" || s.id === "gba") && s.gameCount > 0).length;
        },
        { timeout: 30_000 },
      )
      .toBe(2);

    await gu.tab("systems");
    await expect(gu.view.locator('[data-sys="snes"]')).toBeVisible();
    await expect(gu.view.locator('[data-sys="gba"]')).toBeVisible();

    const setup = JSON.parse(readFileSync(join(gu.fx.data, "setup.json"), "utf8"));
    for (const step of ["welcome", "stores", "roms", "emulators", "players", "quality", "accounts", "startup", "summary"]) {
      expect(setup.steps[step]?.status, step).toBe("done");
    }
  });

  test("un clic sur « Suivant » en bas de l'écran avance d'une étape, sans Options ni Surprends-moi", async ({ gu }) => {
    const title = gu.view.locator(".p-head h1");
    await expect(title).toHaveText(/\S/, { timeout: 20_000 });
    const first = await title.textContent();
    const doIt = gu.page.locator('.hints [data-hint="accept"]');
    await expect(doIt).toContainText("Suivant");
    // Only the setup's own commands.
    await expect(gu.page.locator(".hints .hint")).toHaveText([/Retour/, /Passer/, /Changer/, /Suivant/]);
    await doIt.click();
    await expect(title).not.toHaveText(first ?? "");
    // And « Retour » goes back to it.
    await gu.page.locator('.hints [data-hint="back"]').click();
    await expect(title).toHaveText(first ?? "");
  });

  test("Y passe toutes les étapes et les Réglages les listent", async ({ gu }) => {
    await expect(gu.view.locator(".setup")).toBeVisible();
    await pressUntilSummary(gu, "favorite");

    const state = await gu.invoke<{ steps: Record<string, { status: string }> }>("setup_state");
    const skipped = Object.values(state.steps).filter((r) => r.status === "skipped").length;
    expect(skipped).toBeGreaterThanOrEqual(6);

    // "Let's play" leaves the setup; the settings then list the skipped steps.
    await gu.nav("accept");
    await expect(gu.view).toHaveClass(/\bhome\b/, { timeout: 20_000 });
    await gu.nav("menu");
    await gu.pick(/Réglages|Settings/);
    await gu.view.locator('.set-sec[data-sec="setup"]').click();
    await expect(gu.view.locator('[data-item="skipped"]')).toContainText(String(skipped));
  });
});
