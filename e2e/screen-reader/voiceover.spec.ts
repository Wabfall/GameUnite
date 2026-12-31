// GameUnite heard through VoiceOver, the screen reader of the Mac, in its real window (`npm run
// screen-reader` with GU_VOICEOVER: the path of the program to run). It takes the keyboard and turns
// VoiceOver on: for a machine of its own, as the `voiceover` job of install.yml has one.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import { makeFixture } from "../fixture";
import { VoiceOver } from "./voiceover";

const exe = process.env.GU_VOICEOVER ?? "";
test.skip(process.platform !== "darwin" || !exe, "VoiceOver runs on a Mac, when GU_VOICEOVER is set");

let reader: VoiceOver;
let root = "";

function open(first: boolean): VoiceOver {
  root = mkdtempSync(join(tmpdir(), "gu-vo-"));
  // In a window: full screen is a space of its own, and a key is lost while macOS slides to it.
  const fx = makeFixture(root, { interface: { startFullscreen: false } });
  mkdirSync(join(root, "home"));
  if (!first) return new VoiceOver(exe, fx, {});
  writeFileSync(join(fx.data, "setup.json"), JSON.stringify({ steps: {}, answers: {} }));
  return new VoiceOver(exe, fx, { GAMEUNITE_HOME: join(root, "home") });
}

/** What is heard matches, and is said in the run's own log too. */
async function hears(what: string, words: RegExp, said: Promise<string>): Promise<void> {
  const text = await said;
  console.log(`  ${what}: ${text}`);
  expect(text).toMatch(words);
}

test.afterEach(async ({}, info) => {
  await info.attach("voiceover.log", { body: reader.log(), contentType: "text/plain" });
  reader.stop();
  rmSync(root, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
});

test("a game is found and opened by ear", async () => {
  reader = open(false);
  await reader.front();
  const act = /ActRaiser.*Super Nintendo/;
  const metroid = /Super Metroid.*Super Nintendo/;
  await hears("start", act, reader.heard(act, 40_000));
  await hears("→", metroid, reader.press("Right", metroid));
  await hears("←", act, reader.press("Left", act));
  await hears("Enter", /Jouer/, reader.press("Return", /Jouer/));
  await hears("Esc", act, reader.press("Escape", act));
});

test("the setup is read from its first screen", async () => {
  reader = open(true);
  await reader.front();
  await hears("setup", /C'est parti/, reader.heard(/C'est parti/, 40_000));
  await hears("↑", /Langue|Français/, reader.press("Up", /Langue|Français/));
  await reader.press("Down", /C'est parti/);
  await hears("Enter", /Comment tu joues/, reader.press("Return", /Comment tu joues/));
});
