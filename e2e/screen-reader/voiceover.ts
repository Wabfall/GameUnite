// VoiceOver, the screen reader of the Mac, run for real beside GameUnite in its real window: it is
// asked for its last sentence, and keys are pressed on the window in front, as a keyboard does.
// Its settings (AppleScript allowed) are set by `@guidepup/setup`, on a machine made for the test.
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { join } from "node:path";
import type { Fixture } from "../fixture";

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const osascript = (script: string) =>
  execFileSync("osascript", ["-e", script], { encoding: "utf8", timeout: 10_000 }).trim();

/** The codes of the keys, as macOS numbers them. */
const KEYS = { Left: 123, Right: 124, Down: 125, Up: 126, Return: 36, Escape: 53 };

const STARTER = "/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter";

export class VoiceOver {
  private readonly app: ChildProcess;
  private readonly all: string[] = [];

  /** VoiceOver first, then GameUnite on this library. */
  constructor(exe: string, fx: Fixture, env: Record<string, string>) {
    execFileSync(STARTER);
    this.app = spawn(exe, [], {
      env: {
        ...process.env,
        HOME: join(fx.root, "home"),
        GAMEUNITE_DATA_DIR: fx.data,
        GAMEUNITE_STEAM_DIR: join(fx.data, "steam"),
        GU_TEST_NO_PADS: "1",
        GU_TEST_NO_OPEN: "1",
        ...env,
      },
      stdio: "ignore",
    });
  }

  log(): string {
    return this.all.join("\n");
  }

  /** The last sentence; nothing while VoiceOver starts, or is busy. */
  private said(): string {
    try {
      const text = osascript('tell application "VoiceOver" to get content of last phrase');
      if (text && text !== this.all.at(-1)) this.all.push(text);
      return text;
    } catch {
      return "";
    }
  }

  /** Waits for the window, and puts it in front. */
  async front(): Promise<void> {
    for (let i = 0; i < 60; i++) {
      try {
        const mine = `first process whose unix id is ${this.app.pid}`;
        if (osascript(`tell application "System Events" to count windows of (${mine})`) !== "0")
          return void osascript(`tell application "System Events" to set frontmost of (${mine}) to true`);
      } catch {
        // Not there yet: osascript ends with an error.
      }
      await sleep(500);
    }
    throw new Error("GameUnite showed no window");
  }

  /** What is said until `words` are, for ten seconds at most. */
  async heard(words: RegExp, ms = 10_000): Promise<string> {
    const from = this.all.length;
    const end = Date.now() + ms;
    let last = this.said();
    while (!words.test(last) && Date.now() < end) {
      await sleep(300);
      last = this.said();
    }
    return words.test(last) ? last : this.all.slice(from).join(" | ") || last;
  }

  /** Presses a key, lets VoiceOver begin, then waits for `words`. */
  async press(key: keyof typeof KEYS, words: RegExp): Promise<string> {
    osascript(`tell application "System Events" to key code ${KEYS[key]}`);
    await sleep(500);
    return this.heard(words);
  }

  stop(): void {
    this.app.kill();
    try {
      execFileSync("killall", ["VoiceOver"]);
    } catch {
      // Already gone.
    }
  }
}
