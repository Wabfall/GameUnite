// GameUnite heard through a real screen reader, NVDA, in its real window on Windows (`npm run
// screen-reader`, with GU_NVDA: the folder of a portable NVDA). The other tests read what the
// interface tells the browser; this one, what a blind player hears.
import { expect, test } from "../app";
import { Nvda, NVDA_DIR } from "./nvda";

test.skip(process.platform !== "win32" || !NVDA_DIR, "NVDA runs on Windows, from the folder GU_NVDA");

let nvda: Nvda;
const said: string[] = [];

/** What was said, kept for the run's summary. */
async function hear(what: string, words: Promise<string>): Promise<string> {
  const text = await words;
  said.push(`${what}: ${text}`);
  console.log(`  ${what}: ${text}`);
  return text;
}

test.beforeAll(async () => {
  nvda = await Nvda.start();
});

test.afterAll(async ({}, info) => {
  await info.attach("nvda.log", { body: nvda.log(), contentType: "text/plain" });
  nvda.stop();
});

test("a game is found, opened and made a favourite by ear", async ({ gu }) => {
  await gu.expectFocusName("ActRaiser");
  await nvda.front(gu.child.pid!);
  expect(await hear("→", nvda.press("right"))).toMatch(/Super Metroid.*Super Nintendo/);
  expect(await hear("←", nvda.press("left"))).toMatch(/ActRaiser.*Super Nintendo/);
  expect(await hear("↓", nvda.press("down"))).not.toBe("");
  expect(await hear("↑", nvda.press("up"))).toMatch(/ActRaiser/);
  expect(await hear("Enter", nvda.press("enter"))).toMatch(/Jouer/);
  // A message that shows for a moment is said too.
  expect(await hear("F", nvda.press("f"))).toMatch(/favoris/i);
  expect(await hear("Esc", nvda.press("escape"))).toMatch(/ActRaiser/);
});

test("the settings say their name and their state", async ({ gu }) => {
  await gu.expectFocusName("ActRaiser");
  await nvda.front(gu.child.pid!);
  await gu.page.locator('.top [data-act="settings"]').click();
  await gu.page.locator('.set-nav [data-sec="startup"]').click();
  const line = gu.view.getByRole("switch").first();
  const name = (await line.getAttribute("data-name")) ?? (await line.innerText()).split("\n")[0];
  nvda.skip();
  await line.focus();
  expect(await hear("switch", nvda.heard())).toContain(name.trim());
  const on = (await line.getAttribute("aria-checked")) === "true";
  // Said again with its new state, whatever the words of NVDA for it.
  expect(await hear("Enter", nvda.press("enter"))).toMatch(on ? /\boff\b/ : /\bon\b/);
});

test.describe("the first start", () => {
  test.use({ fresh: true });
  test("the setup is read from its first screen", async ({ gu }) => {
    await nvda.front(gu.child.pid!);
    // Said as the window opened, before the test had its turn.
    expect(await hear("setup", nvda.heard())).toMatch(/Bienvenue dans GameUnite.*C'est parti/);
    // "button Français" here: NVDA reads GameUnite as a web page, and the arrows are its own
    // (`screen_reader_runs`, src-tauri/src/lib.rs).
    expect(await hear("↑", nvda.press("up"))).toMatch(/Langue/);
    await nvda.press("down");
    // The selection stays on the same button: the new screen is said all the same.
    expect(await hear("Enter", nvda.press("enter"))).toMatch(/Comment tu joues/);
  });
});
