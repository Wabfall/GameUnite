import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { BRIDGE, bridgeEnv, EXE, expect, Gu, start, stop, test, type Running } from "../app";
import { makeFixture } from "../fixture";

/** Two real GameUnite on this machine, a PC and the device that plays from it: found, paired, a game
 * played through the stream and the end of it. Only Moonlight and Apollo are not real: a script
 * stands for both, and starts on the PC what Apollo starts there. */
const WORKER = Number(process.env.TEST_PARALLEL_INDEX ?? 0);
const HOST_PORT = 28100 + WORKER;
const PC = "PC du salon";
const HOST = { hostEnabled: true, port: HOST_PORT, hostName: PC, sharedSystems: ["snes", "megadrive"] };

/** `moonlight pair` ends well after a moment; `moonlight stream` lasts as long as the PC's session. */
function fakeMoonlight(dir: string, host: Gu, port: number): string {
  const env = bridgeEnv(host.fx, port);
  const own = ["GAMEUNITE_DATA_DIR", "GAMEUNITE_STEAM_DIR", "GAMEUNITE_E2E_BRIDGE", "HOME"];
  const script = join(dir, "moonlight");
  writeFileSync(
    script,
    `#!/bin/sh
echo "$@" >> "${dir}/calls"
case "$1" in
  pair) sleep 2 ;;
  stream) exec env ${own.map((k) => `${k}="${env[k]}"`).join(" ")} "${EXE}" --stream-session ;;
esac
`,
  );
  chmodSync(script, 0o755);
  return script;
}

const item = (gu: Gu, id: string) => gu.view.locator(`.set-panel .set-item[data-item^="${id}"]`).first();

async function openSettings(gu: Gu, section: string): Promise<void> {
  await gu.nav("menu");
  await gu.pick("Réglages…");
  await gu.view.locator(`.set-sec[data-sec="${section}"]`).click();
}

/** The device asks, the PC shows its code, the device types it. */
async function pair(pc: Gu, device: Gu): Promise<void> {
  await openSettings(device, "remote");
  await item(device, "remoteAddress").click();
  await device.typeText(`127.0.0.1:${HOST_PORT}`);
  const code = await pc.page.locator(".remote-code strong").textContent({ timeout: 20_000 });
  await expect(device.page.locator(".text-modal")).toContainText("Code affiché sur");
  await device.typeText(code!.replace(/\D/g, ""));
}

test.describe("two devices", () => {
  test.skip(!BRIDGE, "two of them on one screen");
  test.use({ settings: { remote: HOST } });

  let dir = "";
  let running: Running | undefined;
  let device: Gu;

  test.beforeEach(async ({ gu }) => {
    dir = mkdtempSync(join(tmpdir(), "gu-e2e-device-"));
    const fx = makeFixture(dir, { remote: { prefer: "remote" } });
    running = await start(fx, 9900 + WORKER, {
      GU_TEST_SECRETS: "1",
      GU_TEST_MOONLIGHT: fakeMoonlight(dir, gu, 9950 + WORKER),
    });
    device = new Gu(running.page, fx, running.child);
    await expect(running.page.locator(".track > .row").first()).toBeVisible({ timeout: 20_000 });
    await device.listening();
  });

  test.afterEach(async ({ gu: _pc }, info) => {
    if (info.status !== info.expectedStatus && running) {
      await running.page.screenshot({ path: info.outputPath("device.png") }).catch(() => {});
      await info.attach("the device's log", { body: device.log() });
    }
    if (running) await stop(running);
    running = undefined;
    rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  });

  test("a device pairs with a PC, plays one of its games there, and the time counts on both", async ({ gu }) => {
    await pair(gu, device);
    // Nobody types Moonlight's own code here; the PC, whose streamer GameUnite did not install, asks.
    await expect(gu.modal).toContainText("Moonlight", { timeout: 20_000 });
    await expect(device.modal).toContainText("C'est prêt", { timeout: 20_000 });
    await expect(device.modal).toContainText(PC);
    await gu.closeModals();
    await device.closeModals();
    await expect(item(device, "remoteHost")).toContainText(PC);

    await device.tab("home");
    await device.focusGame("ActRaiser");
    await device.play();
    await expect(device.page.locator(".game-screen")).toContainText(PC, { timeout: 20_000 });
    // The PC runs it, and says so.
    await expect(gu.page.locator(".game-screen")).toContainText("ActRaiser", { timeout: 20_000 });
    await expect(device.page.locator(".game-screen")).toHaveCount(0, { timeout: 30_000 });
    await expect(gu.page.locator(".game-screen")).toHaveCount(0);

    const played = async (on: Gu) => {
      const id = Number(
        await on.page.locator('.row[data-k="continue"] .fx[data-name="ActRaiser"]').getAttribute("data-g"),
      );
      return (await on.invoke<{ summary: { playCount: number } }>("game", { id })).summary.playCount;
    };
    await expect.poll(() => played(gu)).toBe(4);
  });

  test("the PC busy with another game says which; a game is left from the device; a PC is forgotten", async ({
    gu,
  }) => {
    await pair(gu, device);
    await expect(device.modal).toContainText("C'est prêt", { timeout: 20_000 });
    await gu.closeModals();
    await device.closeModals();

    // The PC plays Super Metroid: the device is told, and does not cut it.
    const metroid = Number(await gu.page.locator('.fx[data-name="Super Metroid"]').first().getAttribute("data-g"));
    await gu.invoke("launch", { id: metroid, emulator: null });
    await device.tab("home");
    await device.focusGame("ActRaiser");
    await device.play();
    await expect(device.modal).toContainText("Super Metroid", { timeout: 20_000 });
    await expect(gu.page.locator(".game-screen")).toHaveCount(0, { timeout: 20_000 });
    await device.closeModals();

    // Left from the device, the game closes on the PC and does not wait for the next stream.
    await device.play();
    await expect(gu.page.locator(".game-screen")).toContainText("ActRaiser", { timeout: 20_000 });
    await expect(device.page.locator(".game-screen")).toContainText("Partie en cours", { timeout: 20_000 });
    await device.nav("accept");
    await device.modal.locator("button", { hasText: /^Fermer le jeu$/ }).click();
    await expect(device.page.locator(".game-screen")).toHaveCount(0, { timeout: 20_000 });
    await expect(gu.page.locator(".game-screen")).toHaveCount(0, { timeout: 20_000 });

    const [host] = await device.invoke<{ id: string }[]>("remote_hosts");
    await device.invoke("remote_forget", { id: host.id });
    expect(await device.invoke("remote_hosts")).toEqual([]);
    // Taken out of the PC's list, a device has to pair again.
    const [known] = await gu.invoke<{ id: string }[]>("remote_devices");
    await gu.invoke("remote_revoke", { id: known.id });
    expect(await gu.invoke("remote_devices")).toEqual([]);
  });

  test("a wrong code is refused", async ({ gu }) => {
    await openSettings(device, "remote");
    await item(device, "remoteAddress").click();
    await device.typeText(`127.0.0.1:${HOST_PORT}`);
    const code = (await gu.page.locator(".remote-code strong").textContent({ timeout: 20_000 }))!.replace(/\D/g, "");
    const wrong = code === "123456" ? "654321" : "123456";
    await device.typeText(wrong);
    await expect(device.toast).toBeVisible();
    await expect(device.page.locator(".text-modal")).toBeVisible();
    expect(await device.invoke("remote_hosts")).toEqual([]);
  });
});
