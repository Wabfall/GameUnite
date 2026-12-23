import { describe, expect, it } from "vitest";
import { adjusted, choiceOptions, getPath, valueText, type Item } from "./items";

const s = { launch: { killAfterS: 6 }, language: null, interface: { previews: true } };

describe("setting items", () => {
  it("reads values by path", () => {
    expect(getPath(s, "launch.killAfterS")).toBe(6);
    expect(getPath(s, "launch.nope")).toBeUndefined();
    expect(getPath(s, "language")).toBeNull();
  });

  it("shows the current value and ticks the current choice", () => {
    const toggle: Item = { kind: "toggle", id: "p", label: "Aperçus", path: "interface.previews" };
    expect(valueText(toggle, s, "Oui", "Non")).toBe("Oui");
    const choice: Item = {
      kind: "choice",
      id: "k",
      label: "Délai",
      path: "launch.killAfterS",
      options: [
        { value: 3, label: "3 s" },
        { value: 6, label: "6 s" },
      ],
    };
    expect(valueText(choice, s, "Oui", "Non")).toBe("6 s");
    if (choice.kind !== "choice") throw new Error();
    expect(choiceOptions(choice, s).map((o) => o.on)).toEqual([false, true]);
    const lang: Item = {
      kind: "choice",
      id: "l",
      label: "Langue",
      path: "language",
      options: [{ value: null, label: "Système" }],
    };
    expect(valueText(lang, s, "", "")).toBe("Système");
  });
});

describe("a value turned up and down with a pad", () => {
  const item = {
    kind: "choice",
    id: "v",
    label: "",
    path: "a.v",
    options: [0, 20, 40].map((value) => ({ value, label: String(value) })),
  } as unknown as Parameters<typeof adjusted>[0];

  it("goes to the next one on that side, from between two as well, and stops at the ends", () => {
    expect(adjusted(item, { a: { v: 20 } }, 1)).toBe(40);
    expect(adjusted(item, { a: { v: 20 } }, -1)).toBe(0);
    expect(adjusted(item, { a: { v: 25 } }, 1)).toBe(40);
    expect(adjusted(item, { a: { v: 25 } }, -1)).toBe(20);
    expect(adjusted(item, { a: { v: 40 } }, 1)).toBe(40);
    expect(adjusted(item, { a: { v: 0 } }, -1)).toBe(0);
  });
});
