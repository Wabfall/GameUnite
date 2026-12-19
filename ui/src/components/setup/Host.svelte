<script lang="ts">
  import type { ApolloStatus } from "../../lib/bindings/ApolloStatus";
  import { t } from "../../lib/i18n";
  import { actions } from "../../lib/settings/actions";

  let { info, answers = $bindable({}), reload }: { info: any; answers: any; reload: () => Promise<void> } = $props();
  const apollo = $derived(((info ?? {}).apollo ?? null) as ApolloStatus | null);

  async function addToApollo() {
    await actions.addToApollo();
    await reload();
  }
</script>

<div class="setup-card">
  <button
    class="fx set-item"
    data-host="enabled"
    tabindex="-1"
    onclick={() => (answers = { ...answers, enabled: !answers.enabled })}
  >
    <span class="setup-row">
      <span>{t("set.remote.host")}</span>
      <small>{t("setup.host.enabled_help")}</small>
    </span>
    <i class="toggle" class:on={answers.enabled}></i>
  </button>
</div>

<div class="setup-label">{t("set.remote.apollo")}</div>
<div class="setup-card">
  <div class="set-item status">
    <span class="setup-row">
      <span>{t("setup.host.apollo")}</span>
      <small>{t("setup.host.apollo_help")}</small>
    </span>
    {#if apollo === null}
      <span class="pill">…</span>
    {:else if apollo.installed}
      <span class="pill" class:ok={apollo.serviceRunning} class:warn={!apollo.serviceRunning}>
        {apollo.serviceRunning ? t("set.remote.apollo.running") : t("set.remote.apollo.stopped")}
      </span>
    {:else}
      <span class="pill warn">{t("set.remote.apollo.missing")}</span>
    {/if}
  </div>
  {#if apollo?.installed || apollo?.firewallOpen === false}
    <button
      class="fx set-item"
      data-host="apollo"
      tabindex="-1"
      disabled={apollo.ready}
      onclick={() => void addToApollo()}
    >
      <span>{t("set.remote.apollo.add")}</span>
      {#if apollo.ready}<span class="pill ok">{t("set.remote.apollo.present")}</span>{/if}
    </button>
  {/if}
</div>
<p class="note foot">{t("setup.host.foot")}</p>

<style>
  .status {
    cursor: default;
  }
  .foot {
    margin: 12px 4px 0;
  }
</style>
