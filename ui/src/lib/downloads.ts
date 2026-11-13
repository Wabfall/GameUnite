import type { Download } from "./bindings/Download";
import type { GameSummary } from "./bindings/GameSummary";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { Queue } from "./bindings/Queue";
import type { RemoteDownload } from "./bindings/RemoteDownload";
import { storeLabel } from "./launch";

/** What a tile shows for a game: its install state, or its place in the queue. */
export type TileState = "installed" | "notInstalled" | "queued" | "downloading" | "failed";

export function tileState(g: { installed: boolean }, d: Download | undefined): TileState {
  switch (d?.state.kind) {
    case "queued":
    case "waitingForClient":
      return "queued";
    case "running":
    case "paused":
      return "downloading";
    case "failed":
      return "failed";
    default:
      return g.installed ? "installed" : "notInstalled";
  }
}

/** The queue item of a library key, if any. */
export function queued(q: Queue | null | undefined, key: string): Download | undefined {
  return q?.items.find((d) => d.key === key);
}

/** The host's item that corresponds to a game: by host row id for a remote-only row, by
 * store key for a local row that can also live on the host. */
export function hostDownload(g: GameSummary, hosts: HostDownloadsView[]): RemoteDownload | undefined {
  const view = g.remoteHost
    ? hosts.find((h) => h.host === g.remoteHost && h.online)
    : g.remoteAltHost
      ? hosts.find((h) => h.host === g.remoteAltHost)
      : undefined;
  if (!view) return undefined;
  return g.remoteHost
    ? view.downloads.items.find((d) => d.game === g.remoteGame)
    : view.downloads.items.find((d) => d.key === g.key);
}

/** The 1-based place of that host item in its queue, or 0. */
export function hostDownloadPlace(g: GameSummary, hosts: HostDownloadsView[]): number {
  const item = hostDownload(g, hosts);
  if (!item) return 0;
  const host = g.remoteHost ?? g.remoteAltHost;
  const view = hosts.find((h) => h.host === host);
  return (view?.downloads.items.findIndex((d) => d.key === item.key) ?? -1) + 1;
}

/** `[dash, circumference]` of the progress ring, in pixels. */
export function ringDash(fraction: number, r: number): [number, number] {
  const circumference = 2 * Math.PI * r;
  const f = Math.min(1, Math.max(0, fraction));
  return [Math.round(f * circumference), Math.round(circumference)];
}

const GB = 1e9;
const MB = 1e6;

export function sizeText(n: number, lang: "fr" | "en"): string {
  return (n / GB).toLocaleString(lang === "fr" ? "fr-FR" : "en-GB", {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  });
}

function speed(bps: number, lang: "fr" | "en"): string {
  return `${Math.round(bps / MB)} ${lang === "fr" ? "Mo/s" : "MB/s"}`;
}

/** "1 min", "2 min 35", "< 1 min": minutes, seconds once they matter. */
export function etaText(s: number, lang: "fr" | "en"): string {
  if (s < 60) return lang === "fr" ? "< 1 min" : "< 1 min";
  const m = Math.floor(s / 60);
  const rest = s % 60;
  return rest >= 15 ? `${m} min ${rest}` : `${m} min`;
}

/** The line under the bar, in the interface's language. */
export function statusLine(d: Download, lang: "fr" | "en"): string {
  const fr = lang === "fr";
  switch (d.state.kind) {
    case "queued":
      return fr ? "En attente" : "In queue";
    case "waitingForClient": {
      const store = storeLabel(d.key);
      if (d.backend === "steam") return fr ? "Confirme dans Steam" : "Confirm in Steam";
      return fr ? `Installation dans ${store}` : `Installing in ${store}`;
    }
    case "paused":
      return fr ? "En pause" : "Paused";
    case "failed":
      return fr ? `Échec : ${d.state.reason}` : `Failed: ${d.state.reason}`;
    case "done":
      return fr ? "Prêt à jouer" : "Ready to play";
    default: {
      const parts: string[] = [];
      if (d.progress.total !== null) {
        parts.push(
          `${sizeText(d.progress.done, lang)} / ${sizeText(d.progress.total, lang)} ${fr ? "Go" : "GB"}`,
        );
      } else if (d.progress.done > 0) {
        parts.push(`${sizeText(d.progress.done, lang)} ${fr ? "Go" : "GB"}`);
      }
      if (d.progress.speedBps !== null) parts.push(speed(d.progress.speedBps, lang));
      if (d.progress.etaS !== null) parts.push(etaText(d.progress.etaS, lang));
      return parts.join(" · ") || (fr ? "En cours" : "Downloading");
    }
  }
}

/** The top bar's ring: done bytes over total bytes of every running download. */
export function overall(items: Download[]): number | null {
  let done = 0;
  let total = 0;
  for (const d of items) {
    if (d.state.kind !== "running" || !d.progress.total) continue;
    done += d.progress.done;
    total += d.progress.total;
  }
  return total > 0 ? done / total : null;
}

/** The percentage shown in a ring, 0 when unknown. */
export function percent(fraction: number | null | undefined): number {
  return Math.round((fraction ?? 0) * 100);
}
