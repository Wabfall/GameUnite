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

/** The host is not needed: the card shows what the core says of the launch. */
test("the launch card shows the game's picture and a spinner that turns", async ({ gu }) => {
  await gu.nav("accept");
  const page = gu.page.locator("[data-gpage]");
  const id = Number(await page.getAttribute("data-g"));
  const name = (await page.getAttribute("data-name")) ?? "";
  await gu.emit("game_started", { id, name, emulator: "Moonlight", background: false, messages: [] });
  await gu.emit("remote_launch_step", { id, name, host: "PC du salon", state: { step: "connecting" } });
  const card = gu.page.locator(".remote-launch");
  await expect(card).toContainText("PC du salon");
  // The interface is still during a game, the card is not.
  await expect(gu.page.locator("body")).toHaveClass(/ingame/);
  await expect(card.locator("li.now .mark")).toHaveCSS("animation-play-state", "running");
  await expect
    .poll(() => card.locator(".art img").evaluate((i) => (i as HTMLImageElement).naturalWidth))
    .toBeGreaterThan(0);
  await test.info().attach("card", { body: await gu.page.screenshot(), contentType: "image/png" });
  await gu.emit("remote_launch_step", { id, name, host: "PC du salon", state: { step: "streaming" } });
  await expect(card).toHaveCount(0);
});
