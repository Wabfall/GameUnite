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

  private get mine(): string {
    return `first process whose unix id is ${this.app.pid}`;
  }

  /** Puts the window in front, unless it is: an alert of macOS takes its place at any time. */
  private raise(): void {
    const inFront = osascript(`tell application "System Events" to get frontmost of (${this.mine})`);
    if (inFront !== "true") osascript(`tell application "System Events" to set frontmost of (${this.mine}) to true`);
  }

  /** Waits for the window, and puts it in front. */
  async front(): Promise<void> {
    for (let i = 0; i < 60; i++) {
      try {
        if (osascript(`tell application "System Events" to count windows of (${this.mine})`) !== "0")
          return this.raise();
      } catch {
        // Not there yet: osascript ends with an error.
      }
      await sleep(500);
    }
    throw new Error("GameUnite showed no window");
  }

  /** What is said until `words` are, for `ms` at most. */
  async heard(words: RegExp, ms = 15_000): Promise<string> {
    const from = this.all.length;
    const end = Date.now() + ms;
    let last = this.said();
    while (!words.test(last) && Date.now() < end) {
      await sleep(300);
      this.raise();
      last = this.said();
    }
    return words.test(last) ? last : this.all.slice(from).join(" | ") || last;
  }

  /** What is said of the window as it opens. VoiceOver may be reading an alert of macOS, or already be
   * at its next sentence: leaving the window and coming back makes it read where it is again. */
  async opening(words: RegExp): Promise<string> {
    const all: string[] = [];
    for (let i = 0; i < 6; i++) {
      const text = await this.heard(words, 8_000);
      if (words.test(text)) return text;
      all.push(text);
      osascript('tell application "Finder" to activate');
      await sleep(1000);
    }
    return all.join(" | ");
  }

  /** Presses a key, lets VoiceOver begin, then waits for `words`. */
  async press(key: keyof typeof KEYS, words: RegExp): Promise<string> {
    this.raise();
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
