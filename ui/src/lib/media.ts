import type { MediaKind } from "./bindings/MediaKind";

export type Size = "poster" | "wide" | "backdrop";
export type Want = MediaKind | "art";

/** WebView2 exposes custom schemes as http://<scheme>.localhost. */
const BASE =
  typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent)
    ? "http://gu.localhost/"
    : "gu://localhost/";

export function mediaUrl(id: number, want: Want, size?: Size): string {
  return `${BASE}${id}/${want}${size ? `?s=${size}` : ""}`;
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
