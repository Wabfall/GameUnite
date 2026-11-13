<script lang="ts">
  import { api } from "../lib/api";
  import type { Download } from "../lib/bindings/Download";
  import { percent, sizeText, statusLine } from "../lib/downloads";
  import { lang, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import DownloadRing from "../components/DownloadRing.svelte";

  const items = $derived(ui.downloads.items);
  const current = $derived(items[0]);
  const done = $derived(ui.downloads.completed);
  const fraction = $derived(
    current?.state.kind === "running" && current.progress.total
      ? current.progress.done / current.progress.total
      : null,
  );

  async function moveTop(key: string) {
    try {
      ui.setDownloads(await api.downloadMoveToFront(key));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function forget(key: string) {
    try {
      ui.setDownloads(await api.downloadRemove(key));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function manage(d: Download) {
    try {
      await api.manageDownload(d.key);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function togglePause(d: Download) {
    try {
      ui.setDownloads(
        d.state.kind === "paused"
          ? await api.downloadResume(d.key)
          : await api.downloadPause(d.key),
      );
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  const isTool = (d: Download) => d.backend === "legendary" || d.backend === "gogdl";

  async function play(d: Download) {
    try {
      const [g] = await api.search(d.key);
      if (g) void ui.launch(g.id, g.name);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  $effect(() => {
    void ui.refreshRemoteDownloads();
    const timer = setInterval(() => void ui.refreshRemoteDownloads(), 2000);
    return () => clearInterval(timer);
  });

  $effect(() => {
    ui.extraHints = [["sound", t("download.move_top")]];
    ui.navHook = (n) => {
      if (n !== "sound") return false;
      const el = document.querySelector<HTMLElement>("#views .view:not([hidden]) .fx.f[data-key]");
      if (!el?.dataset.key) return false;
      void moveTop(el.dataset.key);
      return true;
    };
    return () => {
      ui.extraHints = [];
      ui.navHook = null;
    };
  });
</script>

<div class="inner downloads">
  <div class="p-head">
    <h1>{t("download.title")}</h1>
  </div>

  {#if current}
    <section class="dl-current" data-current={current.key}>
      <span class="dl-big-ring">
        <DownloadRing fraction={fraction} size={96} label={current.name} showPercent />
      </span>
      <div class="dl-info">
        <h2>{current.name}</h2>
        <p>{statusLine(current, lang())}</p>
        {#if current.progress.total !== null}
          <div class="bar"><i style="width: {percent(fraction)}%"></i></div>
          <p class="dl-figures">
            {sizeText(current.progress.done, lang())} / {sizeText(current.progress.total, lang())}
            {lang() === "fr" ? "Go" : "GB"}
          </p>
        {/if}
        <div class="actions">
          {#if current.backend === "steam"}
            <button class="fx btn" tabindex="-1" onclick={() => manage(current)}>{t("download.manage")}</button>
          {:else if isTool(current)}
            <button class="fx btn" tabindex="-1" onclick={() => togglePause(current)}>
              {current.state.kind === "paused" ? t("download.resume") : t("download.pause")}
            </button>
          {/if}
          <button class="fx btn ghost" tabindex="-1" onclick={() => forget(current.key)}>{t("download.remove")}</button>
        </div>
      </div>
    </section>
  {:else}
    <p class="desc">{t("download.empty")}</p>
  {/if}

  {#if items.length > 1}
    <section class="dl-block">
      <h2>{t("download.queue")}</h2>
      {#each items.slice(1) as d, i (d.key)}
        <button class="fx dl-line" data-key={d.key} tabindex="-1" onclick={() => moveTop(d.key)}>
          <span class="dl-n">{i + 2}</span>
          <span class="dl-name">{d.name}</span>
          <span class="dl-status">{statusLine(d, lang())}</span>
        </button>
      {/each}
    </section>
  {/if}

  {#if done.length}
    <section class="dl-block">
      <h2>{t("download.completed")}</h2>
      {#each done as d (d.key)}
        <div class="dl-line done">
          <span class="dl-name">{d.name}</span>
          <span class="dl-status">{statusLine(d, lang())}</span>
          <button class="fx btn small" data-key={d.key} tabindex="-1" onclick={() => play(d)}>
            {t("download.play")}
          </button>
        </div>
      {/each}
    </section>
  {/if}

  {#each ui.hostDownloads as h (h.host)}
    {#if h.online && (h.downloads.items.length || h.downloads.completed.length)}
      <section class="dl-block">
        <h2>{t("download.on_host", { host: h.name })}</h2>
        {#each h.downloads.items as d (d.key)}
          <div class="dl-line">
            {#if d.state.kind === "running" && d.progress.total}
              <DownloadRing
                fraction={d.progress.done / d.progress.total}
                size={30}
                label={d.name}
              />
            {/if}
            <span class="dl-name">{d.name}</span>
            <span class="dl-status">{statusLine(d, lang())}</span>
          </div>
        {/each}
        {#each h.downloads.completed as d (d.key)}
          <div class="dl-line done">
            <span class="dl-name">{d.name}</span>
            <span class="dl-status">{statusLine(d, lang())}</span>
          </div>
        {/each}
      </section>
    {/if}
  {/each}
</div>
