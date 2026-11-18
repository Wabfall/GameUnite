<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../lib/i18n";
  import { SECTION_ICONS } from "../lib/icons";
  import { actions } from "../lib/settings/actions";
  import { SECTION_GROUPS, type SectionId } from "../lib/settings/items";
  import { emptyContext, loadContext, sectionItems, type SectionCtx } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let ctx = $state<SectionCtx>(emptyContext());
  let root = $state<HTMLElement>();
  const items = $derived(
    ui.settings
      ? sectionItems(ui.settingsSection, ui.settings, { ...ctx, theme: ui.theme, inputMap: ui.inputMap ?? ctx.inputMap }, actions)
      : [],
  );

  async function load() {
    ctx = await loadContext();
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void ui.settingsVersion;
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void ui.mode;
    void load();
  });

  /** A on a section: its details get the focus (B brings it back here). */
  async function openSection(s: SectionId) {
    ui.settingsSection = s;
    await tick();
    const first = root?.querySelector<HTMLElement>(".set-panel .fx:not([disabled])");
    if (first) ui.focusEl(first);
  }

  // The section follows the focus in the left column (like the tabs).
  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const s = (e.target as HTMLElement).dataset.sec as SectionId | undefined;
      if (s && s !== ui.settingsSection) ui.settingsSection = s;
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings">
    <div class="p-head"><h1>{t("settings.title")}</h1></div>
    <div class="set-cols">
      <nav class="set-nav">
        {#each SECTION_GROUPS as g (g.id)}
          <div class="set-group">{t(`settings.group.${g.id}`)}</div>
          {#each g.sections as s (s)}
            <button
              class="fx set-sec"
              class:on={ui.settingsSection === s}
              data-sec={s}
              tabindex="-1"
              onclick={() => void openSection(s)}
              ><span class="ico"><svg viewBox="0 0 24 24" aria-hidden="true"><path d={SECTION_ICONS[s]} /></svg></span
              ><span class="t">{t(`settings.sec.${s}`)}</span></button
            >
          {/each}
        {/each}
      </nav>
      <div class="set-panel">
        {#if items.length}<SettingItems {items} />{/if}
      </div>
    </div>
  </div>
</div>
