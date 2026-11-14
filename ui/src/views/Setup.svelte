<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SetupState } from "../lib/bindings/SetupState";
  import type { Step } from "../lib/bindings/Step";
  import { t } from "../lib/i18n";
  import { defaultAnswers, firstShownStep, nextStep, previousStep, progress, STEP_ORDER, stepsToShow } from "../lib/setup";
  import { ui } from "../lib/ui.svelte";
  import Accounts from "../components/setup/Accounts.svelte";
  import Bios from "../components/setup/Bios.svelte";
  import Emulators from "../components/setup/Emulators.svelte";
  import Existing from "../components/setup/Existing.svelte";
  import Players from "../components/setup/Players.svelte";
  import Quality from "../components/setup/Quality.svelte";
  import Roms from "../components/setup/Roms.svelte";
  import Startup from "../components/setup/Startup.svelte";
  import Stores from "../components/setup/Stores.svelte";
  import Summary from "../components/setup/Summary.svelte";
  import Welcome from "../components/setup/Welcome.svelte";

  let { only = null }: { only?: Step | null } = $props();

  let setup = $state<SetupState>({ steps: {}, answers: {} });
  let infos = $state<Record<string, unknown>>({});
  let answers = $state<Record<string, any>>({});
  let current = $state<Step | null>(null);
  let busy = $state(false);
  /** The library is being read after the game folders were chosen. */
  let scanning = $state(false);

  const shown = $derived(stepsToShow(infos, ui.capabilities));
  const pos = $derived(current ? progress(shown, current) : { index: 1, total: shown.length });
  const summary = $derived(
    (() => {
      const info = (infos.summary ?? {}) as { items?: { step: Step }[] };
      if (!info.items) return infos.summary;
      return { ...info, items: info.items.filter((i) => shown.includes(i.step)) };
    })(),
  );

  async function load() {
    setup = await api.setupState().catch(() => ({ steps: {}, answers: {} }));
    const entries = await Promise.all(
      STEP_ORDER.map((step) =>
        api
          .setupStepInfo(step)
          .then((info) => [step, info] as const)
          .catch(() => [step, null] as const),
      ),
    );
    infos = Object.fromEntries(entries);
    const next: Record<string, any> = {};
    for (const step of STEP_ORDER) next[step] = defaultAnswers(step, infos[step], ui.capabilities);
    answers = next;
    const shownNow = stepsToShow(infos, ui.capabilities);
    // A step this platform or this library does not need is marked skipped, so the setup
    // does not open again for it and the summary omits it.
    const hidden = STEP_ORDER.filter((step) => !shownNow.includes(step) && !setup.steps[step]);
    await skipSteps(hidden);
    if (hidden.length) infos.summary = await api.setupStepInfo("summary").catch(() => infos.summary);
    current = only ?? firstShownStep(setup, shownNow);
  }

  /** Marks steps skipped one after the other: the backend rewrites one file per call. */
  async function skipSteps(list: Step[]) {
    for (const step of list) {
      try {
        await api.setupStepSkip(step);
        setup.steps[step] = { status: "skipped", at: Date.now() / 1000 };
      } catch {
        // The next visit asks again.
      }
    }
  }

  /** Steps that became hidden after an import are never shown: record them as skipped. */
  async function skipUnanswered() {
    await skipSteps(STEP_ORDER.filter((step) => step !== "summary" && !setup.steps[step]));
  }

  function advance() {
    if (!current) return;
    const n = nextStep(shown, current);
    if (n) current = n;
    else void finish();
  }

  async function finish() {
    await skipUnanswered();
    await ui.back();
    ui.settingsVersion++;
  }

  async function doIt() {
    if (!current || busy) return;
    if (current === "summary") {
      try {
        await api.setupStepApply("summary", answers.summary ?? {});
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
      await finish();
      return;
    }
    busy = true;
    try {
      const step = current;
      // The later steps (emulators, system files) depend on the games found: wait for the
      // import these steps start (any end, even a failure, clears `importing`), then read them
      // again.
      const imports = step === "roms" || (step === "existing" && answers.existing?.import !== false);
      if (imports) ui.importing = true;
      await api.setupStepApply(step, answers[step] ?? {});
      setup.steps[step] = { status: "done", at: Date.now() / 1000 };
      if (imports) {
        scanning = true;
        await waitForImport();
        await refreshAfter(step);
        scanning = false;
      }
      advance();
    } catch (e) {
      ui.notify(ui.errorText(e));
      setup.steps[current] = { status: "failed", at: Date.now() / 1000 };
    } finally {
      busy = false;
    }
  }

  /** Until the import started by a step ends (`library_changed` clears `importing`), two minutes at most. */
  async function waitForImport(): Promise<void> {
    for (let i = 0; i < 400 && ui.importing; i++) await new Promise((r) => setTimeout(r, 300));
  }

  /** Reads the steps after `step` again, and their default answers when not answered yet. */
  async function refreshAfter(step: Step): Promise<void> {
    const later = STEP_ORDER.slice(STEP_ORDER.indexOf(step) + 1);
    const fresh = await Promise.all(
      later.map((s) =>
        api
          .setupStepInfo(s)
          .then((info) => [s, info] as const)
          .catch(() => [s, infos[s] ?? null] as const),
      ),
    );
    infos = { ...infos, ...Object.fromEntries(fresh) };
    for (const s of later) {
      if (!setup.steps[s]) answers[s] = defaultAnswers(s, infos[s], ui.capabilities);
    }
  }

  async function skip() {
    if (!current || busy) return;
    busy = true;
    try {
      await api.setupStepSkip(current);
      setup.steps[current] = { status: "skipped", at: Date.now() / 1000 };
      advance();
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
  }

  async function back() {
    if (!current) return;
    const p = previousStep(shown, current);
    if (p) current = p;
    else if (only) await finish();
  }

  /** Android: pick a folder through SAF, then its system, and keep `{ path, tree, system }`. */
  async function pickAndroidFolder(a: any) {
    try {
      const folder = await api.pickRomFolder();
      // No question: GameUnite places each game itself (folders named after a console, and each
      // file of a folder in bulk). Settings › Game folders can still force one console.
      a.rootsSaf = [
        ...((a.rootsSaf ?? []) as { path: string }[]).filter((r) => r.path !== folder.path),
        { path: folder.path, tree: folder.tree, system: null },
      ];
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  function toggleChoice(title: string, options: { id: string; label: string; on: boolean }[], set: (id: string) => void) {
    void ui.openModal({
      kind: "choice",
      title,
      options: options.map((o) => ({ id: o.id, label: o.label, on: o.on })),
      pick: (id) => {
        set(id);
        void ui.closeModal();
      },
    });
  }

  async function change() {
    if (!current) return;
    const a = answers[current] ?? {};
    switch (current) {
      case "welcome":
        toggleChoice(t("setup.welcome.language"), [
          { id: "fr", label: "Français", on: a.language === "fr" },
          { id: "en", label: "English", on: a.language === "en" },
        ], (id) => (a.language = id));
        return;
      case "existing":
        toggleChoice(t("setup.existing.import"), [
          { id: "import", label: t("setup.existing.import"), on: a.import === true },
          { id: "sync", label: t("setup.existing.sync"), on: a.sync === true },
          ...((a.frontends ?? []) as { kind: string; dir: string; import?: boolean }[]).map((f, i) => ({
            id: `f:${i}`,
            label: `${t(`frontends.kind.${f.kind}`)} \u00b7 ${f.dir}`,
            on: f.import === true,
          })),
        ], (id) => {
          if (id.startsWith("f:")) {
            const index = Number(id.slice(2));
            const list = (a.frontends ?? []) as { import?: boolean }[];
            list[index] = { ...list[index], import: !list[index].import };
            a.frontends = list;
          } else {
            a[id] = !a[id];
          }
        });
        return;
      case "stores":
        toggleChoice(
          t("setup.stores.found"),
          Object.keys(a.stores ?? {}).map((k) => ({ id: k, label: k, on: a.stores[k] === true })),
          (id) => (a.stores = { ...a.stores, [id]: !a.stores[id] }),
        );
        return;
      case "roms": {
        if (ui.capabilities?.platform === "android") {
          await pickAndroidFolder(a);
          return;
        }
        const candidates = ((infos.roms as any)?.candidates ?? []) as { path: string; system: string | null }[];
        toggleChoice(
          t("setup.roms.found", { n: candidates.length }),
          candidates.map((c) => ({
            id: c.path,
            label: c.path,
            on: (a.roots ?? []).some((r: { path: string }) => r.path === c.path),
          })),
          (id) => {
            const roots = (a.roots ?? []) as { path: string; system: string | null }[];
            const c = candidates.find((x) => x.path === id);
            a.roots = roots.some((r) => r.path === id)
              ? roots.filter((r) => r.path !== id)
              : [...roots, { path: id, system: c?.system ?? null }];
          },
        );
        return;
      }
      case "emulators": {
        const systems = ((infos.emulators as any)?.systems ?? []) as any[];
        toggleChoice(
          t("setup.step.emulators"),
          systems
            .filter((s) => !s.present && (s.install || s.guided))
            .map((s) => ({
              id: s.emulator,
              label: `${s.system.toUpperCase()} Â· ${s.emulator}`,
              on: (a.install ?? []).includes(s.emulator),
            })),
          (id) => {
            const list = (a.install ?? []) as string[];
            a.install = list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
          },
        );
        return;
      }
      case "bios":
        await ui.askText(t("setup.bios.pick"), a.folder ?? "", (path) => {
          a.folder = path.trim();
          void ui.closeModal();
        }, { hint: t("setup.bios.hint") });
        return;
      case "quality":
        toggleChoice(t("setup.quality.widescreen"), [
          { id: "on", label: t("common.on"), on: a.widescreen === true },
          { id: "off", label: t("common.off"), on: a.widescreen === false },
        ], (id) => (a.widescreen = id === "on"));
        return;
      case "startup":
        if (ui.capabilities?.platform === "android") {
          a.homeApp = !a.homeApp;
          return;
        }
        toggleChoice(t("setup.startup.found"), [
          { id: "startWithWindows", label: t("set.startWithWindows"), on: a.startWithWindows === true },
          { id: "fullscreen", label: t("set.startFullscreen"), on: a.fullscreen === true },
        ], (id) => (a[id] = !a[id]));
        return;
      default:
        return;
    }
  }

  function handleNav(n: Nav): boolean {
    if (ui.top?.kind !== "setup") return false;
    if (n === "accept") void doIt();
    else if (n === "favorite") void skip();
    else if (n === "sound") void change();
    else if (n === "back") void back();
    else return false;
    return true;
  }

  onMount(() => {
    void load();
    // Read left to right, Next last (at the right edge, under the thumb).
    ui.extraHints = [
      ["back", t("setup.hint.back")],
      ["favorite", t("setup.hint.skip")],
      ["sound", t("setup.hint.change")],
      ["accept", t("setup.hint.do")],
    ];
    const previous = ui.navHook;
    ui.navHook = (n) => handleNav(n);
    const self = ui.navHook;
    return () => {
      if (ui.navHook === self) ui.navHook = previous;
      ui.extraHints = [];
    };
  });

  $effect(() => {
    void current;
    if (current) queueMicrotask(() => ui.focusFirstIfNone());
  });
</script>

<div class="scroller setup">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("setup.title")}</div>
      <h1>{current ? t(`setup.step.${current}`) : ""}</h1>
      <div class="meta">
        <span>{t("setup.progress", { n: pos.index, total: pos.total })}</span>
      </div>
    </div>

    {#if !current}
      <p class="note">{t("setup.loading")}</p>
    {:else if scanning}
      <p class="note">{t("setup.scanning")}</p>
    {:else if current === "welcome"}
      <Welcome info={infos.welcome} bind:answers={answers.welcome} />
    {:else if current === "existing"}
      <Existing info={infos.existing} bind:answers={answers.existing} />
    {:else if current === "stores"}
      <Stores info={infos.stores} bind:answers={answers.stores} />
    {:else if current === "roms"}
      <Roms info={infos.roms} bind:answers={answers.roms} pickFolder={() => void pickAndroidFolder(answers.roms)} />
    {:else if current === "emulators"}
      <Emulators info={infos.emulators} bind:answers={answers.emulators} />
    {:else if current === "bios"}
      <Bios info={infos.bios} bind:answers={answers.bios} />
    {:else if current === "players"}
      <Players info={infos.players} />
    {:else if current === "quality"}
      <Quality info={infos.quality} bind:answers={answers.quality} />
    {:else if current === "accounts"}
      <Accounts info={infos.accounts} />
    {:else if current === "startup"}
      <Startup info={infos.startup} bind:answers={answers.startup} />
    {:else if current === "summary"}
      <Summary info={summary} />
    {/if}
  </div>
</div>

