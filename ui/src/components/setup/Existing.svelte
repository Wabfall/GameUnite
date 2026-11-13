<script lang="ts">
  import { plural, t } from "../../lib/i18n";

  type FrontendEntry = { kind: string; dir: string; games: number; modified: number; import: boolean };

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
  const frontends = $derived((answers.frontends ?? found.frontends ?? []) as FrontendEntry[]);

  function toggleFrontend(index: number) {
    const next = frontends.map((f, i) => (i === index ? { ...f, import: !f.import } : f));
    answers.frontends = next;
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    {#if found.found || found.games}
      <p>{t("setup.existing.found", { n: found.games ?? 0 })}</p>
      {#if found.location}<p class="note">{found.location}</p>{/if}
      <p class="note">{t("setup.existing.explain")}</p>
    {:else}
      <p class="note">{t("setup.existing.frontends.only")}</p>
    {/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#if found.found || found.games}
        <button
          class="fx set-item"
          data-existing="import"
          tabindex="-1"
          onclick={() => (answers.import = !answers.import)}
        >
          <span>{t("setup.existing.import")}</span>
          <i class="toggle" class:on={answers.import}></i>
        </button>
        <button class="fx set-item" data-existing="sync" tabindex="-1" onclick={() => (answers.sync = !answers.sync)}>
          <span>{t("setup.existing.sync")}</span>
          <i class="toggle" class:on={answers.sync}></i>
        </button>
        {#if !found.sync}<small class="note">{t("setup.existing.old")}</small>{/if}
      {/if}
      {#if frontends.length}
        {#if found.found || found.games}<div class="set-sep"></div>{/if}
        <p class="note">{t("setup.existing.frontends")}</p>
        <p class="note">{t("setup.existing.frontends.help")}</p>
        {#each frontends as f, i (`${f.kind}:${f.dir}`)}
          <button
            class="fx set-item"
            data-frontend={`${f.kind}:${f.dir}`}
            tabindex="-1"
            onclick={() => toggleFrontend(i)}
          >
            <span>{t(`frontends.kind.${f.kind}`)}</span>
            <small>{f.dir}</small>
            <small>{plural("frontends.games", f.games ?? 0)}</small>
            <i class="toggle" class:on={f.import}></i>
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>
