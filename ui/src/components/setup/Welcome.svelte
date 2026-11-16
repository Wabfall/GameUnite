<script lang="ts">
  import { lang, t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info }: { info: any } = $props();
  const found = $derived(info ?? {});
  /** `null`: the system's language, as long as nothing was chosen. */
  const chosen = $derived((found.language ?? null) as string | null);
  const NAMES: Record<string, string> = { fr: "Français", en: "English" };

  /** Changing the language reloads the interface, back on this screen. */
  function changeLanguage() {
    void ui.openModal({
      kind: "choice",
      title: t("setup.welcome.language"),
      options: [
        { id: "system", label: t("setup.welcome.system", { name: NAMES[lang()] ?? lang() }), on: chosen === null },
        { id: "fr", label: NAMES.fr, on: chosen === "fr" },
        { id: "en", label: NAMES.en, on: chosen === "en" },
      ],
      pick: async (id) => {
        await ui.closeModal();
        await ui.setSetting("language", id === "system" ? null : id);
      },
    });
  }
</script>

<div class="setup-card setup-welcome">
  <div class="setup-pad">
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={PAD} /></svg>
    <div class="setup-row">
      <span>
        {#if found.pad}
          {t("setup.welcome.pad", { name: found.pad })}
        {:else if ui.touchOnly}
          {t("setup.welcome.touch")}
        {:else}
          {t("setup.welcome.press")}
        {/if}
      </span>
      <small class="note">{t("setup.welcome.controls")}</small>
    </div>
  </div>
  <button class="fx set-item" data-setup-language tabindex="-1" onclick={changeLanguage}>
    <span class="setup-row">
      <span>{t("setup.welcome.language")}</span>
      <small>{chosen ? NAMES[chosen] ?? chosen : t("setup.welcome.system", { name: NAMES[lang()] ?? lang() })}</small>
    </span>
    <span class="pill">{t("setup.welcome.change")}</span>
  </button>
</div>

<script lang="ts" module>
  const PAD =
    "M7 7h10a5 5 0 014.9 6l-.9 4.2A2.5 2.5 0 0116.6 18l-2.1-2.5h-5L7.4 18A2.5 2.5 0 013 17.2L2.1 13A5 5 0 017 7zm0 3v1.5H5.5v1H7V14h1v-1.5h1.5v-1H8V10H7zm9.5.5a1 1 0 100 2 1 1 0 000-2zm-2 2a1 1 0 100 2 1 1 0 000-2z";
</script>

<style>
  .setup-welcome {
    gap: 12px;
  }
  .setup-pad {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px 16px 12px;
    font-weight: 600;
    font-size: calc(17px * var(--fs));
  }
  .setup-pad svg {
    flex: none;
    width: 44px;
    height: 44px;
    fill: var(--fg);
    opacity: 0.85;
  }
</style>
