import type { PhoneFormInfo } from "./bindings/PhoneFormInfo";
import { tick } from "svelte";
import { sfx, themeSoundUrls } from "./sfx";
import { api } from "./api";
import type { Capabilities } from "./bindings/Capabilities";
import type { Ended } from "./bindings/Ended";
import type { GameSummary } from "./bindings/GameSummary";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { InputMap } from "./bindings/InputMap";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import type { MediaKind } from "./bindings/MediaKind";
import type { ModeChange } from "./bindings/ModeChange";
import type { Nav } from "./bindings/Nav";
import { isTouchOnly, type LastInput } from "./touch";
import type { PadKind } from "./bindings/PadKind";
import type { PreviewSound } from "./bindings/PreviewSound";
import type { Queue } from "./bindings/Queue";
import type { RemoteLaunchEvent } from "./bindings/RemoteLaunchEvent";
import type { ScrapeScope } from "./bindings/ScrapeScope";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import type { Settings } from "./bindings/Settings";
import type { Step } from "./bindings/Step";
import type { ThemeView } from "./bindings/ThemeView";
import { applyDisplay } from "./display";
import { defaultActions, type Action, type GlyphCtx } from "./glyphs";
import { t } from "./i18n";
import { keyMap } from "./keymap";
import {
  coreOptions,
  missingCore,
  emulatorOptions,
  failureView,
  isFailure,
  type ChoiceOption,
  type LaunchErrorView,
} from "./launch";
import { listOf, type ListCtl } from "./listctl";
import { bumpMedia } from "./media";
import type { Mode } from "./menu";
import type { Format } from "./screen";
import { hasFinished } from "./remote";
import { sectionGroups, SECTIONS, type SectionId } from "./settings/items";
import { applyTheme } from "./theme";

export type Tab = "home" | "systems" | "collections" | "favorites" | "search";
export const TABS: Tab[] = ["home", "systems", "collections", "favorites", "search"];

export type NewPage =
  | { kind: "system"; id: string }
  | { kind: "collection"; id: number }
  | { kind: "game"; id: number }
  | { kind: "edit"; id: number }
  | { kind: "scraper" }
  | { kind: "emulators" }
  | { kind: "emulator"; id: string }
  | { kind: "system_files" }
  | { kind: "manual"; id: number }
  | { kind: "licenses" }
  | { kind: "settings" }
  | { kind: "settings_sub"; sub: string; title: string }
  | { kind: "home_editor" }
  | { kind: "systems_editor" }
  | { kind: "roots" }
  | { kind: "unrecognised" }
  | { kind: "organise"; rootId: string }
  | { kind: "import_frontend" }
  | { kind: "players" }
  | { kind: "downloads" }
  | { kind: "add_game"; id?: string | null }
  | { kind: "setup"; only?: Step };
export type Page = NewPage & { key: number };

export type Modal =
  | {
      kind: "choice";
      title: string;
      /** Over the title: what the choice is about. */
      eyebrow?: string;
      /** Under the options. */
      note?: string;
      options: ChoiceOption[];
      pick: (id: string) => void | Promise<void>;
      /** Option to focus when the dialog opens (a list redrawn after a toggle). */
      keep?: string;
      /** The options of what is on screen: in the corner of a tablet, with what they open. */
      menu?: boolean;
    }
  | { kind: "launch_error"; view: LaunchErrorView }
  | {
      kind: "text";
      title: string;
      ok: (value: string) => void | Promise<void>;
      /** Characters at most (60 by default). */
      max?: number;
      /** OK with nothing typed (clears a field). */
      allowEmpty?: boolean;
      /** Long text: shown on several lines. */
      multiline?: boolean;
      /** Shown under the title. */
      hint?: string;
      /** Shown as dots (password). */
      secret?: boolean;
    }
  | { kind: "filter"; ctl: ListCtl }
  | { kind: "report"; title: string; text: string; lines: string[] }
  | { kind: "capture"; title: string; target: "pad" | "key"; done: (value: string) => void | Promise<void> }
  | { kind: "code"; eyebrow: string; title: string; done: (code: string[]) => void | Promise<void> }
  | {
      kind: "phone";
      /** What the phone signs in to. */
      form: "steam" | "cheevos";
      title: string;
      info: PhoneFormInfo;
      /** The on-screen keyboard instead. */
      typeHere: () => void | Promise<void>;
      done?: () => void;
    };

