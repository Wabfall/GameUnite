<script lang="ts">
  import { api } from "../lib/api";
  import type { Download } from "../lib/bindings/Download";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { InstallTarget } from "../lib/bindings/InstallTarget";
  import type { Queue } from "../lib/bindings/Queue";
  import type { RemoteDownload } from "../lib/bindings/RemoteDownload";
  import { missingSpace, percent, sizeText, statusLine } from "../lib/downloads";
  import { t } from "../lib/i18n";
  import { art } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import DownloadRing from "../components/DownloadRing.svelte";

  const TOP = "M5 5h14M12 20V9M7.5 13.5L12 9l4.5 4.5";
  const AGAIN = "M20 11a8 8 0 10-2.3 6.3M20 5v6h-6";
  const GET = "M12 4v11M7 10l5 5 5-5M5 20h14";

  const items = $derived(ui.downloads.items);
  const current = $derived(items[0]);
  const done = $derived(ui.downloads.completed);
  const hosts = $derived(
    ui.hostDownloads.filter((h) => h.online && (h.downloads.items.length || h.downloads.completed.length)),
  );
  const fraction = $derived(
    current?.state.kind === "running" && current.progress.total ? current.progress.done / current.progress.total : null,
  );

  /** The library's game of each download: its picture, its page. */
  let games = $state<Record<string, GameSummary>>({});
  /** Where a stopped download goes: how much is to free there. */
  let targets = $state<Record<string, InstallTarget>>({});
  const asked = new Set<string>();

  async function look(d: Download) {
    if (asked.has(d.key)) return;
    asked.add(d.key);
    const g = (await api.search(d.name).catch(() => [])).find((x) => x.key === d.key);
    if (g) games[d.key] = g;
  }
  $effect(() => {
    for (const d of [...items, ...done]) void look(d);
  });
  $effect(() => {
    for (const d of items) {
      const g = games[d.key];
      if (!g || d.state.kind !== "failed" || targets[d.key]) continue;
      void api
        .installTarget(g.id)
        .then((x) => (targets[d.key] = x))
        .catch(() => {});
    }
  });

  /** The status, with the space to free when the drive is full. */
  function line(d: Download): string {
    const need = missingSpace(d, targets[d.key] ?? null);
    return need
      ? t("download.status.no_space_need", { n: sizeText(need.bytes), unit: t("unit.gb"), drive: need.drive })
      : statusLine(d);
  }

  async function queue(change: Promise<Queue>) {
    try {
      ui.setDownloads(await change);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
  const moveTop = (key: string) => queue(api.downloadMoveToFront(key));
  const forget = (key: string) => queue(api.downloadRemove(key));
  const resume = (key: string) => queue(api.downloadResume(key));

  const isTool = (d: Download) => d.backend === "legendary" || d.backend === "gogdl";
  /** Stopped, and GameUnite can start it again itself. */
  const canRetry = (d: Download) => d.state.kind === "failed" && isTool(d);
  const togglePause = (d: Download) =>
    d.state.kind === "paused" || canRetry(d) ? resume(d.key) : queue(api.downloadPause(d.key));

  async function manage(d: Download) {
    try {
      await api.manageDownload(d.key);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  function open(d: Download) {
    const g = games[d.key];
    if (g) void ui.open({ kind: "game", id: g.id });
  }

  function play(d: Download) {
    const g = games[d.key];
    if (g) void ui.launch(g.id, g.name);
  }

  $effect(() => {
    void ui.refreshRemoteDownloads();
    const timer = setInterval(() => void ui.refreshRemoteDownloads(), 2000);
    return () => clearInterval(timer);
  });

  /** The line of the queue that has the focus: X acts on it, and on nothing else. */
  let focused = $state<string | null>(null);
  const picked = $derived(ui.touchOnly ? undefined : items.slice(1).find((d) => d.key === focused));

  $effect(() => {
    const onFocus = (e: Event) => (focused = (e.target as HTMLElement).dataset.queued ?? null);
    document.addEventListener("gu-focus", onFocus);
    return () => document.removeEventListener("gu-focus", onFocus);
  });
  $effect(() => {
    const d = picked;
    if (!d) return;
    ui.extraHints = [["sound", t(canRetry(d) ? "error.retry" : "download.move_top")]];
    ui.navHook = (n) => {
      if (n !== "sound") return false;
      void (canRetry(d) ? resume(d.key) : moveTop(d.key));
      return true;
    };
    return () => {
      ui.extraHints = [];
      ui.navHook = null;
    };
  });
</script>

{#snippet picture(d: Download | RemoteDownload)}
  {@const a = games[d.key] ? art(games[d.key], "wide") : null}
  <span class="dl-thumb">
    {#if a}
      <img src={a.url} alt="" />
    {:else if d.state.kind === "running" && d.progress.total}
      <DownloadRing fraction={d.progress.done / d.progress.total} size={30} label={d.name} />
    {:else}
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={GET} /></svg>
    {/if}
  </span>
{/snippet}

{#snippet words(d: Download | RemoteDownload, status: string)}
  <span class="dl-txt">
    <span class="dl-name">{d.name}</span>
    <span class="dl-status" class:bad={d.state.kind === "failed"}>{status}</span>
  </span>
{/snippet}

<div class="scroller">
  <div class="inner downloads">
    <div class="p-head">
      <h1>{t("download.title")}</h1>
    </div>

    {#if current}
      <section class="dl-current" data-current={current.key}>
        {@render picture(current)}
        <div class="dl-info">
          <h2>{current.name}</h2>
          {#if fraction !== null}
            <div class="bar"><i style="width: {percent(fraction)}%"></i></div>
          {/if}
          <p class="dl-figures" class:bad={current.state.kind === "failed"}>{line(current)}</p>
          <div class="actions">
            {#if current.backend === "steam"}
              <button class="fx btn" tabindex="-1" onclick={() => manage(current)}>{t("download.manage")}</button>
            {:else if isTool(current)}
              <button class="fx btn" tabindex="-1" onclick={() => togglePause(current)}>
                {t(
                  current.state.kind === "failed"
                    ? "error.retry"
                    : current.state.kind === "paused"
                      ? "download.resume"
                      : "download.pause",
                )}
              </button>
            {/if}
            <button class="fx btn" tabindex="-1" onclick={() => forget(current.key)}>{t("download.remove")}</button>
          </div>
        </div>
      </section>
    {/if}

    <div class="dl-cols">
      {#if items.length > 1}
        <section class="dl-block">
          <h2>{t("download.queue")}</h2>
          {#each items.slice(1) as d (d.key)}
            <div class="dl-line">
              <button class="fx dl-hit" data-key={d.key} data-queued={d.key} tabindex="-1" onclick={() => open(d)}>
                {@render picture(d)}{@render words(d, line(d))}
              </button>
              {#if ui.touchOnly}
                {@const label = t(canRetry(d) ? "error.retry" : "download.move_top")}
                <button
                  class="round-act"
                  tabindex="-1"
                  aria-label={label}
                  title={label}
                  onclick={() => (canRetry(d) ? resume(d.key) : moveTop(d.key))}
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={canRetry(d) ? AGAIN : TOP} /></svg>
                </button>
              {/if}
            </div>
          {/each}
        </section>
      {/if}

      {#if done.length}
        <section class="dl-block">
          <h2>{t("download.completed")}</h2>
          {#each done as d (d.key)}
            <div class="dl-line still">
              {@render picture(d)}{@render words(d, statusLine(d))}
              <button class="fx btn small" data-key={d.key} tabindex="-1" onclick={() => play(d)}>
                {t("download.play")}
              </button>
            </div>
          {/each}
        </section>
      {/if}

      {#each hosts as h (h.host)}
        <section class="dl-block">
          <h2>{t("download.on_host", { host: h.name })}</h2>
          {#each [...h.downloads.items, ...h.downloads.completed] as d (d.key)}
            <div class="dl-line still">{@render picture(d)}{@render words(d, statusLine(d))}</div>
          {/each}
        </section>
      {/each}
    </div>

    {#if !current && !done.length && !hosts.length}
      <div class="dl-none">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={GET} /></svg>
        <b>{t("download.empty.title")}</b>
        <span>{t("download.empty")}</span>
      </div>
    {/if}
  </div>
</div>
