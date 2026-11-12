import { describe, expect, it } from "vitest";
import { actionOf, assignKey, keyMap, keyName } from "./keymap";

describe("keymap", () => {
  it("names keys", () => {
    expect(keyName({ key: "f", shiftKey: false })).toBe("F");
    expect(keyName({ key: " ", shiftKey: false })).toBe("Space");
    expect(keyName({ key: "Tab", shiftKey: true })).toBe("Shift+Tab");
    expect(keyName({ key: "F10", shiftKey: false })).toBe("F10");
  });

  it("defaults, then the settings", () => {
    const m = keyMap(undefined);
    expect(actionOf(m, "F")).toBe("favorite");
    expect(actionOf(m, "Shift+Tab")).toBe("tab_prev");
    expect(actionOf(m, "X")).toBeNull();
    const custom = keyMap({ favorite: ["G"] });
    expect(actionOf(custom, "G")).toBe("favorite");
    expect(actionOf(custom, "F")).toBeNull();
  });

  it("a key does one action: assigning takes it from the others", () => {
    const stored = assignKey(keyMap(undefined), "favorite", "R");
    const m = keyMap(stored);
    expect(m.favorite).toEqual(["R"]);
    expect(m.select).toEqual([]);
    expect(actionOf(m, "R")).toBe("favorite");
  });
});
