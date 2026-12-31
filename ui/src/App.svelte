<script lang="ts">
  import { nameView } from "./lib/a11y";
  import { sheet } from "./lib/sheet";
  import { firstShown, isKeyboardKey } from "./lib/touch";
  import { onMount, tick } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { api, events } from "./lib/api";
  import type { Nav } from "./lib/bindings/Nav";
  import type { PairingCode } from "./lib/bindings/PairingCode";
  import { codeKeyOf, isCodeKey } from "./lib/code";
  import { FocusEngine } from "./lib/focus/engine";
  import type { Dir } from "./lib/focus/spatial";
  import { t } from "./lib/i18n";
  import { askMoonlightPin } from "./lib/settings/actions";
  import { FIXED, actionOf, keyMap, keyName } from "./lib/keymap";
  import { quickExitView } from "./lib/launch";
  import { listOf } from "./lib/listctl";
  import { openQuickMenu } from "./lib/quickmenu";
  import { Idle, shouldStart } from "./lib/screensaver";
  import { STEP_ORDER } from "./lib/setup";
  import { sfx } from "./lib/sfx";
  import { systemAccent } from "./lib/theme";
  import { TABS, ui, type Tab } from "./lib/ui.svelte";
  import ChoiceModal from "./components/ChoiceModal.svelte";
  import CaptureModal from "./components/CaptureModal.svelte";
  import CodeModal from "./components/CodeModal.svelte";
  import FilterModal from "./components/FilterModal.svelte";
  import Hints from "./components/Hints.svelte";
  import LaunchError from "./components/LaunchError.svelte";
  import ReportModal from "./components/ReportModal.svelte";
  import PhoneModal from "./components/PhoneModal.svelte";
  import RemoteCode from "./components/RemoteCode.svelte";
  import GameScreen from "./components/GameScreen.svelte";
  import Screensaver from "./components/Screensaver.svelte";
  import SessionEnd from "./components/SessionEnd.svelte";
  import Stage from "./components/Stage.svelte";
  import TextModal from "./components/TextModal.svelte";
  import Toast from "./components/Toast.svelte";
  import BottomNav from "./components/BottomNav.svelte";
  import TopBar from "./components/TopBar.svelte";
  import CollectionPage from "./views/CollectionPage.svelte";
  import Collections from "./views/Collections.svelte";
  import Downloads from "./views/Downloads.svelte";
  import AddGame from "./views/AddGame.svelte";
  import Editor from "./views/Editor.svelte";
  import Emulators from "./views/Emulators.svelte";
  import Favorites from "./views/Favorites.svelte";
  import Game from "./views/Game.svelte";
  import Home from "./views/Home.svelte";
  import HomeEditor from "./views/HomeEditor.svelte";
  import ImportFrontend from "./views/ImportFrontend.svelte";
  import Licenses from "./views/Licenses.svelte";
  import Manual from "./views/Manual.svelte";
  import Organise from "./views/Organise.svelte";
  import Players from "./views/Players.svelte";
  import Roots from "./views/Roots.svelte";
  import Scraper from "./views/Scraper.svelte";
  import Search from "./views/Search.svelte";
  import Settings from "./views/Settings.svelte";
  import Setup from "./views/Setup.svelte";
  import SettingsSub from "./views/SettingsSub.svelte";
  import SystemFiles from "./views/SystemFiles.svelte";
  import SystemPage from "./views/SystemPage.svelte";
  import Systems from "./views/Systems.svelte";
  import SystemsEditor from "./views/SystemsEditor.svelte";
  import Unrecognised from "./views/Unrecognised.svelte";

  let topEl = $state<HTMLElement>();
  let bottomEl = $state<HTMLElement>();
  /** A long press by touch, as Android's own (≈ ViewConfiguration.getLongPressTimeout). */
  const LONG_PRESS_MS = 450;
  const tabsEl = () => (ui.format === "narrow" ? bottomEl : topEl);
  const activeView = () => document.querySelector<HTMLElement>("#views > .view:not([hidden])");

  const engine = new FocusEngine({
    roots: () => {
      const modal = document.querySelector<HTMLElement>("#modal .panel");
      if (modal) return [modal];
      const out: HTMLElement[] = [];
      if (ui.pages.length === 0 && tabsEl()) out.push(tabsEl()!);
      const v = activeView();
      if (v) out.push(v);
      return out;
    },
    onFocus: (el, pointer) => {
      const view = el.closest<HTMLElement>("#views > .view");
      if (view) nameView(view);
      const d = el.dataset;
      ui.focus = {
        game: d.g ? Number(d.g) : undefined,
        key: d.key !== undefined,
        hasVideo: d.video === "1",
        adjust: d.adjust !== undefined,
        plays: d.act === "play" || d.act === "continue",
      };
      if (d.tab && d.tab !== ui.tab) void ui.switchTab(d.tab as Tab);
      ui.letters = false;
      el.dispatchEvent(new CustomEvent("gu-focus", { bubbles: true, detail: { pointer } }));
    },
    marks: () => !ui.touchOnly,
    // Home: the row above is hidden (scrolled past) but stays reachable going up.
    extra: (dir, from) => {
      const v = activeView();
      if (dir !== "up" || !v?.classList.contains("home")) return [];
      const row = from.closest<HTMLElement>(".row");
      if (!row) return [];
      const rows = [...v.querySelectorAll<HTMLElement>(".track > .row")];
      const i = rows.indexOf(row);
      return i > 0 ? [...rows[i - 1].querySelectorAll<HTMLElement>(".fx")] : [];
    },
    align: (el) => {
      const v = el.closest<HTMLElement>(".view") ?? activeView();
      if (!v?.classList.contains("home")) return false;
      v.dispatchEvent(new CustomEvent("gu-align", { detail: el }));
      return true;
    },
  });

  let beforeModal: HTMLElement | null = null;
  /** Code a client must type, shown full screen on the host while it pairs. */
  let pairing = $state<PairingCode | null>(null);
  let pairingTimer: ReturnType<typeof setTimeout> | undefined;
  ui.focusEl = (el) => engine.set(el);
  ui.afterChange = (what, focusContent) => {
    if (what === "modal") {
      if (!engine.cur?.closest("#modal")) beforeModal = engine.cur;
      const m = ui.modal;
      const keep =
        m?.kind === "choice" && m.keep !== undefined
          ? document.querySelector<HTMLElement>(`#modal [data-opt="${CSS.escape(m.keep)}"]`)
          : null;
      if (keep) engine.set(keep);
      else engine.focusFirst();
      return;
    }
    if (what === "unmodal") {
      const prev = beforeModal;
      beforeModal = null;
      if (prev?.isConnected) engine.set(prev);
      else engine.focusFirst();
      return;
    }
    if (what !== "tab" || focusContent) engine.focusFirst();
  };
  ui.focusFirstIfNone = (prefer) => {
    const c = engine.cur;
    if (!c || !c.isConnected || c.closest("[hidden]")) {
      engine.drop();
      // By touch nothing shows a selection: the page stays where the finger left it.
      if (prefer) engine.set(prefer, false, !ui.touchOnly);
      else engine.focusFirst(undefined, !ui.touchOnly);
    }
  };
  ui.focusGame = (id) => {
    if (ui.top?.kind === "game" && ui.top.id === id) return;
    const t0 = performance.now();
    const attempt = () => {
      const el = activeView()?.querySelector<HTMLElement>(`.fx[data-g="${id}"]`);
      if (el) engine.set(el);
      else if (performance.now() - t0 < 2500) requestAnimationFrame(attempt);
    };
    requestAnimationFrame(attempt);
  };

  // The layout swaps with the screen format (turning the phone): give the focus back to the game
  // or the console it was on, else to the current tab's button, else to the first thing.
  let seenFormat = ui.format;
  $effect(() => {
    const f = ui.format;
    if (f === seenFormat) return;
    seenFormat = f;
    const cur = engine.cur;
    const id = ui.tab === "home" && !ui.pages.length && cur?.dataset.g ? Number(cur.dataset.g) : null;
    if (id !== null) {
      void tick().then(() => {
        if (!cur?.isConnected) ui.focusGame(id);
      });
      return;
    }
    const sys = cur?.dataset.sys;
    void tick().then(() => {
      // Starting up (the window goes full screen before the games are there): Home gives the
      // first focus itself once it has loaded, a tab must not take it meanwhile.
      if (!cur && !engine.cur) return ui.focusFirstIfNone();
      const c = engine.cur;
      if (c && c.isConnected && !c.closest("[hidden]")) return;
      const same = sys && activeView()?.querySelector<HTMLElement>(`.fx[data-sys="${CSS.escape(sys)}"]`);
      if (same) {
        engine.drop();
        engine.set(same);
        return;
      }
      const bar = f === "narrow" ? ".bnav" : ".top";
      const btn = ui.pages.length ? null : document.querySelector<HTMLElement>(`${bar} [data-tab="${ui.tab}"]`);
      if (btn) {
        engine.drop();
        engine.set(btn);
      } else ui.focusFirstIfNone();
    });
  });

  const idle = new Idle();

  /** A focus move with its tick, or a thud when nothing is that way. */
  function move(dir: Dir) {
    sfx.play(engine.move(dir) ? "move" : "bump");
  }

  async function startSaver() {
    if (ui.saver || ui.session) return;
    try {
      const s = await api.screensaver();
      if (!s.games.length) return;
      ui.preview = null;
      ui.saver = { video: s.video, games: s.games, i: 0 };
      void api.screensaverEvent(true);
    } catch {
      // Nothing to show: the interface stays as it is.
    }
  }

  /** Any action: the idle time starts over; true when it closed the screensaver. */
  function wake(): boolean {
    idle.touch();
    if (!ui.saver) return false;
    ui.saver = null;
    void api.screensaverEvent(false);
    return true;
  }

  ui.startSaver = () => void startSaver();

  async function back() {
    sfx.play("back");
    if (ui.modal) {
      await ui.closeModal();
      return;
    }
    // Settings: B in a section's details goes back to the section list, then B leaves. By touch the
    // list is beside it: Back leaves, but on an upright phone where the section is a page of its own.
    const upright = ui.top?.kind === "settings" && ui.format === "narrow" && ui.settingsIn;
    if (upright) {
      ui.settingsIn = false;
      await tick();
    }
    const sec =
      upright || (!ui.touchOnly && engine.cur?.closest(".set-panel"))
        ? document.querySelector<HTMLElement>(`#views .view:not([hidden]) [data-sec="${ui.settingsSection}"]`)
        : null;
    if (sec) {
      engine.set(sec);
      return;
    }
    if (await ui.back()) return;
    // By touch there is no focus to bring back to the tabs: Back goes straight to Home.
    if (!ui.touchOnly && !engine.cur?.closest(".top, .bnav")) {
      engine.set(tabsEl()?.querySelector<HTMLElement>(`[data-tab="${ui.tab}"]`) ?? null);
      return;
    }
    if (ui.tab !== "home") {
      await ui.switchTab("home");
      engine.set(tabsEl()?.querySelector<HTMLElement>('[data-tab="home"]') ?? null);
      return;
    }
    // Nothing left to go back to: B (circle) offers to quit, like a console's home.
    await ui.quitApp();
  }

  function cycleTab(step: number) {
    if (ui.top?.kind === "settings" || !ui.pages.length) sfx.play("tab");
    if (ui.top?.kind === "settings") {
      void ui.cycleSection(step);
      return;
    }
    if (ui.pages.length) return;
    const i = TABS.indexOf(ui.tab);
    void ui.switchTab(TABS[(i + step + TABS.length) % TABS.length], true);
  }

  /** Plays a download that just finished, by its library key. */
  async function playKey(key: string) {
    try {
      const [g] = await api.search(key);
      if (g) void ui.launch(g.id, g.name);
    } catch (e) {
      ui.notify(String(e));
    }
  }

  function favKey() {
    if (ui.mode !== "full") return;
    const el = engine.cur?.dataset.g ? engine.cur : activeView()?.querySelector<HTMLElement>("[data-gpage]");
    if (!el?.dataset.g) return;
    sfx.play("toggle");
    void ui.toggleFavorite(Number(el.dataset.g), el.dataset.name ?? "");
  }

  /** The quick menu is about the focused game or collection, else the game page shown. */
  function openMenu() {
    const cur = engine.cur && engine.inRoots(engine.cur) ? engine.cur : null;
    const view = activeView();
    const page = view?.querySelector<HTMLElement>("[data-gpage]") ?? null;
    const g = cur?.dataset.g ? cur : page;
    void openQuickMenu({
      game: g?.dataset.g ? { id: Number(g.dataset.g), name: g.dataset.name ?? "" } : undefined,
      colId: cur?.dataset.col ? Number(cur.dataset.col) : undefined,
      view,
    });
  }

  /** X on the on-screen keyboard: erases the last letter. True when that keyboard has the focus. */
  function eraseLetter(): boolean {
    if (!ui.padOnly) return false;
    if (ui.modal?.kind === "text") ui.text = ui.text.slice(0, -1);
    else if (!ui.modal && ui.tab === "search" && !ui.pages.length && ui.focus.key) ui.query = ui.query.slice(0, -1);
    else return false;
    sfx.play("move");
    return true;
  }

  /** The first element whole on screen, bars left out: where a pad starts after the fingers. */
  function shownFirst(): HTMLElement | null {
    const root = engine.activeView();
    if (!root) return null;
    const css = (sel: string) => {
      const b = document.querySelector<HTMLElement>(sel)?.getBoundingClientRect();
      return b && b.height ? b : null;
    };
    const free = ui.modal
      ? root.getBoundingClientRect()
      : {
          left: 0,
          right: innerWidth,
          // On a phone's or a tablet's home, the picture of the last game goes up behind the bar.
          top: ui.pages.length || (ui.homeScrolls && ui.tab === "home") ? 0 : (css(".top")?.bottom ?? 0),
          bottom: css(".bnav")?.top ?? innerHeight,
        };
    const list = [...root.querySelectorAll<HTMLElement>(".fx")].filter((e) => e.getClientRects().length > 0);
    return firstShown(
      list.map((item) => ({ item, box: item.getBoundingClientRect() })),
      free,
    );
  }

  // From a pad to the fingers the bars move (the buttons' names leave the bottom): only once the
  // finger has done its thing (tap, scroll, long press), or its click would land on what comes
  // under it meanwhile.
  let touching = false;
  let liftTimer: ReturnType<typeof setTimeout> | undefined;
  function byTouch() {
    if (!touching) return;
    touching = false;
    clearTimeout(liftTimer);
    ui.lastInput = "touch";
  }

  /** A pad's button. The first one after the fingers only shows where you are (D48), starting from
   * what is on screen; the game and the screensaver, which have nothing to select, take it. */
  function onPad(n: Nav) {
    byTouch();
    const fingers = ui.touchOnly;
    ui.lastInput = "pad";
    if (!fingers || ui.touchOnly || ui.saver || (ui.playing && !ui.modal) || ui.modal?.kind === "capture") {
      handleNav(n);
      return;
    }
    idle.touch();
    const was = engine.cur;
    void tick().then(() => {
      const seen = was && engine.inRoots(was) && was.getClientRects().length ? [was] : [];
      const box = seen[0]?.getBoundingClientRect();
      // Still in sight where the finger left it: it stays the one.
      const el = box && box.top >= 0 && box.bottom <= innerHeight && ui.modal ? seen[0] : shownFirst();
      if (el) {
        engine.drop();
        engine.set(el, false, false);
      }
      engine.mark(true);
    });
  }

  function handleNav(n: Nav) {
    if (ui.saver) {
      const g = ui.saver.games[ui.saver.i % ui.saver.games.length];
      wake();
      if (n === "accept") void ui.launch(g.id, g.name);
      return;
    }
    idle.touch();
    ui.firstGesture();
    if (ui.modal?.kind === "capture") return;
    if (ui.modal?.kind === "code") {
      if (n === "back") void ui.closeModal();
      else if (isCodeKey(n)) void ui.codeKey(n);
      return;
    }
    if (ui.playing && !ui.modal) {
      // The game has the screen: the menus behind it do not move.
      if (n === "accept" || (n === "back" && ui.playing.step !== "playing")) void ui.leaveGame();
      return;
    }
    if (n === "sound" && eraseLetter()) return;
    if (ui.modal && !["up", "down", "left", "right", "accept", "back"].includes(n)) return;
    if (!ui.modal && ui.navHook?.(n)) return;
    switch (n) {
      case "up":
      case "down":
      case "left":
      case "right":
        // A phone's settings: ◀ ▶ turn a value up and down, B goes back to the list.
        if (ui.phone && ui.focus.adjust && (n === "left" || n === "right") && engine.cur) {
          sfx.play("move");
          engine.cur.dispatchEvent(new CustomEvent("gu-adjust", { detail: n === "right" ? 1 : -1 }));
          break;
        }
        move(n);
        break;
      case "accept":
        // The play button has its own chime (ui.launch).
        if (engine.cur?.dataset.act !== "play") sfx.play("accept");
        engine.activate();
        break;
      case "back":
        void back();
        break;
      case "favorite":
        favKey();
        break;
      case "sound":
        // Only the sound: the downloads page is in the top bar and the quick menu.
        ui.toggleSound();
        break;
      case "tab_prev":
        cycleTab(-1);
        break;
      case "tab_next":
        cycleTab(1);
        break;
      case "page_prev":
        sfx.play("move");
        listOf(activeView())?.jump(-1);
        break;
      case "page_next":
        sfx.play("move");
        listOf(activeView())?.jump(1);
        break;
      case "select":
        sfx.play("accept");
        void ui.surprise(activeView());
        break;
      case "menu":
        openMenu();
        break;
      default:
        break;
    }
  }

  async function toggleFullscreen() {
    const w = getCurrentWindow();
    await w.setFullscreen(!(await w.isFullscreen()));
  }

  const DIRS: Record<string, Dir> = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down" };

  /** Keys a view with its own commands (editor, manual) can use. */
  const KEY_NAV: Record<string, Nav> = {
    ArrowLeft: "left",
    ArrowRight: "right",
    ArrowUp: "up",
    ArrowDown: "down",
    Enter: "accept",
    PageUp: "tab_prev",
    PageDown: "tab_next",
    "+": "page_next",
    "-": "page_prev",
    x: "sound",
    X: "sound",
    Delete: "sound",
  };

  function onKey(e: KeyboardEvent) {
    if (isKeyboardKey(e.key)) ui.lastInput = "key";
    // AltGr (Ctrl + Alt under Windows) types @ # { [ | on a French keyboard: a character, not a shortcut.
    const altGr = e.ctrlKey && e.altKey && !e.metaKey && e.key.length === 1;
    if (!altGr && (e.ctrlKey || e.metaKey || e.altKey)) return;
    // A text field (search or a name without a pad) gets its keys from the system keyboard:
    // only Escape, Enter and up / down still move between the field and the page.
    const field = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement;
    if (field && !["Escape", "ArrowUp", "ArrowDown"].includes(e.key) && !(e.key === "Enter" && !ui.modal)) return;
    if (field && e.key === "Enter") {
      (e.target as HTMLElement).blur();
      return;
    }
    if (ui.modal?.kind === "capture") {
      e.preventDefault();
      if (ui.captureKey) ui.captureKey(e);
      else if (e.key === "Escape") void ui.closeModal();
      return;
    }
    if (ui.saver) {
      e.preventDefault();
      const g = ui.saver.games[ui.saver.i % ui.saver.games.length];
      wake();
      if (e.key === "Enter") void ui.launch(g.id, g.name);
      return;
    }
    idle.touch();
    const action: string | null = FIXED[e.key] ?? actionOf(keyMap(ui.settings?.input.keyboard), keyName(e));
    if (action === "fullscreen") {
      e.preventDefault();
      void toggleFullscreen();
      return;
    }
    if (ui.playing && !ui.modal) {
      e.preventDefault();
      if (action === "accept" || action === "back") handleNav(action);
      return;
    }
    if (action === "menu") {
      e.preventDefault();
      if (!ui.modal) openMenu();
      return;
    }
    ui.firstGesture();
    if (ui.modal?.kind === "code") {
      e.preventDefault();
      if (e.key === "Escape" || (e.key === "Backspace" && !ui.code.length)) void ui.closeModal();
      else if (e.key === "Backspace") ui.eraseCode();
      else {
        const k = codeKeyOf(e.key, e.shiftKey);
        if (k) void ui.codeKey(k);
      }
      return;
    }
    const m = ui.modal;
    if (m?.kind === "text" && !DIRS[e.key] && e.key !== "Enter" && e.key !== "Escape") {
      e.preventDefault();
      if (e.key === "Backspace") ui.text = ui.text.slice(0, -1);
      else if (e.key.length === 1) ui.text = (ui.text + e.key).slice(0, m.max ?? 60);
      return;
    }
    if (m) {
      const dir = DIRS[e.key] ?? (e.key === "Tab" ? (e.shiftKey ? "up" : "down") : undefined);
      if (dir) {
        e.preventDefault();
        move(dir);
      } else if (action === "accept" || action === "back") {
        e.preventDefault();
        handleNav(action);
      }
      return;
    }
    // A button out of the selection (Back) that a screen reader went to: its own click.
    if (action === "accept" && e.target instanceof HTMLButtonElement && !e.target.matches(".fx")) return;
    const hooked = KEY_NAV[e.key];
    if (hooked && ui.navHook?.(hooked)) {
      e.preventDefault();
      return;
    }
    // Search counts as open as soon as a letter asked for it: switchTab is asynchronous, and the
    // next letters (typed fast, or slower WebView2 on Windows) must not become shortcuts meanwhile.
    const inSearch = (ui.tab === "search" || openingSearch) && ui.pages.length === 0;
    if (inSearch && e.key === "Backspace") {
      e.preventDefault();
      ui.query = ui.query.slice(0, -1);
      return;
    }
    if (inSearch && e.key.length === 1) {
      e.preventDefault();
      ui.query = (ui.query + e.key.toLowerCase()).slice(0, 40);
      return;
    }
    if (action) {
      e.preventDefault();
      handleNav(action as Nav);
      return;
    }
    if (/^[a-z0-9]$/i.test(e.key) && ui.pages.length === 0) {
      // A letter typed anywhere opens the search (spec Â§7.1).
      e.preventDefault();
      ui.query = e.key.toLowerCase();
      openingSearch = true;
      void ui.switchTab("search", true).finally(() => (openingSearch = false));
    }
  }
  let openingSearch = false;

  let lastPointer: { x: number; y: number } | null = null;
  function onPointerMove(e: PointerEvent) {
    if (e.pointerType === "touch") return;
    // The first event only tells where the cursor is: a window opening under a still cursor
    // (and Chromium's synthetic moves after a layout) must not take the focus. On the screen, not
    // in the page: going full screen moves the page under a still cursor.
    if (!lastPointer) {
      lastPointer = { x: e.screenX, y: e.screenY };
      return;
    }
    const dist = Math.hypot(e.screenX - lastPointer.x, e.screenY - lastPointer.y);
    if (dist === 0) return;
    lastPointer = { x: e.screenX, y: e.screenY };
    if (dist > 8 && wake()) return;
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx");
    if (!el || !engine.inRoots(el)) return;
    engine.set(el, true);
    if (el.classList.contains("tile")) {
      const b = el.getBoundingClientRect();
      const x = (e.clientX - b.left) / b.width;
      const y = (e.clientY - b.top) / b.height;
      el.style.setProperty("--ry", `${(x - 0.5) * 10}deg`);
      el.style.setProperty("--rx", `${(0.5 - y) * 10}deg`);
      el.style.setProperty("--gx", `${x * 100}%`);
      el.style.setProperty("--gy", `${y * 100}%`);
    }
  }

  // A long press on a game or a collection, by touch: its options (Android's usual gesture).
  let pressTimer: ReturnType<typeof setTimeout> | null = null;
  let pressAt: { x: number; y: number } | null = null;
  let pressFired = false;
  function cancelPress() {
    if (pressTimer) clearTimeout(pressTimer);
    pressTimer = null;
    pressAt = null;
  }
  function onPressStart(e: PointerEvent) {
    cancelPress();
    pressFired = false;
    if (e.pointerType !== "touch" && e.pointerType !== "pen") return;
    if (ui.modal) return;
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx[data-g], .fx[data-col]");
    if (!el || !engine.inRoots(el)) return;
    pressAt = { x: e.clientX, y: e.clientY };
    pressTimer = setTimeout(() => {
      pressTimer = null;
      pressFired = true;
      navigator.vibrate?.(12);
      byTouch();
      engine.set(el, true);
      openMenu();
    }, LONG_PRESS_MS);
  }
  function onPressMove(e: PointerEvent) {
    if (pressAt && Math.hypot(e.clientX - pressAt.x, e.clientY - pressAt.y) > 10) cancelPress();
  }

  function onContextMenu(e: Event) {
    if (ui.touchOnly && !(e.target as Element | null)?.closest("input, textarea")) e.preventDefault();
  }

  /** The window comes back to the front: the system gives its focus to what had it, not to what
   * the mouse has selected since. */
  let returning = false;
  function onWindowFocus() {
    returning = true;
    setTimeout(() => {
      returning = false;
      engine.restore();
    });
  }

  /** A screen reader or the system moved the focus by itself: the selection goes with it. */
  function onFocusIn(e: FocusEvent) {
    if (ui.saver || wokeByTouch || returning) return;
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx");
    if (el && el !== engine.cur && engine.inRoots(el)) engine.set(el, true);
  }

  // Capture phase: the focus moves before the button's own action runs.
  function onClickCapture(e: MouseEvent) {
    if (pressFired) {
      // The click that ends a long press does not open the game too.
      pressFired = false;
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (wake() || wokeByTouch) {
      wokeByTouch = false;
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    ui.firstGesture();
    const el = (e.target as Element | null)?.closest<HTMLElement>(".fx");
    if (el && engine.inRoots(el)) {
      // A synthetic click (A on the pad) already played its sound.
      if (e.detail > 0 && el.dataset.act !== "play") sfx.play("accept");
      engine.set(el, true);
    } else if ((e.target as Element | null)?.closest("button")) {
      // Back, a hint: the keyboard's Enter stays for the selection, not for what was clicked.
      void tick().then(() => engine.restore());
    }
  }

  let lastWheel = 0;
  function onWheel(e: WheelEvent) {
    if (wake()) return;
    if (ui.homeScrolls || !activeView()?.classList.contains("home") || Math.abs(e.deltaY) < Math.abs(e.deltaX)) return;
    e.preventDefault();
    const now = Date.now();
    if (now - lastWheel < 260) return;
    lastWheel = now;
    move(e.deltaY > 0 ? "down" : "up");
  }

  /** The tap that leaves the screensaver only does that: its click must not open what is below. */
  let wokeByTouch = false;
  const onTouchStart = () => {
    wokeByTouch = wake();
  };

  /** Android: explained before its settings open; coming back starts the installs. */
  function askInstallPermission(names: string[]) {
    void ui.openModal({
      kind: "choice",
      title: t("emu.android.permissionTitle", { name: names.join(", ") }),
      options: [
        { id: "open", label: t("emu.android.permission.open"), detail: t("emu.android.needsPermission") },
        { id: "later", label: t("assistant.emu.later") },
      ],
      pick: async (id) => {
        await ui.closeModal();
        if (id === "later") await api.androidDropWaitingInstalls();
        else await api.androidOpenUnknownSources();
      },
    });
  }

  onMount(() => {
    ui.sendNav = handleNav;
    // Fingers (phone, tablet): the hints become buttons. The last input decides; before any,
    // the primary pointer does.
    const coarse = matchMedia("(pointer: coarse)");
    const pointer = () => (ui.coarsePointer = coarse.matches);
    pointer();
    coarse.addEventListener("change", pointer);
    const lastPointer = (e: PointerEvent) => {
      if (e.pointerType === "touch" || e.pointerType === "pen") touching = true;
      else if (e.pointerType === "mouse") ui.lastInput = "mouse";
      if (touching && ui.touchOnly) byTouch();
    };
    const lifted = () => {
      clearTimeout(liftTimer);
      if (touching) liftTimer = setTimeout(byTouch, 300);
    };
    document.addEventListener("pointerdown", lastPointer, true);
    document.addEventListener("click", byTouch, true);
    document.addEventListener("pointercancel", byTouch, true);
    document.addEventListener("pointerup", lifted, true);
    const showPairing = (p: PairingCode) => {
      pairing = p;
      clearTimeout(pairingTimer);
      pairingTimer = setTimeout(() => (pairing = null), 125_000);
    };
    const pairingListener = events.remotePairingCode(showPairing);
    // A request that came before this page listened (GameUnite was starting) still has its code.
    void pairingListener
      .then(() => api.remotePairingPending())
      .then((p) => {
        if (p && !pairing) showPairing(p);
      })
      .catch(() => {});
    const libraryListener = events.libraryChanged((r) => {
      ui.importing = false;
      if (!r.ok) {
        ui.notify(t("import.failed", { error: r.error ?? "" }));
        return;
      }
      ui.libraryVersion++;
      if (r.added || r.removed) ui.notify(t("import.done", { added: r.added, removed: r.removed }));
    });
    // The first import may have ended before this page listened: "Reading the library" would
    // stay for ever.
    void libraryListener
      .then(() => api.importRunning())
      .then((running) => {
        if (running || !ui.importing) return;
        ui.importing = false;
        ui.libraryVersion++;
      })
      .catch(() => {});
    const unlisten = [
      events.nav(onPad),
      events.systemBack(() => handleNav("back")),
      events.padChanged((p) => (ui.pad = p.connected ? { kind: p.kind, name: p.name } : null)),
      libraryListener,
      events.gameStarted((s) => {
        wake();
        ui.session = { id: s.id, name: s.name, emulator: s.emulator };
        ui.inGame = !s.background && ui.pauseInterface;
        s.messages.forEach((m) => ui.notify(m));
      }),
      events.gameEnded((e) => {
        ui.gameOver();
        ui.libraryVersion++;
        if (e.quickExit) {
          void ui.openModal({ kind: "launch_error", view: quickExitView(e) });
        } else {
          ui.ended = e;
          ui.focusGame(e.id);
        }
      }),
      events.gameAbandoned((name) => {
        ui.gameOver();
        ui.libraryVersion++;
        ui.notify(t("toast.game_abandoned", { name }));
      }),
      events.launchFailed((f) => void ui.launchFailed(f)),
      events.toast((m) => ui.notify(m)),
      events.homeChanged(() => ui.homeVersion++),
      events.updateAvailable((u) => ui.notify(t("update.available", { v: u.version }))),
      events.emulatorUpdates((list) =>
        ui.notify(t("emu.updates.toast", { names: list.map((u) => u.name).join(", ") })),
      ),
      events.scrapeProgress((x) => (ui.scrapeStatus = x)),
      pairingListener,
      events.remoteMoonlightPin((ask) => void askMoonlightPin(ask)),
      events.remoteMoonlightWaiting((w) => ui.notify(t("setup.remote.moonlight.waiting", { host: w.host }))),
      events.remoteDevicesChanged(() => ui.settingsVersion++),
      events.remoteHostsChanged(() => ui.settingsVersion++),
      events.remoteLaunchStep((e) => ui.remoteStep(e)),
      events.installFailed((f) => ui.notify(t("emu.install.failed", { name: f.name, error: f.message }))),
      events.installPermission(askInstallPermission),
      events.downloadsChanged((q) => ui.setDownloads(q)),
      events.downloadFinished((d) => {
        ui.notify(t("download.ready", { name: d.name }), {
          label: t("download.play"),
          run: () => void playKey(d.key),
        });
      }),
      // Android lifecycle: previews stop and the interface sleeps while the app is away.
      events.appPaused(() => {
        ui.paused = true;
        ui.preview = null;
      }),
      events.appResumed(() => {
        ui.paused = false;
        if (ui.capabilities?.platform === "android") void api.androidResumed();
      }),
      // Another window in front (a game, a browser): GameUnite goes quiet.
      getCurrentWindow().onFocusChanged(({ payload }) => (ui.focused = payload)),
    ];
    void getCurrentWindow()
      .isFocused()
      .then((f) => (ui.focused = f))
      .catch(() => {});
    document.addEventListener("pointermove", onPointerMove);
    document.addEventListener("focusin", onFocusIn);
    document.addEventListener("click", onClickCapture, true);
    document.addEventListener("wheel", onWheel, { passive: false });
    document.addEventListener("touchstart", onTouchStart, { passive: true });
    document.addEventListener("pointerdown", onPressStart, true);
    document.addEventListener("pointermove", onPressMove, true);
    document.addEventListener("pointerup", cancelPress, true);
    document.addEventListener("pointercancel", cancelPress, true);
    // The WebView's own long-press menu (copy, share…) never shows over GameUnite.
    document.addEventListener("contextmenu", onContextMenu);
    const saverTimer = setInterval(() => {
      if (
        shouldStart({
          idleMs: idle.idleMs(),
          delayMin: ui.saverDelayMin,
          playing: ui.session !== null,
          visible: document.visibilityState === "visible",
          running: ui.saver !== null,
        })
      ) {
        void startSaver();
      }
    }, 5000);
    // Started by --launch / --continue: the core shows the window when the game ends.
    if (!ui.startHidden) void api.showMainWindow();
    void api
      .downloads()
      .then((q) => ui.setDownloads(q))
      .catch(() => {})
      .finally(() => void ui.refreshRemoteDownloads());
    // The hosts' queues, for the tiles while the Downloads screen is closed (R4).
    const remoteTimer = setInterval(() => void ui.refreshRemoteDownloads(), 5000);
    void ui.reopen();
    // First run: the setup opens by itself until every step was answered.
    void api
      .setupState()
      .then((s) => {
        if (STEP_ORDER.some((step) => !s.steps[step])) void ui.open({ kind: "setup" });
      })
      .catch(() => {})
      .finally(() => (decided = true));
    return () => {
      unlisten.forEach((p) => p.then((f) => f()));
      clearInterval(saverTimer);
      clearInterval(remoteTimer);
      clearTimeout(pairingTimer);
      document.removeEventListener("click", byTouch, true);
      document.removeEventListener("pointercancel", byTouch, true);
      document.removeEventListener("pointerup", lifted, true);
      clearTimeout(liftTimer);
      document.removeEventListener("pointermove", onPointerMove);
      document.removeEventListener("focusin", onFocusIn);
      document.removeEventListener("click", onClickCapture, true);
      document.removeEventListener("wheel", onWheel);
      document.removeEventListener("touchstart", onTouchStart);
      document.removeEventListener("pointerdown", onPressStart, true);
      document.removeEventListener("pointermove", onPressMove, true);
      document.removeEventListener("pointerup", cancelPress, true);
      document.removeEventListener("pointercancel", cancelPress, true);
      document.removeEventListener("contextmenu", onContextMenu);
      cancelPress();
    };
  });

  // Android: its navigation bar (Back) stays on screen while the fingers are used, out of a game (D51).
  $effect(() => {
    const on = !ui.touchOnly || ui.playing !== null;
    if (ui.capabilities?.platform === "android") void api.setImmersive(on).catch(() => {});
  });

  // The game's screen took the system's focus: the selection gets it back once it is gone.
  let covered = false;
  $effect(() => {
    const on = ui.playing !== null;
    if (covered && !on) void tick().then(() => engine.restore());
    covered = on;
  });

  // Android: the orientation setting, at start and whenever it changes.
  $effect(() => {
    const mode = ui.settings?.interface.orientation;
    if (mode && ui.capabilities?.platform === "android") void api.setOrientation(mode).catch(() => {});
  });

  // The home preview stops as soon as the home is not shown, unless the game page shown took
  // it over (OK while its video played).
  $effect(() => {
    const top = ui.top;
    const kept = top?.kind === "game" && top.key === ui.handoff && ui.preview?.id === top.id;
    if (!kept) ui.handoff = null;
    if (kept) return;
    if (ui.paused || ui.tab !== "home" || ui.pages.length) ui.preview = null;
  });

  $effect(() => {
    document.body.classList.toggle("ingame", ui.inGame);
    // During a game the interface sleeps: no sound, the audio device is let go.
    sfx.sleep(ui.inGame || ui.paused);
  });

  // `theme.css` can target a view: the current tab, or the kind of the open page.
  $effect(() => {
    document.body.dataset.view = ui.pages.length ? (ui.top?.kind ?? ui.tab) : ui.tab;
  });

  $effect(() => {
    sfx.allowed = ui.focused && !ui.inGame && !ui.paused;
  });

  $effect(() => {
    document.body.classList.toggle("handoff", ui.handoff !== null && ui.previewPlaying && ui.top?.key === ui.handoff);
  });

  // Fingers: Android-style options (bottom sheets, ⋮), see styles/touch.css.
  $effect(() => {
    document.documentElement.toggleAttribute("data-touch", ui.touchOnly);
    document.documentElement.toggleAttribute("data-pad", ui.padOnly);
    document.documentElement.toggleAttribute("data-tablet", ui.tablet);
    engine.mark(!ui.touchOnly);
  });

  /** A page scrolled under the Back button and the status bar: they get a background. */
  function onScroll(e: Event): void {
    const el = e.target as HTMLElement;
    if (el.matches?.(".scroller, .editor, .scraper")) ui.scrolled = el.scrollTop > 24;
  }
  // Another page, another position: a hidden page keeps its own.
  $effect(() => {
    void ui.pages.length;
    void ui.tab;
    void tick().then(() => {
      const open = document.querySelector("#views > .view:not([hidden])");
      const el = open?.querySelector(".scroller, .editor, .scraper");
      ui.scrolled = (el?.scrollTop ?? 0) > 24;
    });
  });
  const bnavOn = $derived(ui.format === "narrow" && !ui.pages.length);
  $effect(() => {
    if (bnavOn) document.documentElement.setAttribute("data-bnav", "");
    else document.documentElement.removeAttribute("data-bnav");
    return () => document.documentElement.removeAttribute("data-bnav");
  });

  /** The home or the setup: known. On a slow device the home showed first, for a few seconds. */
  let decided = $state(false);

  /** The page has a header of its own, with its Back arrow. */
  const ownBack = $derived(ui.phone && ["settings", "manual"].includes(ui.top?.kind ?? ""));
  const veilOn = $derived(ui.pages.length ? ui.top?.kind !== "game" : ui.tab !== "home");
</script>

<svelte:window onkeydown={onKey} onfocus={onWindowFocus} />

<!-- The setup hides the whole picture: blurring it would be work for nothing. -->
<Stage veiled={veilOn && ui.top?.kind !== "setup"} />
<div class="veil" class:on={veilOn}></div>
<TopBar bind:el={topEl} gone={ui.pages.length > 0} />
{#if ui.pages.length && (!ui.pad || ui.coarsePointer || ui.touchOnly || (ui.roomy && ui.top?.kind !== "setup")) && !ownBack}
  <!-- Like Android's toolbars, the same as B: always there on a touch screen, and without a pad. -->
  <button class="page-back" aria-label={t("hint.back")} title={t("hint.back")} onclick={() => ui.sendNav?.("back")}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
  </button>
{/if}
{#if ui.format === "narrow" || ui.format === "pocket"}
  <!-- What scrolls under the title, the Back button and the status bar fades out. -->
  <div class="page-shade" class:on={ui.scrolled} aria-hidden="true"></div>
{/if}
{#if bnavOn}
  <BottomNav bind:el={bottomEl} />
{/if}

<div id="views" class:undecided={!decided} onscrollcapture={onScroll} inert={ui.playing !== null}>
  {#each ui.visited as name (name)}
    <section class="view {name === 'home' ? 'home' : 'page'}" hidden={ui.pages.length > 0 || ui.tab !== name}>
      {#if name === "home"}
        <Home />
      {:else if name === "systems"}
        <Systems />
      {:else if name === "collections"}
        <Collections />
      {:else if name === "favorites"}
        {#key ui.favViewKey}<Favorites />{/key}
      {:else}
        <Search />
      {/if}
    </section>
  {/each}
  {#each ui.pages as p, i (p.key)}
    <section
      class="view {p.kind === 'game' ? 'game' : p.kind === 'manual' ? 'manual-view' : 'page sub'}"
      hidden={i !== ui.pages.length - 1}
      use:systemAccent={{ system: p.kind === "system" ? p.id : null, accents: ui.theme?.theme.accents }}
    >
      {#if p.kind === "system"}
        <SystemPage id={p.id} />
      {:else if p.kind === "collection"}
        <CollectionPage id={p.id} />
      {:else if p.kind === "edit"}
        <Editor id={p.id} active={i === ui.pages.length - 1} />
      {:else if p.kind === "scraper"}
        <Scraper />
      {:else if p.kind === "emulators"}
        <Emulators />
      {:else if p.kind === "emulator"}
        <Emulators id={p.id} />
      {:else if p.kind === "system_files"}
        <SystemFiles />
      {:else if p.kind === "manual"}
        <Manual id={p.id} active={i === ui.pages.length - 1} />
      {:else if p.kind === "licenses"}
        <Licenses active={i === ui.pages.length - 1} />
      {:else if p.kind === "settings"}
        <Settings />
      {:else if p.kind === "settings_sub"}
        <SettingsSub sub={p.sub} title={p.title} />
      {:else if p.kind === "home_editor"}
        <HomeEditor />
      {:else if p.kind === "systems_editor"}
        <SystemsEditor />
      {:else if p.kind === "roots"}
        <Roots />
      {:else if p.kind === "unrecognised"}
        <Unrecognised />
      {:else if p.kind === "organise"}
        <Organise rootId={p.rootId} />
      {:else if p.kind === "add_game"}
        <AddGame id={p.id ?? null} />
      {:else if p.kind === "import_frontend"}
        <ImportFrontend />
      {:else if p.kind === "players"}
        <Players />
      {:else if p.kind === "downloads"}
        <Downloads />
      {:else if p.kind === "setup"}
        <Setup only={p.only} />
      {:else}
        <Game id={p.id} pkey={p.key} active={i === ui.pages.length - 1} />
      {/if}
    </section>
  {/each}
</div>

<Hints />
<Toast />

{#if ui.modal}
  {@const m = ui.modal}
  <!-- A tap beside the panel closes it (a menu, a choice), like Android's sheets and dialogs. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div
    id="modal"
    class="modal-wrap"
    class:drawer={m.kind === "choice"}
    class:corner={m.kind === "choice" && m.menu}
    use:sheet={{
      on: () => ui.touchOnly && ui.format !== "pocket" && ui.modal?.kind !== "capture",
      close: () => void ui.closeModal(),
    }}
    onclick={(e) => {
      if (e.target === e.currentTarget && m.kind !== "capture") void ui.closeModal();
    }}
  >
    {#if m.kind === "choice"}<ChoiceModal {m} />{:else if m.kind === "text"}<TextModal
        {m}
      />{:else if m.kind === "code"}<CodeModal {m} />{:else if m.kind === "filter"}<FilterModal
        {m}
      />{:else if m.kind === "capture"}<CaptureModal {m} />{:else if m.kind === "report"}<ReportModal
        {m}
      />{:else if m.kind === "launch_error"}<LaunchError view={m.view} />{:else if m.kind === "phone"}<PhoneModal
        {m}
      />{/if}
  </div>
{/if}
{#if ui.saver}<Screensaver />{/if}
{#if pairing}<RemoteCode code={pairing.code} client={pairing.client} />{/if}
<GameScreen />
<SessionEnd />
