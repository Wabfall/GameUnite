<script lang="ts">
  import { onMount, tick } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { api, events } from "../lib/api";
  import type { EmulatorRow } from "../lib/bindings/EmulatorRow";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import {
    androidChannels,
    candidateOption,
    candidateOrder,
    groupRows,
    quickInstall,
    rowNote,
    rowVersion,
    sheetActions,
    sortRows,
    statusLine,
    withUpdates,
    type AndroidInstallChannel,
    type SheetAction,
  } from "../lib/emulators";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { id = null }: { id?: string | null } = $props();
  let rows = $state<EmulatorRow[]>([]);
  let systems = $state<SystemEntry[]>([]);
  let failed = $state(false);
  /** The list is drawn whole: a pad starts on the first emulator, not on what is under them. */
  let loaded = $state(false);
  let searching = $state(false);
  let checking = $state(false);
  const android = $derived(ui.capabilities?.platform === "android");
  type Gatekeeper = { id: string; name: string; bundle: string; status: string };
  let gatekeeper = $state<Gatekeeper | null>(null);

  /** The consoles by name, never by the id of their folder. */
  const names = $derived(new Map(systems.map((s) => [s.id, s.fullName] as const)));

  const DOMAINS = ["pads", "quality", "cheevos"] as const;
  const row = $derived(id ? (rows.find((r) => r.id === id) ?? null) : null);
  const pending = $derived(withUpdates(rows));
  const groups = $derived(groupRows(rows));
  const here = $derived(new Set(groups.here.map((r) => r.id)));

  async function load() {
    try {
      const [list, known] = await Promise.all([api.emulators(), api.systemList().catch(() => systems)]);
      rows = sortRows(list);
      systems = known;
      failed = false;
    } catch {
      failed = true;
    }
    loaded = true;
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  onMount(() => {
    const off = events.installProgress((p) => {
      if (p.job) return;
      void load();
    });
    // The APK's result comes once the user confirmed in Android's installer.
    const offResult = events.androidInstallResult(() => void load());
    return () => {
      void off.then((f) => f());
      void offResult.then((f) => f());
    };
  });

  async function searchAgain() {
    searching = true;
    try {
      await api.discoverNow();
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      searching = false;
    }
  }

  async function checkUpdates() {
    checking = true;
    try {
      const list = await api.checkEmulatorUpdates();
      await load();
      if (!list.length) ui.notify(t("emu.updates.none"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      checking = false;
    }
  }

  async function updateAll() {
    try {
      const n = await api.updateAllEmulators();
      ui.notify(t("emu.updates.queued", { count: n }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  function addDir() {
    void ui.askText(
      t("emu.found.addDirTitle"),
      "",
      async (value) => {
        const dir = value.trim();
        if (!dir) return;
        try {
          await api.addEmulatorDir(dir);
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
      { hint: t("emu.found.addDirHint") },
    );
  }

  async function choose(r: EmulatorRow) {
    const options = candidateOrder(r.candidates).map((c) => ({
      id: c.exe,
      ...candidateOption(c),
      on: c.chosen,
    }));
    await ui.openModal({
      kind: "choice",
      title: t("emu.found.chooseAction"),
      options,
      pick: async (exe) => {
        try {
          await api.chooseEmulatorPath(r.id, exe);
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    });
  }

  function openRow(r: EmulatorRow) {
    if (r.candidates.length > 1) void choose(r);
    else void ui.open({ kind: "emulator", id: r.id });
  }

  async function checkGatekeeper(id: string) {
    const g = await invoke<Gatekeeper | null>("emulator_gatekeeper", { id });
    gatekeeper = g?.status === "needsApproval" ? g : null;
  }

  async function openPrivacy() {
    try {
      await invoke("open_privacy_settings");
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function tryAgain() {
    if (!gatekeeper) return;
    try {
      await invoke("try_launch_emulator", { id: gatekeeper.id });
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function run(r: EmulatorRow, a: SheetAction) {
    try {
      if (a === "install" || a === "update") {
        await api.installEmulator(r.id);
        await checkGatekeeper(r.id);
      } else if (a === "guided") {
        await ui.openModal({
          kind: "report",
          title: r.name,
          text: [android ? "" : r.policyNote, t("emu.guided.how")].filter(Boolean).join("\n\n"),
          lines: [],
        });
        await api.guidedInstall(r.id);
        await checkGatekeeper(r.id);
      } else if (a === "uninstall" || a === "uninstall_all") {
        await api.uninstallEmulator(r.id, a === "uninstall");
        gatekeeper = null;
      }
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function installAndroid(r: EmulatorRow, channel: AndroidInstallChannel) {
    try {
      await api.androidInstall(r.id, channel);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function toggleDomain(r: EmulatorRow, d: "pads" | "quality" | "cheevos") {
    try {
      await api.setEmulatorDomain(r.id, d, !r[d]);
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function release(r: EmulatorRow) {
    try {
      ui.notify(await api.releaseEmulator(r.id));
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  function license(r: EmulatorRow) {
    const text = [r.license, r.licenseUrl, r.homepage, r.donateUrl].filter(Boolean).join("\n");
    void ui.openModal({ kind: "report", title: r.name, text, lines: [] });
  }
</script>

{#snippet line(r: EmulatorRow)}
  {@const quick = quickInstall(r, android)}
  {@const note = rowNote(r)}
  {@const known = r.systems.map((s) => names.get(s) ?? s).join(", ")}
  <div class="set-row">
    <button class="fx set-item" data-emu={r.id} tabindex="-1" onclick={() => openRow(r)}>
      <span class="two">
        <b>{r.name}</b>
        {#if known}<em>{known}</em>{/if}
        {#if note}<em class="warn">{note}</em>{/if}
      </span>
      {#if !quick || here.has(r.id)}
        <small>{rowVersion(r)}</small>
        <svg class="chev" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
      {/if}
    </button>
    {#if quick && !here.has(r.id)}
      <button
        class="fx pill"
        data-emu-install={r.id}
        tabindex="-1"
        aria-label="{t('emu.action.install')} {r.name}"
        onclick={() => (quick === "install" || quick === "guided" ? run(r, quick) : installAndroid(r, quick))}
      >
        {t("emu.action.install")}
      </button>
    {/if}
  </div>
{/snippet}

{#if id}
  {#if row}
    <div class="scroller">
      <div class="inner settings">
        <div class="p-head">
          <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.emulators")}</div>
          <h1>{row.name}</h1>
          <div class="meta">
            <span>{row.license}</span>
            <span class="dot">{statusLine(row)}</span>
          </div>
          {#if row.policyNote && !android}<p class="note">{row.policyNote}</p>{/if}
        </div>
        {#if gatekeeper && gatekeeper.id === row.id}
          <div class="set-panel wide" data-emu-gatekeeper={gatekeeper.id}>
            <div class="set-items">
              <div class="set-item">
                <span>{t("emu.gatekeeper.title", { name: gatekeeper.name })}</span>
                <small>{t("emu.gatekeeper.steps", { name: gatekeeper.name })}</small>
              </div>
              <div class="set-sep"></div>
              <button class="fx set-item" data-emu-action="gatekeeper-open" tabindex="-1" onclick={openPrivacy}>
                <span>{t("emu.gatekeeper.open")}</span>
              </button>
              <button class="fx set-item" data-emu-action="gatekeeper-retry" tabindex="-1" onclick={tryAgain}>
                <span>{t("emu.gatekeeper.retry")}</span>
              </button>
            </div>
          </div>
        {/if}
        <div class="set-panel wide">
          <div class="set-items">
            {#if android}
              {#each androidChannels(row) as c (c.channel)}
                <button
                  class="fx set-item"
                  data-emu-action={`android-${c.channel}`}
                  tabindex="-1"
                  onclick={() => installAndroid(row, c.channel)}
                >
                  <span>
                    {c.channel === "apk"
                      ? t("emu.android.apk", { version: c.version ?? "" })
                      : t(`emu.android.${c.channel}`)}
                  </span>
                </button>
              {/each}
              {#if androidChannels(row).length === 0}
                <p class="note">{t("emu.android.none")}</p>
              {/if}
              <div class="set-sep"></div>
              {#if row.androidConfig?.status === "automatic"}
                <div class="set-item info" data-emu-config="automatic">
                  <span>{t("emu.android.config.automatic")}</span>
                  <small>{t("emu.android.config.path", { path: row.androidConfig.path ?? "" })}</small>
                </div>
              {:else if row.androidConfig}
                <div class="set-item info" data-emu-config="manual">
                  <span>{t("emu.android.config.manual")}</span>
                  <small>
                    {t("emu.android.config.controller")} · {t("emu.android.config.resolution")} · {t(
                      "emu.android.config.cheevos",
                    )}
                  </small>
                </div>
              {:else}
                <p class="note">{t("emu.android.config.none")}</p>
              {/if}
            {:else}
              {#each sheetActions(row) as a (a)}
                <button class="fx set-item" data-emu-action={a} tabindex="-1" onclick={() => run(row, a)}>
                  <span>{t(`emu.action.${a}`)}</span>
                </button>
              {/each}
            {/if}
            {#if row.candidates.length > 1}
              <button class="fx set-item" data-emu-action="choose" tabindex="-1" onclick={() => choose(row)}>
                <span>{t("emu.found.chooseAction")}</span>
              </button>
            {/if}
            {#if !android}
              <div class="set-sep"></div>
              {#each DOMAINS as d (d)}
                <button
                  role="switch"
                  aria-checked={row[d]}
                  class="fx set-item"
                  data-domain={d}
                  tabindex="-1"
                  onclick={() => toggleDomain(row, d)}
                >
                  <span>{t(`emu.domain.${d}`)}</span>
                  <i class="toggle" class:on={row[d]}></i>
                </button>
              {/each}
              <div class="set-sep"></div>
              <button class="fx set-item" data-emu-action="release" tabindex="-1" onclick={() => release(row)}>
                <span>{t("emu.release")}</span>
              </button>
            {/if}
            <button class="fx set-item" data-emu-action="license" tabindex="-1" onclick={() => license(row)}>
              <span>{t("emu.license")}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  {:else}
    <div class="scroller">
      <div class="inner settings">
        <div class="p-head">
          <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.emulators")}</div>
          <h1>{t("emu.title")}</h1>
          {#if failed}
            <div class="empty">
              {t("error.load")}
              <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}
{:else}
  <div class="scroller">
    <div class="inner settings">
      <div class="p-head">
        <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.emulators")}</div>
        <h1>{t("emu.title")}</h1>
      </div>
      {#if failed}
        <div class="empty">
          {t("error.load")}
          <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
        </div>
      {:else if loaded}
        <div class="set-panel wide">
          <div class="set-items">
            {#if groups.here.length}
              <h3 class="set-label">{t("emu.group.here")}</h3>
              {#each groups.here as r (r.id)}{@render line(r)}{/each}
            {/if}
            {#if groups.missing.length}
              <h3 class="set-label">{t("emu.group.missing")}</h3>
              {#each groups.missing as r (r.id)}{@render line(r)}{/each}
            {/if}
            {#if rows.length}<div class="set-sep"></div>{/if}
            <button
              class="fx set-item"
              data-emu-action="discover"
              tabindex="-1"
              onclick={searchAgain}
              disabled={searching}
            >
              <span>{searching ? t("emu.found.searching") : t("emu.found.search")}</span>
            </button>
            <button class="fx set-item" data-emu-action="add-dir" tabindex="-1" onclick={addDir}>
              <span>{t("emu.found.addDir")}</span>
            </button>
            {#if !android}
              <button
                class="fx set-item"
                data-emu-action="check-updates"
                tabindex="-1"
                onclick={checkUpdates}
                disabled={checking}
              >
                <span>{checking ? t("emu.updates.checking") : t("emu.updates.check")}</span>
              </button>
              {#if pending.length}
                <button class="fx set-item" data-emu-action="update-all" tabindex="-1" onclick={updateAll}>
                  <span>{t("emu.updates.all", { count: pending.length })}</span>
                </button>
              {/if}
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}
