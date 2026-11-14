<script lang="ts">
  import { lang, t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const infoAny = $derived(info ?? {});
  const languages = [
    { id: "fr", label: "Français" },
    { id: "en", label: "English" },
  ];
  const densities = [
    { id: "large", label: t("setup.welcome.tv") },
    { id: "normal", label: t("setup.welcome.desk") },
  ];
  function chooseLanguage(id: string) {
    answers.language = id;
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>
      {#if infoAny.pad}
        {t("setup.welcome.pad", { name: infoAny.pad })}
      {:else if ui.touchOnly}
        {t("setup.welcome.touch")}
      {:else}
        {t("setup.welcome.press")}
      {/if}
    </p>
    {#if infoAny.padKind}<p class="note">{t("setup.welcome.kind", { kind: infoAny.padKind })}</p>{/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      <div class="setup-label">{t("setup.welcome.language")}</div>
      {#each languages as l (l.id)}
        <button class="fx set-item" data-language={l.id} tabindex="-1" onclick={() => chooseLanguage(l.id)}>
          <span>{l.label}</span>
          {#if (answers.language ?? lang()) === l.id}<i class="toggle on"></i>{/if}
        </button>
      {/each}
      <!-- TV or desk monitor: meaningless on a phone or a handheld. -->
      {#if ui.capabilities?.platform !== "android"}
        <div class="set-sep"></div>
        <div class="setup-label">{t("setup.welcome.screen")}</div>
        {#each densities as d (d.id)}
          <button class="fx set-item" data-density={d.id} tabindex="-1" onclick={() => (answers.density = d.id)}>
            <span>{d.label}</span>
            {#if answers.density === d.id}<i class="toggle on"></i>{/if}
          </button>
        {/each}
      {/if}
    </div>
  </div>
</div>
