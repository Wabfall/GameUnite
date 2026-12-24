import type { GameSummary } from "./bindings/GameSummary";
import { locale, plural, t } from "./i18n";

/** "Played 5 days ago"; `lastPlayed` in Unix seconds. */
export function ago(lastPlayed: number | null, nowMs = Date.now()): string {
  if (!lastPlayed) return "";
  const h = (nowMs - lastPlayed * 1000) / 36e5;
  if (h < 1) return t("ago.now");
  if (h < 24) return t("ago.hours", { n: Math.round(h) });
  const d = Math.round(h / 24);
  if (d === 1) return t("ago.yesterday");
  if (d < 30) return t("ago.days", { n: d });
  const date = new Date(lastPlayed * 1000).toLocaleDateString(locale(), { month: "long", year: "numeric" });
  return t("ago.month", { date });
}

export function duration(seconds: number): string {
  if (!seconds) return "";
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  if (h) return m && h < 10 ? t("duration.hm", { h, m: String(m).padStart(2, "0") }) : t("duration.h", { h });
  return t("duration.min", { m: Math.max(1, m) });
}

/** Rating 0–1 as stars out of 5, one decimal. */
export function stars(rating: number | null): string {
  return rating ? (rating * 5).toLocaleString(locale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : "";
}

export function players(max: number | null): string {
  return max ? plural("meta.players", max) : "";
}

export function gamesCount(n: number): string {
  return plural("meta.games", n, { n: n.toLocaleString(locale()) });
}

/** `YYYY-MM-DD` as a long date; anything else unchanged. */
export function formatDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  const d = new Date(Date.UTC(+m[1], +m[2] - 1, +m[3]));
  return d.toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
}

/** What is known of a list, on one line. */
export function lineOf(parts: (string | null | undefined)[]): string {
  return parts.filter(Boolean).join(" · ");
}

/** What a game is, on one line: its console, its year, its genre, how many play it, its rating. */
export function gameLine(g: GameSummary): string {
  return lineOf([
    g.systemName,
    g.year ? String(g.year) : "",
    g.genre,
    players(g.playersMax),
    g.rating ? `★ ${stars(g.rating)}` : "",
  ]);
}

export function statusLine(
  g: { lastPlayed: number | null; playtimeS: number; playCount: number },
  nowMs = Date.now(),
): string {
  if (!g.lastPlayed) return "";
  return [
    ago(g.lastPlayed, nowMs),
    g.playtimeS ? t("playtime", { d: duration(g.playtimeS) }) : "",
    g.playCount > 1 ? t("launched", { n: g.playCount }) : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

/** A game's name and, apart, the region or version that tells its copies apart: a caption cut
 * short still shows it. `Super Mario World (Europe)` → `["Super Mario World", "(Europe)"]`. */
export function splitCopy(name: string): [string, string] {
  const m = /^(.*\S)\s+(\([^()]{1,24}\))$/.exec(name);
  return m ? [m[1], m[2]] : [name, ""];
}
