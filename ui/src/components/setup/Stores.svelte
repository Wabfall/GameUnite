<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
  const LABELS: Record<string, string> = {
    steam: "Steam",
    epic: "Epic Games",
    ubisoft: "Ubisoft Connect",
    gog: "GOG",
    ea: "EA app",
    battlenet: "Battle.net",
    xbox: "Xbox",
  };
  const keys = ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"];
  function toggle(key: string) {
    answers.stores = { ...(answers.stores ?? {}), [key]: !answers.stores?.[key] };
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.stores.found")}</p>
    {#if found.steamConnected}
      <p class="note">{t("setup.stores.steam_connected", { id: found.steamId ?? "", n: found.steamOwned ?? 0 })}</p>
    {:else}
      <p class="note">{t("setup.stores.steam_optional")}</p>
    {/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#each keys as key (key)}
        <button class="fx set-item" data-store={key} tabindex="-1" onclick={() => toggle(key)}>
          <span>{LABELS[key]}</span>
          <small class="dot">{found.detected?.[key] ? t("setup.stores.detected") : ""}</small>
          <i class="toggle" class:on={answers.stores?.[key]}></i>
        </button>
      {/each}
    </div>
  </div>
</div>
