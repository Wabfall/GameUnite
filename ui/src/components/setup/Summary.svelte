<script lang="ts">
  import { api } from "../../lib/api";
  import type { SummaryFacts } from "../../lib/bindings/SummaryFacts";
  import { plural, t } from "../../lib/i18n";
  import { startWithSystemKey } from "../../lib/setup";
  import { ui } from "../../lib/ui.svelte";

  let { info, startup = $bindable({}) }: { info: any; startup: any } = $props();
  const facts = $derived(((info ?? {}).facts ?? null) as SummaryFacts | null);
  const failed = $derived(
    (((info ?? {}).items ?? []) as { step: string; status: string }[]).filter((i) => i.status === "failed"),
  );
  const android = $derived(ui.capabilities?.platform === "android");
  const STORES: Record<string, string> = {
    steam: "Steam",
    epic: "Epic Games",
    ubisoft: "Ubisoft Connect",
    gog: "GOG",
    ea: "EA app",
    battlenet: "Battle.net",
    xbox: "Xbox",
    riot: "Riot Games",
    ankama: "Ankama",
    minecraft: "Minecraft",
    amazon: "Amazon Games",
    itch: "itch.io",
    rockstar: "Rockstar Games",
    hoyoverse: "HoYoPlay",
    wargaming: "Wargaming Game Center",
    roblox: "Roblox",
    lutris: "Lutris",
    launchers: t("store.launchers"),
  };

  async function openUsageAccess() {
    try {
      await api.openUsageAccess();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function addToSteam() {
    try {
      const n = await api.steamAddShortcut();
      ui.notify(t("set.addToSteam.done", { n }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="setup-card facts">
  {#if !facts}
    <p class="note inset">{t("setup.loading")}</p>
  {:else}
    <div class="fact" data-summary="games">
      <b>{facts.games}</b>
      <span class="setup-row">
        <span>{plural("setup.summary.games", facts.games)}</span>
        <small>
          {#if ui.importing}{t("setup.summary.importing")}{:else}{plural("setup.summary.systems", facts.systems)}{/if}
        </small>
      </span>
    </div>
    {#if facts.stores.length && !android}
      <div class="fact" data-summary="stores">
        <b>{facts.stores.length}</b>
        <span class="setup-row">
          <span>{plural("setup.summary.stores", facts.stores.length)}</span>
          <small>{facts.stores.map((s) => STORES[s] ?? s).join(", ")}</small>
        </span>
      </div>
    {/if}
    {#if facts.installing}
      <div class="fact" data-summary="installing">
        <b>⟳</b>
        <span class="setup-row">
          <span>{t("setup.summary.installing")}</span>
          <small>{t("setup.summary.play_meanwhile")}</small>
        </span>
      </div>
    {/if}
    {#if facts.hosts.length}
      <div class="fact" data-summary="hosts">
        <b>{facts.hosts.length}</b>
        <span class="setup-row">
          <span>{plural("setup.summary.hosts", facts.hosts.length)}</span>
          <small>{facts.hosts.join(", ")}</small>
        </span>
      </div>
    {/if}
    {#if facts.sharing}
      <div class="fact" data-summary="sharing">
        <b>✓</b>
        <span class="setup-row"><span>{t("setup.summary.sharing")}</span></span>
      </div>
    {/if}
    {#each failed as f (f.step)}
      <div class="fact warn" data-summary-failed={f.step}>
        <b>!</b>
        <span class="setup-row">
          <span>{t(`setup.step.${f.step}`)} · {t("setup.summary.failed")}</span>
          <small>{t("setup.summary.retry")}</small>
        </span>
      </div>
    {/each}
  {/if}
</div>

<div class="setup-label">{t("setup.step.startup")}</div>
<div class="setup-card">
  {#if android}
    {#if ui.capabilities?.hasHomeApp}
      <button
        role="switch"
        aria-checked={!!startup.homeApp}
        class="fx set-item"
        data-startup="home"
        tabindex="-1"
        onclick={() => (startup = { ...startup, homeApp: !startup.homeApp })}
      >
        <span class="setup-row">
          <span>{t("setup.startup.homeApp")}</span><small>{t("setup.startup.android")}</small>
        </span>
        <i class="toggle" class:on={startup.homeApp}></i>
      </button>
    {/if}
    {#if ui.capabilities?.hasUsageAccess}
      <button class="fx set-item" data-startup="usage" tabindex="-1" onclick={openUsageAccess}>
        <span class="setup-row">
          <span>{t("setup.startup.usage")}</span><small>{t("setup.startup.usage.hint")}</small>
        </span>
      </button>
    {/if}
  {:else}
    {#if ui.capabilities?.canAutostart !== false}
      <button
        role="switch"
        aria-checked={!!startup.startWithWindows}
        class="fx set-item"
        data-startup="system"
        tabindex="-1"
        onclick={() => (startup = { ...startup, startWithWindows: !startup.startWithWindows })}
      >
        <span>{t(startWithSystemKey(ui.capabilities))}</span>
        <i class="toggle" class:on={startup.startWithWindows}></i>
      </button>
    {/if}
    <button
      role="switch"
      aria-checked={!!startup.fullscreen}
      class="fx set-item"
      data-startup="fullscreen"
      tabindex="-1"
      onclick={() => (startup = { ...startup, fullscreen: !startup.fullscreen })}
    >
      <span>{t("set.startFullscreen")}</span>
      <i class="toggle" class:on={startup.fullscreen}></i>
    </button>
    {#if info?.steamInstalled && ui.capabilities?.canAddToSteam}
      <button class="fx set-item" data-startup="steam" tabindex="-1" onclick={addToSteam}>
        <span class="setup-row"><span>{t("set.addToSteam")}</span><small>{t("setup.summary.steam")}</small></span>
      </button>
    {/if}
  {/if}
</div>
<p class="note foot">{t("setup.summary.later")}</p>

<style>
  /* The numbers of the library, side by side like the canvas's "C'est prêt". */
  :global(.setup .setup-card).facts {
    flex-direction: row;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: center;
    gap: 14px 56px;
    padding: 8px 0 18px;
    background: none;
    -webkit-backdrop-filter: none;
    backdrop-filter: none;
  }
  .fact {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    max-width: 260px;
    text-align: center;
  }
  .fact b {
    flex: none;
    font-family: var(--display);
    font-weight: 800;
    font-size: calc(48px * var(--fs));
    letter-spacing: -0.03em;
    line-height: 1;
    font-variant-numeric: tabular-nums;
  }
  .facts .fact :global(.setup-row) {
    align-items: center;
    text-align: center;
    flex: none;
  }
  .facts .fact :global(.setup-row small) {
    font-size: calc(14px * var(--fs));
    color: var(--fg-dim);
    text-align: center;
  }
  :global(:root[data-format="salon"] .setup:not(.touch)) .fact b {
    font-size: calc(38px * var(--fs));
  }
  .fact.warn b {
    color: #ffc266;
  }
  .inset {
    margin: 8px 12px;
  }
  .foot {
    margin: 12px 4px 0;
  }
</style>
