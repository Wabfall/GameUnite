import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { ago, duration, formatDate, gamesCount, players, splitCopy, stars, statusLine } from "./format";

const NOW = Date.UTC(2026, 10, 11, 12, 0, 0);
const S = NOW / 1000;

describe("format (fr)", () => {
  beforeEach(() => setLanguage("fr"));

  it("keeps the region of a copy apart from its name", () => {
    expect(splitCopy("Super Mario World (Europe)")).toEqual(["Super Mario World", "(Europe)"]);
    expect(splitCopy("Super Mario World")).toEqual(["Super Mario World", ""]);
    expect(splitCopy("(Untitled)")).toEqual(["(Untitled)", ""]);
  });

  it("ago", () => {
    expect(ago(null, NOW)).toBe("");
    expect(ago(S - 600, NOW)).toBe("Joué à l'instant");
    expect(ago(S - 5 * 3600, NOW)).toBe("Joué il y a 5 h");
    expect(ago(S - 86400, NOW)).toBe("Joué hier");
    expect(ago(S - 5 * 86400, NOW)).toBe("Joué il y a 5 jours");
    expect(ago(S - 90 * 86400, NOW)).toBe("Joué en août 2026");
  });

  it("duration", () => {
    expect(duration(0)).toBe("");
    expect(duration(30)).toBe("1 min");
    expect(duration(600)).toBe("10 min");
    expect(duration(3600)).toBe("1 h");
    expect(duration(5400)).toBe("1 h 30");
    expect(duration(37800)).toBe("10 h");
  });

  it("stars, players, counts, dates", () => {
    expect(stars(0.82)).toBe("4,1");
    expect(stars(null)).toBe("");
    expect(players(null)).toBe("");
    expect(players(1)).toBe("1 joueur");
    expect(players(4)).toBe("Jusqu'à 4 joueurs");
    expect(gamesCount(2826)).toBe(new Intl.NumberFormat("fr-FR").format(2826) + " jeux");
    expect(formatDate("1990-12-16")).toBe("16 décembre 1990");
    expect(formatDate("1990")).toBe("1990");
  });

  it("status line", () => {
    expect(statusLine({ lastPlayed: null, playtimeS: 0, playCount: 0 }, NOW)).toBe("");
    expect(statusLine({ lastPlayed: S - 86400, playtimeS: 5400, playCount: 3 }, NOW)).toBe(
      "Joué hier · 1 h 30 de jeu · lancé 3 fois",
    );
  });
});

describe("format (en)", () => {
  beforeEach(() => setLanguage("en"));
  it("uses English words", () => {
    expect(duration(5400)).toBe("1h 30m");
    expect(players(4)).toBe("Up to 4 players");
    expect(stars(0.82)).toBe("4.1");
  });
});
