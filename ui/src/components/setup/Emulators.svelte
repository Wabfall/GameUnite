<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../../lib/api";
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  type Channel = { channel: string; version: string | null };
  type SystemInfo = {
    system: string;
    present: boolean;
    install: boolean;
    guided: boolean;
    configureOnly: boolean;
    emulator: string | null;
    note: string;
    channels: Channel[];
    /** Android: the RetroArch core to add. */
    core: string | null;
  };
  type BiosSystem = { system: string; state: string; missing: string[] };

  let {
    info,
    bios,
    answers = $bindable({}),
    biosAnswers = $bindable({}),
    pickFolder,
    ontouch,
    reload,
  }: {
    info: any;
    bios: any;
    answers: any;
    biosAnswers: any;
    pickFolder: (done: (path: string) => void) => void;
    ontouch: () => void;
    reload: () => Promise<void>;
  } = $props();

  const android = $derived(ui.capabilities?.platform === "android");
  const systems = $derived(((info ?? {}).systems ?? []) as SystemInfo[]);
  const biosBySystem = $derived(new Map((((bios ?? {}).systems ?? []) as BiosSystem[]).map((b) => [b.system, b])));
  const missingBios = $derived([...biosBySystem.values()].filter((b) => b.state === "missing"));
  const ready = $derived(systems.filter((s) => s.present && biosBySystem.get(s.system)?.state !== "missing").length);
  const installable = $derived([
    ...new Set(
      systems.filter((s) => !s.present && (s.install || s.guided) && s.emulator).map((s) => s.emulator as string),
    ),
  ]);
  const allQueued = $derived(installable.length > 0 && installable.every((id) => (answers.install ?? []).includes(id)));

  // Android: RetroArch is there, without the cores of these consoles.
  const coreless = $derived(systems.filter((s) => s.core).length);
  let addingCores = $state(false);
  /** `ask`: Android's question for RetroArch's folder may be shown. */
  async function addCores(ask: boolean) {
    if (addingCores || !(await api.retroarchAllowed(ask).catch(() => false))) return;
    addingCores = true;
    await api.retroarchInstallCores(null).catch(() => false);
    await reload();
    addingCores = false;
  }
  // Already allowed: nothing to ask, again for the consoles found meanwhile.
  $effect(() => {
    if (coreless) void untrack(() => addCores(false));
  });

  let names = $state<Record<string, string>>({});
  // Again after each import: a console found since then has its name too.
  $effect(() => {
    void ui.libraryVersion;
    void api
      .systems()
      .then((rows) => (names = Object.fromEntries(rows.map((r) => [r.id, r.fullName || r.name]))))
      .catch(() => {});
  });
  const nameOf = (id: string) => names[id] ?? "…";

  function queued(s: SystemInfo): boolean {
    return !!s.emulator && (answers.install ?? []).includes(s.emulator);
  }
  function toggle(s: SystemInfo) {
    if (!s.emulator) return;
    ontouch();
    const list = (answers.install ?? []) as string[];
    answers = { ...answers, install: queued(s) ? list.filter((id) => id !== s.emulator) : [...list, s.emulator] };
  }
  function toggleAll() {
    ontouch();
    answers = { ...answers, install: allQueued ? [] : installable };
  }

  // Android: one channel per emulator, the first one by default; A cycles through the others.
  function channelOf(s: SystemInfo): string | null {
    return (
      ((answers.androidInstalls ?? []) as { id: string; channel: string }[]).find((i) => i.id === s.emulator)
        ?.channel ?? null
    );
  }
  function cycleChannel(s: SystemInfo) {
    if (!s.emulator) return;
    ontouch();
    const list = ((answers.androidInstalls ?? []) as { id: string; channel: string }[]).filter(
      (i) => i.id !== s.emulator,
    );
    const options = [...s.channels.map((c) => c.channel), null];
    const next = options[(options.indexOf(channelOf(s)) + 1) % options.length];
    answers = { ...answers, androidInstalls: next ? [...list, { id: s.emulator, channel: next }] : list };
  }
  function channelLabel(s: SystemInfo, channel: string): string {
    const c = s.channels.find((x) => x.channel === channel);
    return channel === "apk" ? t("emu.android.apk", { version: c?.version ?? "" }) : t(`emu.android.${channel}`);
  }

  /** What the line says, and how it looks. */
  function status(s: SystemInfo): { label: string; kind: "ok" | "warn" | "" } {
    const b = biosBySystem.get(s.system);
    if (s.present) {
      return b?.state === "missing"
        ? { label: t("setup.consoles.bios_missing"), kind: "warn" }
        : { label: t("setup.consoles.ready"), kind: "ok" };
    }
    if (android && s.core)
      return { label: t(addingCores ? "setup.consoles.will_install" : "setup.consoles.later"), kind: "" };
    if (android) {
      const channel = channelOf(s);
      if (!s.channels.length)
        return { label: t(s.note ? "setup.consoles.by_hand" : "setup.consoles.no_android"), kind: "warn" };
      return channel ? { label: channelLabel(s, channel), kind: "" } : { label: t("setup.consoles.later"), kind: "" };
    }
    if (queued(s))
      return { label: s.install ? t("setup.consoles.will_install") : t("setup.consoles.will_open"), kind: "" };
    if (s.install || s.guided) return { label: t("setup.consoles.later"), kind: "" };
    return { label: t("setup.emulators.configure"), kind: "warn" };
  }

  /** The emulator by its name, then the system files still missing. */
  function detail(s: SystemInfo): string {
    const name = (s.present || s.install || android) && s.note ? s.note : (s.emulator ?? "—");
    const missing = biosBySystem.get(s.system)?.state === "missing" ? (biosBySystem.get(s.system)?.missing ?? []) : [];
    return [name, ...(missing.length ? [missing.join(", ")] : [])].join(" · ");
  }

  function pickBios() {
    ontouch();
    pickFolder((path) => (biosAnswers = { ...biosAnswers, folder: path }));
  }
