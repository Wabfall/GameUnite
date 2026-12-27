import { describe, expect, it } from "vitest";
import type { GameSummary } from "./bindings/GameSummary";
import { gameLabel, nameView } from "./a11y";
import { setLanguage } from "./i18n";

const game = { name: "Super Mario 64", systemName: "Nintendo 64", hidden: false } as GameSummary;

describe("what a screen reader says", () => {
  it("a tile says its console, and what its picture shows", () => {
    setLanguage("en");
    expect(gameLabel(game, false)).toBe("Super Mario 64, Nintendo 64");
    expect(gameLabel(game, true, "Not installed")).toBe("Super Mario 64, Not installed, Nintendo 64, Favorite");
  });

  it("a page has the name of its heading, also after it changes", () => {
    const view = document.createElement("section");
    nameView(view);
    expect(view.hasAttribute("aria-label")).toBe(false);
    view.innerHTML = "<h1> Settings </h1>";
    nameView(view);
    expect(view.getAttribute("aria-label")).toBe("Settings");
    view.innerHTML = "<h1>Réglages</h1>";
    nameView(view);
    expect(view.getAttribute("aria-label")).toBe("Réglages");
  });
});
