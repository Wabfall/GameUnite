import { describe, expect, it } from "vitest";
import type { ScrapeLine } from "./bindings/ScrapeLine";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import { lineText, progress, quotaRatio } from "./scraper";

const tr = (k: string, v?: Record<string, unknown>) => (v ? `${k}:${JSON.stringify(v)}` : k);

const line = (over: Partial<ScrapeLine>): ScrapeLine => ({
  id: 1,
  name: "Course Néon",
  status: "found",
  fields: [],
  media: [],
  matchedBy: "checksum",
  errors: [],
  ...over,
});

describe("scraper screen", () => {
  it("says what each game got", () => {
    expect(lineText(line({ fields: ["genre"], media: ["cover", "video"] }), tr)).toEqual({
      text: 'scraper.line.found:{"what":"scraper.what.fields, media.kind.cover, media.kind.video"}',
      tone: "ok",
    });
    expect(lineText(line({ status: "name_only", media: ["cover"] }), tr).tone).toBe("warn");
    expect(lineText(line({ status: "not_found" }), tr, 30)).toEqual({
      text: 'scraper.line.not_found:{"days":30}',
      tone: "bad",
    });
    expect(lineText(line({ status: "complete" }), tr).tone).toBe("faint");
    expect(lineText(line({ status: "error", errors: ["screenscraper: HTTP 500"] }), tr).text).toContain("HTTP 500");
  });

  it("measures progress and quota", () => {
    const s = { done: 128, queued: 202, quota: { used: 4312, max: 10000 } } as ScrapeStatus;
    expect(progress(s)).toBeCloseTo(128 / 330);
    expect(quotaRatio(s)).toBeCloseTo(0.4312);
    expect(progress({ done: 0, queued: 0 } as ScrapeStatus)).toBe(0);
    expect(quotaRatio({ quota: null } as ScrapeStatus)).toBeNull();
  });
});