</script>

{#if !systems.length}
  <div class="setup-card">
    <p class="note inset">{ui.importing ? t("setup.consoles.scanning") : t("setup.consoles.none")}</p>
  </div>
{:else}
  <div class="setup-card">
    {#if !android && installable.length}
      <button
        role="switch"
        aria-checked={!!allQueued}
        class="fx set-item all"
        data-emulators-all
        tabindex="-1"
        onclick={toggleAll}
      >
        <span class="setup-row">
          <span>{t("setup.consoles.all", { n: installable.length })}</span>
          <small>{t("setup.consoles.all_help")}</small>
        </span>
        <i class="toggle" class:on={allQueued}></i>
      </button>
      <div class="set-sep"></div>
    {/if}
    {#if coreless}
      <button
        class="fx set-item all"
        data-cores-all
        tabindex="-1"
        disabled={addingCores}
        onclick={() => addCores(true)}
      >
        <span class="setup-row">
          <span>{t("setup.consoles.all", { n: coreless })}</span>
          <small>{t("launch.core.install_help")}</small>
        </span>
        <span class="pill">{addingCores ? "…" : "＋"}</span>
      </button>
      <div class="set-sep"></div>
    {/if}
    {#each systems as s (s.system)}
      {@const st = status(s)}
      {@const actionable = !s.present && (android ? s.channels.length > 0 : s.install || s.guided)}
      <button
        class="fx set-item"
        data-emulator-system={s.system}
        role={actionable && !android ? "switch" : undefined}
        aria-checked={actionable && !android ? queued(s) : undefined}
        tabindex="-1"
        disabled={!actionable}
        onclick={() => (android ? cycleChannel(s) : toggle(s))}
      >
        <span class="setup-row">
          <span>{nameOf(s.system)}</span>
          <small>{detail(s)}</small>
        </span>
        <span class="pill {st.kind}">{st.label}</span>
        {#if actionable && !android}<i class="toggle" class:on={queued(s)}></i>{/if}
      </button>
    {/each}
    {#if ui.importing}<p class="note inset">{t("setup.consoles.scanning")}</p>{/if}
  </div>

  {#if missingBios.length}
    <div class="setup-label">{t("setup.consoles.bios_title")}</div>
    <div class="setup-card">
      {#if android}
        <p class="note inset">{t("setup.bios.manual")}</p>
      {:else}
        <button class="fx set-item" data-bios-folder tabindex="-1" onclick={pickBios}>
          <span class="setup-row">
            <span>{t("setup.consoles.bios_pick")}</span>
            <small>{biosAnswers.folder || t("setup.consoles.bios_help")}</small>
          </span>
          <span class="pill">{biosAnswers.folder ? "✓" : "＋"}</span>
        </button>
      {/if}
    </div>
  {/if}
  <p class="note foot">{t("setup.consoles.foot", { n: ready, total: systems.length })}</p>
{/if}

<style>
  .inset {
    margin: 8px 12px;
  }
  .foot {
    margin: 12px 4px 0;
  }
  .set-item:disabled {
    cursor: default;
  }
</style>
