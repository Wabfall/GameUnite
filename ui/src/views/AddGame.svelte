<script lang="ts">
  import { onMount, tick } from "svelte";
  import type { CustomGame } from "../lib/bindings/CustomGame";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  /** `id`: a game added earlier, to change or remove; none: a new one. */
  let { id = null }: { id?: string | null } = $props();

  let game = $state<CustomGame>({ id: "", name: "", target: "", args: [], startDir: null });
  let picking = $state<"program" | "folder" | null>(null);

  const list = (): CustomGame[] => ui.settings?.pcGames.customGames ?? [];
  const editing = $derived(id !== null && list().some((g) => g.id === id));

  onMount(async () => {
    const found = id ? list().find((g) => g.id === id) : undefined;
    if (found) game = { ...found, args: [...found.args] };
    await tick();
    ui.focusFirstIfNone();
  });

  /** The file name without its extension: the name proposed for a new program. */
  function stem(path: string): string {
    const file = path.split(/[\\/]/).filter(Boolean).pop() ?? path;
    return file.replace(/\.(exe|app|lnk|url|bat|cmd|sh|desktop|appimage|jar)$/i, "");
  }

  function setTarget(v: string) {
    game.target = v.trim();
    if (!game.name && game.target && !game.target.includes("://")) game.name = stem(game.target);
  }

  async function chooseTarget() {
    await ui.openModal({
      kind: "choice",
      title: t("addgame.target"),
      options: [
        { id: "browse", label: t("addgame.browse") },
        { id: "type", label: t("addgame.type"), detail: game.target || undefined },
      ],
      pick: async (choice) => {
        await ui.closeModal();
        if (choice === "browse") picking = "program";
        else
          await ui.askText(
            t("addgame.target"),
            game.target,
            (v) => {
              setTarget(v);
              void ui.closeModal();
            },
            { hint: t("addgame.target.hint") },
          );
      },
    });
  }

  async function ask(title: string, current: string, done: (v: string) => void) {
    await ui.askText(title, current, (v) => {
      done(v);
      void ui.closeModal();
    });
  }

  /** Arguments typed as a command line: spaces separate them, quotes keep one together. */
  function splitArgs(line: string): string[] {
    return [...line.matchAll(/"([^"]*)"|(\S+)/g)].map((m) => m[1] ?? m[2]);
  }
  const joinArgs = (args: string[]) => args.map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(" ");

  async function chooseDir() {
    await ui.openModal({
      kind: "choice",
      title: t("addgame.dir"),
      options: [
        { id: "browse", label: t("addgame.browse") },
        { id: "auto", label: t("addgame.dir.auto"), on: !game.startDir },
      ],
      pick: async (choice) => {
        await ui.closeModal();
        if (choice === "browse") picking = "folder";
        else game.startDir = null;
      },
    });
  }

  async function save() {
    if (!game.target) {
      ui.notify(t("addgame.missing"));
      return;
    }
    const g: CustomGame = { ...game, id: game.id || `g${Date.now().toString(36)}` };
    const next = editing ? list().map((x) => (x.id === g.id ? g : x)) : [...list(), g];
    if (await ui.setSetting("pcGames.customGames", next)) {
      ui.notify(t(editing ? "addgame.saved" : "addgame.added", { name: g.name || stem(g.target) }));
      await ui.back();
    }
  }

  async function remove() {
    if (!(await ui.confirm(t("addgame.remove.confirm", { name: game.name }), t("addgame.remove")))) return;
    if (
      await ui.setSetting(
        "pcGames.customGames",
        list().filter((x) => x.id !== game.id),
      )
    )
      await ui.back();
  }

  const eyebrow = $derived(`${t("settings.title")} › ${t("addgame.title")}`);
</script>

{#if picking}
  <FolderPicker
    start={null}
    files={picking === "program"}
    title={picking === "program" ? t("addgame.pick.program") : null}
    {eyebrow}
    choose={(p) => {
      if (picking === "program") setTarget(p);
      else game.startDir = p;
      picking = null;
    }}
    cancel={() => (picking = null)}
  />
{:else}
  <div class="scroller">
    <div class="inner settings">
      <div class="p-head">
        <div class="eyebrow soft">{eyebrow}</div>
        <h1>{editing ? game.name : t("addgame.heading")}</h1>
        <div class="meta"><span>{t("addgame.scrape")}</span></div>
      </div>
      <div class="set-panel wide">
        <div class="set-items">
          <button class="fx set-item" data-add="target" tabindex="-1" onclick={chooseTarget}>
            <span>{t("addgame.target")}</span>
            <small>{game.target || t("addgame.target.hint")}</small>
          </button>
          <button
            class="fx set-item"
            data-add="name"
            tabindex="-1"
            onclick={() => ask(t("addgame.name"), game.name, (v) => (game.name = v.trim()))}
          >
            <span>{t("addgame.name")}</span>
            <small>{game.name || t("addgame.name.hint")}</small>
          </button>
          <button
            class="fx set-item"
            data-add="args"
            tabindex="-1"
            onclick={() => ask(t("addgame.args"), joinArgs(game.args), (v) => (game.args = splitArgs(v)))}
          >
            <span>{t("addgame.args")}</span>
            <small>{game.args.length ? joinArgs(game.args) : t("addgame.optional")}</small>
          </button>
          <button class="fx set-item" data-add="dir" tabindex="-1" onclick={chooseDir}>
            <span>{t("addgame.dir")}</span>
            <small>{game.startDir ?? t("addgame.dir.auto")}</small>
          </button>
          <div class="set-item" tabindex="-1"><span>{t("addgame.system")}</span><small>PC</small></div>
          <div class="set-sep"></div>
          <button class="fx set-item" data-add="save" tabindex="-1" onclick={save}>
            {editing ? t("addgame.save") : t("addgame.add")}
          </button>
          {#if editing}
            <button class="fx set-item" data-add="remove" tabindex="-1" onclick={remove}>{t("addgame.remove")}</button>
          {/if}
        </div>
      </div>
    </div>
  </div>
{/if}
