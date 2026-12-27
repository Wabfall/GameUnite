<script lang="ts">
  import { t } from "../lib/i18n";
  import { adjusted, choiceOptions, getPath, valueText, type Item } from "../lib/settings/items";
  import { sfx } from "../lib/sfx";
  import { ui } from "../lib/ui.svelte";

  let { items, source }: { items: Item[]; source?: unknown } = $props();
  /** Where toggles and choices read their value: settings.json unless told otherwise. */
  const data = $derived(source ?? ui.settings);

  type Choice = Extract<Item, { kind: "choice" }>;
  /** The slider under the finger, before it is let go. */
  let sliding = $state<number | null>(null);
  const percent = (it: Choice) => Number(getPath(data, it.path) ?? 0);

  async function slide(it: Choice, value: number) {
    await ui.setSetting(it.path, value);
    sliding = null;
    sfx.play("move");
  }

  /** ◀ ▶ of a pad (App.svelte sends them to the line that has the focus). */
  function adjusts(node: HTMLElement, it: Item) {
    let item = it;
    const on = (e: Event) => {
      if (item.kind !== "choice") return;
      const to = adjusted(item, data, (e as CustomEvent<number>).detail);
      if (to !== getPath(data, item.path)) void ui.setSetting(item.path, to);
    };
    node.addEventListener("gu-adjust", on);
    return { update: (x: Item) => (item = x), destroy: () => node.removeEventListener("gu-adjust", on) };
  }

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
      {#if it.label}<h3 class="set-label">{it.label}</h3>{:else}<div class="set-sep"></div>{/if}
    {:else if it.kind === "info"}
      <div class="set-item info" data-item={it.id}><span>{it.label}</span><small>{it.value}</small></div>
    {:else if it.kind === "choice" && it.slider && ui.touchOnly}
      <div class="set-item vol" data-item={it.id}>
        <span>{it.label}</span><small>{sliding ?? percent(it)} %</small>
        <input
          type="range"
          min="0"
          max="100"
          step="5"
          value={percent(it)}
          aria-label={it.label}
          oninput={(e) => (sliding = Number(e.currentTarget.value))}
          onchange={(e) => void slide(it, Number(e.currentTarget.value))}
        />
      </div>
    {:else}
      <button
        class="fx set-item"
        class:vol={it.kind === "choice" && it.slider && ui.phone}
        data-adjust={it.kind === "choice" && it.adjust ? "" : undefined}
        use:adjusts={it}
        class:danger={it.kind === "action" && it.danger}
        aria-busy={it.kind === "action" && it.busy ? "true" : undefined}
        data-item={it.id}
        role={it.kind === "toggle" ? "switch" : undefined}
        aria-checked={it.kind === "toggle" ? !!getPath(data, it.path) : undefined}
        tabindex="-1"
        onclick={() => activate(it)}
      >
        <span>{it.label}</span>
        {#if it.kind === "toggle"}
          <i class="toggle" class:on={!!getPath(data, it.path)}></i>
        {:else}
          <small>{valueText(it, data, t("common.on"), t("common.off"))}</small>
          {#if it.kind === "choice" && it.slider && ui.phone}
            <span class="bar" aria-hidden="true"><i style:width="{percent(it)}%"></i></span>
          {/if}
        {/if}
      </button>
    {/if}
  {/each}
</div>
