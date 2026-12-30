// GameUnite heard through Orca, the screen reader of Linux, in its real window (`npm run
// screen-reader` with GU_ORCA=1, in a desktop session with a window manager and a sound server).
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { makeFixture } from "../fixture";
import { Orca } from "./orca";

test.skip(process.platform !== "linux" || !process.env.GU_ORCA, "Orca runs on Linux, when GU_ORCA is set");

let orca: Orca;
let root = "";

function open(first: boolean): Orca {
  root = mkdtempSync(join(tmpdir(), "gu-orca-"));
  const fx = makeFixture(root);
  mkdirSync(join(root, "home"));
  if (!first) return new Orca(fx, {});
  writeFileSync(join(fx.data, "setup.json"), JSON.stringify({ steps: {}, answers: {} }));
  return new Orca(fx, { GAMEUNITE_HOME: join(root, "home") });
}

/** Said in the run's own log too: a summary of what a blind player hears. */
async function hear(what: string, words: Promise<string>): Promise<string> {
  const text = await words;
  console.log(`  ${what}: ${text}`);
  return text;
}

test.afterEach(async ({}, info) => {
  await info.attach("orca.log", { body: orca.log(), contentType: "text/plain" });
  orca.stop();
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
});

test("a game is found, opened and made a favourite by ear", async () => {
  orca = open(false);
  await orca.front();
  expect(await hear("start", orca.opening(/ActRaiser/))).toMatch(/ActRaiser.*Super Nintendo/);
  expect(await hear("→", orca.press("Right"))).toMatch(/Super Metroid.*Super Nintendo/);
  expect(await hear("←", orca.press("Left"))).toMatch(/ActRaiser.*Super Nintendo/);
  expect(await hear("↓", orca.press("Down"))).toMatch(/Tes favoris/);
  expect(await hear("↑", orca.press("Up"))).toMatch(/Continuer.*ActRaiser/);
  expect(await hear("Enter", orca.press("Return"))).toMatch(/Jouer/);
  // A message that shows for a moment is said too.
  expect(await hear("F", orca.press("f"))).toMatch(/favoris/i);
  expect(await hear("Esc", orca.press("Escape"))).toMatch(/ActRaiser/);
});

test("the setup is read from its first screen", async () => {
  orca = open(true);
  await orca.front();
  expect(await hear("setup", orca.opening(/C'est parti/))).toMatch(/Bienvenue dans GameUnite/);
  expect(await hear("↑", orca.press("Up"))).toMatch(/Langue|Français/);
  await orca.press("Down");
  expect(await hear("Enter", orca.press("Return"))).toMatch(/Comment tu joues/);
});
