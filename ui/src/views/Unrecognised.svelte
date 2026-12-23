<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import type { UnrecognisedRow } from "../lib/bindings/UnrecognisedRow";
  import { t } from "../lib/i18n";
  import { sortUnrecognised, systemsForGuess } from "../lib/roots";
  import { actions } from "../lib/settings/actions";
  import { ui } from "../lib/ui.svelte";

  let rows = $state<UnrecognisedRow[]>([]);
  let systems = $state<SystemEntry[]>([]);
  /** Root id → its folder: an id ("r1") means nothing to the player. */
  let folders = $state<Record<string, string>>({});
  let failed = $state(false);
  let ready = $state(false);

  const nameOf = (id: string) => systems.find((s) => s.id === id)?.fullName ?? id;

  async function load() {
    try {
      const [found, all, roots] = await Promise.all([api.unrecognisedList(), api.systemList(), api.rootsList()]);
      [rows, systems] = [found, all];
      folders = Object.fromEntries(roots.map((r) => [r.id, r.path]));
      rows = sortUnrecognised(rows);
      failed = false;
    } catch {
      failed = true;
    }
    ready = true;
    await tick();
    ui.focusFirstIfNone();
  }

  // Again when an import ends: a fix or a new folder only shows once the library is re-read.
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  async function fix(row: UnrecognisedRow) {
    const ordered = systemsForGuess(systems, row.guess);
    await ui.openModal({
      kind: "choice",
      title: row.isDir ? t("roots.unrecognised.folder") : t("roots.unrecognised.file"),
      options: [
        ...ordered.map((s) => ({
          id: s.id,
          label: s.fullName,
          on: s.id === row.guess,
        })),
        { id: "ignore", label: t("roots.unrecognised.ignore") },
      ],
      pick: async (id) => {
        await ui.closeModal();
        try {
          if (id === "ignore") {
            await api.unrecognisedIgnore(row.path);
          } else {
            await api.unrecognisedFix(row.path, id, "folder");
            ui.notify(t("roots.fix.done"));
          }
          ui.importing = true;
          ui.settingsVersion++;
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    });
  }
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("roots.unrecognised.title")}</div>
      <h1>{t("roots.unrecognised.title")}</h1>
      <p class="note">{t("roots.unrecognised.help")}</p>
      {#if failed}<div class="empty">{t("error.load")}</div>{/if}
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        {#each rows as r (`${r.rootId}:${r.path}`)}
          <button class="fx set-item" data-unknown={r.path} tabindex="-1" onclick={() => fix(r)}>
            <span>{r.path}</span>
            <small>
              <span>{folders[r.rootId] ?? ""}</span>
              {#if r.guess}<span class="dot">· {t("roots.unrecognised.guess", { system: nameOf(r.guess) })}</span>{/if}
            </small>
          </button>
        {:else}
          {#if ready && !failed}
            <p class="empty">{t("roots.unrecognised.none")}</p>
            <button class="fx set-item" data-act="reimport" tabindex="-1" onclick={() => void actions.reimport()}>
              <span>{t("set.reimport")}</span>
            </button>
          {/if}
        {/each}
      </div>
    </div>
  </div>
</div>
