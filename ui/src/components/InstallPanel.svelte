<script lang="ts">
  import { api } from "../lib/api";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { InstallTarget } from "../lib/bindings/InstallTarget";
  import { percent, statusLine, sizeText } from "../lib/downloads";
  import { lang, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { g, store }: { g: GameSummary; store: string } = $props();

  const dl = $derived(ui.downloads.items.find((d) => d.key === g.key));
  let target = $state<InstallTarget | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (g.installed || dl) return;
    let live = true;
    void api
      .installTarget(g.id)
      .then((x) => {
        if (live) target = x;
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  });

  async function install() {
    busy = true;
    await ui.install(g.id);
    busy = false;
  }

  async function manage() {
    if (!dl) return;
    try {
      await api.manageDownload(dl.key);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function forget() {
    if (!dl) return;
    try {
      ui.setDownloads(await api.downloadRemove(dl.key));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  const fraction = $derived(dl?.state.kind === "running" ? (dl.progress.total ? dl.progress.done / dl.progress.total : null) : null);
</script>

{#if dl}
  <div class="install-panel downloading" data-download={dl.key}>
    <div class="ip-head">
      <span>{statusLine(dl, lang())}</span>
      {#if fraction !== null}<b>{percent(fraction)}%</b>{/if}
    </div>
    <div class="bar" class:warn={dl.state.kind === "failed"}>
      <i style="width: {percent(fraction)}%"></i>
    </div>
    <div class="ip-actions">
      {#if dl.backend === "steam"}
        <button class="fx btn" data-act="manage" tabindex="-1" onclick={manage}>
          {t("download.manage")}
        </button>
      {/if}
      <button class="fx btn ghost" data-act="forget" tabindex="-1" onclick={forget}>
        {t("download.remove")}
      </button>
    </div>
  </div>
{:else}
  <div class="install-panel">
    <button class="fx btn" data-act="install" tabindex="-1" disabled={busy} onclick={install}>
      {t("store.install", { store })}
    </button>
    {#if target?.folder}
      <span class="ip-target">
        {t("download.target", {
          folder: target.folder,
          free: target.free !== null ? sizeText(target.free, lang()) : "?",
          unit: lang() === "fr" ? "Go" : "GB",
        })}
      </span>
    {:else if target}
      <span class="ip-target">{t("download.target.store", { store })}</span>
    {/if}
  </div>
{/if}
