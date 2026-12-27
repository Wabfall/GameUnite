<script lang="ts">
  import { t } from "../../lib/i18n";
  import { signIn } from "../../lib/phonelogin";
  import { ui } from "../../lib/ui.svelte";

  let {
    info,
    answers = $bindable({}),
    ontouch,
    reload,
  }: { info: any; answers: any; ontouch: () => void; reload?: () => void } = $props();
  const found = $derived(info ?? {});
  const LABELS: Record<string, string> = {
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
  const ALL = [
    "steam",
    "epic",
    "ubisoft",
    "gog",
    "ea",
    "battlenet",
    "xbox",
    "riot",
    "ankama",
    "minecraft",
    "amazon",
    "itch",
    "rockstar",
    "hoyoverse",
    "wargaming",
    "roblox",
    "lutris",
    "launchers",
  ];
  const keys = $derived(ui.capabilities?.stores.length ? ui.capabilities.stores : ALL);
  const detected = $derived(keys.filter((k) => found.detected?.[k] || k === "steam"));
  const others = $derived(keys.filter((k) => !detected.includes(k)));
  /** The stores not found here stay folded until asked for. */
  let showOthers = $state(false);

  function toggle(key: string) {
    ontouch();
    answers = { ...answers, stores: { ...(answers.stores ?? {}), [key]: !answers.stores?.[key] } };
  }
</script>

{#snippet store(key: string)}
  <button
    role="switch"
    aria-checked={!!answers.stores?.[key]}
    class="fx set-item"
    data-store={key}
    tabindex="-1"
    onclick={() => toggle(key)}
  >
    <span class="setup-row">
      <span>{LABELS[key] ?? key}</span>
      {#if key === "steam" && found.steamConnected}
        <small>{t("setup.stores.steam_connected", { id: found.steamId ?? "", n: found.steamOwned ?? 0 })}</small>
      {/if}
    </span>
    {#if found.detected?.[key]}<span class="pill ok">{t("setup.stores.detected")}</span>{/if}
    <i class="toggle" class:on={answers.stores?.[key]}></i>
  </button>
  {#if key === "steam" && answers.stores?.steam && !found.steamConnected}
    <!-- Owned games too: the key is typed on the phone (QR code), not with the controller. -->
    <button
      class="fx set-item"
      data-steam-connect
      tabindex="-1"
      onclick={() => void signIn("steam", { needsAccount: !found.steamId, done: reload })}
    >
      <span>{t("store.steam.connect")}</span>
      <span class="pill">{t("phone.with_phone")}</span>
    </button>
  {/if}
{/snippet}

<div class="setup-card">
  {#if detected.length}
    {#each detected as key (key)}{@render store(key)}{/each}
  {:else}
    <p class="note empty">{t("setup.stores.none")}</p>
  {/if}
  {#if others.length}
    {#if showOthers}
      <div class="setup-label">{t("setup.stores.others")}</div>
      {#each others as key (key)}{@render store(key)}{/each}
    {:else}
      <button class="fx set-item" data-stores-more tabindex="-1" onclick={() => (showOthers = true)}>
        <span>{t("setup.stores.more", { n: others.length })}</span>
      </button>
    {/if}
  {/if}
</div>
<p class="note">{t("setup.stores.steam_optional")}</p>

<style>
  .empty {
    margin: 8px 12px;
  }
  .note {
    margin: 12px 4px 0;
  }
</style>
