import { describe, expect, it } from "vitest";
import type { GameFields } from "./bindings/GameFields";
import {
  coverChoices,
  dateInput,
  dateText,
  fieldRows,
  playersId,
  playersText,
  ratingChoices,
  ratingText,
  textOf,
  words,
} from "./edit";

const fields: GameFields = {
  id: 1,
  systemId: "snes",
  systemName: "Super Nintendo",
  path: "A.zip",
  name: "Île Paisible",
  description: "A very calm game on an island.",
  genre: null,
  players: { min: 1, max: 4 },
  rating: 0.75,
  releaseDate: "2020-03-20",
  developer: "Studio",
  publisher: null,
  kidFriendly: true,
  hidden: false,
  locked: ["genre"],
  media: ["cover", "screenshot", "fanart", "video"],
};

const tr = (k: string, v?: Record<string, unknown>) => (v ? `${k}:${JSON.stringify(v)}` : k);

describe("editor values", () => {
  it("formats players, ratings and dates", () => {
    expect(playersText(null)).toBe("—");
    expect(playersText({ min: 1, max: 1 })).toBe("1");
    expect(playersText({ min: 1, max: 4 })).toBe("1–4");
    expect(playersId({ min: 2, max: 4 })).toBe("2-4");
    expect(playersId(null)).toBe("none");
    expect(ratingText(null)).toBe("—");
    expect(ratingText(0.75)).toBe("★★★★☆");
    expect(ratingText(0.7)).toBe("★★★½☆");
    expect(ratingChoices()).toHaveLength(11);
    expect(dateText("2020-03-20")).toBe("20/03/2020");
    expect(dateInput("2020-03-20")).toBe("20 03 2020");
    expect(dateInput(null)).toBe("");
    expect(words(" deux  mots ")).toBe(2);
    expect(words(null)).toBe(0);
  });

  it("builds the rows in the order of the mock-up", () => {
    const rows = fieldRows(fields, tr);
    expect(rows.map((r) => r.field)).toEqual([
      "name",
      "genre",
      "players",
      "rating",
      "release_date",
      "developer",
      "publisher",
      "description",
      "kid_friendly",
      "hidden",
    ]);
    expect(rows[0].value).toBe("Île Paisible");
    expect(rows[1]).toMatchObject({ value: "—", locked: true });
    expect(rows[7].value).toBe('edit.words:{"n":7}');
    expect(rows[8]).toMatchObject({ kind: "flag", on: true });
    expect(textOf(fields, "release_date")).toBe("2020-03-20");
    expect(coverChoices(fields.media)).toEqual(["screenshot", "fanart"]);
  });
});
