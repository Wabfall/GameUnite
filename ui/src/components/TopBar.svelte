<script lang="ts">
  import { locale, t } from "../lib/i18n";
  import { GEAR, TAB_ICONS } from "../lib/icons";
  import { TABS, ui } from "../lib/ui.svelte";
  import { overall } from "../lib/downloads";
  import DownloadRing from "./DownloadRing.svelte";
  import InstallProgress from "./InstallProgress.svelte";

  let { el = $bindable(), gone }: { el?: HTMLElement; gone: boolean } = $props();
  let now = $state(new Date());
  const openSettings = () => (ui.top?.kind === "settings" ? undefined : ui.open({ kind: "settings" }));
  /** Android's overflow button (⋮): the options of the screen; a long press on a game gives its own. */
  const dots = $derived(
    ui.touchOnly || ui.capabilities?.platform === "android" || (ui.format === "narrow" && !ui.pad) || ui.roomy,
  );
  /** It ends the bar of tabs where there is one, on tablets, TVs and phones held sideways. */
  const inBar = $derived(ui.format !== "narrow");
  $effect(() => {
    const h = setInterval(() => (now = new Date()), 15000);
    return () => clearInterval(h);
  });
</script>

{#snippet menu(cls: string)}
  <button
    class="fx {cls}"
    data-act="menu"
    tabindex="-1"
    aria-label={t("hint.menu")}
    onclick={() => ui.sendNav?.("menu")}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5.5v.01M12 12v.01M12 18.5v.01" /></svg>
  </button>
{/snippet}

<header class="top" class:gone bind:this={el}>
  {#if ui.format === "narrow" && ui.tab !== "home"}
    <!-- The home needs no name: it starts with a picture. -->
    <h1 class="ttl">{t(`tabs.${ui.tab}`)}</h1>
  {/if}
  <nav class="tabs" aria-label={t("nav.sections")}>
    {#each TABS as tab (tab)}
      <button
        class="fx tab"
        class:on={ui.tab === tab}
        data-tab={tab}
        aria-current={ui.tab === tab ? "page" : undefined}
        aria-label={t(`tabs.${tab}`)}
        tabindex="-1"
        onclick={() => ui.switchTab(tab, true)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={TAB_ICONS[tab]} /></svg><span>{t(`tabs.${tab}`)}</span>
      </button>
    {/each}
    {#if ui.mode === "full"}
      <span class="sep" aria-hidden="true"></span>
      <button
        class="fx top-set"
        data-act="settings"
        tabindex="-1"
        title={t("settings.title")}
        aria-label={t("settings.title")}
        onclick={openSettings}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d={GEAR} /></svg>
      </button>
    {/if}
    {#if dots && inBar}{@render menu("top-set dots")}{/if}
  </nav>
  <!-- Out of the flow (position: absolute): what comes and goes here (scraper, downloads,
       installs) never moves the tabs, which stay centred. -->
  <div class="top-side">
    {#if ui.scrapeStatus && (ui.scrapeStatus.running || ui.scrapeStatus.queued > 0) && !ui.scrapeStatus.paused}
      <span class="scrape-dot" title={t("scraper.title.running")}>⟳ {ui.scrapeStatus.queued}</span>
    {/if}
    {#if ui.downloads.items.length}
      <button
        class="fx top-dl"
        aria-label="{t('download.title')}, {ui.downloads.items.length}"
        tabindex="-1"
        title={t("download.title")}
        onclick={() => ui.open({ kind: "downloads" })}
      >
        <DownloadRing fraction={overall(ui.downloads.items)} size={18} label={t("download.title")} />
        <span>{ui.downloads.items.length}</span>
      </button>
    {/if}
    <InstallProgress />
    {#if ui.format === "narrow" && ui.mode === "full"}
      <!-- Upright, the tabs are at the bottom: the gear stays up here. -->
      <button
        class="fx top-ib"
        data-act="settings"
        tabindex="-1"
        title={t("settings.title")}
        aria-label={t("settings.title")}
        onclick={openSettings}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d={GEAR} /></svg>
      </button>
    {/if}
    {#if dots && !inBar}{@render menu(`top-menu dots${ui.touchOnly ? " touch" : ""}`)}{/if}
    <div class="clock">{now.toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" })}</div>
  </div>
</header>
