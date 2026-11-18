import { api } from "./api";
import type { BiosLine } from "./bindings/BiosLine";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";

/** What would stop a game before it starts, shown on its page instead of after a failed launch. */
export type Preflight = {
  /** The emulator that would run it is not on this computer (its label). */
  emulatorMissing: string | null;
  /** Required system files of its console are missing. */
  biosMissing: boolean;
};

export function preflight(systemId: string, choice: EmulatorChoice | null, bios: BiosLine[]): Preflight {
  let emulatorMissing: string | null = null;
  if (choice && choice.options.length) {
    const current = choice.options.find((o) => o.label === choice.current);
    if (current ? !current.available : !choice.options.some((o) => o.available)) {
      emulatorMissing = choice.current ?? choice.options[0].label;
    }
  }
  // A line without folder means the emulator itself is missing: that one is said above.
  const biosMissing = bios.some(
    (b) => b.system === systemId && b.required && b.folder !== null && b.state === "missing",
  );
  return { emulatorMissing, biosMissing };
}

/** System files are checked on disk: read once, kept a short while across game pages. */
let cache: { at: number; lines: Promise<BiosLine[]> } | null = null;
const KEEP_MS = 30_000;

export function biosLines(): Promise<BiosLine[]> {
  const now = Date.now();
  if (!cache || now - cache.at > KEEP_MS) cache = { at: now, lines: api.systemFiles().catch(() => []) };
  return cache.lines;
}
