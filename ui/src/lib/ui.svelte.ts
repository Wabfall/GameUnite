import { tick } from "svelte";
import { api } from "./api";
import type { PadKind } from "./bindings/PadKind";
import { t } from "./i18n";

export type Tab = "home" | "systems" | "collections" | "favorites" | "search";
export const TABS: Tab[] = ["home", "systems", "collections", "favorites", "search"];

export type NewPage =
  | { kind: "system"; id: string }
  | { kind: "collection"; id: number }
  | { kind: "game"; id: number };
export type Page = NewPage & { key: number };

let nextKey = 1;

/** Interface state shared by every view. */
class Ui {
  tab = $state<Tab>("home");
  /** Root views already built (kept alive, hidden, to keep their scroll and focus). */
  visited = $state<Tab[]>(["home"]);
  pages = $state<Page[]>([]);
  favs = $state<Record<number, boolean>>({});
  favVersion = $state(0);
  /** Changes on each visit to the Favorites tab: the view is rebuilt with fresh data. */
  favViewKey = $state(0);
  libraryVersion = $state(0);
  importing = $state(true);
  sound = $state(false);
  toast = $state<{ text: string; n: number } | null>(null);
  backdrop = $state<{ url: string; soft: boolean } | null>(null);
  preview = $state<{ id: number; delay: number } | null>(null);
  previewPlaying = $state(false);
  pad = $state<{ kind: PadKind; name: string } | null>(null);
  confirmEast = $state(true);
  inGame = $state(false);
  query = $state("");
  focus = $state<{ game?: number; key?: boolean; hasVideo?: boolean }>({});

  private soundChosen = false;
  /** Set by App: moves the focus once the DOM has changed. */
  afterChange: (what: "tab" | "push" | "pop", focusContent: boolean) => void = () => {};
  /** Set by App: focuses the active view when nothing visible has the focus. */
  focusFirstIfNone: () => void = () => {};

  get top(): Page | null {
    return this.pages.length ? this.pages[this.pages.length - 1] : null;
  }

  isFav(g: { id: number; favorite: boolean }): boolean {
    return this.favs[g.id] ?? g.favorite;
  }

  async switchTab(name: Tab, focusContent = false): Promise<void> {
    this.pages = [];
    if (!this.visited.includes(name)) this.visited = [...this.visited, name];
    if (name === "favorites" && this.tab !== "favorites") this.favViewKey++;
    this.tab = name;
    await tick();
    this.afterChange("tab", focusContent);
  }

  async open(page: NewPage): Promise<void> {
    this.pages = [...this.pages, { ...page, key: nextKey++ }];
    await tick();
    this.afterChange("push", true);
  }

  /** False when there was no page to close. */
  async back(): Promise<boolean> {
    if (!this.pages.length) return false;
    this.pages = this.pages.slice(0, -1);
    await tick();
    this.afterChange("pop", true);
    return true;
  }

  notify(text: string): void {
    this.toast = { text, n: Date.now() };
  }

  async toggleFavorite(id: number, name: string): Promise<void> {
    try {
      const on = await api.toggleFavorite(id);
      this.favs = { ...this.favs, [id]: on };
      this.favVersion++;
      this.notify(t(on ? "toast.fav.added" : "toast.fav.removed", { name }));
    } catch (e) {
      this.notify(String(e));
    }
  }

  /** First user action: preview sound becomes allowed (spec §7.4). */
  firstGesture(): void {
    if (this.soundChosen) return;
    this.soundChosen = true;
    this.sound = true;
  }

  toggleSound(): void {
    this.soundChosen = true;
    this.sound = !this.sound;
    this.notify(t(this.sound ? "toast.sound.on" : "toast.sound.off"));
  }

  async launch(id: number, name: string): Promise<void> {
    this.notify(t("toast.launching", { name }));
    try {
      await api.launch(id);
    } catch (e) {
      this.notify(t("toast.launch_failed", { name, error: String(e) }));
    }
  }
}

export const ui = new Ui();
