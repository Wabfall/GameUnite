// Takes the README screenshots (docs/screenshots/*.png) on a library of made-up games
// (library.ts): home, a game page, the systems and the theme settings, in English, with an
// Xbox controller's button hints.
import { chromium, test, type Page } from "@playwright/test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { start, stop, type Running } from "../app";
import { makeReadmeLibrary } from "./library";

const OUT = join(__dirname, "..", "..", "docs", "screenshots");

const emit = (page: Page, event: string, payload: unknown) =>
  page.evaluate(
    ([event, payload]) =>
      (
        window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }
      ).__TAURI_INTERNALS__.invoke("plugin:event|emit", { event, payload }),
    [event, payload] as const,
  );

async function nav(page: Page, ...cmds: string[]): Promise<void> {
  for (const n of cmds) {
    await emit(page, "nav", n);
    await page.waitForTimeout(150);
  }
}

/** Every image on screen is loaded, and the animations have settled. */
async function settle(page: Page): Promise<void> {
  await page.waitForFunction(
    () =>
      [...document.querySelectorAll<HTMLImageElement>("img")]
        .filter((i) => {
          const b = i.getBoundingClientRect();
          return b.width > 0 && b.bottom > 0 && b.top < innerHeight && b.right > 0 && b.left < innerWidth;
        })
        .every((i) => i.complete),
    undefined,
    { timeout: 60_000, polling: 100 },
  );
  await page.waitForTimeout(1200);
}

const shot = (page: Page, name: string) => page.screenshot({ path: join(OUT, `${name}.png`) });

test("README screenshots", async () => {
  const root = mkdtempSync(join(tmpdir(), "gu-readme-"));
  const painter = await chromium.launch();
  let r: Running | null = null;
  try {
    const lib = await makeReadmeLibrary(root, painter);
    await painter.close();
    r = await start(lib, 47_900, {});
    const page = r.page;
    await page.locator(".track > .row").first().waitFor({ state: "visible", timeout: 120_000 });
    await page.mouse.move(1, 1);
    // The emulator banner of a fresh install: answered, as after a first look.
    const later = page.locator(".emu-assistant button", { hasText: "Later" });
    await later
      .waitFor({ timeout: 15_000 })
      .then(() => later.click())
      .catch(() => {});
    await emit(page, "pad_changed", { kind: "xbox", name: "Xbox Controller", connected: true });
    // Its "Gamepad: …" notice goes before the first picture.
    await page.waitForTimeout(5000);
    await nav(page, "down", "right");
    await settle(page);
    await shot(page, "home");

    await nav(page, "accept");
    await page.locator("[data-gpage]").waitFor({ timeout: 30_000 });
    await settle(page);
    await shot(page, "game");

    await nav(page, "back");
    await page.locator('[data-tab="systems"]').first().click();
    await settle(page);
    await shot(page, "systems");

    await page.locator('.top [data-act="settings"]').click();
    await page.locator('.set-sec[data-sec="theme"]').click();
    // The section reads its context (themes…) in one go: wait for the theme's name.
    await page
      .locator('.set-panel .set-item[data-item="theme"] small')
      .first()
      .filter({ hasText: /^Salon$/ })
      .waitFor({ timeout: 60_000 });
    await settle(page);
    await shot(page, "settings");
  } finally {
    await painter.close().catch(() => {});
    if (r) await stop(r);
    rmSync(root, { recursive: true, force: true });
  }
});
