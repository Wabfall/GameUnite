<script lang="ts">
  import { t } from "../lib/i18n";
  import { choiceOptions, getPath, valueText, type Item } from "../lib/settings/items";
  import { ui } from "../lib/ui.svelte";

  let { items, source }: { items: Item[]; source?: unknown } = $props();
  /** Where toggles and choices read their value: settings.json unless told otherwise. */
  const data = $derived(source ?? ui.settings);

  async function activate(it: Item) {
    if (it.kind === "toggle") {
      await ui.setSetting(it.path, !getPath(data, it.path));
    } else if (it.kind === "choice") {
      await ui.openModal({
        kind: "choice",
        title: it.title ?? it.label,
        options: choiceOptions(it, data),
        pick: async (id) => {
          await ui.closeModal();
          await ui.setSetting(it.path, it.options[Number(id)].value);
        },
      });
    } else if (it.kind === "action" && !it.busy) {
      await it.run();
    }
  }
</script>

<div class="set-items">
  {#each items as it (it.id)}
    {#if it.kind === "sep"}
      <div class="set-sep"></div>
    {:else if it.kind === "info"}
      <div class="set-item info" data-item={it.id}><span>{it.label}</span><small>{it.value}</small></div>
    {:else}
      <button
        class="fx set-item"
        class:danger={it.kind === "action" && it.danger}
        aria-busy={it.kind === "action" && it.busy ? "true" : undefined}
        data-item={it.id}
        tabindex="-1"
        onclick={() => activate(it)}
      >
        <span>{it.label}</span>
        {#if it.kind === "toggle"}
          <i class="toggle" class:on={!!getPath(data, it.path)}></i>
        {:else}
          <small>{valueText(it, data, t("common.on"), t("common.off"))}</small>
        {/if}
      </button>
    {/if}
  {/each}
</div>
