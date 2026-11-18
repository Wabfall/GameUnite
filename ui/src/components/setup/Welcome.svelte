<script lang="ts" module>
  const PAD =
    "M7 7h10a5 5 0 014.9 6l-.9 4.2A2.5 2.5 0 0116.6 18l-2.1-2.5h-5L7.4 18A2.5 2.5 0 013 17.2L2.1 13A5 5 0 017 7zm0 3v1.5H5.5v1H7V14h1v-1.5h1.5v-1H8V10H7zm9.5.5a1 1 0 100 2 1 1 0 000-2zm-2 2a1 1 0 100 2 1 1 0 000-2z";
  const GLOBE =
    "M12 3a9 9 0 100 18 9 9 0 000-18zM3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z";
</script>

<script lang="ts">
  import { LANGUAGES, lang, t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info }: { info: any } = $props();
  const found = $derived(info ?? {});
  /** `null`: the system's language, as long as nothing was chosen. */
  const chosen = $derived((found.language ?? null) as string | null);
  const nameOf = (id: string) => LANGUAGES.find((l) => l.id === id)?.name ?? id;

  /** Changing the language reloads the interface, back on this screen. */
  function changeLanguage() {
    void ui.openModal({
      kind: "choice",
      title: t("setup.welcome.language"),
      options: [
        { id: "system", label: t("setup.welcome.system", { name: nameOf(lang()) }), on: chosen === null },
        ...LANGUAGES.map((l) => ({ id: l.id, label: l.name, on: chosen === l.id })),
      ],
      pick: async (id) => {
        await ui.closeModal();
        await ui.setSetting("language", id === "system" ? null : id);
      },
    });
  }
</script>

<div class="welcome">
  <div class="icon" aria-hidden="true"><svg viewBox="0 0 24 24"><path d={PAD} /></svg></div>
  <div class="chip">
    <span>
      {#if found.pad}
        {t("setup.welcome.pad", { name: found.pad })}
      {:else if ui.touchOnly}
        {t("setup.welcome.touch")}
      {:else}
        {t("setup.welcome.press")}
      {/if}
    </span>
  </div>
  <small class="note">{t("setup.welcome.controls")}</small>
  <button class="fx lang" data-setup-language tabindex="-1" onclick={changeLanguage}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={GLOBE} /></svg>
    <span>{t("setup.welcome.language")}</span>
    <small>{chosen ? nameOf(chosen) : t("setup.welcome.system", { name: nameOf(lang()) })}</small>
  </button>
</div>

<style>
  .welcome {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }
  .icon {
    width: 88px;
    height: 88px;
    border-radius: 22px;
    display: grid;
    place-items: center;
    background: var(--glass);
    backdrop-filter: blur(30px) saturate(1.4);
    -webkit-backdrop-filter: blur(30px) saturate(1.4);
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.12),
      0 24px 60px rgba(0, 0, 0, 0.5);
  }
  .icon svg {
    width: 48px;
    height: 48px;
    fill: currentColor;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    padding: 7px 16px 7px 12px;
    border-radius: 999px;
    background: var(--glass);
    backdrop-filter: blur(30px);
    -webkit-backdrop-filter: blur(30px);
    font-size: calc(14px * var(--fs));
    font-weight: 600;
    color: rgba(var(--fg-rgb), 0.88);
  }
  .chip::before {
    content: "";
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: #34c759;
    box-shadow: 0 0 0 4px rgba(52, 199, 89, 0.2);
  }
  .lang {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 18px;
    border: 0;
    border-radius: 999px;
    background: none;
    color: rgba(var(--fg-rgb), 0.78);
    font: inherit;
    font-weight: 600;
    font-size: calc(15px * var(--fs));
    cursor: pointer;
    outline: none;
  }
  .lang small {
    font-size: inherit;
    font-weight: 500;
    opacity: 0.7;
  }
  .lang svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .lang:global(.f) {
    background: var(--accent);
    color: var(--on-accent);
  }
  @media (max-height: 520px) {
    .icon {
      display: none;
    }
  }
</style>
