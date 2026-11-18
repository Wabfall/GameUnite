<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, events } from "../lib/api";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SetupState } from "../lib/bindings/SetupState";
  import type { Step } from "../lib/bindings/Step";
  import { t } from "../lib/i18n";
  import {
    availableWays,
    defaultAnswers,
    detectedWays,
    firstScreen,
    hasExisting,
    nextScreen,
    previousScreen,
    progress,
    SCREEN_STEPS,
    screenOf,
    screensFor,
    STEP_ORDER,
    type Screen,
    type Way,
  } from "../lib/setup";
  import { ui } from "../lib/ui.svelte";
  import Emulators from "../components/setup/Emulators.svelte";
  import Host from "../components/setup/Host.svelte";
  import Profile from "../components/setup/Profile.svelte";
  import Remote from "../components/setup/Remote.svelte";
  import Roms from "../components/setup/Roms.svelte";
  import Stores from "../components/setup/Stores.svelte";
  import Summary from "../components/setup/Summary.svelte";
  import Welcome from "../components/setup/Welcome.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  /** Settings › Setup reopens one step (a failed one): only its screen is shown. */
  let { only = null }: { only?: Step | null } = $props();

  let setup = $state<SetupState>({ steps: {}, answers: {} });
  let infos = $state<Record<string, any>>({});
  let answers = $state<Record<string, any>>({});
  let current = $state<Screen | null>(null);
  let busy = $state(false);
  /** A folder is being chosen with the controller: what to do with it. */
  let picking = $state<((path: string) => void) | null>(null);
  /** Steps the user changed by hand: new information no longer replaces their answers. */
  const touched = new Set<Step>();
  /** The detections that tick the ways of playing (drives, stores, network). */
  let detecting: Promise<unknown> = Promise.resolve();
  /** Continue waits for a detection or a scan to end. */
  let waiting = $state(false);
  /** The detections are still running: the profile says so. */
  let searching = $state(true);

  const caps = $derived(ui.capabilities);
  const ways = $derived((answers.profile?.ways ?? []) as Way[]);
  const screens = $derived(only ? [screenOf(only)] : screensFor(ways, caps));
  const pos = $derived(current ? progress(screens, current) : { index: 1, total: screens.length });
  const previous = $derived(current ? previousScreen(screens, current) : null);
  const nextLabel = $derived(
    waiting
      ? t("setup.next.wait")
      : current === "welcome"
        ? t("setup.next.start")
        : current === "summary"
          ? t("setup.next.play")
          : t("setup.next"),
  );

  function info(step: Step): Promise<unknown> {
    return api.setupStepInfo(step).catch(() => null);
  }

  /** Keeps a step's information and, while untouched, the answers it proposes. */
  function setInfo(step: Step, value: unknown) {
    infos[step] = value;
    if (!touched.has(step)) answers[step] = defaultAnswers(step, value, caps);
    // What the machine shows ticks the ways of playing, until the user picks them.
    if (!touched.has("profile")) answers.profile = { ways: detectedWays(infos, caps) };
  }

  async function load() {
    setup = await api.setupState().catch(() => ({ steps: {}, answers: {} }));
    const start: Record<string, any> = {};
    for (const step of STEP_ORDER) start[step] = defaultAnswers(step, null, caps);
    answers = start;
    const [welcome, profile] = await Promise.all([info("welcome"), info("profile")]);
    infos.welcome = welcome;
    infos.profile = profile;
    // A re-run keeps the ways chosen last time.
    const chosen = ((profile as { chosen?: Way[] } | null)?.chosen ?? []).filter((w) =>
      availableWays(caps).includes(w),
    );
    if (chosen.length) {
      answers.profile = { ways: chosen };
      touched.add("profile");
    } else {
      answers.profile = { ways: detectedWays(infos, caps) };
    }
    current = only ? screenOf(only) : firstScreen(setup, screensFor(ways, caps));
    // The rest (drives, network, emulators) arrives in the background: each screen fills in
    // as its information comes, instead of one long wait before the first question.
    const loading = STEP_ORDER.filter((step) => step !== "welcome" && step !== "profile").map((step) =>
      info(step).then((value) => setInfo(step, value)),
    );
    detecting = Promise.all(loading).finally(() => (searching = false));
  }

  /** Reads these steps again (after an import, a pairing). */
  async function refresh(steps: Step[]) {
    await Promise.all(steps.map(async (step) => setInfo(step, await info(step))));
  }

  function mark(step: Step, status: "done" | "skipped" | "failed") {
    setup.steps[step] = { status, at: Date.now() / 1000 };
  }

  async function apply(step: Step, value: unknown) {
    try {
      await api.setupStepApply(step, (value ?? {}) as Record<string, unknown>);
      mark(step, "done");
    } catch (e) {
      mark(step, "failed");
      throw e;
    }
  }

  async function skipStep(step: Step) {
    await api.setupStepSkip(step);
    mark(step, "skipped");
  }

  /** Steps of the ways not chosen were never shown: record them as skipped. */
  async function skipUnanswered() {
    for (const step of STEP_ORDER) {
      if (setup.steps[step]) continue;
      try {
        // One after the other: the core rewrites one file per call.
        await skipStep(step);
      } catch {
        // The next visit asks again.
      }
    }
  }

  async function finish() {
    await skipUnanswered();
    await ui.back();
    ui.settingsVersion++;
  }

  async function advance() {
    if (!current) return;
    const n = only ? null : nextScreen(screens, current);
    if (n) current = n;
    else await finish();
  }

  /** Continue: applies what the screen shows, then the next screen. */
  async function doIt() {
    if (!current || busy || picking) return;
    busy = true;
    const screen = current;
    try {
      switch (screen) {
        case "welcome":
          await apply("welcome", {});
          break;
        case "profile": {
          // Pressed before the drives and the network answered: the ticks are not known yet.
          if (!touched.has("profile")) await wait(detecting);
          await apply("profile", { ways });
          const existing = answers.existing ?? {};
          if (hasExisting(infos.existing)) {
            await apply("existing", existing);
            const frontends = (existing.frontends ?? []) as { import?: boolean }[];
            if (existing.import !== false || frontends.some((f) => f.import)) ui.importing = true;
          } else {
            await skipStep("existing");
          }
          break;
        }
        case "roms":
          // The scan runs in the background: the next screens fill in when it ends.
          ui.importing = true;
          await apply("roms", answers.roms);
          break;
        case "emulators":
          // The consoles come from the games found: let the scan end unless choices were made.
          if (ui.importing && !touched.has("emulators")) {
            await wait(waitForImport());
            await refresh(["emulators", "bios"]);
          }
          await apply("emulators", answers.emulators);
          if (answers.bios?.folder) await apply("bios", answers.bios);
          else await skipStep("bios");
          break;
        case "summary":
          await apply("startup", answers.startup);
          await apply("summary", {});
          break;
        default: {
          const step = SCREEN_STEPS[screen][0];
          await apply(step, answers[step]);
        }
      }
      await advance();
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
  }

  async function wait(p: Promise<unknown>) {
    waiting = true;
    try {
      await p;
    } finally {
      waiting = false;
    }
  }

  /** Until the running import ends (`library_changed` clears `importing`), two minutes at most. */
  async function waitForImport(): Promise<void> {
    for (let i = 0; i < 400 && ui.importing; i++) await new Promise((r) => setTimeout(r, 300));
  }

  /** Skip: nothing on this screen is changed. */
  async function skip() {
    if (!current || busy || picking) return;
    busy = true;
    try {
      // Skipping the profile prepares nothing: straight to the end.
      if (current === "profile") {
        touched.add("profile");
        answers.profile = { ways: [] };
      }
      for (const step of SCREEN_STEPS[current]) await skipStep(step);
      await advance();
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
  }

  async function back() {
    if (picking) {
      picking = null;
      return;
    }
    if (previous) current = previous;
    else if (only) await finish();
  }

  /** A folder: the system picker on Android, the controller-friendly browser elsewhere. */
  function pickFolder(done: (path: string) => void) {
    picking = done;
  }

  function touch(step: Step) {
    touched.add(step);
  }

  function handleNav(n: Nav): boolean {
    if (ui.top?.kind !== "setup") return false;
    if (picking) {
      if (n === "back") picking = null;
      // The folder browser has its own buttons; the setup's commands wait for it.
      return n === "back" || n === "menu" || n === "favorite";
    }
    if (n === "menu") void doIt();
    else if (n === "favorite") void skip();
    else if (n === "back") void back();
    else return false;
    return true;
  }

  /** The focus is on the Continue button (where every screen opens). */
  let onNext = $state(true);

  // The hints follow the focus: on the Continue button A says what that button says, elsewhere
  // Choose. Menu still goes on from anywhere, as a shortcut that is not shown (UX audit 2026-11-17).
  $effect(() => {
    ui.extraHints = [
      ["back", t("setup.hint.back")],
      ["favorite", t("setup.hint.skip")],
      ["accept", onNext ? nextLabel : t("setup.hint.choose")],
    ];
  });

  onMount(() => {
    void load();
    const onFocus = (e: Event) => (onNext = !!(e.target as HTMLElement | null)?.closest?.("[data-setup-next]"));
    document.addEventListener("gu-focus", onFocus);
    const previousHook = ui.navHook;
    ui.navHook = (n) => handleNav(n);
    const self = ui.navHook;
    const unlisten = events.remoteHostsChanged(() => void refresh(["remote"]));
    return () => {
      if (ui.navHook === self) ui.navHook = previousHook;
      document.removeEventListener("gu-focus", onFocus);
      ui.extraHints = [];
      void unlisten.then((f) => f());
    };
  });

  // The library read after a folder choice: the consoles and the summary follow it.
  let wasImporting = false;
  $effect(() => {
    const now = ui.importing;
    if (wasImporting && !now) void refresh(["emulators", "bios", "summary"]);
    wasImporting = now;
  });

  // Each screen opens with the focus on Continue: A, A, A goes through with the defaults,
  // and up reaches the choices.
  $effect(() => {
    const screen = current;
    const folder = picking;
    if (!screen) return;
    if (screen === "summary") void refresh(["summary"]);
    void tick().then(() => {
      const el = folder
        ? document.querySelector<HTMLElement>(".setup .fx")
        : document.querySelector<HTMLElement>("[data-setup-next]");
      if (el) ui.focusEl(el);
      else ui.focusFirstIfNone();
    });
  });
</script>

<div class="scroller setup" class:touch={ui.touchOnly}>
  {#if picking}
    <FolderPicker
      start={null}
      eyebrow={t("setup.title")}
      choose={(path) => {
        const done = picking;
        picking = null;
        done?.(path);
      }}
      cancel={() => (picking = null)}
    />
  {:else}
    <div class="inner setup-shell">
      <ol class="setup-journey" aria-label={t("setup.progress", { n: pos.index, total: pos.total })}>
        {#each screens as s, i (s)}
          <li class:on={s === current} class:done={i < pos.index - 1}>{t(`setup.journey.${s}`)}</li>
        {/each}
      </ol>

      {#if !current}
        <p class="note">{t("setup.loading")}</p>
      {:else}
        <div class="setup-body" data-screen={current}>
          <div class="setup-intro">
            <h1>{t(`setup.screen.${current}.title`)}</h1>
            <p class="lede">{t(`setup.screen.${current}.lede`)}</p>
          </div>
          <div class="setup-main">
            {#if current === "welcome"}
              <Welcome info={infos.welcome} />
            {:else if current === "profile"}
              <Profile
                {infos}
                {searching}
                bind:ways={answers.profile.ways}
                bind:existing={answers.existing}
                ontouch={touch}
              />
            {:else if current === "stores"}
              <Stores
                info={infos.stores}
                bind:answers={answers.stores}
                ontouch={() => touch("stores")}
                reload={() => void refresh(["stores"])}
              />
            {:else if current === "roms"}
              <Roms info={infos.roms} bind:answers={answers.roms} {pickFolder} ontouch={() => touch("roms")} />
            {:else if current === "emulators"}
              <Emulators
                info={infos.emulators}
                bios={infos.bios}
                bind:answers={answers.emulators}
                bind:biosAnswers={answers.bios}
                {pickFolder}
                ontouch={() => touch("emulators")}
              />
            {:else if current === "remote"}
              <Remote info={infos.remote} reload={() => refresh(["remote"])} />
            {:else if current === "host"}
              <Host info={infos.host} bind:answers={answers.host} reload={() => refresh(["host"])} />
            {:else if current === "summary"}
              <Summary info={infos.summary} bind:startup={answers.startup} />
            {/if}
          </div>
        </div>
      {/if}

      <div class="setup-actions">
        {#if previous}
          <button class="fx btn ghost" data-setup-back tabindex="-1" onclick={() => void back()}>
            {t("setup.hint.back")}
          </button>
        {/if}
        <span class="spacer"></span>
        {#if current && current !== "summary" && current !== "welcome"}
          <button class="fx btn ghost" data-setup-skip tabindex="-1" onclick={() => void skip()}>
            {t("setup.hint.skip")}
          </button>
        {/if}
        <button
          class="fx btn primary"
          data-setup-next
          tabindex="-1"
          disabled={busy || !current}
          onclick={() => void doIt()}
        >
          {nextLabel}
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .setup-shell {
    padding-bottom: 0;
    min-height: 100%;
    box-sizing: border-box;
    max-width: 1280px;
    margin: 0 auto;
    gap: clamp(18px, 3vh, 32px);
  }
  .setup-journey {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: calc(12px * var(--fs));
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  .setup-journey li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .setup-journey li::before {
    content: "";
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.5;
  }
  .setup-journey li.done {
    color: var(--fg-dim);
  }
  .setup-journey li.done::before {
    opacity: 1;
  }
  .setup-journey li.on {
    color: var(--fg);
  }
  .setup-journey li.on::before {
    opacity: 1;
    box-shadow: 0 0 0 4px rgba(var(--fg-rgb), 0.18);
  }
  .setup-body {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(240px, 0.8fr) minmax(0, 1.3fr);
    gap: clamp(24px, 4vw, 72px);
    align-items: start;
  }
  .setup-intro {
    position: sticky;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .setup-intro h1 {
    margin: 0;
    font-family: var(--display);
    font-weight: 800;
    font-size: calc(clamp(30px, 4vw, 58px) * var(--fs));
    letter-spacing: -0.025em;
    line-height: 1.02;
  }
  .lede {
    margin: 0;
    max-width: 42ch;
    font-size: calc(16px * var(--fs));
    line-height: 1.5;
    color: var(--fg-dim);
  }
  .setup-main {
    min-width: 0;
  }
  .setup-actions {
    position: sticky;
    bottom: 0;
    z-index: 3;
    display: flex;
    align-items: center;
    gap: 12px;
    /* Clear of the button hints, fixed in the bottom-right corner. */
    padding: 18px 0 64px;
    background: linear-gradient(to bottom, transparent, rgba(var(--ink-rgb), 0.85) 35%);
  }
  .setup.touch .setup-actions {
    padding-bottom: calc(16px + env(safe-area-inset-bottom, 0px));
  }
  .spacer {
    flex: 1;
  }
  .btn.ghost {
    background: none;
    color: var(--fg-dim);
  }
  .btn.ghost:global(.f) {
    background: var(--glass-hi);
    color: var(--fg);
  }
  .btn.primary {
    min-width: 180px;
    justify-content: center;
    background: var(--glass-hi);
  }
  .btn.primary:global(.f) {
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  /* A phone, or a narrow window: one column, the buttons under the thumb. */
  @media (max-width: 820px) {
    .setup-body {
      grid-template-columns: 1fr;
    }
    .setup-intro {
      position: static;
    }
    .setup-actions .btn {
      min-height: 48px;
    }
    .btn.primary {
      flex: 1;
      min-width: 0;
    }
    /* No room to grow on a phone: the colour shows the focus. */
    .setup-actions .btn:global(.f) {
      transform: none;
    }
  }

  /* Shared by the screens. */
  .setup :global(.setup-card) {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 16px;
    border-radius: calc(20px * var(--rk));
    background: var(--glass);
    backdrop-filter: blur(30px);
    -webkit-backdrop-filter: blur(30px);
  }
  .setup :global(.setup-label) {
    margin: 10px 4px 4px;
    font-size: calc(12px * var(--fs));
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--fg-faint);
  }
  .setup :global(.setup-card .set-item) {
    min-height: 48px;
    box-sizing: border-box;
  }
  .setup :global(.setup-row) {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    min-width: 0;
  }
  .setup :global(.setup-row small) {
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .setup :global(.pill) {
    flex: none;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: calc(12px * var(--fs));
    font-weight: 600;
    background: rgba(var(--fg-rgb), 0.1);
    color: var(--fg-dim);
  }
  .setup :global(.pill.ok) {
    background: rgba(52, 199, 89, 0.18);
    color: #6fe08f;
  }
  .setup :global(.pill.warn) {
    background: rgba(255, 159, 10, 0.18);
    color: #ffc266;
  }
  .setup :global(.set-item.f .pill) {
    background: rgba(var(--ink-rgb), 0.12);
    color: var(--on-accent);
  }
</style>
