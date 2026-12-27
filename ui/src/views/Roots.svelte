<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { RootRow } from "../lib/bindings/RootRow";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import { plural, t } from "../lib/i18n";
  import { loadSystemNames, systemName } from "../lib/names.svelte";
  import { summary, totalGames } from "../lib/roots";
  import { ui } from "../lib/ui.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  let roots = $state<RootRow[]>([]);
  let systems = $state<SystemEntry[]>([]);
  let picking = $state(false);
  let failed = $state(false);

  const order = $derived(systems.map((s) => s.id));
  const android = $derived(ui.capabilities?.platform === "android");

  async function load() {
    try {
      [roots, systems] = await Promise.all([api.rootsList(), api.systemList(), loadSystemNames()]);
      failed = false;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  // Again when an import ends: a fix or a new folder only shows once the library is re-read.
  $effect(() => {
    void ui.libraryVersion;
    void load();
  });

  async function pickSystem(path: string, done: (system: string | null) => void | Promise<void>) {
    await ui.openModal({
      kind: "choice",
      title: t("roots.add.system", { path }),
      options: [
        { id: "multi", label: t("roots.add.multi") },
        ...systems.map((s) => ({ id: s.id, label: s.fullName, detail: t("roots.add.single") })),
      ],
      pick: async (id) => {
        await ui.closeModal();
        await done(id === "multi" ? null : id);
      },
    });
  }

  async function add(path: string) {
    picking = false;
    await pickSystem(path, async (system) => {
      try {
        await api.rootAdd(path, system);
        ui.importing = true;
        ui.settingsVersion++;
        await load();
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
    });
  }

  async function pickAndroidFolder() {
    try {
      const folder = await api.pickRomFolder();
      await pickSystem(folder.path, async (system) => {
        try {
          await api.rootAddSaf(folder.path, folder.tree, system);
          ui.importing = true;
          ui.settingsVersion++;
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      });
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function actions(r: RootRow) {
    await ui.openModal({
      kind: "choice",
      title: r.path,
      options: [
        { id: "rescan", label: t("roots.rescan") },
        { id: "watch", label: t("roots.watch"), on: r.watch },
        { id: "organise", label: t("organise.title") },
        { id: "remove", label: t("roots.remove") },
      ],
      pick: async (id) => {
        await ui.closeModal();
        try {
          if (id === "rescan") {
            await api.reimport();
            ui.importing = true;
          } else if (id === "watch") {
            await api.rootSetWatch(r.id, !r.watch);
          } else if (id === "organise") {
            await ui.open({ kind: "organise", rootId: r.id });
          } else if (id === "remove") {
            if (!(await ui.confirm(t("roots.remove.confirm", { path: r.path }), t("roots.remove")))) return;
            await api.rootRemove(r.id);
            ui.importing = true;
            ui.settingsVersion++;
          }
          await load();
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    });
  }
</script>

{#if picking}
  <FolderPicker start={null} choose={add} cancel={() => (picking = false)} />
{:else}
  <div class="scroller">
    <div class="inner settings">
      <div class="p-head">
        <div class="eyebrow soft">{t("settings.title")} › {t("roots.title")}</div>
        <h1>{t("roots.title")}</h1>
        <div class="meta"><span>{plural("roots.folders", roots.length)}</span></div>
        {#if failed}<div class="empty">{t("error.load")}</div>{/if}
      </div>
      <div class="set-panel wide">
        <div class="set-items">
          <button
            class="fx set-item"
            data-roots-action="add"
            tabindex="-1"
            onclick={() => (android ? pickAndroidFolder() : (picking = true))}
          >
            {android ? t("roots.pickFolder") : t("roots.add")}
          </button>
          <div class="set-sep"></div>
          {#each roots as r (r.id)}
            <button class="fx set-item" data-root={r.id} tabindex="-1" onclick={() => actions(r)}>
              <span>{r.path}</span>
              <small>
                <span>{r.system ? systemName(r.system) : t("roots.all")}</span>
                <span class="dot">· {plural("meta.games", totalGames(r))}</span>
                {#if r.network}<span class="dot">· {t("roots.network", { n: r.rescanMinutes })}</span>{/if}
                {#if r.watch === false}<span class="dot">· {t("roots.unwatched")}</span>{/if}
              </small>
              <small>{summary(r.counts, order, systemName) || t("roots.summary.empty")}</small>
            </button>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}
