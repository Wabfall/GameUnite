<script lang="ts">
  // "Partager ce PC" (maquette RemoteHost): what is there, what "Préparer ce PC" will do, one
  // administrator prompt for all of it.
  import type { ApolloStatus } from "../../lib/bindings/ApolloStatus";
  import { t } from "../../lib/i18n";
  import { hostTiles } from "../../lib/hostTiles";
  import { actions } from "../../lib/settings/actions";

  let { info, answers = $bindable({}), reload }: { info: any; answers: any; reload: () => Promise<void> } = $props();
  const apollo = $derived(((info ?? {}).apollo ?? null) as ApolloStatus | null);
  const tiles = $derived(apollo ? hostTiles(apollo) : []);
  const left = $derived(tiles.filter((x) => x.todo).length);
  let busy = $state(false);

  async function prepare() {
    busy = true;
    try {
      await actions.addToApollo();
      await reload();
    } finally {
      busy = false;
    }
  }
</script>

<div class="setup-card">
  <button
    role="switch"
    aria-checked={!!answers.enabled}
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

{#if apollo === null}
  <p class="note inset">…</p>
{:else}
  <div class="tiles">
    {#each tiles as tile (tile.id)}
      <div class="setup-card tile" data-host-tile={tile.id}>
        <b>{tile.label}</b>
        <small>{tile.detail}</small>
        <span class="pill" class:ok={tile.state === "ok"} class:warn={tile.state === "warn"}>{tile.pill}</span>
      </div>
    {/each}
  </div>
  {#if left > 0}
    <div class="setup-card">
      <button class="fx set-item" data-host="apollo" tabindex="-1" disabled={busy} onclick={() => void prepare()}>
        <span>{t("setup.host.prepare", { n: left })}</span>
      </button>
    </div>
    <p class="note foot">
      {apollo.installed
        ? t("setup.host.caption.keep", { name: apollo.name ?? "Sunshine" })
        : t("setup.host.caption.install")}
    </p>
  {:else if apollo.ready}
    <p class="note foot done" data-host="ready">{t("setup.host.done")}</p>
  {/if}
{/if}
<p class="note foot">{t("setup.host.foot")}</p>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 12px;
    margin: 12px 0;
  }
  .tile {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 14px 16px;
    margin: 0;
    min-height: 140px;
  }
  .tile small {
    opacity: 0.72;
    line-height: 1.4;
  }
  .tile .pill {
    margin-top: auto;
    align-self: flex-start;
  }
  .inset {
    margin: 8px 12px;
  }
  .foot {
    margin: 12px 4px 0;
  }
  .done {
    opacity: 1;
  }
</style>
