import type { MediaKind } from "./bindings/MediaKind";

export type Size = "poster" | "wide" | "backdrop";
export type Want = MediaKind | "art";

/** WebView2 exposes custom schemes as http://<scheme>.localhost. */
export const MEDIA_BASE =
  typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent)
    ? "http://gu.localhost/"
    : "gu://localhost/";

/** Games whose images changed in this session: their URLs change so the WebView reloads them. */
const versions = new Map<number, number>();

export function bumpMedia(id: number): void {
  versions.set(id, (versions.get(id) ?? 0) + 1);
}

export function mediaUrl(id: number, want: Want, size?: Size): string {
  const v = versions.get(id);
  const q = [size ? `s=${size}` : "", v ? `v=${v}` : ""].filter(Boolean).join("&");
  return `${MEDIA_BASE}${id}/${want}${q ? `?${q}` : ""}`;
}

export interface WithMedia {
  id: number;
  media: MediaKind[];
}

export const has = (g: WithMedia, kind: MediaKind): boolean => g.media.includes(kind);

/** Wide illustration (fanart, screenshot, title screen); a lone cover is shown blurred. */
export function art(g: WithMedia, size: Size): { url: string; soft: boolean } | null {
  if (has(g, "fanart") || has(g, "screenshot") || has(g, "titlescreen")) {
    return { url: mediaUrl(g.id, "art", size), soft: false };
  }
  if (has(g, "cover")) return { url: mediaUrl(g.id, "cover", size), soft: true };
  return null;
}
