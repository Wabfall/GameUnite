<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { BiosLine } from "../lib/bindings/BiosLine";
  import { lang, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let lines = $state<BiosLine[]>([]);
  let failed = $state(false);
  // Android keeps every emulator's folder closed: nothing to check nor to copy, a list to follow.
  const android = $derived(ui.capabilities?.platform === "android");

  async function load() {
    try {
      lines = await api.systemFiles();
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  const groups = $derived.by(() => {
    const m = new Map<string, { folder: string | null; lines: BiosLine[] }>();
    for (const l of lines) {
      const g = m.get(l.system) ?? { folder: null, lines: [] };
      if (l.folder) g.folder = l.folder;
      g.lines.push(l);
      m.set(l.system, g);
    }
    return [...m];
  });

  const purpose = (l: BiosLine) => (lang() === "fr" ? l.purposeFr : l.purposeEn);
  const stateClass = (s: string) => (s === "ok" ? "line-ok" : s === "missing" ? "line-bad" : "line-faint");

  function importFrom() {
    void ui.askText(
      t("bios.import.title"),
      "",
      async (path) => {
        try {
          const copied = await api.importSystemFiles(path);
          await ui.openModal({
            kind: "report",
            title: t("bios.import.done"),
            text: t("bios.import.copied", { n: copied.length }),
            lines: copied,
          });
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
      { allowEmpty: false, max: 260, hint: t("bios.import.hint") },
    );
  }

  async function openFolder(folder: string) {
    try {
      await api.openPath(folder);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.emulators")}</div>
      <h1>{t("bios.title")}</h1>
      <p class="note">{t(android ? "setup.bios.manual" : "bios.help")}</p>
    </div>
    {#if !android}
      <div class="set-panel wide">
        <div class="set-items">
          <button class="fx set-item" data-bios="import" tabindex="-1" onclick={importFrom}>
            <span>{t("bios.import")}</span>
          </button>
        </div>
      </div>
    {/if}
    {#if failed}
      <div class="empty">
        {t("error.load")}
        <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
      </div>
    {/if}
    {#each groups as [system, g] (system)}
      <section class="sect">
        <div class="meta-row">
          <h2>{g.lines[0].systemName}</h2>
          {#if g.folder}
            <button class="fx chipb" data-folder={system} tabindex="-1" onclick={() => openFolder(g.folder!)}>
              {t("bios.open_folder")}
            </button>
          {/if}
        </div>
        <div class="set-panel wide">
          <div class="set-items">
            {#each g.lines as l (l.name)}
              <div class="set-item info" data-bios-line={l.name}>
                <span>
                  {l.name}
                  {#if l.required}<span class="dot">· {t("bios.required")}</span>{/if}
                </span>
                <small class={stateClass(l.state)}>
                  {#if android}{purpose(l)}{:else}{t(`bios.state.${l.state}`)}
                    {#if purpose(l)}<span class="dot">· {purpose(l)}</span>{/if}{/if}
                </small>
              </div>
            {/each}
          </div>
        </div>
      </section>
    {/each}
  </div>
</div>
