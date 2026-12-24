import type { Download } from "./bindings/Download";
import type { GameSummary } from "./bindings/GameSummary";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { InstallTarget } from "./bindings/InstallTarget";
import type { Queue } from "./bindings/Queue";
import type { RemoteDownload } from "./bindings/RemoteDownload";
import { locale, t } from "./i18n";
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

export function sizeText(n: number): string {
  return (n / GB).toLocaleString(locale(), {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  });
}

function speed(bps: number): string {
  return t("download.speed", { n: Math.round(bps / MB) });
}

/** "1 min", "2 min 35", "< 1 min": minutes, seconds once they matter. */
export function etaText(s: number): string {
  if (s < 60) return t("download.eta.under_minute");
  const m = Math.floor(s / 60);
  const rest = s % 60;
  return rest >= 15 ? t("download.eta.minutes_seconds", { m, s: rest }) : t("download.eta.minutes", { m });
}

/** Stopped because the drive is full, in the words of the stores' tools and of the systems. */
export function noSpace(d: Pick<Download, "state">): boolean {
  return (
    d.state.kind === "failed" &&
    /no space|not enough.*(space|room)|insufficient.*space|disk (is )?full|enospc/i.test(d.state.reason)
  );
}

/** What is still to free for this download, and on which drive (`D:`, else its folder). */
export function missingSpace(d: Download, target: InstallTarget | null): { bytes: number; drive: string } | null {
  if (!noSpace(d) || !target?.folder || target.free === null) return null;
  const total = d.progress.total ?? target.size;
  if (total === null) return null;
  const bytes = total - d.progress.done - target.free;
  return bytes > 0 ? { bytes, drive: /^[a-z]:/i.exec(target.folder)?.[0].toUpperCase() ?? target.folder } : null;
}

/** The line under the bar, in the interface's language; `rate` false leaves the speed out. */
export function statusLine(d: Download, rate = true): string {
  switch (d.state.kind) {
    case "queued":
      return t("download.status.queued");
    case "waitingForClient":
      if (d.backend === "steam") return t("download.status.confirm_steam");
      return t("download.status.installing_in", { store: storeLabel(d.key) });
    case "paused":
      return t("download.status.paused");
    case "failed":
      if (noSpace(d)) return t("download.status.no_space");
      if (/cancel(l)?ed/i.test(d.state.reason)) return t("download.status.cancelled");
      return t("download.status.failed", { reason: d.state.reason });
    case "done":
      return t("download.status.done");
    default: {
      const parts: string[] = [];
      const unit = t("unit.gb");
      if (d.progress.total !== null) {
        parts.push(`${sizeText(d.progress.done)} / ${sizeText(d.progress.total)} ${unit}`);
      } else if (d.progress.done > 0) {
        parts.push(`${sizeText(d.progress.done)} ${unit}`);
      }
      if (rate && d.progress.speedBps !== null) parts.push(speed(d.progress.speedBps));
      if (d.progress.etaS !== null) parts.push(etaText(d.progress.etaS));
      return parts.join(" · ") || t("download.status.running");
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
