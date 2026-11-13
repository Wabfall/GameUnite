<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { FrontendReport } from "../lib/bindings/FrontendReport";
  import type { FrontendRow } from "../lib/bindings/FrontendRow";
  import { frontendLabel, reportLines } from "../lib/frontends";
  import { plural, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let rows = $state<FrontendRow[]>([]);
  let loading = $state(true);
  let failed = $state(false);
  let selected = $state<FrontendRow | null>(null);
  let preview = $state<FrontendReport | null>(null);
  let result = $state<FrontendReport | null>(null);
  let busy = $state(false);

  async function load() {
    loading = true;
    try {
      rows = await api.frontendsDetect();
      failed = false;
    } catch {
      failed = true;
    }
    loading = false;
    await tick();
    ui.focusFirstIfNone();
  }

  onMount(() => void load());

  async function select(row: FrontendRow) {
    selected = row;
    preview = null;
    result = null;
    busy = true;
    try {
      preview = await api.frontendImport(row.kind, row.dir, true);
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function runImport() {
    if (!selected || busy) return;
    if (!(await ui.confirm(t("frontends.import.confirm", { kind: frontendLabel(selected.kind) }), t("frontends.import")))) return;
    busy = true;
    ui.importing = true;
    try {
      result = await api.frontendImport(selected.kind, selected.dir, false);
      preview = null;
      ui.settingsVersion++;
      ui.libraryVersion++;
      ui.notify(t("frontends.import.done", { n: result.matched }));
    } catch (e) {
      ui.importing = false;
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function addRoot(path: string) {
    if (busy) return;
    busy = true;
    try {
      await api.rootAdd(path, null);
      ui.importing = true;
      ui.settingsVersion++;
      ui.libraryVersion++;
      if (result) result = { ...result, suggestedRoots: result.suggestedRoots.filter((p) => p !== path) };
      ui.notify(t("frontends.root.added", { path }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    } finally {
      busy = false;
    }
    await tick();
    ui.focusFirstIfNone();
  }
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.library")}</div>
      <h1>{t("frontends.title")}</h1>
      <p class="note">{t("frontends.help")}</p>
      {#if failed}<div class="empty">{t("error.load")}</div>{/if}
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        {#if loading}
          <p class="note">{t("frontends.loading")}</p>
        {:else if !rows.length}
          <p class="note">{t("frontends.none")}</p>
        {/if}
        {#each rows as row (`${row.kind}:${row.dir}`)}
          <button
            class="fx set-item"
            data-frontend={`${row.kind}:${row.dir}`}
            tabindex="-1"
            onclick={() => void select(row)}
          >
            <span>{frontendLabel(row.kind)}</span>
            <small>{row.dir}</small>
            <small>{plural("frontends.games", row.games)}</small>
          </button>
        {/each}
        {#if busy}<p class="note">{t("import.running")}</p>{/if}
        {#if preview}
          <div class="set-sep"></div>
          <p class="note">{t("frontends.preview")}</p>
          {#if reportLines(preview).length}
            {#each reportLines(preview) as line (line)}
              <div class="set-item" tabindex="-1"><span>{line}</span></div>
            {/each}
          {:else}
            <p class="note">{t("frontends.preview.empty")}</p>
          {/if}
          <button class="fx set-item" data-import tabindex="-1" onclick={() => void runImport()}>
            {t("frontends.import")}
          </button>
        {/if}
        {#if result}
          <div class="set-sep"></div>
          <p class="note">{t("frontends.report")}</p>
          {#each reportLines(result) as line (line)}
            <div class="set-item" tabindex="-1"><span>{line}</span></div>
          {/each}
          {#each result.suggestedRoots as root (root)}
            <button
              class="fx set-item"
              data-suggested-root={root}
              tabindex="-1"
              onclick={() => void addRoot(root)}
            >
              <span>{t("frontends.root.add")}</span>
              <small>{root}</small>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
</div>