/** The page starts again (language): back in the settings section the player was in. */
export function reloadInSettings(): void {
  sessionStorage.setItem(REOPEN, "settings");
  location.reload();
}
const REOPEN = "gu.reopen";

let nextKey = 1;

/** Interface state shared by every view. */
/** What the game screen shows. */
export interface GameOnScreen {
  id: number;
  name: string;
  /** Name of the host the game runs on. */
  host: string | null;
  emulator: string | null;
  step: RemoteLaunchEvent["state"]["step"];
}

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
  toast = $state<{ text: string; n: number; action?: { label: string; run: () => void } } | null>(null);
  backdrop = $state<{ url: string; soft: boolean } | null>(null);
  preview = $state<{ id: number; delay: number } | null>(null);
  previewPlaying = $state(false);
  /** Key of the game page that took over the home preview (it keeps playing, no restart). */
  handoff = $state<number | null>(null);
  /** The GameUnite window is the one in front: sounds only then. */
  focused = $state(true);
  pad = $state<{ kind: PadKind; name: string } | null>(null);
  /** Layout picked from the window's space (`lib/screen.ts`); markup changes only in `narrow`. */
  format = $state<Format>("salon");
  /** The game editor: the focused field was changed by hand and can go back. */
  canReset = $state(false);
  /** The page on screen is scrolled away from its top. */
  scrolled = $state(false);
  /** The primary pointer is a finger (phone, tablet); see `touchOnly`. */
  coarsePointer = $state(false);
  /** The kind of the last input (finger or stylus, mouse, key, pad); see `touchOnly`. */
  lastInput = $state<LastInput>(null);
  /** Sends a command as the gamepad would (set by App: tapped hints use it). */
  sendNav: ((n: Nav) => void) | null = null;
  confirmEast = $state(true);
  inGame = $state(false);
  /** Android put the app in the background: previews stop and the interface sleeps. */
  paused = $state(false);
  query = $state("");
  focus = $state<{ game?: number; key?: boolean; hasVideo?: boolean; adjust?: boolean; plays?: boolean }>({});
  modal = $state<Modal | null>(null);
  /** Game being played. */
  session = $state<{ id: number; name: string; emulator?: string | null } | null>(null);
  /** Last game ended normally (session panel). */
  ended = $state<Ended | null>(null);
  /** Game started on a host: from the connection to the end of the stream. */
  remoteLaunch = $state<RemoteLaunchEvent | null>(null);
  /** That host was asleep. */
  woken = $state(false);
  pauseInterface = true;
  startHidden = false;
  mode = $state<Mode>("full");
  /** Text typed in the text dialog. */
  text = $state("");
  /** Keys typed in the code dialog. */
  code = $state<string[]>([]);
  /** Collections changed (created, renamed, filled…): the views listing them reload. */
  collectionsVersion = $state(0);
  showHiddenCollections = $state(false);
  /** Hidden games come back in lists, greyed (Full mode only). */
  showHiddenGames = $state(false);
  /** Bumped after a game was edited: its page reloads. */
  editVersion = $state(0);
  /** A view that reads the gamepad itself (editor, manual): true when it used the command. */
  navHook: ((n: Nav) => boolean) | null = null;
  /** Capture dialog: receives the next key typed. */
  captureKey: ((e: KeyboardEvent) => void) | null = null;
  /** The focused list is sorted by name: LT / RT jump between letters. */
  letters = $state(false);
  saver = $state<{ video: boolean; games: GameSummary[]; i: number } | null>(null);
  saverDelayMin = 10;
  /** settings.json as the core has it (null until read). */
  settings = $state<Settings | null>(null);
  inputMap = $state<InputMap | null>(null);
  theme = $state<ThemeView | null>(null);
  /** What this platform can do; read once at start-up. */
  capabilities = $state<Capabilities | null>(null);
  /** home.json changed (editor or by hand): the home reloads. */
  homeVersion = $state(0);
  /** Lists of the settings screen to read again (themes, collections…). */
  settingsVersion = $state(0);
  settingsSection = $state<SectionId>(SECTIONS[0]);
  /** Upright phone: the section fills the screen, over the list of sections. */
  settingsIn = $state(false);
  /** Extra hints a view adds while it is open. */
  extraHints = $state<[Action, string][]>([]);
  /** Latest scraper progress, for the discreet indicator. */
  scrapeStatus = $state<ScrapeStatus | null>(null);
  /** The download queue, kept by the `downloads-changed` event. */
  downloads = $state<Queue>({ items: [], completed: [] });
  /** The paired hosts' download queues, polled while the app runs (R4). */
  hostDownloads = $state<HostDownloadsView[]>([]);
  /** Set by App: gives the focus to an element. */
  focusEl: (el: HTMLElement) => void = () => {};
  /** Set by App: starts the screensaver now. */
  startSaver: () => void = () => {};

  private soundChosen = false;
  /** Set by App: moves the focus once the DOM has changed. */
  afterChange: (what: "tab" | "push" | "pop" | "modal" | "unmodal", focusContent: boolean) => void = () => {};
  /** Set by App: focuses the active view when nothing visible has the focus. */
  focusFirstIfNone: (prefer?: HTMLElement | null) => void = () => {};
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

  /** Preview sound allowed and the window in front (no double sound with a game). */
  get audible(): boolean {
    return this.sound && this.focused && !this.inGame;
  }

  async open(page: NewPage): Promise<void> {
    const key = nextKey++;
    if (page.kind === "settings") this.settingsIn = false;
    // OK on a home tile whose video plays: the game page goes on with that video.
    if (page.kind === "game" && !this.pages.length && this.previewPlaying && this.preview?.id === page.id)
      this.handoff = key;
    this.pages = [...this.pages, { ...page, key }];
    await tick();
    this.afterChange("push", true);
  }

  /** The page of a game shows another of its copies, the one that now stands for it (D50). */
  showCopy(from: number, to: number): void {
    this.pages = this.pages.map((p) => (p.kind === "game" && p.id === from ? { ...p, id: to } : p));
    this.libraryVersion++;
  }

  /** False when there was no page to close. */
  async back(): Promise<boolean> {
    if (!this.pages.length) return false;
    this.pages = this.pages.slice(0, -1);
    await tick();
    this.afterChange("pop", true);
    return true;
  }

  notify(text: string, action?: { label: string; run: () => void }): void {
    if (text) this.toast = { text, n: Date.now(), action };
  }

  /** The queue as the core just gave it. */
  setDownloads(q: Queue): void {
    this.downloads = q;
  }

  /** Polls the paired hosts; a finished item triggers one library resync. Silent when offline. */
  async refreshRemoteDownloads(): Promise<void> {
    try {
      const next = await api.remoteDownloads();
      const resync = hasFinished(this.hostDownloads, next);
      this.hostDownloads = next;
      if (resync) await api.remoteResync();
    } catch {
      // Offline client or host: the next poll will tell.
    }
  }

  /** Asks a host to install a game of its library (R4). */
  async installOnHost(host: string, game: string, name = host): Promise<void> {
    try {
      await api.remoteInstall(host, game);
      this.notify(t("download.install_on_host_started", { host: name }));
    } catch (e) {
      this.notify(this.errorText(e));
    } finally {
      await this.refreshRemoteDownloads();
    }
  }

  /** Installs an owned store game; the core queues it and opens the store's window. */
  async install(id: number): Promise<void> {
    try {
      this.setDownloads(await api.installGame(id));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** Updates an Epic / GOG game installed by GameUnite (D2). */
  async update(id: number): Promise<void> {
    try {
      this.setDownloads(await api.updateGame(id));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  async openModal(m: Modal): Promise<void> {
    if (m.kind !== "capture" && m.kind !== "code") sfx.play(m.kind === "launch_error" ? "error" : "open");
    if (m.kind === "choice" && this.modal?.kind === "choice" && this.modal.menu) m.menu = true;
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

  async askText(
    title: string,
    value: string,
    ok: (v: string) => void | Promise<void>,
    opts: number | { max?: number; allowEmpty?: boolean; multiline?: boolean; hint?: string; secret?: boolean } = {},
  ): Promise<void> {
    this.text = value;
    await this.openModal({ kind: "text", title, ok, ...(typeof opts === "number" ? { max: opts } : opts) });
  }

  /** A game changed (sheet, images): pages and lists reload, its images too. */
  edited(id: number): void {
    bumpMedia(id);
    this.editVersion++;
    this.libraryVersion++;
  }

  async setHidden(id: number, name: string, hidden: boolean): Promise<void> {
    try {
      await api.setGameHidden(id, hidden);
      this.edited(id);
      this.notify(t(hidden ? "toast.hidden" : "toast.unhidden", { name }));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** Queues games for the scraper; a message says how many. */
  async scrape(
    scope: ScrapeScope,
    name: string,
    opts: { overwrite?: boolean; kinds?: MediaKind[] } = {},
  ): Promise<void> {
    try {
      const n = await api.scrape(scope, opts.overwrite ?? null, opts.kinds ?? null);
      this.notify(t("toast.scrape.queued", { n, name }));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  async askCode(eyebrow: string, title: string, done: (code: string[]) => void | Promise<void>): Promise<void> {
    this.code = [];
    await this.openModal({ kind: "code", eyebrow, title, done });
  }

  /** The last digit typed, taken back. */
  eraseCode(): void {
    if (this.code.length < 4) this.code = this.code.slice(0, -1);
  }

  /** A key of the code dialog; the fourth hands the code over. */
  async codeKey(k: string): Promise<void> {
    const m = this.modal;
    if (m?.kind !== "code" || this.code.length >= 4) return;
    this.code = [...this.code, k];
    if (this.code.length < 4) return;
    const code = this.code;
    await new Promise((r) => setTimeout(r, 150));
    await m.done(code);
  }

  /** Yes or no; B closes the dialog and nothing happens. */
  /** B on the home tabs, or Menu › Quit: asks first, Cancel has the focus. */
  async quitApp(): Promise<void> {
    if (this.capabilities?.platform === "android") {
      await api.moveToBack();
      return;
    }
    if (!(await this.confirm(t("quit.confirm"), t("quit.yes")))) return;
    await api.quitApp();
  }

  confirm(title: string, yes: string): Promise<boolean> {
    return new Promise((resolve) => {
      void this.openModal({
        kind: "choice",
        title,
        options: [
          { id: "no", label: t("common.cancel") },
          { id: "yes", label: yes },
        ],
        pick: async (id) => {
          await this.closeModal();
          resolve(id === "yes");
        },
      });
    });
  }

  /** A refusal code from the core (`name_taken`, `setting_invalid:<path>`…) in words; any
   * other error as it is. */
  errorText(e: unknown): string {
    const s = String(e);
    // Android's folder picker closed without a choice: nothing went wrong, nothing to say.
    if (s.includes("no folder chosen")) return "";
    for (const k of [s, s.split(":")[0]]) {
      const text = t(`error.${k}`);
      if (text !== `error.${k}`) return text;
    }
    return s;
  }

  /** Runs a credential save; when no keyring is unlocked (Linux), offers the encrypted file
   * in GameUnite's config folder and retries once. */
  async withSecretFallback<T>(f: () => Promise<T>): Promise<T> {
    try {
      return await f();
    } catch (e) {
      if (!/secret service|keyring|org\.freedesktop\.secrets/i.test(String(e))) throw e;
      if (!(await this.confirm(t("secrets.fallback.ask"), t("secrets.fallback.yes")))) throw e;
      await api.setSetting("secrets.allowFileFallback", true);
      return await f();
    }
  }

  /** After `reloadInSettings`: the settings again, over the home. */
  async reopen(): Promise<void> {
    if (sessionStorage.getItem(REOPEN) !== "settings") return;
    sessionStorage.removeItem(REOPEN);
    await this.open({ kind: "settings" });
    // The section follows the focus: a new page gives it to the first one.
    this.settingsSection = "interface";
    this.settingsIn = true;
    const el = document.querySelector<HTMLElement>('#views .view:not([hidden]) [data-sec="interface"]');
    if (el) this.focusEl(el);
  }

  /** After a mode change: every view is built again from the home. */
  async resetViews(): Promise<void> {
    this.pages = [];
    this.visited = ["home"];
    this.tab = "home";
    this.libraryVersion++;
    this.collectionsVersion++;
    await tick();
    this.afterChange("tab", true);
  }

  /** In a list: a game shown at random; elsewhere: any game of the catalogue. */
  async surprise(view: Element | null): Promise<void> {
    const ctl = listOf(view);
    if (ctl?.count) return ctl.surprise();
    try {
      const [g] = await api.listGames({ sort: "random", limit: 1 });
      if (g) await this.open({ kind: "game", id: g.id });
      else this.notify(t("surprise.none"));
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** Emulator of a game (game page, quick menu). */
  async pickEmulator(id: number, name: string, after?: () => void | Promise<void>): Promise<void> {
    const choice = await api.emulatorChoice(id).catch(() => null);
    if (!choice) return;
    await this.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setGameEmulator(id, label || null);
          await after?.();
        } catch (e) {
          this.notify(this.errorText(e));
        }
        await this.closeModal();
      },
    });
  }

  /** The emulator of every game of a console. */
  async pickSystemEmulator(system: string, name: string): Promise<void> {
    const choice = await api.systemEmulatorChoice(system).catch(() => null);
    if (!choice) return;
    await this.openModal({
      kind: "choice",
      title: t("choice.emulator.title", { name }),
      options: emulatorOptions(choice),
      pick: async (label) => {
        try {
          await api.setSystemEmulator(system, label || null);
          this.settingsVersion++;
        } catch (e) {
          this.notify(this.errorText(e));
        }
        await this.closeModal();
      },
    });
  }

  /** Mode picker (quick menu). */
  async changeMode(): Promise<void> {
    const modes: Mode[] = ["full", "kiosk", "kid"];
    await this.openModal({
      kind: "choice",
      title: t("mode.title"),
      options: modes.map((m) => ({ id: m, label: t(`mode.${m}`), detail: t(`mode.${m}.detail`), on: m === this.mode })),
      pick: (m) => this.applyMode(m as Mode, null),
    });
  }

  /** Asks the core; the code dialogs follow its answers. */
  async applyMode(mode: Mode, code: string[] | null): Promise<void> {
    let r: ModeChange;
    try {
      r = await api.setMode(mode, code);
    } catch (e) {
      this.notify(this.errorText(e));
      await this.closeModal();
      return;
    }
    switch (r.result) {
      case "ok":
        await this.closeModal();
        if (mode !== this.mode) {
          this.mode = mode;
          this.notify(t(`mode.now.${mode}`));
          await this.resetViews();
        }
        break;
      case "new_code":
        await this.chooseCode((c) => this.applyMode(mode, c));
        break;
      case "code_required":
        await this.askCode(t(`mode.active.${this.mode}`), t("code.enter"), (c) => this.applyMode(mode, c));
        break;
      case "wrong":
        await this.askCode(t("code.wrong", { n: r.left }), t("code.enter"), (c) => this.applyMode(mode, c));
        break;
      case "locked":
        await this.closeModal();
        this.notify(t("code.locked", { s: r.seconds }));
        break;
    }
  }

  /** A new code typed twice, then `done(code)`. */
  async chooseCode(done: (code: string[]) => void | Promise<void>): Promise<void> {
    await this.askCode(t("code.new.eyebrow"), t("code.new"), async (first) => {
      await this.askCode(t("code.new.eyebrow"), t("code.confirm"), async (second) => {
        if (first.join() === second.join()) {
          await done(first);
        } else {
          this.notify(t("code.mismatch"));
          await this.closeModal();
        }
      });
    });
  }

  /** "Change the code…" (Full mode). */
  async newCode(): Promise<void> {
    await this.chooseCode(async (code) => {
      try {
        await api.setCode(code);
        this.notify(t("code.saved"));
      } catch (e) {
        this.notify(this.errorText(e));
      }
      await this.closeModal();
    });
  }

  /** Preview videos: the setting and the theme both allow them. */
  get previewsOn(): boolean {
    return (this.settings?.interface.previews ?? true) && (this.theme?.videos ?? true);
  }

  get previewDelay(): number {
    return this.settings?.interface.previewDelayMs ?? 1300;
  }

  /** The phone layouts, held either way: their game page, settings and manual are their own. */
  get phone(): boolean {
    return this.format === "narrow" || this.format === "pocket";
  }

  /** A tablet: the room of a TV, and a finger for pointer. A pad plugged in changes nothing (D48). */
  get tablet(): boolean {
    return this.format === "salon" && this.coarsePointer;
  }

  /** A tablet or a TV: the same pages, larger on a TV (D56). */
  get roomy(): boolean {
    return this.format === "salon";
  }

  /** The pages of D54 and D55: lists, grids, a game's page that goes on. A handheld keeps its own. */
  get paged(): boolean {
    return this.format !== "medium";
  }

  /** Phones and tablets: a home that scrolls as one page. On a TV the game at the top follows the
   * selection, with its video, and the rows go by under it. */
  get homeScrolls(): boolean {
    return this.phone || this.tablet;
  }

  /** A pad plugged in and used: its on-screen keyboard and its buttons. */
  get padOnly(): boolean {
    return this.pad !== null && !this.touchOnly;
  }

  /** Used with the fingers: nothing is selected, hints are buttons without key names. */
  get touchOnly(): boolean {
    return isTouchOnly({ coarse: this.coarsePointer, pad: this.pad !== null, lastInput: this.lastInput });
  }

  /** What the hints print: the pad plugged in (or the keyboard), its remapped buttons, the
   * glyph style chosen. */
  get glyphs(): GlyphCtx {
    const kind = this.pad?.kind ?? "keyboard";
    const style = this.settings?.input.glyphs ?? "auto";
    const labels = style === "auto" ? (kind === "keyboard" ? "xbox" : kind) : style;
    const actions =
      kind === "keyboard" ? {} : (this.inputMap?.profiles[kind] ?? defaultActions(kind, this.confirmEast));
    return { kind, labels, actions, keys: keyMap(this.settings?.input.keyboard) };
  }

  /** Settings read from the core: what the interface uses at once. */
  applySettings(s: Settings): void {
    const before = this.settings;
    this.settings = s;
    this.confirmEast = s.input.nintendoConfirmEast;
    this.pauseInterface = s.launch.pauseInterface;
    this.saverDelayMin = s.screensaver.delayMin;
    this.showHiddenGames = s.library.showHiddenGames;
    applyDisplay(s.display);
    sfx.enabled = s.interface.uiSounds;
    sfx.volume = s.interface.uiSoundVolume / 100;
    if (!before || before.interface.previewSound !== s.interface.previewSound) this.initSound(s.interface.previewSound);
  }

  /** `always` / `never` decide now; `auto` waits for the first action (WebView rule). */
  initSound(policy: PreviewSound): void {
    if (policy === "auto") {
      this.soundChosen = false;
      return;
    }
    this.soundChosen = true;
    this.sound = policy === "always";
  }

  async reloadTheme(): Promise<void> {
    try {
      const v = await api.theme();
      applyTheme(v);
      void sfx.setThemeSounds(themeSoundUrls(v.theme.sounds));
      this.theme = v;
      if (v.warning) this.notify(t("theme.broken"));
      this.homeVersion++;
    } catch (e) {
      this.notify(this.errorText(e));
    }
  }

  /** LB / RB on the settings screen. */
  async cycleSection(step: number): Promise<void> {
    const groups = sectionGroups(this.capabilities?.platform);
    if (this.format === "narrow" && !this.settingsIn) {
      // An upright phone shows the whole list: from group to group.
      const g = groups.findIndex((x) => x.sections.includes(this.settingsSection));
      this.settingsSection = groups[(g + step + groups.length) % groups.length].sections[0];
    } else {
      const all = groups.flatMap((g) => g.sections);
      const i = all.indexOf(this.settingsSection);
      this.settingsSection = all[(i + step + all.length) % all.length];
    }
    await tick();
    if (this.format === "narrow" && this.settingsIn) {
      const first = document.querySelector<HTMLElement>("#views .view:not([hidden]) .set-panel .fx:not([disabled])");
      if (first) this.focusEl(first);
      return;
    }
    const el = document.querySelector<HTMLElement>(`#views .view:not([hidden]) [data-sec="${this.settingsSection}"]`);
    if (el) this.focusEl(el);
  }

  /** One setting; the interface follows at once. False when refused (the reason is shown). */
  async setSetting(path: string, value: unknown): Promise<boolean> {
    try {
      const r = await api.setSetting(path, value);
      this.applySettings(r.settings);
      if (r.reimport) this.importing = true;
      // Hidden games in or out: the lists already shown reload.
      if (path === "library.showHiddenGames") this.libraryVersion++;
      if (path.startsWith("input.")) this.inputMap = await api.inputMap();
      if (path === "display.theme") await this.reloadTheme();
      if (path === "language") reloadInSettings();
      return true;
    } catch (e) {
      this.notify(this.errorText(e));
      return false;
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

  /** Plays on the paired host: the connecting card follows `remote-launch-step`. */
  async launchRemote(id: number, name: string): Promise<void> {
    try {
      await api.launchRemote(id);
    } catch (e) {
      if (!isFailure(e)) this.notify(t("toast.launch_failed", { name, error: String(e) }));
      else if (e.kind === "already_running") this.notify(t("launch.already", { name: e.message }));
      else await this.launchFailed(e);
    }
  }

  /** Play on the home: where the player chose for this game, here or on the PC that has it. */
  playGame(g: { id: number; name: string }): Promise<void> {
    return this.launch(g.id, g.name);
  }

  /** B on the connecting card: the host is not asked, Moonlight is stopped. */
  /** The game that has the whole screen, starting or running; null: the menus have it.
   * Not for a game that leaves the interface active (`%RUNINBACKGROUND%`, or the setting). */
  get playing(): GameOnScreen | null {
    const r = this.remoteLaunch;
    if (r) return { id: r.id, name: r.name, host: r.host, emulator: null, step: r.state.step };
    const s = this.session;
    if (s && this.inGame) return { id: s.id, name: s.name, host: null, emulator: s.emulator ?? null, step: "playing" };
    return null;
  }

  /** No game any more: the menus come back. */
  gameOver(): void {
    this.session = null;
    this.inGame = false;
    this.remoteLaunch = null;
    this.woken = false;
  }

  remoteStep(e: RemoteLaunchEvent): void {
    const step = e.state.step;
    if (step === "ended" || step === "cancelled" || step === "failed") {
      this.gameOver();
      return;
    }
    if (step === "waking") this.woken = true;
    this.remoteLaunch = e;
  }

  /** The button of the game screen: cancels a launch, closes a running game after a question. */
  async leaveGame(): Promise<void> {
    const game = this.playing;
    if (!game || this.modal) return;
    // Android closes no other app: there the button only brings the menus back.
    if (game.step === "playing" && this.capabilities?.canKillGame !== false) {
      const yes = await this.confirm(t("menu.stop_game", { name: game.name }), t("playing.close"));
      if (!yes || this.playing?.id !== game.id) return;
    }
    // Nothing runs in the core: never keep the player on this screen.
    if (!(await api.stopGame().catch(() => false))) this.gameOver();
  }

  /** The screen of a game that did not start. A missing RetroArch core is installed, then the game
   * starts again with the same emulator. */
  async launchFailed(f: LaunchFailure, emulator: string | null = null): Promise<void> {
    const core = missingCore(f);
    if (!core) return this.openModal({ kind: "launch_error", view: failureView(f) });
    const got = await this.installCore(f, core, false);
    if (got === "done") return this.launch(f.id, f.name, emulator);
    await this.coreChoice(f, core, emulator, got === "failed");
  }

  private async coreChoice(f: LaunchFailure, core: string, emulator: string | null, byHand: boolean): Promise<void> {
    await this.openModal({
      kind: "choice",
      title: t("launch.core.title", { core: f.message }),
      options: coreOptions(f, byHand),
      pick: async (id) => {
        if (id === "install") {
          const got = await this.installCore(f, core, true);
          // Refused: the question stays, with the other emulators.
          if (got === "needs_access") return;
          await this.closeModal();
          if (got === "done") return this.launch(f.id, f.name, emulator);
          return this.coreChoice(f, core, emulator, true);
        }
        // Stays open meanwhile: back from RetroArch, the next step is "it is installed".
        if (id === "open") return api.androidOpenRetroarch();
        await this.closeModal();
        if (id === "ready") {
          await api.retroarchCoreReady(core);
          return this.launch(f.id, f.name);
        }
        return this.launch(f.id, f.name, id.slice("with:".length));
      },
    });
  }

  /** `ask`: Android's question for RetroArch's folder may be shown. */
  private async installCore(f: LaunchFailure, core: string, ask: boolean): Promise<"done" | "failed" | "needs_access"> {
    const allowed = await api.retroarchAllowed(ask).catch(() => null);
    if (allowed === null) return "failed";
    if (!allowed) return "needs_access";
    this.notify(t("launch.core.installing", { core: f.message }));
    if (await api.retroarchInstallCores(core).catch(() => false)) return "done";
    this.notify(t("launch.core.failed", { core: f.message }));
    return "failed";
  }

  async launch(
    id: number,
    name: string,
    emulator: string | null = null,
    mode: "play" | "new" | "continue" = "play",
    location: "local" | "remote" | null = null,
  ): Promise<void> {
    this.notify(t("toast.launching", { name }));
    try {
      await api.launch(id, emulator, mode, location);
    } catch (e) {
      if (!isFailure(e)) this.notify(t("toast.launch_failed", { name, error: String(e) }));
      else if (e.kind === "already_running") this.notify(t("launch.already", { name: e.message }));
      else await this.launchFailed(e, emulator);
    }
  }
}

export const ui = new Ui();
