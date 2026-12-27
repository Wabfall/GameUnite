import type { GameSummary } from "./bindings/GameSummary";
import { t } from "./i18n";

/** What a screen reader says of a tile: the game, its console, and what its picture shows of it. */
export function gameLabel(g: GameSummary, favorite: boolean, state?: string): string {
  return [g.name, state ?? "", g.systemName, favorite ? t("hint.favorite") : "", g.hidden ? t("game.hidden") : ""]
    .filter(Boolean)
    .join(", ");
}

/** Gives a page the name of its first heading: said when the focus enters it. */
export function nameView(view: HTMLElement): void {
  const name = view.querySelector("h1")?.textContent?.trim();
  if (name) view.setAttribute("aria-label", name);
}

/** The system's focus goes to the element as soon as it is shown: a field to type in, the only button
 * of a screen, a page that only scrolls. */
export function takesFocus(el: HTMLElement): void {
  el.focus({ preventScroll: true });
}
