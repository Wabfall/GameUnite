import { describe, expect, it } from "vitest";
import { jumpFrom, letterAt, letterMarks, letterOf, markAt, rulerLetters } from "./letters";

describe("letters", () => {
  it("first letter without accent, # otherwise", () => {
    expect(letterOf("Écho")).toBe("E");
    expect(letterOf(" zelda")).toBe("Z");
    expect(letterOf("1942")).toBe("#");
    expect(letterOf("¡Hola")).toBe("#");
  });

  const marks = letterMarks(["1942", "Aladdin", "Astérix", "Bomberman", "Écho", "Mario", "Metroid", "Zelda"]);

  it("marks the first game of each letter", () => {
    expect(marks).toEqual([
      { letter: "#", index: 0 },
      { letter: "A", index: 1 },
      { letter: "B", index: 3 },
      { letter: "E", index: 4 },
      { letter: "M", index: 5 },
      { letter: "Z", index: 7 },
    ]);
    expect(markAt(marks, 6)?.letter).toBe("M");
  });

  it("jumps to the previous and next letter", () => {
    expect(jumpFrom(marks, 2, 1)).toBe(3);
    expect(jumpFrom(marks, 6, -1)).toBe(4);
    expect(jumpFrom(marks, 7, 1)).toBeNull();
    expect(jumpFrom(marks, 0, -1)).toBeNull();
  });

  it("a phone's ruler has the whole alphabet, # only when needed", () => {
    expect(rulerLetters(marks).join("")).toBe("#ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    expect(rulerLetters(marks.slice(1))[0]).toBe("A");
  });

  it("a place on the ruler gives its letter, or the next one with games", () => {
    const letters = rulerLetters(marks);
    const at = (l: string) => letterAt(marks, letters, (letters.indexOf(l) + 0.5) / letters.length)?.letter;
    expect(at("B")).toBe("B");
    expect(at("C")).toBe("E");
    expect(at("Z")).toBe("Z");
    expect(letterAt(marks, letters, -1)?.letter).toBe("#");
    expect(letterAt(marks, letters, 2)?.letter).toBe("Z");
    expect(letterAt(marks.slice(1, 3), letters.slice(1), 1)?.letter).toBe("B");
  });
});
