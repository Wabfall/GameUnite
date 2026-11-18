<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { OrganisePlanView } from "../lib/bindings/OrganisePlanView";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let { rootId }: { rootId: string } = $props();
  let plan = $state<OrganisePlanView | null>(null);
  let undo = $state(false);

  const groups = $derived.by(() => {
    const out: Record<string, number> = {};
    for (const m of plan?.moves ?? []) {
      const cut = Math.max(m.to.lastIndexOf("\\"), m.to.lastIndexOf("/"));
      const system = cut > 0 ? (m.to.slice(0, cut).split(/[\\/]/).pop() ?? "") : "";
      out[system] = (out[system] ?? 0) + 1;
    }
    return Object.entries(out).sort((a, b) => a[0].localeCompare(b[0]));
  });

  async function load() {
    try {
      plan = await api.organisePlan(rootId);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
    await tick();
    ui.focusFirstIfNone();
  }

  onMount(() => void load());

  async function apply() {
    if (!(await ui.confirm(t("organise.apply.confirm"), t("organise.apply")))) return;
    try {
      await api.organiseApply(rootId);
      ui.importing = true;
      ui.notify(t("organise.done"));
      await ui.back();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function undoIt() {
    try {
      undo = await api.organiseUndo(rootId);
      ui.importing = true;
      ui.notify(t(undo ? "organise.undone" : "organise.no_undo"));
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("roots.title")}</div>
      <h1>{t("organise.title")}</h1>
      <p class="note">{t("organise.help")}</p>
      {#if plan}
        <div class="meta">
          <span>{plural("organise.move_count", plan.moves.length)}</span>
          {#if plan.conflicts.length}<span class="dot">
              · {plural("organise.conflicts", plan.conflicts.length)}
            </span>{/if}
        </div>
      {/if}
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        <button class="fx set-item" data-organise="apply" tabindex="-1" onclick={apply}>
          {t("organise.apply")}
        </button>
        <button class="fx set-item" data-organise="undo" tabindex="-1" onclick={undoIt}>
          {t("organise.undo")}
        </button>
        <button class="fx set-item" data-organise="cancel" tabindex="-1" onclick={() => void ui.back()}>
          {t("common.cancel")}
        </button>
        <div class="set-sep"></div>
        {#each groups as [system, n] (system)}
          <div class="set-item" tabindex="-1">
            <span>{system}</span>
            <small>{plural("organise.move_count", n)}</small>
          </div>
        {/each}
        {#if plan && !plan.moves.length}
          <p class="note">{t("organise.nothing")}</p>
        {/if}
        {#if plan?.conflicts.length}
          <div class="set-sep"></div>
          <p class="note">{t("organise.conflicts.help")}</p>
          {#each plan.conflicts as c (c)}
            <div class="set-item" tabindex="-1"><span>{c}</span></div>
          {/each}
        {/if}
        {#if plan?.unknown.length}
          <div class="set-sep"></div>
          <p class="note">{t("organise.unknown.help")}</p>
          {#each plan.unknown as u (u)}
            <div class="set-item" tabindex="-1"><span>{u}</span></div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
</div>
