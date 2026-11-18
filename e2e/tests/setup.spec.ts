// First-run setup on a clean PC: A (Enter) all the way with the controller, or Y at every screen.
// Each screen opens with the focus on Continue, so A alone goes through with the defaults.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test, type Gu, type Nav } from "../app";

test.use({ fresh: true });
test.describe.configure({ timeout: 90_000 });

async function pressUntilSummary(gu: Gu, nav: Nav): Promise<void> {
  // The first information probes the ROM folders: wait for the first step to be on screen.
  await expect(gu.view.locator(".setup-intro h1")).toHaveText(/\S/, { timeout: 20_000 });
  const last = gu.view.locator('[data-screen="summary"]');
  for (let i = 0; i < 200; i++) {
    if ((await last.count()) > 0) return;
    await gu.nav(nav);
    // Continue may wait for the detections or the scan: let it end before pressing again.
    await expect(gu.view.locator("[data-setup-next]:not([disabled])")).toHaveCount(1, { timeout: 60_000 });
  }
  await expect(last).toBeVisible();
}

test.describe("première installation", () => {
  test("A jusqu'au bout installe la collection et ouvre le jeu", async ({ gu }) => {
    await expect(gu.view.locator(".setup")).toBeVisible();
    await pressUntilSummary(gu, "accept");
    await expect(gu.view.locator('[data-summary="games"]')).toBeVisible();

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
    // The ROM folder ticked "Emulation" by itself; "PC" too when this machine has a store
    // installed (Steam.app on a Mac: /Applications is not the test's); nothing else.
    const stores = await gu.invoke<{ detected?: Record<string, boolean>; steamConnected?: boolean }>(
      "setup_step_info",
      {
        step: "stores",
      },
    );
    const pc = Object.values(stores.detected ?? {}).some(Boolean) || stores.steamConnected === true;
    expect([...setup.answers.profile].sort()).toEqual(pc ? ["emulation", "pc"] : ["emulation"]);
    for (const step of ["welcome", "profile", "roms", "emulators", "startup", "summary", ...(pc ? ["stores"] : [])]) {
      expect(setup.steps[step]?.status, step).toBe("done");
    }
    for (const step of [...(pc ? [] : ["stores"]), "remote", "host"]) {
      expect(setup.steps[step]?.status, step).toBe("skipped");
    }
  });

  test("un clic sur « Continuer » avance d'un écran, sans Options ni Surprends-moi", async ({ gu }) => {
    const title = gu.view.locator(".setup-intro h1");
    await expect(title).toHaveText(/\S/, { timeout: 20_000 });
    const first = await title.textContent();
    // Only the setup's own commands; the focus is on Continue, so A says Continue.
    await expect(gu.page.locator(".hints .hint")).toHaveText([/Retour/, /Passer/, /C.est parti/]);
    // The focus starts on the on-screen Continue button.
    await expect(gu.view.locator("[data-setup-next]")).toHaveClass(/\bf\b/);
    await gu.view.locator("[data-setup-next]").click();
    await expect(title).not.toHaveText(first ?? "");
    // And « Retour » goes back to it.
    await gu.page.locator('.hints [data-hint="back"]').click();
    await expect(title).toHaveText(first ?? "");
  });

  test("Y passe toutes les étapes et les Réglages les listent", async ({ gu }) => {
    await expect(gu.view.locator(".setup")).toBeVisible();
    // Skipping the profile prepares nothing: straight to the last screen.
    await pressUntilSummary(gu, "favorite");

    // "Play" leaves the setup; the screens never shown are recorded as skipped.
    await gu.nav("accept");
    await expect(gu.view).toHaveClass(/\bhome\b/, { timeout: 20_000 });
    const state = await gu.invoke<{ steps: Record<string, { status: string }> }>("setup_state");
    const skipped = Object.values(state.steps).filter((r) => r.status === "skipped").length;
    expect(skipped).toBeGreaterThanOrEqual(6);
    await gu.nav("menu");
    await gu.pick(/Réglages|Settings/);
    await gu.view.locator('.set-sec[data-sec="about"]').click();
    await expect(gu.view.locator('[data-item="skipped"]')).toContainText(String(skipped));
  });
});
