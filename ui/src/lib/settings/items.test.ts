import { describe, expect, it } from "vitest";
import { choiceOptions, getPath, valueText, type Item } from "./items";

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
