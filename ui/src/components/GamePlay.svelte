<script lang="ts">
  import { api } from "../lib/api";
  import type { ClientHostView } from "../lib/bindings/ClientHostView";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { GameDetail } from "../lib/bindings/GameDetail";
  import type { ResumeInfo } from "../lib/bindings/ResumeInfo";
  import { t } from "../lib/i18n";
  import { storeLabel } from "../lib/launch";
  import { currentSource, sourceId, sourceLabel, sourceOptions, sourcesOf } from "../lib/sources";
  import { ui } from "../lib/ui.svelte";
  import InstallPanel from "./InstallPanel.svelte";
  import RemoteInstallPanel from "./RemoteInstallPanel.svelte";

  /** What starts a game on its page: one Play (or Install), and where it plays when there is a
   * choice (D49, D50). The same on a phone and on a TV. */
  let {
    d,
    hosts,
    choice,
    resume,
    active,
    reload,
  }: {
    d: GameDetail;
    hosts: ClientHostView[];
    choice: EmulatorChoice | null;
    resume: ResumeInfo | null;
    active: boolean;
    reload: () => Promise<void>;
  } = $props();

  const g = $derived(d.summary);
  const dl = $derived(ui.downloads.items.find((x) => x.key === g.key));
  const sources = $derived(sourcesOf(d, hosts, (id) => (id === g.id ? choice?.current : null)));
  const source = $derived(currentSource(sources, g.id, d.playFrom, ui.settings?.remote.prefer ?? "local"));
  const there = $derived(source?.place === "remote");
  const empty = $derived(ui.paged && d.romIssue === "empty" && !there);
  const choose = $derived(sources.length > 1 && !!source && ui.mode === "full");
  let checking = $state(false);

  async function check() {
    checking = true;
    await reload();
    checking = false;
  }

  async function pickSource() {
    // What runs the other copies is only read when asked.
    const others = [...new Set(sources.filter((s) => s.place === "local" && s.game !== g.id).map((s) => s.game))];
    const runs = new Map(
      await Promise.all(
        others.map(async (id) => [id, (await api.emulatorChoice(id).catch(() => null))?.current ?? null] as const),
      ),
    );
    const list = sourcesOf(d, hosts, (id) => (id === g.id ? choice?.current : runs.get(id)));
    const now = list.find((s) => source && sourceId(s) === sourceId(source));
    await ui.openModal({
      kind: "choice",
      eyebrow: g.name,
      title: t("game.from.title"),
      note: t("game.from.kept"),
      keep: now && sourceId(now),
      options: sourceOptions(list, now, ui.paged),
      pick: async (id) => {
        await ui.closeModal();
        const to = list.find((s) => sourceId(s) === id);
        if (!to) return;
        try {
          await api.setPlayFrom(to.game, to.place);
          if (to.game === g.id) await reload();
          else ui.showCopy(g.id, to.game);
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    });
  }

  // With a pad on a TV, X chooses too.
  $effect(() => {
    if (!active || !choose || ui.phone || ui.tablet) return;
    const onNav = (n: string) => {
      if (n !== "sound") return false;
      void pickSource();
      return true;
    };
    ui.navHook = onNav;
    ui.extraHints = [["sound", t("game.from.title")]];
    return () => {
      if (ui.navHook !== onNav) return;
      ui.navHook = null;
      ui.extraHints = [];
    };
  });
</script>

{#snippet play(act: string, label: string, run: () => unknown)}
  <button class="fx btn cta" data-act={act} tabindex="-1" onclick={() => void run()}>
    <svg class="fill" viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>{label}
  </button>
{/snippet}

{#if empty}
  <!-- No Play that would only fail: what is wrong, and what to do about it. -->
  <div class="pg-err" role="status" data-rom-issue={d.romIssue}>
    <b>{t("game.empty.title")}</b>{t("game.empty.help")}
  </div>
  <button class="fx btn cta plain" data-act="check" tabindex="-1" disabled={checking} onclick={check}>
    {t("game.empty.check")}
  </button>
{:else if there && d.remote && source}
  {#if !source.installed}
    <RemoteInstallPanel {g} remote={d.remote} hostName={source.host} />
  {:else}
    {@render play("play", ui.paged ? t("game.play") : t("game.play_on", { host: source.host }), () =>
      ui.launchRemote(g.id, g.name),
    )}
  {/if}
{:else if d.localRunner}
  {@render play("play", t("game.play"), () => ui.launch(g.id, g.name, null, "play", "local"))}
{:else if g.installed === false || dl || g.updateAvailable}
  <InstallPanel {g} store={storeLabel(d.path)} />
{:else if resume}
  {@render play("continue", t("game.continue", { name: resume.emulatorName }), () =>
    ui.launch(g.id, g.name, null, "continue", "local"),
  )}
  <button
    class="fx btn wide"
    data-act="new"
    tabindex="-1"
    onclick={() => ui.launch(g.id, g.name, null, "new", "local")}
  >
    {t("game.new_game")}
  </button>
{:else}
  {@render play("play", t("game.play"), () => ui.launch(g.id, g.name, null, "play", "local"))}
{/if}
{#if choose && source}
  <button
    class="fx btn wide"
    data-act="from"
    tabindex="-1"
    aria-label={`${t("game.from.title")} : ${sourceLabel(source)}`}
    onclick={pickSource}
  >
    <span class="cut">{sourceLabel(source)}</span><svg class="after" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M6 9l6 6 6-6" />
    </svg>
  </button>
{/if}
