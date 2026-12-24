<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { gamesCount } from "../lib/format";
  import { plural, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";
  import SystemTile from "../components/SystemTile.svelte";

  let systems = $state<SystemRow[]>([]);
  let failed = $state(false);
  let root = $state<HTMLElement>();

  async function load() {
    try {
      systems = (await api.systems()).filter((s) => s.gameCount > 0);
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    if (ui.tab === "systems") ui.focusFirstIfNone();
  }
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  const groups = $derived.by((): [string, SystemRow[]][] => {
    // On an upright phone a maker often has one console: a title and a line each left it alone.
    if (ui.format === "narrow") return systems.length ? [["", systems]] : [];
    const m = new Map<string, SystemRow[]>();
    for (const s of systems) {
      const k = s.manufacturer ?? t("systems.other");
      m.set(k, [...(m.get(k) ?? []), s]);
    }
    return [...m];
  });
  const total = $derived(systems.reduce((a, s) => a + s.gameCount, 0));

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const s = systems.find((x) => x.id === (e.target as HTMLElement).dataset.sys);
      if (s && s.artGame !== null) ui.backdrop = { url: mediaUrl(s.artGame, "art", "backdrop"), soft: true };
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner">
    <header class="p-head">
      <h1>{t("page.systems")}</h1>
      <div class="meta">
        <span>{plural("meta.systems", systems.length)}</span><span class="dot">{gamesCount(total)}</span>
      </div>
    </header>
    {#if failed}
      <div class="empty">
        {t("error.load")} <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      </div>
    {/if}
    {#each groups as [maker, list] (maker)}
      <section class="sect">
        {#if maker}<h2>{maker}</h2>{/if}
        <div class="grid systems">
          {#each list as s (s.id)}<SystemTile {s} />{/each}
        </div>
      </section>
    {/each}
  </div>
</div>
