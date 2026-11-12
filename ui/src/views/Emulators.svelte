<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, events } from "../lib/api";
  import type { EmulatorRow } from "../lib/bindings/EmulatorRow";
  import { rowState, sheetActions, sortRows, type SheetAction } from "../lib/emulators";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { id = null }: { id?: string | null } = $props();
  let rows = $state<EmulatorRow[]>([]);
  let failed = $state(false);

  const DOMAINS = ["pads", "quality", "cheevos"] as const;
  const row = $derived(id ? (rows.find((r) => r.id === id) ?? null) : null);
  const systemCount = $derived(new Set(rows.flatMap((r) => r.systems)).size);

  async function load() {
    try {
      rows = sortRows(await api.emulators());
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
      if (!p.job) void load();
    });
    return () => void off.then((f) => f());
  });

  const version = (r: EmulatorRow) => (rowState(r) === "update" ? r.update : r.installed) ?? "";
  const stateText = (r: EmulatorRow) => t(`emu.state.${rowState(r)}`, { version: version(r) });

  async function run(r: EmulatorRow, a: SheetAction) {
    try {
      if (a === "install" || a === "update") await api.installEmulator(r.id);
      else if (a === "guided") {
        await ui.openModal({
          kind: "report",
          title: r.name,
          text: [r.policyNote, t("emu.guided.how")].filter(Boolean).join("\n\n"),
          lines: [],
        });
        await api.guidedInstall(r.id);
      } else if (a === "uninstall" || a === "uninstall_all") await api.uninstallEmulator(r.id, a === "uninstall");
      await load();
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
            <span class="dot">{stateText(row)}</span>
          </div>
          {#if row.policyNote}<p class="note">{row.policyNote}</p>{/if}
        </div>
        <div class="set-panel wide">
          <div class="set-items">
            {#each sheetActions(row) as a (a)}
              <button class="fx set-item" data-emu-action={a} tabindex="-1" onclick={() => run(row, a)}>
                <span>{t(`emu.action.${a}`)}</span>
              </button>
            {/each}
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
      {#if failed}
        <div class="empty">
          {t("error.load")}
          <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
        </div>
      {:else if rows.length}
        <div class="set-panel wide">
          <div class="set-items">
            {#each rows as r (r.id)}
              <button class="fx set-item" data-emu={r.id} tabindex="-1" onclick={() => ui.open({ kind: "emulator", id: r.id })}>
                <span>{r.name}</span>
                <small>
                  <span>{stateText(r)}</span>
                  {#if r.systems.length}<span class="dot">· {r.systems.join(", ")}</span>{/if}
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
