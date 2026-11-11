import { tick } from "svelte";
import { api } from "./api";
import type { Ended } from "./bindings/Ended";
import type { PadKind } from "./bindings/PadKind";
import { t } from "./i18n";
import { failureView, isFailure, type ChoiceOption, type LaunchErrorView } from "./launch";

export type Tab = "home" | "systems" | "collections" | "favorites" | "search";
export const TABS: Tab[] = ["home", "systems", "collections", "favorites", "search"];

export type NewPage =
  | { kind: "system"; id: string }
  | { kind: "collection"; id: number }
  | { kind: "game"; id: number };
export type Page = NewPage & { key: number };

export type Modal =
  | { kind: "choice"; title: string; options: ChoiceOption[]; pick: (id: string) => void | Promise<void> }
  | { kind: "launch_error"; view: LaunchErrorView };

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
  modal = $state<Modal | null>(null);
  /** Game being played. */
  session = $state<{ id: number; name: string } | null>(null);
  /** Last game ended normally (session panel). */
  ended = $state<Ended | null>(null);
  pauseInterface = true;
  startHidden = false;

  private soundChosen = false;
  /** Set by App: moves the focus once the DOM has changed. */
  afterChange: (what: "tab" | "push" | "pop" | "modal" | "unmodal", focusContent: boolean) => void = () => {};
  /** Set by App: focuses the active view when nothing visible has the focus. */
  focusFirstIfNone: () => void = () => {};
  /** Set by App: puts the focus on a game of the active view (after a game). */
  focusGame: (id: number) => void = () => {};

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

  async openModal(m: Modal): Promise<void> {
    this.modal = m;
    await tick();
    this.afterChange("modal", true);
  }

  async closeModal(): Promise<void> {
    if (!this.modal) return;
    this.modal = null;
    await tick();
    this.afterChange("unmodal", true);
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

  async launch(id: number, name: string, emulator: string | null = null): Promise<void> {
    this.notify(t("toast.launching", { name }));
    try {
      await api.launch(id, emulator);
    } catch (e) {
      if (!isFailure(e)) this.notify(t("toast.launch_failed", { name, error: String(e) }));
      else if (e.kind === "already_running") this.notify(t("launch.already", { name: e.message }));
      else await this.openModal({ kind: "launch_error", view: failureView(e) });
    }
  }
}

export const ui = new Ui();
