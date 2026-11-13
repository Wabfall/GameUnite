import type { ScrapeLine } from "./bindings/ScrapeLine";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import { t } from "./i18n";

type Tr = (key: string, vars?: Record<string, string | number>) => string;
export type Tone = "ok" | "warn" | "bad" | "faint";

/** What a game got, as in mock-up 10. */
export function lineText(l: ScrapeLine, tr: Tr = t, retryDays = 30): { text: string; tone: Tone } {
  const what = [
    ...(l.fields.length ? [tr("scraper.what.fields")] : []),
    ...l.media.map((k) => tr(`media.kind.${k}`)),
  ].join(", ");
  switch (l.status) {
    case "found":
      return { text: tr("scraper.line.found", { what }), tone: "ok" };
    case "name_only":
      return { text: tr("scraper.line.name_only", { what }), tone: "warn" };
    case "not_found":
      return { text: tr("scraper.line.not_found", { days: retryDays }), tone: "bad" };
    case "complete":
      return { text: tr("scraper.line.complete"), tone: "faint" };
    default:
      return { text: tr("scraper.line.error", { error: l.errors[0] ?? "" }), tone: "bad" };
  }
}

/** Share of the queue done since it was last empty. */
export function progress(s: ScrapeStatus): number {
  const total = s.done + s.queued;
  return total ? s.done / total : 0;
}

export function quotaRatio(s: ScrapeStatus): number | null {
  return s.quota && s.quota.max ? s.quota.used / s.quota.max : null;
}
