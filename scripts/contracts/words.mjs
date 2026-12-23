// The words written in a program: every run of printable characters, in one byte per character
// (C, C++, Rust) or two (Windows, C#, Qt), as `strings` does.

const FEWEST = 3;

function runs(bytes, step, start, into) {
  const keep = (from, to) => {
    if ((to - from) / step >= FEWEST) into.add(bytes.toString(step === 1 ? "latin1" : "utf16le", from, to));
  };
  let from = -1;
  let i = start;
  for (; i + step <= bytes.length; i += step) {
    const printable = bytes[i] >= 0x20 && bytes[i] < 0x7f && (step === 1 || bytes[i + 1] === 0);
    if (printable) {
      if (from < 0) from = i;
    } else if (from >= 0) {
      keep(from, i);
      from = -1;
    }
  }
  if (from >= 0) keep(from, i);
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

export class Words {
  #all = new Set();
  #text = null;

  add(bytes) {
    runs(bytes, 1, 0, this.#all);
    runs(bytes, 2, 0, this.#all);
    runs(bytes, 2, 1, this.#all);
    this.#text = null;
  }

  /** A word of its own, or, when it is long enough to be no accident, a part of one. */
  #has(name) {
    if (this.#all.has(name)) return true;
    if (name.length < 8) return false;
    this.#text ??= [...this.#all].join("\n");
    return this.#text.includes(name);
  }

  /**
   * Is this name in the program? Programs put some names together only when they run:
   * - `a|b`: one of them is enough;
   * - `player_*_button_a`: the number is filled in, so `player_%d_button_a` or the two pieces;
   * - `Main Stick/Up` (Dolphin): the group, then the control;
   * - `--fullscreen`: the options are often declared without their dashes;
   * - `input_rewind_btn` (RetroArch): the action, then what it is on;
   * - `Hotkeys.ini`: the name, then the extension.
   */
  has(name) {
    if (name.includes("|")) return name.split("|").some((n) => this.has(n));
    if (name.includes("*")) {
      const pieces = name.split("*");
      this.#text ??= [...this.#all].join("\n");
      if (new RegExp(pieces.map(escape).join("[^\\n]{1,8}")).test(this.#text)) return true;
      return pieces.filter((p) => p.length >= FEWEST).every((p) => this.#has(p));
    }
    if (this.#has(name)) return true;
    const bind = name.match(/^input_(\w+)_(btn|axis)$/);
    if (bind) return this.#has(bind[1]);
    if (name.startsWith("-")) return this.#has(name.replace(/^-+/, ""));
    if (/\.\w+$/.test(name)) return this.#has(name.replace(/\.\w+$/, ""));
    if (name.includes("/"))
      return name
        .split("/")
        .filter((p) => p.length >= FEWEST)
        .every((p) => this.#has(p));
    return false;
  }
}

/** Can this name be looked for at all? One or two letters are everywhere. */
export const readable = (name) =>
  name
    .replace(/^-+/, "")
    .split(/[|*/]/)
    .some((p) => p.length >= FEWEST);
