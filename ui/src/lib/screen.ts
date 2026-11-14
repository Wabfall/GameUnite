/** The layout picked from the window's space (spec screen formats §2). */
export type Format = "narrow" | "pocket" | "medium" | "salon";

/** Width and height in CSS px; the first matching rule wins. */
export function screenFormat(width: number, height: number): Format {
  if (width < 600) return "narrow";
  if (height < 480) return "pocket";
  if (height < 760) return "medium";
  return "salon";
}

/** Writes the format on `<html data-format>` and returns it. */
export function applyFormat(win: Window = window): Format {
  const format = screenFormat(win.innerWidth, win.innerHeight);
  win.document.documentElement.dataset.format = format;
  return format;
}
