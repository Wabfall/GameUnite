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

  // WebKitGTK passes no live region on to the screen reader: there, each screen has a Continue button
  // of its own, which takes the focus and says the title of its screen.
  const ownNext = $derived(ui.capabilities?.platform === "linux");

  // Each screen opens with the focus on Continue: A, A, A goes through with the defaults,
  // and up reaches the choices. Once the last one is done with: a disabled button takes no focus.
  let opened = "";
  $effect(() => {
    const screen = current;
    const folder = picking;
    if (!screen || busy) return;
    const now = `${screen} ${!!folder}`;
    if (now === opened) return;
    opened = now;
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
  <div class="setup-bg" aria-hidden="true"></div>
  {#if current === "welcome" || current === "summary"}
    <!-- Colour tiles stand for the games (no picture is shipped, none is known yet). -->
    <div class="wall" class:ready={current === "summary"} aria-hidden="true">
      {#each Array(current === "summary" ? 22 : 40) as _, i (i)}<i class={`c${(i * 5 + (i >> 3)) % 6}`}></i>{/each}
    </div>
    <div class="wall-shade" aria-hidden="true"></div>
  {/if}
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
    <!-- For screen readers: the screen's title comes with the first button, then each new screen is
         said, since Continue keeps the selection from one to the next. -->
    <div class="inner setup-shell" role="region" aria-labelledby="setup-title" aria-describedby="setup-lede">
      {#if !current}
        <p class="note">{t("setup.loading")}</p>
      {:else}
        <div class="setup-body" data-screen={current}>
          <div class="setup-intro" aria-live="polite">
            <h1 id="setup-title">{t(`setup.screen.${current}.title`)}</h1>
            <p class="lede" id="setup-lede">
              {t(
                current === "roms" && ui.capabilities?.platform === "android"
                  ? "setup.screen.roms.lede.android"
                  : `setup.screen.${current}.lede`,
              )}
            </p>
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
                reload={() => refresh(["emulators"])}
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
        {#key ownNext && current}
          <button
            class="fx btn primary"
            data-setup-next
            tabindex="-1"
            aria-describedby={ownNext && current !== "welcome" ? "setup-title" : undefined}
            disabled={busy || !current}
            onclick={() => void doIt()}
          >
            {nextLabel}
          </button>
        {/key}
      </div>
      <ol class="setup-journey" aria-label={t("setup.progress", { n: pos.index, total: pos.total })}>
        {#each screens as s, i (s)}
          <li aria-current={s === current ? "step" : undefined} class:on={s === current} class:done={i < pos.index - 1}>
            {t(`setup.journey.${s}`)}
          </li>
        {/each}
      </ol>
    </div>
  {/if}
</div>

<style>
  /* The setup keeps its own look whatever the theme (Salon, fixed): the theme only starts to
     apply once the setup is over. Same variables as the default Salon theme, set here so that
     they win over the ones the theme puts on <html>. */
  .setup {
    --ink: #0b0c10;
    --ink-rgb: 11, 12, 16;
    --ink-2: #15171d;
    --glass: rgba(42, 44, 54, 0.55);
    --glass-hi: rgba(255, 255, 255, 0.16);
    --fg: #f4f5f7;
    --fg-rgb: 244, 245, 247;
    --fg-dim: rgba(244, 245, 247, 0.64);
    --fg-faint: rgba(244, 245, 247, 0.54);
    --accent: #f4f5f7;
    --on-accent: #0b0c10;
    --heart: #ff5a6e;
    --display: "Inter Tight", "SF Pro Display", system-ui, sans-serif;
    --text: "Inter", "SF Pro Text", system-ui, sans-serif;
    --rk: 1;
    --focus-scale: 1.06;
    --focus-tilt: 0;
    --focus-glow: transparent;
    --focus-glow-size: 0px;
    --focus-outline: 0px;
    --focus-shadow: 0.55;
    --focus-anim: none;
    color: var(--fg);
    font-family: var(--text);
    background: var(--ink);
    z-index: 4;
  }
  /* As in styles/system.css, for the greys the setup has of its own. */
  @media (prefers-contrast: more) {
    .setup {
      --fg-dim: rgba(244, 245, 247, 0.92);
      --fg-faint: rgba(244, 245, 247, 0.8);
    }
  }
  .setup-bg {
    position: fixed;
    inset: 0;
    background:
      radial-gradient(ellipse 60% 66% at 50% 48%, rgba(42, 44, 54, 0.55) 0%, rgba(11, 12, 16, 0.9) 70%, #0b0c10 100%),
      #0b0c10;
  }
  .wall {
    position: fixed;
    left: -12%;
    top: -30%;
    width: 124%;
    display: grid;
    grid-template-columns: repeat(10, minmax(0, 1fr));
    gap: 22px;
    transform: rotate(-8deg);
    filter: blur(1px) brightness(0.8) saturate(1.1);
    opacity: 0.55;
  }
  .wall.ready {
    left: -3%;
    top: 36px;
    width: 106%;
    grid-template-columns: repeat(11, minmax(0, 1fr));
    gap: 18px;
    transform: none;
    filter: brightness(0.66) saturate(1.1);
  }
  .wall i {
    display: block;
    height: 250px;
    border-radius: 18px;
  }
  .wall.ready i {
    height: 180px;
    border-radius: 16px;
  }
  .wall i:nth-child(3n + 1) {
    height: 190px;
  }
  .wall.ready i:nth-child(2n) {
    margin-top: 26px;
  }
  .c0 {
    background: linear-gradient(160deg, #3b5b8c, #1b2a44);
  }
  .c1 {
    background: linear-gradient(160deg, #7a3f5a, #34192a);
  }
  .c2 {
    background: linear-gradient(160deg, #3f6e55, #1a3226);
  }
  .c3 {
    background: linear-gradient(160deg, #7a5a2e, #362713);
  }
  .c4 {
    background: linear-gradient(160deg, #54458a, #241d40);
  }
  .c5 {
    background: linear-gradient(160deg, #2f6f78, #14313a);
  }
  .wall-shade {
    position: fixed;
    inset: 0;
    background: radial-gradient(
      ellipse 60% 66% at 50% 48%,
      rgba(11, 12, 16, 0.5) 0%,
      rgba(11, 12, 16, 0.88) 66%,
      #0b0c10 100%
    );
  }
  @media (max-width: 640px) {
    .wall,
    .wall.ready {
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: 14px;
      top: -10%;
    }
    .wall i,
    .wall.ready i {
      height: 170px;
    }
  }
  @media (max-height: 520px) {
    .wall i,
    .wall.ready i {
      height: 120px;
    }
  }
  .setup-shell {
    position: relative;
    z-index: 1;
    padding: 0;
    min-height: 100%;
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 0;
  }
  .setup-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: safe center;
    gap: 30px;
    padding: 56px max(72px, var(--gl)) 16px;
  }
  .setup-body::-webkit-scrollbar {
    display: none;
  }
  .setup-intro {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    text-align: center;
  }
  .setup-intro h1 {
    margin: 0;
    font-family: var(--display);
    font-weight: 800;
    font-size: calc(clamp(28px, 3.1vw, 40px) * var(--fs));
    letter-spacing: -0.025em;
    line-height: 1.04;
    text-wrap: balance;
  }
  .lede {
    margin: 0;
    max-width: 58ch;
    font-size: calc(16px * var(--fs));
    line-height: 1.5;
    color: var(--fg-dim);
    text-wrap: pretty;
  }
  .setup-main {
    min-width: 0;
    width: min(880px, 100%);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .setup-actions {
    flex: none;
    display: grid;
    grid-template-columns: auto auto;
    justify-content: center;
    justify-items: center;
    gap: 2px 18px;
    padding: 8px 72px 92px;
  }
  .setup.touch .setup-actions {
    padding-bottom: calc(36px + env(safe-area-inset-bottom, 0px));
  }
  .spacer {
    display: none;
  }
  .setup-actions .btn {
    min-width: 240px;
    height: 48px;
    padding: 0 26px;
    justify-content: center;
    border-radius: 999px;
    font-size: calc(16px * var(--fs));
    font-weight: 600;
    background: rgba(255, 255, 255, 0.16);
  }
  /* Continue comes first, whatever the order in the markup. */
  .setup-actions .btn.primary {
    order: -1;
    grid-column: 1 / -1;
  }
  .setup-actions .btn.ghost {
    order: 0;
    min-width: 0;
    height: 44px;
    background: none;
    color: var(--fg-dim);
  }
  .btn.ghost:global(.f) {
    background: var(--glass-hi);
    color: var(--fg);
  }
  .setup.touch .btn.primary {
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn.primary:global(.f) {
    background: var(--accent);
    color: var(--on-accent);
  }
  .btn:disabled {
    opacity: 0.5;
  }
  /* Dots for the steps: the labels stay for screen readers. */
  .setup-journey {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 40px;
    display: flex;
    justify-content: center;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
    pointer-events: none;
  }
  .setup.touch .setup-journey {
    top: calc(28px + env(safe-area-inset-top, 0px));
    bottom: auto;
  }
  .setup-journey li {
    font-size: 0;
    width: 8px;
    height: 8px;
    border-radius: 4px;
    background: rgba(var(--fg-rgb), 0.3);
  }
  .setup-journey li.done {
    background: rgba(var(--fg-rgb), 0.62);
  }
  .setup-journey li.on {
    width: 26px;
    background: var(--fg);
  }
  /* A phone, or a narrow window: the buttons under the thumb. */
  @media (max-width: 820px) {
    .setup-body {
      justify-content: flex-start;
      padding: 84px 20px 12px;
      gap: 20px;
    }
    .setup-actions {
      padding: 8px 20px 54px;
    }
    .setup.touch .setup-actions {
      padding-bottom: calc(28px + env(safe-area-inset-bottom, 0px));
    }
    .setup-actions .btn.primary {
      width: 100%;
    }
  }
  /* Its title is in the middle: no room kept for a Back button. */
  :global(:root[data-format="salon"] .page) .setup-shell {
    padding-top: 0;
    gap: 0;
  }
  /* A TV: drawn for 1280 × 720, everything fits in sight. */
  :global(:root[data-format="salon"]) .setup:not(.touch) .setup-body {
    gap: 18px;
    padding: 32px 72px 10px;
  }
  :global(:root[data-format="salon"]) .setup:not(.touch) .setup-actions {
    padding-bottom: 64px;
  }
  :global(:root[data-format="salon"]) .setup:not(.touch) .setup-journey {
    bottom: 28px;
  }
  /* A phone with a pad: the bar of buttons says Back and Skip. */
  :global(:root[data-pad][data-format="narrow"]) .setup-actions .btn.ghost {
    display: none;
  }
  :global(:root[data-pad][data-format="narrow"]) .setup .setup-actions {
    padding-bottom: calc(var(--keys-h) + 20px);
  }
  :global(:root[data-pad][data-format="narrow"]) .setup .setup-journey {
    top: calc(28px + env(safe-area-inset-top, 0px));
    bottom: auto;
  }
  /* A handheld, or a phone held sideways: Continue is on screen from the start. With a pad or a
     keyboard, Back and Skip are the hints. */
  @media (max-height: 640px) and (min-width: 641px) {
    .scroller.setup .setup-shell {
      padding-top: 0;
    }
    .setup:not(.touch) .setup-actions .btn.ghost {
      display: none;
    }
    .setup-body {
      gap: 22px;
      padding: 40px max(48px, var(--gl)) 10px;
    }
    .setup-intro h1 {
      font-size: calc(clamp(28px, 4.3vw, 42px) * var(--fs));
    }
    .setup-actions {
      padding: 10px 48px 76px;
    }
    .setup-actions .btn.primary {
      height: 52px;
      font-size: calc(18px * var(--fs));
    }
    .setup-journey {
      bottom: 52px;
    }
    .setup.touch .setup-actions {
      padding-bottom: calc(20px + env(safe-area-inset-bottom, 0px));
    }
    .setup.touch .setup-journey {
      top: calc(18px + env(safe-area-inset-top, 0px));
    }
  }
  /* A phone held sideways: what to choose on the left, over the whole height; Continue stays on
     the right. */
  @media (max-height: 520px) and (min-width: 641px) {
    .setup-shell {
      display: grid;
      grid-template: 1fr auto auto 1fr / minmax(0, 1fr) 208px;
      column-gap: 32px;
      padding: 0 max(28px, env(safe-area-inset-right, 0px)) var(--keys-h, 0px) max(28px, env(safe-area-inset-left, 0px));
    }
    .setup-shell {
      padding-left: calc(76px + env(safe-area-inset-left, 0px));
    }
    .setup-body {
      grid-area: 1 / 1 / 5 / 2;
      align-items: stretch;
      justify-content: flex-start;
      gap: 14px;
      padding: 20px 0;
    }
    .setup-body[data-screen="welcome"] {
      justify-content: safe center;
    }
    .setup-intro {
      align-items: flex-start;
      gap: 6px;
      text-align: left;
    }
    .setup-intro h1 {
      font-size: calc(28px * var(--fs));
    }
    .lede {
      font-size: calc(15px * var(--fs));
      line-height: 1.45;
    }
    .setup-main {
      width: 100%;
    }
    .setup-actions,
    .setup.touch .setup-actions {
      grid-area: 3 / 2;
      grid-template-columns: minmax(0, 1fr);
      justify-content: stretch;
      gap: 10px;
      padding: 0;
    }
    .setup-actions .btn {
      width: 100%;
      min-width: 0;
      padding: 0 12px;
    }
    /* The arrow at the top left goes back. */
    .setup .setup-actions [data-setup-back] {
      display: none;
    }
    .setup-journey,
    .setup.touch .setup-journey {
      grid-area: 2 / 2;
      position: static;
      margin-bottom: 14px;
    }
  }

  /* Shared by the screens. */
  .setup :global(.setup-card) {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border-radius: 16px;
    background: var(--glass);
    -webkit-backdrop-filter: blur(30px);
    backdrop-filter: blur(30px);
  }
  .setup :global(.setup-label) {
    margin: 10px 4px 4px;
    font-size: calc(12px * var(--fs));
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: rgba(var(--fg-rgb), 0.52);
  }
  .setup :global(.setup-card .set-item) {
    min-height: 56px;
    box-sizing: border-box;
    border-radius: 12px;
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
    /* As wide as its word: a line's label keeps the room (salon.css gives every span 9em). */
    min-width: 0;
    height: auto;
    flex: none;
    padding: 4px 10px;
    border-radius: 999px;
    font-size: calc(12px * var(--fs));
    font-weight: 600;
    line-height: 1.4;
    background: rgba(var(--fg-rgb), 0.12);
    color: rgba(var(--fg-rgb), 0.86);
  }
  .setup :global(.pill.ok) {
    background: rgba(52, 199, 89, 0.18);
    color: #7fe39a;
  }
  .setup :global(.pill.warn) {
    background: rgba(255, 159, 10, 0.18);
    color: #ffc266;
  }
  .setup :global(.set-item.f .pill) {
    background: rgba(var(--ink-rgb), 0.1);
    color: var(--on-accent);
  }
</style>
