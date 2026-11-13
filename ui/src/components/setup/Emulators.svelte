<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
  const systems = $derived((found.systems ?? []) as any[]);

  function missing(s: any): boolean {
    return !s.present && (s.install || s.guided);
  }
  function selected(s: any): boolean {
    return (answers.install ?? []).includes(s.emulator);
  }
  function toggle(s: any) {
    const list = (answers.install ?? []) as string[];
    answers.install = selected(s) ? list.filter((id) => id !== s.emulator) : [...list, s.emulator];
  }
  function state(s: any): string {
    if (s.present) return t("setup.emulators.present");
    if (s.install) return t("setup.emulators.install");
    if (s.guided) return t("setup.emulators.guided");
    return t("setup.emulators.configure");
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.emulators.found", { n: systems.filter((s) => s.present).length, total: systems.length })}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#each systems as s (s.system)}
        <button
          class="fx set-item"
          data-emulator-system={s.system}
          tabindex="-1"
          disabled={!missing(s)}
          onclick={() => toggle(s)}
        >
          <span>{s.system.toUpperCase()} · {s.emulator ?? "—"}</span>
          <small class="dot">{state(s)}{s.note ? ` · ${s.note}` : ""}</small>
          {#if missing(s)}<i class="toggle" class:on={selected(s)}></i>{/if}
        </button>
      {/each}
    </div>
  </div>
</div>
