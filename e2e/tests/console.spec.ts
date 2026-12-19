import { execFileSync } from "node:child_process";
import { BRIDGE, expect, test } from "../app";

/** Minimizes the main window of a process (it loses the foreground). */
function minimize(pid: number): void {
  const ps = `
Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);'
$h = (Get-Process -Id ${pid}).MainWindowHandle
[W.U]::ShowWindow($h, 6) | Out-Null`;
  execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", ps]);
}

const stageTime = (gu: { page: import("@playwright/test").Page }) =>
  gu.page.locator(".stage video").evaluate((v: HTMLVideoElement) => v.currentTime);

test.describe("video preview carried into the game page", () => {
  test.use({ videos: ["snes/ActRaiser (France)"], settings: { interface: { previewDelayMs: 800 } } });

  test("A on a game whose video is playing: the page opens without stopping or restarting the video", async ({
    gu,
  }) => {
    await expect(gu.focused).toHaveAttribute("data-name", "ActRaiser");
    await expect(gu.page.locator(".stage video.on")).toBeVisible({ timeout: 10_000 });
    await expect.poll(() => stageTime(gu), { timeout: 10_000 }).toBeGreaterThan(1.5);
    const before = await stageTime(gu);
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
    await expect(gu.page.locator("body")).toHaveClass(/\bhandoff\b/);
    await expect(gu.view.locator(".g-bg.through")).toHaveCount(1);
    // The home video goes on: its time keeps growing from where it was, and the page's own
    // video does not start.
    await gu.page.waitForTimeout(1500);
    const after = await stageTime(gu);
    expect(after).toBeGreaterThan(before + 1);
    expect(await gu.page.locator(".stage video").evaluate((v: HTMLVideoElement) => v.paused)).toBe(false);
    await expect(gu.view.locator(".g-bg video.on")).toHaveCount(0);
    // Back on the home: still the same video, still playing.
    await gu.nav("back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
    await gu.page.waitForTimeout(500);
    expect(await stageTime(gu)).toBeGreaterThan(after);
    await expect(gu.page.locator(".stage video.on")).toBeVisible();
  });

  test("A on a game whose video has not started: the page starts its own", async ({ gu }) => {
    await gu.nav("right", "left");
    await gu.nav("accept");
    await expect(gu.page.locator("[data-gpage]")).toHaveAttribute("data-name", "ActRaiser");
    await expect(gu.page.locator("body")).not.toHaveClass(/\bhandoff\b/);
    await expect(gu.view.locator(".g-bg video.on")).toBeVisible({ timeout: 10_000 });
  });
});

test.describe("sleep during a game", () => {
  // Minimizing the window and WebView2's suspension: Windows only (the bridge has no window).
  test.skip(BRIDGE, "WebView2 and Windows windows only");
  test("the UI sleeps during the game and wakes up at the end", async ({ gu }) => {
    await gu.play();
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    // The test game has no window: put GameUnite in the background, as a real game would.
    minimize(gu.child.pid!);
    await expect.poll(() => gu.log(), { timeout: 10_000 }).toContain("interface asleep while the game runs");
    await expect.poll(() => gu.log(), { timeout: 10_000 }).toContain("webview suspended");
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 25_000 });
    expect(gu.log()).toContain("interface awake");
    // The interface answers again.
    await gu.nav("back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
  });
});

test.describe("UI sounds", () => {
  test("on by default, configurable, and navigation goes on without sound", async ({ gu }) => {
    const s = await gu.invoke<{ interface: { uiSounds: boolean; uiSoundVolume: number } }>("settings_get");
    expect(s.interface).toMatchObject({ uiSounds: true, uiSoundVolume: 60 });
    await gu.invoke("settings_set", { path: "interface.uiSoundVolume", value: 101 }).then(
      () => {
        throw new Error("volume 101 accepted");
      },
      () => {},
    );
    await gu.invoke("settings_set", { path: "interface.uiSounds", value: false });
    await gu.nav("right", "left", "accept", "back");
    await expect(gu.page.locator("[data-gpage]")).toHaveCount(0);
  });
});

test.describe("quitting and closing the game", () => {
  test('B on the home screen: the tab bar, then "Quit GameUnite?" with Cancel first', async ({ gu }) => {
    await gu.nav("back");
    await expect(gu.focused).toHaveAttribute("data-tab", "home");
    await gu.nav("back");
    await expect(gu.modal).toContainText("Quitter GameUnite ?");
    await expect(gu.modal.locator(".fx.f")).toContainText("Annuler");
    await gu.nav("back");
    await expect(gu.modal).toHaveCount(0);
  });

  test("Quit in that dialog ends GameUnite", async ({ gu }) => {
    gu.quitting = true;
    const exited = new Promise<number | null>((r) =>
      gu.child.exitCode !== null ? r(gu.child.exitCode) : gu.child.once("exit", r),
    );
    await gu.nav("back", "back");
    await gu.pick("Quitter");
    expect(await Promise.race([exited, new Promise((r) => setTimeout(() => r("still running"), 8_000))])).toBe(0);
  });

  test.use({ settings: { launch: { killAfterS: 1 } } });

  test("closing the game (like the combo): forced kill after the delay, end of session", async ({ gu }) => {
    await gu.play();
    await expect(gu.toast).toContainText("Lancement de ActRaiser");
    await expect.poll(() => gu.invoke<boolean>("stop_game"), { timeout: 5_000 }).toBe(true);
    await expect(gu.page.locator(".session-end.on")).toContainText("Session terminée", { timeout: 10_000 });
    expect(gu.log()).toMatch(/game ended: ActRaiser after [0-3] s/);
    expect(await gu.invoke<boolean>("stop_game")).toBe(false);
  });
});
