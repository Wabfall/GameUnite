import { request } from "node:https";
import { expect, test } from "../app";

/** Free port of this worker for the host's HTTPS server (the bridge uses 9400 + 20 × index). */
const HOST_PORT = 47900 + Number(process.env.TEST_PARALLEL_INDEX ?? 0);

/** What a client does first: asks the host to show a code. Self-signed certificate: a real client pins
 * it, here it does not matter. */
function pairStart(name: string): Promise<number> {
  return new Promise((resolve, reject) => {
    const body = JSON.stringify({ name });
    const req = request(
      {
        host: "127.0.0.1",
        port: HOST_PORT,
        path: "/v1/pair/start",
        method: "POST",
        rejectUnauthorized: false,
        headers: { "content-type": "application/json", "content-length": Buffer.byteLength(body) },
      },
      (res) => {
        res.resume();
        resolve(res.statusCode ?? 0);
      },
    );
    req.on("error", reject);
    req.end(body);
  });
}

test.describe("remote play host", () => {
  test.use({ settings: { remote: { hostEnabled: true, port: HOST_PORT } } });

  test("a pairing request shows its code on the host", async ({ gu }) => {
    await expect.poll(() => pairStart("Mac de test").catch(() => 0), { timeout: 20_000 }).toBe(202);
    const dialog = gu.page.locator(".remote-code");
    await expect(dialog).toBeVisible();
    await expect(dialog).toContainText("Mac de test");
    await expect(dialog.locator("strong")).toHaveText(/^\d{3} \d{3}$/);
  });

  test("a code made before the interface listened is still shown", async ({ gu }) => {
    await expect.poll(() => pairStart("Mac de test").catch(() => 0), { timeout: 20_000 }).toBe(202);
    const code = gu.page.locator(".remote-code strong");
    const before = await code.textContent();
    // A page that loads after the request: the event is gone, only the core still has the code.
    await gu.page.reload();
    await expect(code).toHaveText(before ?? "", { timeout: 20_000 });
  });
});

/** The host is not needed: the screen shows what the core says of the launch. */
test("a streamed game has the whole screen until it ends, then the menus come back", async ({ gu }) => {
  await gu.nav("accept");
  const page = gu.page.locator("[data-gpage]");
  await expect(page).toBeVisible();
  const id = Number(await page.getAttribute("data-g"));
  const name = (await page.getAttribute("data-name")) ?? "";
  const step = (state: Record<string, unknown>) =>
    gu.emit("remote_launch_step", { id, name, host: "PC du salon", state });
  const shot = async (n: string) =>
    test.info().attach(n, { body: await gu.page.screenshot(), contentType: "image/png" });

  await step({ step: "connecting" });
  await gu.emit("game_started", { id, name, emulator: "Moonlight", background: false, messages: [] });
  const screen = gu.page.locator(".game-screen");
  await expect(screen).toContainText("PC du salon");
  await expect(screen.locator("li.now .mark")).toHaveCSS("animation-play-state", "running");
  await expect
    .poll(() => screen.locator(".art img").evaluate((i) => (i as HTMLImageElement).naturalWidth))
    .toBeGreaterThan(0);
  await shot("launching");

  // Moonlight is open, then the game runs: still one screen, and the menus do not move.
  await step({ step: "streaming" });
  await expect(screen.locator("li.now")).toContainText("Ouverture du flux");
  await step({ step: "playing" });
  await expect(screen).toContainText("Partie en cours");
  await gu.nav("back", "tab_next", "menu", "down");
  await gu.page.keyboard.press("Escape");
  await gu.page.keyboard.press("z");
  await expect(page).toHaveAttribute("data-name", name);
  await expect(gu.modal).toHaveCount(0);
  await expect(gu.page.locator("#views")).toHaveAttribute("inert", "");
  await shot("playing");

  // Back from Moonlight: nothing of the launch stays over the menus.
  await step({ step: "ended", played_s: 12 });
  await expect(screen).toHaveCount(0);
  await expect(gu.page.locator("#views")).not.toHaveAttribute("inert");
  await expect(gu.page.locator("body")).not.toHaveClass(/ingame/);
  await gu.nav("back");
  await expect(page).toHaveCount(0);
});

for (const step of ["cancelled", "failed"]) {
  test(`a launch that ends "${step}" gives the menus back`, async ({ gu }) => {
    const state = (s: Record<string, unknown>) =>
      gu.emit("remote_launch_step", { id: 1, name: "Zelda", host: "PC", state: s });
    await state({ step: "connecting" });
    await expect(gu.page.locator(".game-screen")).toBeVisible();
    await state({ step, reason: "", fix: "" });
    await expect(gu.page.locator(".game-screen")).toHaveCount(0);
  });
}
