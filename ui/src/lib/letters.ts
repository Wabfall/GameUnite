/** First letter without accent, `#` for anything else. */
export function letterOf(name: string): string {
  const c = name
    .trim()
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .charAt(0)
    .toUpperCase();
  return c >= "A" && c <= "Z" ? c : "#";
}

export type Mark = { letter: string; index: number };

/** First index of each letter, in list order (the list is sorted by name). */
export function letterMarks(names: string[]): Mark[] {
  const out: Mark[] = [];
  names.forEach((n, index) => {
    const letter = letterOf(n);
    if (!out.some((m) => m.letter === letter)) out.push({ letter, index });
  });
  return out;
}

/** The letter the game at `index` is under. */
export function markAt(marks: Mark[], index: number): Mark | null {
  let cur: Mark | null = null;
  for (const m of marks) {
    if (m.index > index) break;
    cur = m;
  }
  return cur;
}

/** First index of the previous or next letter; null at the ends. */
export function jumpFrom(marks: Mark[], index: number, dir: -1 | 1): number | null {
  const cur = markAt(marks, index);
  const i = cur ? marks.indexOf(cur) : -1;
  const next = marks[i + dir];
  return next ? next.index : null;
}

const ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZ".split("");

/** The letters of a phone's ruler: the alphabet, after `#` when some games start with no letter. */
export function rulerLetters(marks: Mark[]): string[] {
  return marks.some((m) => m.letter === "#") ? ["#", ...ALPHABET] : ALPHABET;
}

/** The mark for a place on the ruler (0 at its top, 1 at its bottom): its letter, else the next
 * one that has games, else the last. */
export function letterAt(marks: Mark[], letters: string[], ratio: number): Mark | null {
  const i = Math.max(0, Math.min(letters.length - 1, Math.floor(ratio * letters.length)));
  for (const l of letters.slice(i)) {
    const m = marks.find((x) => x.letter === l);
    if (m) return m;
  }
  return marks.at(-1) ?? null;
}
