import type { MediaKind } from "./bindings/MediaKind";

export type Size = "poster" | "wide" | "backdrop";
export type Want = MediaKind | "art";

/** Base of the `gu` protocol for a WebView user agent: WebView2 (Windows) and the Android
 * WebView expose custom schemes as http://<scheme>.localhost, WKWebView and WebKitGTK as gu://. */
export function mediaBaseFor(userAgent: string): string {
  return /Windows|Android/.test(userAgent) ? "http://gu.localhost/" : "gu://localhost/";
}

/** The end-to-end bridge (`e2e/bridge-shim.js`) serves the protocol under its own `/gu/`. */
export const MEDIA_BASE =
  (typeof window !== "undefined" ? (window as { __GU_MEDIA_BASE__?: string }).__GU_MEDIA_BASE__ : undefined) ??
  mediaBaseFor(typeof navigator !== "undefined" ? navigator.userAgent : "");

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
