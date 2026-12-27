<script lang="ts" module>
  import { emptyContext, type SectionCtx } from "../lib/settings/sections";

  /** What the last visit read: shown at once when the screen opens again, then refreshed. */
  let last: { ctx: SectionCtx; loaded: ReadonlySet<string> } = { ctx: emptyContext(), loaded: new Set() };
</script>

<script lang="ts">
  import { tick } from "svelte";
  import { t } from "../lib/i18n";
  import { SECTION_ICONS } from "../lib/icons";
  import { MEDIA_BASE } from "../lib/media";
  import { actions } from "../lib/settings/actions";
  import { api } from "../lib/api";
  import { sectionGroups, type SectionId } from "../lib/settings/items";
  import { loadContext, pendingItems, sectionItems, sectionSummary } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let ctx = $state.raw<SectionCtx>(last.ctx);
  let loaded = $state.raw<ReadonlySet<string>>(last.loaded);
  let reading = 0;
  let root = $state<HTMLElement>();
  const linesOf = (id: SectionId) =>
    ui.settings
      ? pendingItems(
          id,
          sectionItems(id, ui.settings, { ...ctx, theme: ui.theme, inputMap: ui.inputMap ?? ctx.inputMap }, actions),
          loaded,
        )
      : [];
  const items = $derived(linesOf(ui.settingsSection));

  async function load() {
    const mine = ++reading;
    await loadContext((part) => {
      if (mine !== reading) return; // a newer reading took over
      ctx = { ...ctx, ...part };
      loaded = new Set([...loaded, ...Object.keys(part)]);
      last = { ctx, loaded };
    });
    await tick();
    // Not the first section: the focus chooses the section, and would leave the open one.
    ui.focusFirstIfNone(root?.querySelector<HTMLElement>(`[data-sec="${ui.settingsSection}"]`));
  }

  $effect(() => {
    void ui.settingsVersion;
    void ui.libraryVersion;
    void ui.collectionsVersion;
    void ui.mode;
    void load();
  });

  // Another section starts at its top.
  let panel = $state<HTMLElement>();
  $effect(() => {
    void ui.settingsSection;
    void ui.settingsIn;
    if (panel) panel.scrollTop = 0;
  });

  // Android 17+ hides the player's PC until it is allowed: asked when they open this section.
  let networkAsked = false;
  $effect(() => {
    if (ui.settingsSection !== "remote" || ui.capabilities?.platform !== "android" || networkAsked) return;
    networkAsked = true;
    void api
      .localNetwork(false)
      .then(async (allowed) => {
        if (!allowed && (await api.localNetwork(true))) void load();
      })
      .catch(() => {});
  });

  /** A on a section: its details get the focus (B brings it back here). */
  async function openSection(s: SectionId) {
    ui.settingsSection = s;
    ui.settingsIn = true;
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

{#snippet details()}
  {#if ui.settingsSection === "theme" && ctx.themes.length}
    <div class="st-themes" role="group" aria-label={t("set.theme")}>
      {#each ctx.themes as th (th.id)}
        <button
          class="fx st-theme"
          class:on={ui.settings?.display.theme === th.id}
          aria-pressed={ui.settings?.display.theme === th.id}
          data-theme-card={th.id}
          tabindex="-1"
          onclick={() => void ui.setSetting("display.theme", th.id)}
        >
          <span class="card" style={th.preview ? `background-image:url(${MEDIA_BASE}theme-preview/${th.id})` : ""}>
            {#if !th.preview}
              <!-- A theme without a picture of itself (the built-in one) is drawn. -->
              <span class="st-draw" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
            {/if}
            {#if ui.settings?.display.theme === th.id}
              <span class="gu-check on">
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>
              </span>
            {/if}
          </span>
          <b>{th.name}</b>
          <small>{th.builtin ? t("set.theme.builtin") : ""}</small>
        </button>
      {/each}
    </div>
  {/if}
  {#if items.length}<SettingItems {items} />{/if}
{/snippet}

{#snippet backArrow()}
  <button class="hd-back" aria-label={t("hint.back")} title={t("hint.back")} onclick={() => ui.sendNav?.("back")}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
  </button>
{/snippet}

{#if ui.phone}
  <!-- A phone: the whole list with what each section is set to, then the section. Upright, one after
       the other; sideways, side by side, each with its own header and its own scrolling. -->
  <div class="ps" bind:this={root}>
    <div class="ps-col" hidden={ui.format === "narrow" && ui.settingsIn}>
      <header class="ps-hd">
        {@render backArrow()}
        <h1>{t("settings.title")}</h1>
      </header>
      <div class="ps-body">
        <nav class="scroller ps-list" aria-label={t("hint.sections")}>
          {#each sectionGroups(ui.capabilities?.platform) as g (g.id)}
            <div class="set-group">{t(`settings.group.${g.id}`)}</div>
            {#each g.sections as s (s)}
              <button
                class="fx set-sec"
                class:on={ui.format === "pocket" && ui.settingsSection === s}
                aria-current={ui.format === "pocket" && ui.settingsSection === s ? "true" : undefined}
                data-sec={s}
                tabindex="-1"
                onclick={() => void openSection(s)}
              >
                <span class="ico">
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SECTION_ICONS[s]} /></svg>
                </span><span class="t">{t(`settings.sec.${s}`)}</span>
                {#if ui.format === "narrow" && ui.settings}
                  <small>{sectionSummary(s, linesOf(s), ui.settings)}</small>
                  <svg class="chev" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
                {/if}
              </button>
            {/each}
          {/each}
        </nav>
      </div>
    </div>
    <div class="ps-pan" hidden={ui.format === "narrow" && !ui.settingsIn}>
      <header class="ps-hd">
        {#if ui.format === "narrow"}{@render backArrow()}{/if}
        <h2>{t(`settings.sec.${ui.settingsSection}`)}</h2>
      </header>
      <div class="ps-body">
        <div class="scroller set-panel" bind:this={panel}>{@render details()}</div>
      </div>
    </div>
  </div>
{:else}
  <div class="scroller" bind:this={root}>
    <div class="inner settings">
      <div class="p-head"><h1>{t("settings.title")}</h1></div>
      <div class="set-cols main">
        <nav class="set-nav" aria-label={t("hint.sections")}>
          {#each sectionGroups(ui.capabilities?.platform) as g (g.id)}
            <div class="set-group">{t(`settings.group.${g.id}`)}</div>
            {#each g.sections as s (s)}
              <button
                class="fx set-sec"
                class:on={ui.settingsSection === s}
                aria-current={ui.settingsSection === s ? "true" : undefined}
                data-sec={s}
                tabindex="-1"
                onclick={() => void openSection(s)}
              >
                <span class="ico">
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SECTION_ICONS[s]} /></svg>
                </span><span class="t">{t(`settings.sec.${s}`)}</span>
                {#if ui.roomy && ui.settings}<small>{sectionSummary(s, linesOf(s), ui.settings)}</small>{/if}
              </button>
            {/each}
          {/each}
        </nav>
        <div class="set-panel">
          <header class="set-head">
            <h2>{t(`settings.sec.${ui.settingsSection}`)}</h2>
            <p>{t(`settings.desc.${ui.settingsSection}`)}</p>
            {#if ui.settingsSection === "theme"}
              <div class="st-preview" aria-hidden="true">
                <div class="mini"><span><i></i><i></i><i></i><i></i><i></i></span></div>
                <b class="pv-title">{ui.theme?.name ?? "Salon"}</b>
                <div class="pv-row"><i></i><i></i><i></i><i></i></div>
              </div>
            {/if}
          </header>
          {@render details()}
        </div>
      </div>
    </div>
  </div>
{/if}
