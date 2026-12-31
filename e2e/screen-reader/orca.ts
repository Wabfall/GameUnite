// Orca, the screen reader of Linux, run for real beside GameUnite in its real window: what it says is
// read in its debug file, and keys are pressed on the window in front, as a keyboard does.
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { EXE } from "../app";
import type { Fixture } from "../fixture";

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const xdotool = (...args: string[]) => execFileSync("xdotool", args, { encoding: "utf8" }).trim();

/** The words of the `SPEECH OUTPUT: 'ActRaiser button.' {…}` lines, in order; not the names of the keys. */
export function spoken(log: string, key = ""): string[] {
  return [...log.matchAll(/SPEECH OUTPUT: '(.*?)'(?: |$)/gm)]
    .map((m) => m[1].trim())
    .filter((s) => s && s.toLowerCase() !== key.toLowerCase());
}

/** Orca writes its debug file by blocks: a sentence could stay in its memory until the next key. This
 * starts it with each line written at once. */
const LINE_BY_LINE = `
import builtins, sys
whole = builtins.open
builtins.open = lambda f, mode="r", buffering=-1, *a, **k: whole(f, mode, 1 if mode == "w" else buffering, *a, **k)
sys.argv = ["orca", *sys.argv[1:]]
exec(compile(whole("/usr/bin/orca").read(), "/usr/bin/orca", "exec"))
`;

export class Orca {
  private readonly orca: ChildProcess;
  private readonly app: ChildProcess;
  private readonly file: string;
  private read = 0;

  /** Orca first, then GameUnite on this library: its page is described only to a reader that is there. */
  constructor(fx: Fixture, env: Record<string, string>) {
    this.file = join(fx.root, "orca.log");
    this.orca = spawn("/usr/bin/python3", ["-c", LINE_BY_LINE, "--replace", `--debug-file=${this.file}`], {
      stdio: "ignore",
    });
    this.app = spawn(EXE, [], {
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
    return existsSync(this.file) ? readFileSync(this.file, "utf8") : "";
  }

  /** Waits for the window, and puts it in front. */
  async front(): Promise<void> {
    for (let i = 0; i < 60; i++) {
      try {
        const window = xdotool("search", "--onlyvisible", "--name", "^GameUnite$").split("\n").at(-1);
        if (window) return void xdotool("windowactivate", "--sync", window);
      } catch {
        // Not there yet: xdotool ends with an error.
      }
      await sleep(500);
    }
    throw new Error("GameUnite showed no window");
  }

  /** Presses a key (its X name), and gives what is said in the next moments. */
  async press(key: string): Promise<string> {
    this.read = this.log().length;
    xdotool("key", key);
    return this.heard(key);
  }

  /** What was said since the last key: waits for a first word, then for a moment of silence. */
  async heard(key = ""): Promise<string> {
    let last = "";
    let still = 0;
    for (let i = 0; i < 60 && still < 5; i++) {
      await sleep(200);
      const now = spoken(this.log().slice(this.read), key).join(" | ");
      still = now && now === last ? still + 1 : 0;
      last = now;
    }
    return last;
  }

  /** What was said since the start, once it has `words`. */
  async opening(words: RegExp): Promise<string> {
    for (let i = 0; i < 80; i++) {
      const all = spoken(this.log()).join(" | ");
      if (words.test(all)) return all;
      await sleep(500);
    }
    return spoken(this.log()).join(" | ");
  }

  stop(): void {
    this.app.kill();
    this.orca.kill();
  }
}
