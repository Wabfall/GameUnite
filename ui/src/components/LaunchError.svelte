<script lang="ts">
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n";
  import type { LaunchErrorView } from "../lib/launch";
  import { ui } from "../lib/ui.svelte";

  let { view }: { view: LaunchErrorView } = $props();

  /** The paths tried, the last lines of the log: for who looks for them. */
  let details = $state(untrack(() => view.open ?? false));

  async function again(emulator: string | null) {
    await ui.closeModal();
    // Asked of a host: asked of it again, even when this device could play the game too.
    if (view.remote) await ui.launchRemote(view.id, view.name);
    else await ui.launch(view.id, view.name, emulator);
  }

  function openLog() {
    api.openLog().catch((e) => ui.notify(String(e)));
  }

  function openPrivacy() {
    invoke("open_privacy_settings").catch((e) => ui.notify(String(e)));
  }

  async function install() {
    const i = view.install;
    if (!i) return;
    try {
      if (i.core) await api.installCore(i.core);
      else if (i.guided) await api.guidedInstall(i.id);
      else await api.installEmulator(i.id);
      await ui.closeModal();
      ui.notify(t("launch.installing"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="panel launch-error" role="alertdialog" aria-modal="true" aria-label={view.title}>
  {#if view.eyebrow}<div class="eyebrow">{view.eyebrow}</div>{/if}
  <h2>{view.title}</h2>
  {#if view.text}<p>{view.text}</p>{/if}
  {#if details}<pre>{view.lines.join("\n")}</pre>{/if}
  <div class="actions">
    {#if view.gatekeeper}
      <button class="fx btn cta" data-launch-action="gatekeeper-open" tabindex="-1" onclick={openPrivacy}>
        {t("emu.gatekeeper.open")}
      </button>
      <button class="fx btn" data-launch-action="gatekeeper-retry" tabindex="-1" onclick={() => again(null)}>
        {t("emu.gatekeeper.retry")}
      </button>
    {:else}
      {#if view.install}
        <button class="fx btn cta" tabindex="-1" onclick={install}>{view.install.label}</button>
      {/if}
      {#each view.alternatives as alt (alt)}
        <button class="fx btn" tabindex="-1" onclick={() => again(alt)}>{t("launch.try", { name: alt })}</button>
      {/each}
    {/if}
  </div>
  <div class="actions minor">
    {#if !view.gatekeeper}
      <button class="fx btn ghost" tabindex="-1" onclick={() => again(null)}>{t("launch.retry")}</button>
    {/if}
    {#if view.lines.length}
      <button
        class="fx btn ghost"
        data-launch-action="details"
        tabindex="-1"
        aria-expanded={details}
        onclick={() => (details = !details)}
      >
        {t("launch.details")}
      </button>
    {/if}
    {#if view.hasLog}
      <button class="fx btn ghost" tabindex="-1" onclick={openLog}>{t("launch.open_log")}</button>
    {/if}
    <button class="fx btn ghost" tabindex="-1" onclick={() => ui.closeModal()}>{t("launch.close")}</button>
  </div>
</div>
