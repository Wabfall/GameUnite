<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import { groupLabel } from "../lib/collections";
  import { plural, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import CollectionTile from "../components/CollectionTile.svelte";

  let cols = $state<CollectionRow[]>([]);
  let failed = $state(false);
  let root = $state<HTMLElement>();

  async function load() {
    try {
      cols = (await api.collections(ui.showHiddenCollections)).filter((c) => c.gameCount > 0 || c.kind !== "auto");
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    if (ui.tab === "collections") ui.focusFirstIfNone();
  }
  $effect(() => {
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void ui.showHiddenCollections;
    void load();
  });

  const groups = $derived.by(() => {
    const m = new Map<string, CollectionRow[]>();
    for (const c of cols) {
      const k = groupLabel(c.groupName);
      m.set(k, [...(m.get(k) ?? []), c]);
    }
    return [...m];
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const c = cols.find((x) => x.id === Number((e.target as HTMLElement).dataset.col));
      if (c && c.artGame !== null) ui.backdrop = { url: mediaUrl(c.artGame, "art", "backdrop"), soft: true };
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner">
    <header class="p-head">
      <h1>{t("page.collections")}</h1>
      <div class="meta"><span>{plural("meta.collections", cols.length)}</span></div>
    </header>
    {#if failed}
      <div class="empty">
        {t("error.load")} <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      </div>
    {/if}
    {#each groups as [group, list] (group)}
      <section class="sect">
        <h2>{group}</h2>
        <div class="grid colls">
          {#each list as c (c.id)}<CollectionTile {c} />{/each}
        </div>
      </section>
    {/each}
  </div>
</div>
