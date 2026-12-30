import { spawn } from "node:child_process";
import { once } from "node:events";
import { request } from "node:https";
import { createServer, type Server } from "node:net";
import { BRIDGE, bridgeEnv, EXE, expect, test } from "../app";

/** Free port of this worker for the host's HTTPS server (the bridge uses 9400 + 20 × index). Under 32768:
 * Linux gives the ports above to outgoing connections, and keeps each a minute after its end. */
const HOST_PORT = 27900 + Number(process.env.TEST_PARALLEL_INDEX ?? 0);

const TAKEN_PORT = HOST_PORT + 50;

/** What a client does first: asks the host to show a code. Self-signed certificate: a real client pins
 * it, here it does not matter. */
function pairStart(name: string, port = HOST_PORT): Promise<number> {
  return new Promise((resolve, reject) => {
    const body = JSON.stringify({ name });
    const req = request(
      {
        host: "127.0.0.1",
        port,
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

test.describe("remote play host, its port taken when GameUnite starts", () => {
  let other: Server;
  test.beforeAll(async () => {
    other = createServer((socket) => socket.destroy()).listen(TAKEN_PORT, "0.0.0.0");
    await once(other, "listening");
  });
  test.afterAll(() => void other.close());
  test.use({ settings: { remote: { hostEnabled: true, port: TAKEN_PORT } } });

  test("the other devices find it once the port is free", async ({ gu }) => {
    await expect(gu.view).toBeVisible();
    const answers = () => pairStart("Mac de test", TAKEN_PORT).catch(() => 0);
    expect(await answers()).toBe(0);
    other.close();
    await expect.poll(answers, { timeout: 30_000 }).toBe(202);
  });
});

/** Apollo starts `--stream-session` in a group of programs and ends the group with the stream. On
 * Windows the group is a job: `stream_session.rs` tests it. */
test.describe("a stream on a PC where GameUnite is closed", () => {
  test.skip(!BRIDGE, "process groups");
  test.use({ settings: { remote: { hostEnabled: true, port: HOST_PORT } } });

  test("opens GameUnite, which stays when the stream ends", async ({ gu }) => {
    const answers = () => pairStart("Mac de test").catch(() => 0);
    await expect.poll(answers, { timeout: 20_000 }).toBeGreaterThan(0);
    gu.quitting = true;
    const gone = once(gu.child, "exit");
    gu.child.kill("SIGKILL");
    await gone;
    expect(await answers()).toBe(0);

    const port = 9700 + Number(process.env.TEST_PARALLEL_INDEX ?? 0);
    const stream = spawn(EXE, ["--stream-session"], {
      env: bridgeEnv(gu.fx, port),
      detached: true,
      stdio: "ignore",
    });
    let opened = 0;
    try {
      await expect.poll(answers, { timeout: 30_000 }).toBeGreaterThan(0);
      expect(stream.exitCode, "the stream shows the interface until it is left").toBeNull();
      opened = Number(await (await fetch(`http://127.0.0.1:${port}/__e2e/ping`)).text());
      expect(opened).not.toBe(stream.pid);

      const ended = once(stream, "exit");
      process.kill(-stream.pid!, "SIGKILL");
      await ended;
      await gu.page.waitForTimeout(1_000);
      expect(await answers(), "GameUnite still answers the other devices").toBeGreaterThan(0);
    } finally {
      if (stream.exitCode === null && stream.signalCode === null) process.kill(-stream.pid!, "SIGKILL");
      if (opened) process.kill(opened, "SIGKILL");
    }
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
    .poll(() => screen.locator("img.back").evaluate((i) => (i as HTMLImageElement).naturalWidth))
    .toBeGreaterThan(0);
  await shot("launching");

  // Moonlight is open, then the game runs: still one screen, and the menus do not move.
  await step({ step: "streaming" });
  await expect(screen.locator("li.now")).toContainText("Ouverture de l'image");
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

test("a PC being woken is not said to be connected", async ({ gu }) => {
  const state = (s: Record<string, unknown>) =>
    gu.emit("remote_launch_step", { id: 1, name: "Zelda", host: "PC", state: s });
  const steps = gu.page.locator(".game-screen li");
  await state({ step: "connecting" });
  await expect(steps).toHaveText(["Connexion à PC", "Lancement du jeu", "Ouverture de l'image"]);
  await expect(steps.nth(0)).toHaveClass(/now/);
  await state({ step: "waking" });
  await expect(steps).toHaveText(["Réveil de PC", "Connexion à PC", "Lancement du jeu", "Ouverture de l'image"]);
  await expect(steps.nth(0)).toHaveClass(/now/);
  await expect(gu.page.locator(".game-screen li.done")).toHaveCount(0);
  await state({ step: "connecting" });
  await expect(steps.nth(0)).toHaveClass(/done/);
  await expect(steps.nth(1)).toHaveClass(/now/);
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
