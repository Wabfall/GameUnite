<script lang="ts">
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info, answers = $bindable({}) }: { info: any; answers: any } = $props();
  const found = $derived(info ?? {});
  const systems = $derived((found.systems ?? []) as any[]);
  const android = $derived(ui.capabilities?.platform === "android");

  function missing(s: any): boolean {
    if (android) return !s.present && (s.channels?.length ?? 0) > 0;
    return !s.present && (s.install || s.guided);
  }
  function selected(s: any): boolean {
    return (answers.install ?? []).includes(s.emulator);
  }
  function selectedChannel(s: any, channel: string): boolean {
    return (answers.androidInstalls ?? []).some(
      (i: { id: string; channel: string }) => i.id === s.emulator && i.channel === channel,
    );
  }
  function toggle(s: any) {
    const list = (answers.install ?? []) as string[];
    answers.install = selected(s) ? list.filter((id) => id !== s.emulator) : [...list, s.emulator];
  }
  function toggleChannel(s: any, channel: string) {
    const list = (answers.androidInstalls ?? []) as { id: string; channel: string }[];
    answers.androidInstalls = selectedChannel(s, channel)
      ? list.filter((i) => !(i.id === s.emulator && i.channel === channel))
      : [...list.filter((i) => i.id !== s.emulator), { id: s.emulator, channel }];
  }
  function state(s: any): string {
    if (s.present) return t("setup.emulators.present");
    if (android && (s.channels?.length ?? 0) > 0) return t("setup.emulators.channels");
    if (s.install) return t("setup.emulators.install");
    if (s.guided) return t("setup.emulators.guided");
    return t("setup.emulators.configure");
  }
  function channelLabel(c: { channel: string; version: string | null }): string {
    return c.channel === "apk"
      ? t("emu.android.apk", { version: c.version ?? "" })
      : t(`emu.android.${c.channel}`);
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.emulators.found", { n: systems.filter((s) => s.present).length, total: systems.length })}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#each systems as s (s.system)}
        {#if android && !s.present && (s.channels?.length ?? 0) > 0}
          {#each s.channels as c (c.channel)}
            <button
              class="fx set-item"
              data-emulator-system={s.system}
              data-emulator-channel={c.channel}
              tabindex="-1"
              onclick={() => toggleChannel(s, c.channel)}
            >
              <span>{s.system.toUpperCase()} · {s.emulator ?? "—"} · {channelLabel(c)}</span>
              <i class="toggle" class:on={selectedChannel(s, c.channel)}></i>
            </button>
          {/each}
        {:else}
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
        {/if}
      {/each}
    </div>
  </div>
</div>
