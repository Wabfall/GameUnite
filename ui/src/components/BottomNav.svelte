<script lang="ts">
  import { t } from "../lib/i18n";
  import { TABS, ui, type Tab } from "../lib/ui.svelte";

  let { el = $bindable() }: { el?: HTMLElement } = $props();
  // Outline icons, 24 × 24, stroke drawn by CSS.
  const ICONS: Record<Tab, string> = {
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
    systems: "M7 7h10a4 4 0 014 4v3a4 4 0 01-4 4H7a4 4 0 01-4-4v-3a4 4 0 014-4zM8 11v3M6.5 12.5h3",
    collections: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
    favorites: "M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z",
    search: "M11 5a6 6 0 110 12 6 6 0 010-12zM20 20l-4.5-4.5",
  };
</script>

<nav class="bnav" bind:this={el} aria-label={t("nav.sections")}>
  {#each TABS as tab (tab)}
    <button class="fx" class:on={ui.tab === tab} data-tab={tab} tabindex="-1" onclick={() => ui.switchTab(tab, true)}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[tab]} /></svg>
      <span>{t(`tabs.${tab}`)}</span>
    </button>
  {/each}
</nav>
