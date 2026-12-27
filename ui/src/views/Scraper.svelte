<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, events } from "../lib/api";
  import type { ScrapeStatus } from "../lib/bindings/ScrapeStatus";
  import { locale, t } from "../lib/i18n";
  import { lineText, progress, quotaRatio } from "../lib/scraper";
  import { ui } from "../lib/ui.svelte";

  let s = $state<ScrapeStatus | null>(null);

  onMount(() => {
    void api.scraperStatus().then(async (x) => {
      s = x;
      await tick();
      ui.focusFirstIfNone();
    });
    const un = events.scrapeProgress((x) => (s = x));
    return () => void un.then((f) => f());
  });

  const at = (secs: number) =>
    new Intl.DateTimeFormat(locale(), { weekday: "long", hour: "2-digit", minute: "2-digit" }).format(
      new Date(secs * 1000),
    );

  const title = $derived.by(() => {
    if (!s) return "";
    if (s.waitingUntil) return t("scraper.title.waiting", { at: at(s.waitingUntil) });
    if (s.paused) return t("scraper.title.paused");
    if (s.running || s.queued) return t("scraper.title.running");
    return t("scraper.title.idle");
  });

  async function act(f: () => Promise<unknown>) {
    try {
      await f();
      s = await api.scraperStatus();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function account() {
    await ui.askText(
      t("scraper.account.login"),
      s?.account ?? "",
      async (login) => {
        if (!login) {
          await act(() => api.scraperSetAccount("", ""));
          await ui.closeModal();
          return;
        }
        await ui.askText(
          t("scraper.account.password"),
          "",
          async (pw) => {
            await act(() => ui.withSecretFallback(() => api.scraperSetAccount(login, pw)));
            await ui.closeModal();
          },
          { secret: true, allowEmpty: true, max: 100 },
        );
      },
      { allowEmpty: true, max: 100 },
    );
  }

  async function clear() {
    if (await ui.confirm(t("scraper.clear.confirm"), t("scraper.clear"))) await act(() => api.scraperClear());
  }
</script>

<div class="scraper">
  {#if s}
    <header class="scraper-head">
      <div class="eyebrow soft">{t("scraper.eyebrow")}</div>
      <h1>{title}</h1>
    </header>
    <div class="scraper-body">
      <div class="panel now">
        <div>
          <div class="meta-row">
            <span>{s.current ?? t("scraper.queue")}</span><span>{s.done} / {s.done + s.queued}</span>
          </div>
          <div class="bar"><i style:width="{progress(s) * 100}%"></i></div>
        </div>
        {#if s.quota}
          <div>
            <div class="meta-row"><span>{t("scraper.quota")}</span><span>{s.quota.used} / {s.quota.max}</span></div>
            <div class="bar warn"><i style:width="{(quotaRatio(s) ?? 0) * 100}%"></i></div>
          </div>
        {/if}
        <div class="mi">
          <span>{t("scraper.sources")}</span><span class="val">
            {s.sources.map((x) => t(`set.scraper.source.${x}`)).join(" › ")}
          </span>
        </div>
        <button
          role="switch"
          aria-checked={!s.overwrite}
          class="fx mi"
          tabindex="-1"
          onclick={() => act(() => api.scraperSetOverwrite(!s!.overwrite))}
        >
          <span>{t("scraper.only_empty")}</span><span class="toggle" class:on={!s.overwrite}></span>
        </button>
        <button class="fx mi" tabindex="-1" onclick={account}>
          <span>{t("scraper.account")}</span><span class="val">{s.account ?? t("scraper.account.none")}</span>
        </button>
        {#if !s.hasDev}<p class="note">{t("scraper.no_dev")}</p>{/if}
        {#each s.warnings.filter((w) => s!.hasDev || !w.startsWith("ScreenScraper:")) as w (w)}<p class="note">
            {w}
          </p>{/each}
        <div class="actions">
          <button class="fx btn" tabindex="-1" onclick={() => act(() => api.scraperPause(!s!.paused))}>
            {t(s.paused ? "scraper.resume" : "scraper.pause")}
          </button>
          <button class="fx btn" tabindex="-1" onclick={() => act(() => ui.scrape({ kind: "all" }, t("scraper.all")))}>
            {t("scraper.all")}
          </button>
          {#if s.queued}
            <button class="fx btn" tabindex="-1" onclick={clear}>{t("scraper.clear")}</button>
          {/if}
        </div>
      </div>
      <div class="panel recent">
        <div class="eyebrow soft">{t("scraper.recent")}</div>
        {#each s.recent as l (l.id)}
          {@const x = lineText(l)}
          <button
            class="fx mi"
            data-g={l.id}
            data-name={l.name}
            tabindex="-1"
            onclick={() => ui.open({ kind: "game", id: l.id })}
          >
            <span>{l.name}</span><span class="val line-{x.tone}">{x.text}</span>
          </button>
        {:else}
          <p class="note">{t("scraper.empty")}</p>
        {/each}
      </div>
    </div>
  {/if}
</div>
