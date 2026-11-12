import { beforeEach, describe, expect, it } from "vitest";
import { setLanguage } from "./i18n";
import { choicesFor, newRow, optionValue, rowLabel, rowOptions, setOption, ROW_TYPES } from "./homeedit";

const names = { collections: new Map([["Canapé", "Canapé"]]), systems: new Map([["snes", "Super Nintendo"]]) };

describe("home editor", () => {
  beforeEach(() => setLanguage("fr"));

  it("the same row types as the core", () => {
    expect(ROW_TYPES.length).toBe(12);
    expect(rowOptions("collection")[0]).toBe("collection");
    expect(rowOptions("filter")).toContain("genres");
    expect(rowOptions("systems")).toEqual(["title", "visibleInKidMode"]);
  });

  it("new rows are complete and usable", () => {
    expect(newRow("filter").filter?.minRating).toBe(0.8);
    expect(newRow("system", "snes")).toMatchObject({ system: "snes", sort: "rating" });
    expect(newRow("because_you_played")).toMatchObject({ basedOn: 1, excludePlayed: true });
  });

  it("labels and values", () => {
    expect(rowLabel(newRow("collection", "Canapé"), names)).toBe("Canapé");
    expect(rowLabel(newRow("system", "snes"), names)).toBe("Super Nintendo");
    expect(rowLabel({ ...newRow("favorites"), title: "Mes jeux" }, names)).toBe("Mes jeux");
    const r = newRow("random");
    expect(optionValue(r, "limit", names)).toBe("Automatique");
    expect(optionValue({ ...r, limit: 12 }, "limit", names)).toBe("12");
    expect(optionValue(r, "visibleInKidMode", names)).toBe("Non");
    expect(choicesFor("minRating").map((c) => c.label)).toEqual(["Tous", "3/5", "3.5/5", "4/5", "4.5/5"]);
  });

  it("filter options go inside the filter", () => {
    const f = setOption(setOption(newRow("filter"), "genres", ["RPG"]), "minRating", 0.9);
    expect(f.filter).toMatchObject({ genre: ["RPG"], minRating: 0.9 });
    expect(f.minRating).toBeNull();
    expect(setOption(newRow("never_played"), "minRating", 0.7).minRating).toBe(0.7);
    expect(setOption(newRow("random"), "shape", "wide").shape).toBe("wide");
  });
});
