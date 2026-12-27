<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api } from "../lib/api";
  import type { ClientHostView } from "../lib/bindings/ClientHostView";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { GameDetail } from "../lib/bindings/GameDetail";
  import type { GameProgress } from "../lib/bindings/GameProgress";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { ResumeInfo } from "../lib/bindings/ResumeInfo";
  import { duration, formatDate, players } from "../lib/format";
  import { t } from "../lib/i18n";
  import { biosLines, preflight, type Preflight } from "../lib/preflight";
  import { art, has } from "../lib/media";
  import { PreviewPlayer } from "../lib/preview";
  import { systemAccent } from "../lib/theme";
  import { ui } from "../lib/ui.svelte";
  import Achievements from "../components/Achievements.svelte";
  import GamePhone from "../components/GamePhone.svelte";
  import Poster from "../components/Poster.svelte";

  let { id, pkey, active }: { id: number; pkey: number; active: boolean } = $props();
  let d = $state<GameDetail | null>(null);
  let sim = $state<GameSummary[]>([]);
  /** The best rated of the same console. */
  let others = $state<GameSummary[]>([]);
  let failed = $state(false);
  let video = $state<HTMLVideoElement>();
  let videoOn = $state(false);
  let player = $state<PreviewPlayer>();
  let bgLoaded = $state(false);
  let choice = $state<EmulatorChoice | null>(null);
  let resume = $state<ResumeInfo | null>(null);
  let cheevos = $state<GameProgress | null>(null);
  let cheevosId = -1;
  let cheevosSeenVersion = -1;
  let hosts = $state<ClientHostView[]>([]);
  /** What would stop the game, said before Play rather than after a failed launch. */
  let warn = $state<Preflight>({ emulatorMissing: null, biosMissing: false });

  const g = $derived(d?.summary);
  const bg = $derived(g ? art(g, "backdrop") : null);
  /** Opened while the home video of this game played: that video goes on behind the page. */
  const adopted = $derived(ui.handoff === pkey && ui.preview?.id === id);
  /** The home video shows through (until it ends: then the page's own backdrop). */
  const through = $derived(adopted && ui.previewPlaying);

  async function load() {
    failed = false;
    try {
      d = await api.game(id);
      sim = await api.similar(id);
      others = d
        ? (await api.listGames({ system: d.summary.systemId, sort: "ratingDesc", limit: 24 })).filter(
            (x) => x.id !== id,
          )
        : [];
      hosts = await api.remoteHosts().catch(() => []);
      [choice, resume] = await Promise.all([
        api.emulatorChoice(id).catch(() => null),
        api.resumeState(id).catch(() => null),
      ]);
      warn =
        d && !d.remote && !d.localRunner && d.summary.systemId !== "pcgames"
          ? preflight(d.summary.systemId, choice, await biosLines())
          : { emulatorMissing: null, biosMissing: false };
      if (!d) failed = true;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function loadCheevos(force: boolean) {
    const gid = id;
    try {
      const p = await api.gameCheevos(gid, force);
      if (gid === id) cheevos = p;
    } catch {
      if (gid === id) cheevos = null;
    }
  }

  $effect(() => {
    void id;
    void ui.editVersion;
    const version = ui.libraryVersion;
    untrack(() => {
      if (cheevosId !== id) {
        cheevosId = id;
        cheevos = null;
        cheevosSeenVersion = -1;
      }
      const force = cheevosSeenVersion >= 0 && cheevosSeenVersion !== version;
      cheevosSeenVersion = version;
      if (!adopted) ui.preview = null;
      void load();
      void loadCheevos(force);
    });
  });

  $effect(() => {
    if (!video) return;
    const p = new PreviewPlayer(video, (on) => (videoOn = on));
    player = p;
    return () => p.release();
  });

  $effect(() => {
    const ok = active && !adopted && !ui.inGame && ui.previewsOn && !!g && has(g, "video");
    const pl = player;
    if (!pl) return;
    untrack(() => {
      if (ok) pl.play(id, Math.min(800, ui.previewDelay), ui.audible);
      else pl.stop();
    });
  });

  $effect(() => {
    const s = ui.audible;
    untrack(() => player)?.setSound(s);
  });

  const facts = $derived.by((): [string, string][] => {
    if (!d || !g) return [];
    const list: [string, string][] = [
      [t("fact.developer"), d.developer ?? ""],
      [t("fact.publisher"), d.publisher && d.publisher !== d.developer ? d.publisher : ""],
      [t("fact.release"), d.releaseDate ? formatDate(d.releaseDate) : ""],
      [t("fact.players"), players(g.playersMax)],
      [t("fact.playtime"), duration(g.playtimeS)],
      [t("fact.launched"), g.playCount ? t("fact.launched_n", { n: g.playCount }) : ""],
    ];
    return list.filter((f) => f[1]);
  });
</script>

{#snippet picture()}
  <div class="g-bg" class:through>
    {#if bg}
      <img src={bg.url} alt="" class:soft={bg.soft} class:ld={bgLoaded} onload={() => (bgLoaded = true)} />
    {/if}
    <video bind:this={video} class:on={videoOn} muted playsinline preload="auto"></video>
  </div>
{/snippet}

{#snippet collections(d: GameDetail)}
  {#each d.collections as c (c.id)}
    <button class="fx chipb" data-col={c.id} tabindex="-1" onclick={() => ui.open({ kind: "collection", id: c.id })}>
      {c.name}
    </button>
  {/each}
{/snippet}

{#snippet shelves()}
  {#if sim.length}
    <section class="row" aria-label={t("game.similar")}>
      <h2>{t("game.similar")}</h2>
      <div class="lane">
        {#each sim as s (s.id)}<Poster g={s} />{/each}
      </div>
    </section>
  {/if}
  {#if g}
    <section class="row" aria-label={t("game.others_of", { name: g.systemName })}>
      <h2>
        <button
          class="fx row-all"
          data-sys={g.systemId}
          tabindex="-1"
          onclick={() => ui.open({ kind: "system", id: g.systemId })}
        >
          {t(others.length ? "game.others_of" : "game.all_of", { name: g.systemName })}<svg
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path d="M9 5l7 7-7 7" />
          </svg>
        </button>
      </h2>
      {#if others.length}<div class="lane">
          {#each others as s (s.id)}<Poster g={s} />{/each}
        </div>{/if}
    </section>
  {/if}
  {#if d?.collections.length}
    <section class="row" aria-label={t("page.collections")}>
      <h2>{t("page.collections")}</h2>
      <div class="chips">{@render collections(d)}</div>
    </section>
  {/if}
{/snippet}

{#if bg}<img class="g-amb" src={bg.url} alt="" />{/if}
<div class="scroller" use:systemAccent={{ system: g?.systemId, accents: ui.theme?.theme.accents }}>
  <!-- One page: the picture goes up with it. -->
  {@render picture()}
  {#if g && d}
    <div data-gpage data-g={g.id} data-name={g.name}>
      <GamePhone {d} {hosts} {choice} {resume} {warn} {facts} {active} reload={load} />
      <div class="g-more">
        {@render shelves()}
        <Achievements progress={cheevos} />
      </div>
    </div>
  {:else if failed}
    <div class="g-top">
      <div class="g-main">
        <p class="desc">{t("error.load")}</p>
        <div class="actions"><button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button></div>
      </div>
    </div>
  {/if}
</div>
