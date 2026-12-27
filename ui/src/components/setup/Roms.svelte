<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../../lib/api";
  import { plural, t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";

  type Candidate = { path: string; system: string | null; counts: Record<string, number> };

  let {
    info,
    answers = $bindable({}),
    pickFolder,
    ontouch,
  }: { info: any; answers: any; pickFolder: (done: (path: string) => void) => void; ontouch: () => void } = $props();
  const found = $derived(info ?? null);
  const android = $derived(ui.capabilities?.platform === "android");
  const candidates = $derived((found?.candidates ?? []) as Candidate[]);
  const systems = $derived((found?.scratchSystems ?? []) as string[]);
  const picked = $derived((answers.rootsSaf ?? []) as { path: string; tree: string; system: string | null }[]);
  const extra = $derived((answers.extraPaths ?? []) as string[]);

  /** Console names as people say them (« Super Nintendo », not `snes`). */
  let names = $state<Record<string, string>>({});
  onMount(() => {
    void api
      .systems()
      .then((rows) => (names = Object.fromEntries(rows.map((r) => [r.id, r.fullName || r.name]))))
      .catch(() => {});
  });
  const nameOf = (id: string) => names[id] ?? id.toUpperCase();

  function selected(path: string): boolean {
    return (answers.roots ?? []).some((r: { path: string }) => r.path === path);
  }
  function toggle(c: Candidate) {
    ontouch();
    const roots = (answers.roots ?? []) as { path: string; system: string | null }[];
    answers = {
      ...answers,
      roots: selected(c.path) ? roots.filter((r) => r.path !== c.path) : [...roots, { path: c.path, system: c.system }],
    };
  }
  /** The consoles found in a folder, the biggest first. */
  function summary(c: Candidate): string {
    const parts = Object.entries(c.counts ?? {})
      .filter(([, n]) => n > 0)
      .sort((a, b) => b[1] - a[1]);
    const shown = parts.slice(0, 4).map(([s, n]) => `${nameOf(s)} · ${n}`);
    if (parts.length > 4) shown.push(`+${parts.length - 4}`);
    return shown.join("  ·  ");
  }
  function total(c: Candidate): number {
    return Object.values(c.counts ?? {}).reduce((a, n) => a + n, 0);
  }

  async function addFolder() {
    ontouch();
    if (android) {
      try {
        const folder = await api.pickRomFolder();
        // GameUnite places each game itself; Settings › Game folders can still force a console.
        answers = {
          ...answers,
          rootsSaf: [
            ...picked.filter((r) => r.path !== folder.path),
            { path: folder.path, tree: folder.tree, system: null },
          ],
        };
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
      return;
    }
    pickFolder((path) => {
      if (!extra.includes(path)) answers = { ...answers, extraPaths: [...extra, path] };
    });
  }
  function removeExtra(path: string) {
    ontouch();
    answers = { ...answers, extraPaths: extra.filter((p) => p !== path) };
  }
  function toggleScratch() {
    ontouch();
    answers = { ...answers, scratch: !answers.scratch };
  }
  function pickDrive() {
    ontouch();
    pickFolder((path) => (answers = { ...answers, scratchDrive: path }));
  }
  function toggleSystem(id: string) {
    ontouch();
    const list = (answers.scratchSystems ?? []) as string[];
    answers = { ...answers, scratchSystems: list.includes(id) ? list.filter((x) => x !== id) : [...list, id] };
  }
</script>

<div class="setup-card">
  {#if !android}
    {#if found === null}
      <p class="note inset">{t("setup.roms.searching")}</p>
    {:else if !candidates.length}
      <p class="note inset">{t("setup.roms.none")}</p>
    {/if}
    {#each candidates as c (c.path)}
      <button
        role="switch"
        aria-checked={selected(c.path)}
        class="fx set-item"
        data-rom={c.path}
        tabindex="-1"
        onclick={() => toggle(c)}
      >
        <span class="setup-row">
          <span>{c.path}</span>
          <small>{summary(c) || t("setup.roms.no_games")}</small>
        </span>
        {#if total(c) > 0}<span class="pill ok">{plural("setup.roms.games", total(c))}</span>{/if}
        <i class="toggle" class:on={selected(c.path)}></i>
      </button>
    {/each}
    {#each extra as p (p)}
      <button class="fx set-item" data-rom-extra={p} tabindex="-1" onclick={() => removeExtra(p)}>
        <span class="setup-row"><span>{p}</span><small>{t("setup.roms.added")}</small></span>
        <i class="toggle on"></i>
      </button>
    {/each}
  {:else}
    {#each picked as p (p.path)}
      <div class="set-item info"><span>{p.path}</span></div>
    {/each}
    {#if !picked.length}<p class="note inset">{t("setup.roms.pick_help")}</p>{/if}
  {/if}
  <button class="fx set-item" data-roms-action="add" tabindex="-1" onclick={() => void addFolder()}>
    <span>{android && !picked.length ? t("setup.roms.pick") : t("setup.roms.add")}</span>
    <span class="pill">＋</span>
  </button>
</div>

{#if !android}
  <div class="setup-label">{t("setup.roms.or")}</div>
  <div class="setup-card">
    <button
      role="switch"
      aria-checked={!!answers.scratch}
      class="fx set-item"
      data-roms-action="scratch"
      tabindex="-1"
      onclick={toggleScratch}
    >
      <span class="setup-row">
        <span>{t("setup.roms.scratch")}</span>
        <small>{t("setup.roms.scratch_help")}</small>
      </span>
      <i class="toggle" class:on={answers.scratch}></i>
    </button>
    {#if answers.scratch}
      <button class="fx set-item" data-roms-action="drive" tabindex="-1" onclick={pickDrive}>
        <span>{t("setup.roms.scratch_where")}</span>
        <small>{answers.scratchDrive ?? t("setup.roms.scratch_drive")}</small>
      </button>
      <div class="chips">
        {#each systems as id (id)}
          <button
            class="fx chipb"
            class:on={(answers.scratchSystems ?? []).includes(id)}
            aria-pressed={(answers.scratchSystems ?? []).includes(id)}
            tabindex="-1"
            onclick={() => toggleSystem(id)}
          >
            {nameOf(id)}
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .inset {
    margin: 8px 12px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding: 8px 4px 4px;
  }
</style>
