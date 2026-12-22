<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { DirRow } from "../lib/bindings/DirRow";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  let {
    start = null,
    choose,
    cancel,
    eyebrow = null,
    files = false,
    title = null,
  }: {
    start?: string | null;
    choose: (path: string) => void;
    cancel: () => void;
    /** Where the browser was opened from (Settings › Game folders by default). */
    eyebrow?: string | null;
    /** Pick a program (files and `.app` bundles) instead of a folder. */
    files?: boolean;
    title?: string | null;
  } = $props();

  let path = $state<string | null>(null);
  let dirs = $state<DirRow[]>([]);
  let programs = $state<DirRow[]>([]);

  async function list(p: string | null) {
    const all = await api.listDirs(p);
    programs = files && p ? await api.listFiles(p) : [];
    // An `.app` bundle is a program, not a folder to enter.
    dirs = files ? all.filter((d) => !programs.some((f) => f.path === d.path)) : all;
  }

  async function load() {
    try {
      await list(path);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
    await tick();
    ui.focusFirstIfNone();
  }

  onMount(() => {
    path = start;
    void load();
  });

  function enter(d: DirRow) {
    path = d.path;
    void load();
  }

  function up() {
    if (!path) return;
    const p = path.replace(/[\\/]+$/, "");
    const cut = Math.max(p.lastIndexOf("\\"), p.lastIndexOf("/"));
    path = cut > 0 ? p.slice(0, cut) : null;
    void load();
  }

  function type() {
    ui.askText(
      t("roots.pick.title"),
      path ?? "",
      (v) => {
        path = v;
        void load();
        void ui.closeModal();
      },
      { hint: t("roots.type.hint") },
    );
  }
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{eyebrow ?? `${t("settings.title")} › ${t("roots.title")}`}</div>
      <h1>{title ?? t("roots.pick.title")}</h1>
      <div class="meta"><span>{path ?? ""}</span></div>
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        <button class="fx set-item" tabindex="-1" onclick={up}>{t("roots.pick.up")}</button>
        {#if !files}
          <button class="fx set-item" tabindex="-1" onclick={() => path && choose(path)}>
            {t("roots.pick.here")}
          </button>
        {/if}
        <button class="fx set-item" tabindex="-1" onclick={type}>{t("roots.type")}</button>
        <div class="set-sep"></div>
        {#each dirs as d (d.path)}
          <button class="fx set-item" data-dir={d.path} tabindex="-1" onclick={() => enter(d)}>
            <span>{d.name}</span>
          </button>
        {/each}
        {#if programs.length}
          <div class="set-sep"></div>
          {#each programs as f (f.path)}
            <button class="fx set-item" data-file={f.path} tabindex="-1" onclick={() => choose(f.path)}>
              <span>{f.name}</span>
            </button>
          {/each}
        {/if}
        <div class="set-sep"></div>
        <button class="fx set-item" tabindex="-1" onclick={cancel}>{t("common.cancel")}</button>
      </div>
    </div>
  </div>
</div>
