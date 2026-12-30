// First-run setup on a clean PC: A (Enter) all the way with the controller, or Y at every screen.
// Each screen opens with the focus on Continue, so A alone goes through with the defaults.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, Gu, start, stop, test, type Nav } from "../app";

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
  test.use({ fresh: true });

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

  test("les consoles trouvées ont leur nom avant même le premier import", async ({ gu }) => {
    await expect(gu.view.locator(".setup-intro h1")).toHaveText(/\S/, { timeout: 20_000 });
    const roms = gu.view.locator('[data-screen="roms"]');
    for (let i = 0; i < 20 && !(await roms.count()); i++) {
      await gu.nav("accept");
      await expect(gu.view.locator("[data-setup-next]:not([disabled])")).toHaveCount(1, { timeout: 60_000 });
    }
    // The library is empty: the names do not come from its games.
    expect(await gu.invoke("systems")).toEqual([]);
    const found = roms.locator("[data-rom] small").first();
    await expect(found).toContainText("Nintendo SNES (Super Nintendo) · 1");
    await expect(found).toContainText("Nintendo Game Boy Advance · 1");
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

  test("« Continuer » est à l'écran sur une console portable et un téléphone couché", async ({ gu }) => {
    const next = gu.view.locator("[data-setup-next]");
    await expect(gu.view.locator(".setup-intro h1")).toHaveText(/\S/, { timeout: 20_000 });
    await next.click();
    await expect(gu.view.locator('[data-screen="profile"] .way').first()).toBeVisible({ timeout: 20_000 });
    for (const [width, height] of [
      [960, 540],
      [832, 384],
    ]) {
      await gu.page.setViewportSize({ width, height });
      await expect(next).toBeInViewport({ ratio: 0.99 });
      // Never over a choice: the last one is reached above or beside it.
      const last = gu.view.locator(".way").last();
      await last.scrollIntoViewIfNeeded();
      await expect(last).toBeInViewport({ ratio: 0.99 });
      const [a, b] = [(await last.boundingBox())!, (await next.boundingBox())!];
      expect(a.y + a.height <= b.y || a.x + a.width <= b.x).toBe(true);
    }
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

test.describe("première installation, avec une collection ES-DE", () => {
  // Beside GameUnite's data folder: the clean PC's own home.
  test.use({
    fresh: true,
    files: {
      "../home/ES-DE/settings/es_settings.xml": '<?xml version="1.0"?>\n<bool name="ShowHiddenFiles" value="true" />\n',
    },
  });

  test("la collection à reprendre se voit au-dessus de « Continuer » sur une télé", async ({ gu }) => {
    const next = gu.view.locator("[data-setup-next]");
    await expect(gu.view.locator(".setup-intro h1")).toHaveText(/\S/, { timeout: 20_000 });
    await next.click();
    const label = gu.view.locator('[data-screen="profile"] .setup-label');
    const first = gu.view.locator('[data-existing="import"]');
    await expect(label).toBeVisible({ timeout: 20_000 });
    for (const [width, height] of [
      [1280, 720],
      [1920, 1080],
    ]) {
      await gu.page.setViewportSize({ width, height });
      for (const part of [label, first]) {
        await expect(part).toBeInViewport({ ratio: 0.99 });
        const [a, b] = [(await part.boundingBox())!, (await next.boundingBox())!];
        expect(a.y + a.height, `${width} × ${height}`).toBeLessThanOrEqual(b.y);
      }
    }
  });
});

// Nothing is written before GameUnite starts: it decides by itself whether to open the setup.
test.describe("tout premier démarrage", () => {
  test.use({ untouched: true });

  test("l'assistant s'ouvre, revient s'il est interrompu, puis ne revient plus", async ({ gu }) => {
    await expect(gu.view.locator(".setup")).toBeVisible();
    gu.quitting = true;
    await stop({ child: gu.child, page: gu.page, browser: gu.page.context().browser()! });

    /** GameUnite started again on the same data folder. */
    const again = async (n: number, check: (gu: Gu) => Promise<void>) => {
      const r = await start(gu.fx, 9_800 + test.info().parallelIndex * 5 + n, {
        GAMEUNITE_HOME: join(gu.fx.root, "home"),
        // WebView2 lets go of its profile a moment after the process ends.
        WEBVIEW2_USER_DATA_FOLDER: join(gu.fx.root, `webview-${n}`),
      });
      try {
        await check(new Gu(r.page, gu.fx, r.child));
      } finally {
        await stop(r);
      }
    };

    await again(1, async (gu) => {
      await expect(gu.view.locator(".setup")).toBeVisible({ timeout: 20_000 });
      // No ROM folder is chosen: the default one, which does not exist, must not be asked again.
      await pressUntilSummary(gu, "favorite");
      await gu.nav("accept");
      await expect(gu.view).toHaveClass(/\bhome\b/, { timeout: 20_000 });
    });
    await again(2, async (gu) => {
      await expect(gu.view).toHaveClass(/\bhome\b/, { timeout: 20_000 });
      // What the interface reads to open it: every step has an answer.
      const { steps } = await gu.invoke<{ steps: Record<string, unknown> }>("setup_state");
      expect(Object.keys(steps)).toContain("roms");
      await expect(gu.view.locator(".setup")).toHaveCount(0);
    });
  });
});
