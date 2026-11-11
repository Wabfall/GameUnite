import { beforeEach, describe, expect, it } from "vitest";
import { collectionName } from "./collections";
import { setLanguage } from "./i18n";

describe("collections", () => {
  beforeEach(() => setLanguage("fr"));
  it("translates automatic collections only", () => {
    expect(collectionName({ kind: "auto", name: "auto:recent" })).toBe("Derniers joués");
    expect(collectionName({ kind: "custom", name: "auto:x" })).toBe("auto:x");
    setLanguage("en");
    expect(collectionName({ kind: "auto", name: "auto:all" })).toBe("All games");
  });
});
