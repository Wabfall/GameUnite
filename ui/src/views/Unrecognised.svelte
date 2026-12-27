<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import type { UnrecognisedRow } from "../lib/bindings/UnrecognisedRow";
  import { t } from "../lib/i18n";
  import { loadSystemNames, systemName } from "../lib/names.svelte";
  import { sortUnrecognised, systemsForGuess } from "../lib/roots";
  import { actions } from "../lib/settings/actions";
  import { ui } from "../lib/ui.svelte";

  let rows = $state<UnrecognisedRow[]>([]);
  let systems = $state<SystemEntry[]>([]);
  /** Root id → its folder: an id ("r1") means nothing to the player. */
  let folders = $state<Record<string, string>>({});
  let failed = $state(false);
  let ready = $state(false);

  async function load() {
    try {
      const [found, all, roots] = await Promise.all([
        api.unrecognisedList(),
        api.systemList(),
        api.rootsList(),
        loadSystemNames(),
      ]);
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

  /** `D:\\roms\\Mega Drive (USA)` → its name, and the folder it is in. */
  function split(r: UnrecognisedRow): [string, string] {
    const cut = Math.max(r.path.lastIndexOf("/"), r.path.lastIndexOf("\\"));
    if (cut <= 0 || cut === r.path.length - 1) return [r.path, folders[r.rootId] ?? ""];
    return [r.path.slice(cut + 1), r.path.slice(0, cut)];
  }

  async function settle(row: UnrecognisedRow, system: string | null) {
    try {
      if (system === null) {
        await api.unrecognisedIgnore(row.path);
      } else {
        await api.unrecognisedFix(row.path, system, "folder");
        ui.notify(t("roots.fix.done"));
      }
      ui.importing = true;
      ui.settingsVersion++;
      await load();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function choose(row: UnrecognisedRow) {
    await ui.openModal({
      kind: "choice",
      title: row.isDir ? t("roots.unrecognised.folder") : t("roots.unrecognised.file"),
      options: systemsForGuess(systems, row.guess).map((s) => ({
        id: s.id,
        label: s.fullName,
        on: s.id === row.guess,
      })),
      pick: async (id) => {
        await ui.closeModal();
        await settle(row, id);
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
    <div class="unknowns">
      {#each rows as r (`${r.rootId}:${r.path}`)}
        {@const [name, where] = split(r)}
        <div class="unknown" data-unknown={r.path}>
          <div class="unknown-name"><b>{name}</b><small>{where}</small></div>
          <div class="unknown-acts">
            {#if r.guess}
              <button class="fx btn guess" data-act="guess" tabindex="-1" onclick={() => settle(r, r.guess)}>
                {t("roots.unrecognised.is", { system: systemName(r.guess) })}
              </button>
            {/if}
            <button class="fx btn" data-act="other" tabindex="-1" onclick={() => choose(r)}>
              {t(r.guess ? "roots.unrecognised.other" : "roots.unrecognised.choose")}
            </button>
            <button class="fx btn ghost" data-act="ignore" tabindex="-1" onclick={() => settle(r, null)}>
              {t("roots.unrecognised.ignore")}
            </button>
          </div>
        </div>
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
