<script lang="ts">
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  let { info, answers = $bindable({}), pickFolder = () => {} }: { info: any; answers: any; pickFolder?: () => void } = $props();
  const found = $derived(info ?? {});
  const android = $derived(ui.capabilities?.platform === "android");
  const candidates = $derived((found.candidates ?? []) as { path: string; system: string | null; counts: Record<string, number> }[]);
  const systems = $derived((found.scratchSystems ?? []) as string[]);
  const picked = $derived((answers.rootsSaf ?? []) as { path: string; tree: string; system: string | null }[]);

  function selected(path: string): boolean {
    return (answers.roots ?? []).some((r: { path: string }) => r.path === path);
  }
  function toggle(c: { path: string; system: string | null }) {
    const roots = (answers.roots ?? []) as { path: string; system: string | null }[];
    answers.roots = selected(c.path)
      ? roots.filter((r) => r.path !== c.path)
      : [...roots, { path: c.path, system: c.system }];
  }
  function counts(c: { counts: Record<string, number> }): string {
    return Object.entries(c.counts ?? {})
      .filter(([, n]) => n > 0)
      .map(([s, n]) => `${s.toUpperCase()} ${n}`)
      .join(" · ");
  }
  function addFolder() {
    void ui.askText(t("setup.roms.add"), "", (path) => {
      if (!path.trim()) return;
      answers.extraPaths = [...(answers.extraPaths ?? []), path.trim()];
      void ui.closeModal();
    }, { hint: t("setup.roms.add_hint") });
  }
  function pickDrive() {
    void ui.askText(t("setup.roms.scratch_drive"), "", (path) => {
      answers.scratchDrive = path.trim();
      void ui.closeModal();
    }, { hint: t("setup.roms.scratch_hint") });
  }
  function toggleSystem(id: string) {
    const list = (answers.scratchSystems ?? []) as string[];
    answers.scratchSystems = list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    {#if android}
      <p>{t("setup.roms.pick_found", { n: picked.length })}</p>
      {#each picked as p (p.path)}
        <p class="note">+ {p.path} · {p.system ? p.system.toUpperCase() : t("roots.all")}</p>
      {/each}
    {:else}
      <p>{t("setup.roms.found", { n: candidates.length })}</p>
      {#if (answers.extraPaths ?? []).length}
        {#each answers.extraPaths as p (p)}<p class="note">+ {p}</p>{/each}
      {/if}
    {/if}
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#if android}
        <button class="fx set-item" data-roms-action="pick" tabindex="-1" onclick={pickFolder}>
          <span>{t("setup.roms.pick")}</span>
        </button>
        <button class="fx set-item" data-roms-action="add" tabindex="-1" onclick={pickFolder}>
          <span>{t("setup.roms.pick_more")}</span>
        </button>
      {:else}
        {#each candidates as c (c.path)}
          <button class="fx set-item" data-rom={c.path} tabindex="-1" onclick={() => toggle(c)}>
            <span>{counts(c) || t("setup.roms.no_games")}</span>
            <small class="dot">{c.path}</small>
            <i class="toggle" class:on={selected(c.path)}></i>
          </button>
        {/each}
        <div class="set-sep"></div>
        <button class="fx set-item" data-roms-action="add" tabindex="-1" onclick={addFolder}>
          <span>{t("setup.roms.add")}</span>
        </button>
        <button class="fx set-item" data-roms-action="scratch" tabindex="-1" onclick={() => (answers.scratch = !answers.scratch)}>
          <span>{t("setup.roms.scratch")}</span>
          <i class="toggle" class:on={answers.scratch}></i>
        </button>
        {#if answers.scratch}
          <button class="fx set-item" data-roms-action="drive" tabindex="-1" onclick={pickDrive}>
            <span>{answers.scratchDrive ?? t("setup.roms.scratch_drive")}</span>
          </button>
          <div class="setup-systems">
            {#each systems as id (id)}
              <button class="fx chipb" tabindex="-1" onclick={() => toggleSystem(id)}>
                {id.toUpperCase()}
              </button>
            {/each}
          </div>
        {/if}
      {/if}
    </div>
  </div>
</div>
