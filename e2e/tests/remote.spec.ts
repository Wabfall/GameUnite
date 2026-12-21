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
