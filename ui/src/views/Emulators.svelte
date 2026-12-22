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
    sheetActions,
    sortRows,
    statusLine,
    withUpdates,
    type AndroidInstallChannel,
    type SheetAction,
  } from "../lib/emulators";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { id = null }: { id?: string | null } = $props();
  let rows = $state<EmulatorRow[]>([]);
  let systems = $state<SystemEntry[]>([]);
  let failed = $state(false);
  let searching = $state(false);
  let checking = $state(false);
  let permissionPending = $state<string | null>(null);
  const android = $derived(ui.capabilities?.platform === "android");
  type Gatekeeper = { id: string; name: string; bundle: string; status: string };
  let gatekeeper = $state<Gatekeeper | null>(null);

  /** The consoles by name, never by the id of their folder. */
  const names = $derived(new Map(systems.map((s) => [s.id, s.fullName] as const)));

  const DOMAINS = ["pads", "quality", "cheevos"] as const;
  const row = $derived(id ? (rows.find((r) => r.id === id) ?? null) : null);
  const pending = $derived(withUpdates(rows));
  const systemCount = $derived(new Set(rows.flatMap((r) => r.systems)).size);

  async function load() {
    try {
      const [list, known] = await Promise.all([api.emulators(), api.systemList().catch(() => systems)]);
      rows = sortRows(list);
      systems = known;
      failed = false;
    } catch {
      failed = true;
    }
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
      if (p.lastError === "needsPermission" && permissionPending) {
        const id = permissionPending;
        permissionPending = null;
        void needsPermission(id);
      }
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
          text: [r.policyNote, t("emu.guided.how")].filter(Boolean).join("\n\n"),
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
      // Only the APK can come back asking for "install unknown apps".
      permissionPending = channel === "apk" ? r.id : null;
      await api.androidInstall(r.id, channel);
    } catch (e) {
      permissionPending = null;
      ui.notify(ui.errorText(e));
    }
  }

  async function needsPermission(id: string) {
    const name = rows.find((r) => r.id === id)?.name ?? id;
    await ui.openModal({
      kind: "report",
      title: t("emu.android.permissionTitle", { name }),
      text: t("emu.android.needsPermission"),
      lines: [],
    });
    try {
      await api.androidOpenUnknownSources();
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
          {#if row.policyNote}<p class="note">{row.policyNote}</p>{/if}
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
                <button class="fx set-item" data-domain={d} tabindex="-1" onclick={() => toggleDomain(row, d)}>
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
        <div class="meta"><span>{plural("meta.systems", systemCount)}</span></div>
      </div>
      <div class="actions">
        <button class="fx chipb" data-emu-action="discover" tabindex="-1" onclick={searchAgain} disabled={searching}>
          {searching ? t("emu.found.searching") : t("emu.found.search")}
        </button>
        <button class="fx chipb" data-emu-action="add-dir" tabindex="-1" onclick={addDir}>
          {t("emu.found.addDir")}
        </button>
        {#if !android}
          <button
            class="fx chipb"
            data-emu-action="check-updates"
            tabindex="-1"
            onclick={checkUpdates}
            disabled={checking}
          >
            {checking ? t("emu.updates.checking") : t("emu.updates.check")}
          </button>
          {#if pending.length}
            <button class="fx chipb" data-emu-action="update-all" tabindex="-1" onclick={updateAll}>
              {t("emu.updates.all", { count: pending.length })}
            </button>
          {/if}
        {/if}
      </div>
      {#if failed}
        <div class="empty">
          {t("error.load")}
          <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
        </div>
      {:else if rows.length}
        <div class="set-panel wide">
          <div class="set-items">
            {#each rows as r (r.id)}
              <button class="fx set-item" data-emu={r.id} tabindex="-1" onclick={() => openRow(r)}>
                <span>{r.name}</span>
                <small>
                  <span>{statusLine(r)}</span>
                  {#if r.systems.length}<span class="dot">
                      · {r.systems.map((s) => names.get(s) ?? s).join(", ")}
                    </span>{/if}
                </small>
              </button>
            {/each}
          </div>
        </div>
      {:else}
        <p class="note">{t("set.none")}</p>
      {/if}
    </div>
  </div>
{/if}
