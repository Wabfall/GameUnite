// NVDA, the free screen reader of Windows, run for real beside GameUnite: what it says is read in its
// log ("input/output" level), and keys are pressed as a keyboard does, on the window in front.
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** The folder of a portable copy: `nvda_<version>.exe --create-portable-silent --portable-path=<it>`. */
export const NVDA_DIR = process.env.GU_NVDA ?? "";

const KEYS = { right: 0x27, left: 0x25, down: 0x28, up: 0x26, enter: 0x0d, escape: 0x1b, tab: 0x09, f: 0x46 } as const;
export type Key = keyof typeof KEYS;

/** Runs one line of PowerShell after the other, as they come. */
const SHELL = `Add-Type -Namespace Gu -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
'@
while ($null -ne ($line = [Console]::In.ReadLine())) { Invoke-Expression $line }
`;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** The words of the log's `Speaking [LangChangeCommand ('en'), 'ActRaiser', 'button']` lines, in order. */
export function spoken(log: string): string[] {
  return [...log.matchAll(/^Speaking \[(.*)\]\s*$/gm)]
    .map(([, items]) =>
      [...items.replace(/\w+Command \([^)]*\)/g, "").matchAll(/'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"/g)]
        .map((m) => (m[1] ?? m[2]).replace(/\\(.)/g, "$1"))
        .join(" ")
        .trim(),
    )
    .filter(Boolean);
}

export class Nvda {
  private constructor(
    private readonly child: ChildProcess,
    private readonly shell: ChildProcess,
    private readonly logFile: string,
  ) {}

  private read = 0;

  static async start(): Promise<Nvda> {
    const dir = mkdtempSync(join(tmpdir(), "gu-nvda-"));
    const config = join(dir, "config");
    mkdirSync(config, { recursive: true });
    // No voice: a CI runner has no sound card, and what is said is in the log.
    writeFileSync(
      join(config, "nvda.ini"),
      [
        "[general]\nshowWelcomeDialogAtStartup = False\nlanguage = en\nplayStartAndExitSounds = False",
        "[speech]\nsynth = silence",
        "[update]\nautoCheck = False\naskedAllowUsageStats = True\nallowUsageStats = False",
      ].join("\n"),
    );
    const logFile = join(dir, "nvda.log");
    const child = spawn(
      join(NVDA_DIR, "nvda.exe"),
      ["--minimal", "--disable-addons", `--log-file=${logFile}`, "--log-level=12", `--config-path=${config}`],
      { stdio: "ignore" },
    );
    writeFileSync(join(dir, "keys.ps1"), SHELL);
    const shell = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(dir, "keys.ps1")], {
      stdio: ["pipe", "inherit", "inherit"],
    });
    const nvda = new Nvda(child, shell, logFile);
    for (let i = 0; i < 120 && !/NVDA initialized/.test(nvda.log()); i++) {
      if (child.exitCode !== null) throw new Error(`NVDA stopped with code ${child.exitCode}\n${nvda.log()}`);
      await sleep(500);
    }
    if (!/NVDA initialized/.test(nvda.log())) throw new Error(`NVDA did not start\n${nvda.log().slice(-4000)}`);
    return nvda;
  }

  log(): string {
    return existsSync(this.logFile) ? readFileSync(this.logFile, "utf8").replace(/\r/g, "") : "";
  }

  /** Puts GameUnite's window in front. Alt down first: Windows refuses it to a program without input. */
  async front(pid: number): Promise<void> {
    this.shell.stdin!.write(
      `[Gu.Win]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [void][Gu.Win]::SetForegroundWindow((Get-Process -Id ${pid}).MainWindowHandle); [Gu.Win]::keybd_event(0x12,0,2,[UIntPtr]::Zero); "in front: $((Get-Process | Where-Object MainWindowHandle -eq ([Gu.Win]::GetForegroundWindow())).ProcessName)"\n`,
    );
    await sleep(2500);
  }

  /** Forgets what was said so far. */
  skip(): void {
    this.read = this.log().length;
  }

  /** Presses a key, and gives what is said in the next moments. */
  async press(key: Key): Promise<string> {
    this.skip();
    const k = KEYS[key];
    // The arrows are "extended" keys (flag 1): without it they are those of the numeric pad.
    const ext = k >= 0x25 && k <= 0x28 ? 1 : 0;
    this.shell.stdin!.write(
      `[Gu.Win]::keybd_event(${k},0,${ext},[UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Gu.Win]::keybd_event(${k},0,${ext | 2},[UIntPtr]::Zero)\n`,
    );
    return this.heard();
  }

  /** What was said since the last key: waits for a first word, then for a moment of silence. */
  async heard(): Promise<string> {
    let last = "";
    let still = 0;
    for (let i = 0; i < 60 && still < 5; i++) {
      await sleep(200);
      const now = spoken(this.log().slice(this.read)).join(" | ");
      still = now && now === last ? still + 1 : 0;
      last = now;
    }
    return last;
  }

  stop(): void {
    this.child.kill();
    this.shell.kill();
  }
}
