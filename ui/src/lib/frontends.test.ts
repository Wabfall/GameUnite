import { beforeEach, describe, expect, it } from "vitest";
import type { FrontendReport } from "./bindings/FrontendReport";
import { reportLines } from "./frontends";
import { setLanguage } from "./i18n";

const report = (overrides: Partial<FrontendReport> = {}): FrontendReport => ({
  matched: 0,
  updatedFields: 0,
  descriptions: 0,
  covers: 0,
  favorites: 0,
  mediaCopied: 0,
  collections: 0,
  notFound: 0,
  suggestedRoots: [],
  warnings: [],
  ...overrides,
});

describe("frontend report lines", () => {
  beforeEach(() => setLanguage("en"));

  it("keeps the non-zero lines, in order", () => {
    const lines = reportLines(
      report({
        matched: 212,
        descriptions: 48,
        covers: 30,
        favorites: 12,
        collections: 3,
        notFound: 15,
        suggestedRoots: [String.raw`E:\other`],
      }),
    );
    expect(lines).toEqual([
      "212 games matched",
      "48 descriptions and 30 covers added",
      "12 favorites",
      "3 collections",
      String.raw`15 games not in your game folders: add E:\other?`,
    ]);
  });

  it("leaves out zero lines and lists each suggested folder once", () => {
    expect(reportLines(report())).toEqual([]);
    expect(
      reportLines(
        report({
          descriptions: 4,
          notFound: 2,
          suggestedRoots: [String.raw`E:\other`, String.raw`E:\other`, String.raw`F:\more`],
        }),
      ),
    ).toEqual([
      "4 descriptions added",
      String.raw`2 games not in your game folders: add E:\other, F:\more?`,
    ]);
  });
});
