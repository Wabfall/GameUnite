<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../../lib/api";
  import type { ClientHostView } from "../../lib/bindings/ClientHostView";
  import type { FoundHostView } from "../../lib/bindings/FoundHostView";
  import { t } from "../../lib/i18n";
  import { actions } from "../../lib/settings/actions";

  let { info, reload }: { info: any; reload: () => Promise<void> } = $props();
  const found = $derived(((info ?? {}).found ?? []) as FoundHostView[]);
  const paired = $derived(((info ?? {}).paired ?? []) as ClientHostView[]);
  let searching = $state(false);

  let allowed = $state(true);

  // Android 17+ hides the PC until the player allows it: asked here, where they look for it.
  onMount(async () => {
    const before = await api.localNetwork(false).catch(() => true);
    if (!before) await search();
  });

  async function search() {
    searching = true;
    try {
      allowed = await api.localNetwork(true).catch(() => true);
      await reload();
    } finally {
      searching = false;
    }
  }
</script>

{#if paired.length}
  <div class="setup-card">
    {#each paired as h (h.id)}
      <div class="set-item info-row" data-remote-paired={h.id}>
        <span class="setup-row"><span>{h.name}</span><small>{t("setup.remote.paired")}</small></span>
        <span class="pill ok">✓</span>
      </div>
    {/each}
  </div>
  <div class="setup-label">{t("setup.remote.more")}</div>
{/if}

<div class="setup-card">
  {#if info === undefined || searching}
    <p class="note inset">{t("setup.remote.searching")}</p>
  {:else if !allowed}
    <p class="note inset">{t("remote.network.denied")}</p>
    <button
      class="fx set-item"
      data-remote-action="settings"
      tabindex="-1"
      onclick={() => void actions.openAppSettings()}
    >
      <span>{t("emu.android.permission.open")}</span>
    </button>
  {:else if !found.length}
    <p class="note inset">{t("setup.remote.none")}</p>
  {/if}
  {#each found as h (h.id)}
    <button class="fx set-item" data-remote-host={h.id} tabindex="-1" onclick={() => void actions.pairRemoteHost(h)}>
      <span class="setup-row"><span>{h.name}</span><small>{h.addr}</small></span>
      <span class="pill">{t("setup.remote.pair")}</span>
    </button>
  {/each}
  <div class="set-sep"></div>
  <button class="fx set-item" data-remote-action="search" tabindex="-1" onclick={() => void search()}>
    <span>{t("setup.remote.search")}</span>
  </button>
  <button
    class="fx set-item"
    data-remote-action="address"
    tabindex="-1"
    onclick={() => void actions.addRemoteByAddress()}
  >
    <span>{t("set.remote.client.address")}</span>
  </button>
</div>
<p class="note foot">{t("setup.remote.help")}</p>

<style>
  .inset {
    margin: 8px 12px;
  }
  .foot {
    margin: 12px 4px 0;
  }
  .info-row {
    cursor: default;
  }
</style>
