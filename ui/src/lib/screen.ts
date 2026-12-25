/** The layout picked from the window's space (spec screen formats §2). */
export type Format = "narrow" | "pocket" | "salon";

/** Width and height in CSS px; the first matching rule wins. */
export function screenFormat(width: number, height: number): Format {
  if (width < 600) return "narrow";
  if (height < 480) return "pocket";
  return "salon";
}

/** Pixels in one rem (the styles are built in rem, see `px-to-rem.ts`): the pages are drawn for
 * 1280 × 720, and a TV shows the same page larger instead of a page with more room. A low window
 * (a laptop at 150 %, a handheld) shows it a little smaller, never under 14: it stays readable. */
export function rootSize(width: number, height: number, tv: boolean): number {
  return tv ? Math.max(14, 16 * Math.min(width / 1280, height / 720)) : 16;
}

/** How much larger than drawn the page is: for the few distances the code itself knows. */
export function pageScale(doc: Document = document): number {
  return (parseFloat(doc.documentElement.style.fontSize) || 16) / 16;
}

/** Writes the format on `<html data-format>` and returns it. */
export function applyFormat(win: Window = window): Format {
  const coarse = win.matchMedia?.("(pointer: coarse)").matches ?? false;
  const format = screenFormat(win.innerWidth, win.innerHeight);
  const root = win.document.documentElement;
  root.dataset.format = format;
  root.style.fontSize = `${rootSize(win.innerWidth, win.innerHeight, format === "salon" && !coarse)}px`;
  return format;
}
