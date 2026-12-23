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
  import { loadContext, pendingItems, sectionItems } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let ctx = $state.raw<SectionCtx>(last.ctx);
  let loaded = $state.raw<ReadonlySet<string>>(last.loaded);
  let reading = 0;
  let root = $state<HTMLElement>();
  const items = $derived(
    ui.settings
      ? pendingItems(
          ui.settingsSection,
          sectionItems(
            ui.settingsSection,
            ui.settings,
            { ...ctx, theme: ui.theme, inputMap: ui.inputMap ?? ctx.inputMap },
            actions,
          ),
          loaded,
        )
      : [],
  );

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

  // The sections are one sliding line on a phone: the open one stays in sight.
  $effect(() => {
    const open = root?.querySelector<HTMLElement>(`[data-sec="${ui.settingsSection}"]`);
    const line = open?.closest<HTMLElement>(".set-nav");
    if (!open || !line || ui.format !== "narrow") return;
    const [a, b] = [open.getBoundingClientRect(), line.getBoundingClientRect()];
    line.scrollBy({ left: a.left + a.width / 2 - b.left - b.width / 2, behavior: "smooth" });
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
    <div class="set-cols withhero">
      <aside class="set-hero" aria-hidden="true">
        {#if ui.settingsSection === "theme"}
          <div class="st-preview">
            <div class="mini"><span><i></i><i></i><i></i><i></i><i></i></span></div>
            <b class="pv-title">{ui.theme?.name ?? "Salon"}</b>
            <div class="pv-row"><i></i><i></i><i></i><i></i></div>
          </div>
          <h2>{ui.theme?.name ?? "Salon"}</h2>
          <p>{t("settings.desc.theme")}</p>
        {:else}
          <div class="tile-ico">
            <svg viewBox="0 0 24 24"><path d={SECTION_ICONS[ui.settingsSection]} /></svg>
          </div>
          <h2>{t(`settings.sec.${ui.settingsSection}`)}</h2>
          <p>{t(`settings.desc.${ui.settingsSection}`)}</p>
        {/if}
      </aside>
      <nav class="set-nav">
        {#each sectionGroups(ui.capabilities?.platform) as g (g.id)}
          <div class="set-group">{t(`settings.group.${g.id}`)}</div>
          {#each g.sections as s (s)}
            <button
              class="fx set-sec"
              class:on={ui.settingsSection === s}
              data-sec={s}
              tabindex="-1"
              onclick={() => void openSection(s)}
            >
              <span class="ico">
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SECTION_ICONS[s]} /></svg>
              </span><span class="t">{t(`settings.sec.${s}`)}</span>
            </button>
          {/each}
        {/each}
      </nav>
      <div class="set-panel">
        {#if ui.settingsSection === "theme" && ctx.themes.length}
          <div class="st-themes" role="group" aria-label={t("set.theme")}>
            {#each ctx.themes as th (th.id)}
              <button
                class="fx st-theme"
                class:on={ui.settings?.display.theme === th.id}
                data-theme-card={th.id}
                tabindex="-1"
                onclick={() => void ui.setSetting("display.theme", th.id)}
              >
                <span
                  class="card"
                  style={th.preview ? `background-image:url(${MEDIA_BASE}theme-preview/${th.id})` : ""}
                >
                  {#if !th.preview}
                    <!-- A theme without a picture of itself (the built-in one) is drawn. -->
                    <span class="st-draw" aria-hidden="true"><i></i><i></i><i></i><i></i></span>
                  {/if}
                  {#if ui.settings?.display.theme === th.id}
                    <span class="gu-check on"><svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></span>
                  {/if}
                </span>
                <b>{th.name}</b>
                <small>{th.builtin ? t("set.theme.builtin") : ""}</small>
              </button>
            {/each}
          </div>
        {/if}
        {#if items.length}<SettingItems {items} />{/if}
      </div>
    </div>
  </div>
</div>
