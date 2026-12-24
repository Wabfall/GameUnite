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
  import { HEART } from "../lib/icons";
  import type { GameQuality } from "../lib/bindings/GameQuality";
  import { biasLabel, hasQuality, isNativeApp, openGameQuality } from "../lib/gamequality";
  import { currentDisc, pickDisc } from "../lib/disc";
  import { discName } from "../lib/launch";
  import { biosLines, preflight, type Preflight } from "../lib/preflight";
  import { art, has, mediaUrl } from "../lib/media";
  import { PreviewPlayer } from "../lib/preview";
  import { systemAccent } from "../lib/theme";
  import { ui } from "../lib/ui.svelte";
  import Achievements from "../components/Achievements.svelte";
  import GameLogo from "../components/GameLogo.svelte";
  import GamePhone from "../components/GamePhone.svelte";
  import GameMeta from "../components/GameMeta.svelte";
  import GamePlay from "../components/GamePlay.svelte";
  import Poster from "../components/Poster.svelte";

  let { id, pkey, active }: { id: number; pkey: number; active: boolean } = $props();
  let d = $state<GameDetail | null>(null);
  let sim = $state<GameSummary[]>([]);
  /** The best rated of the same console, on a phone or a tablet. */
  let others = $state<GameSummary[]>([]);
  let failed = $state(false);
  let video = $state<HTMLVideoElement>();
  let videoOn = $state(false);
  let player = $state<PreviewPlayer>();
  let bgLoaded = $state(false);
  let coverLoaded = $state(false);
  let choice = $state<EmulatorChoice | null>(null);
  let resume = $state<ResumeInfo | null>(null);
  let discs = $state<string[]>([]);
  let gq = $state<GameQuality | null>(null);
  let cheevos = $state<GameProgress | null>(null);
  let cheevosId = -1;
  let cheevosSeenVersion = -1;
  let hosts = $state<ClientHostView[]>([]);
  /** What would stop the game, said before Play rather than after a failed launch. */
  let warn = $state<Preflight>({ emulatorMissing: null, biosMissing: false });

  const g = $derived(d?.summary);
  const bg = $derived(g ? art(g, "backdrop") : null);
  const fav = $derived(g ? ui.isFav(g) : false);
  const remote = $derived(d?.remote ?? null);
  const remoteHost = $derived(remote ? (hosts.find((h) => h.id === remote.host)?.name ?? remote.host) : "");
  /** Opened while the home video of this game played: that video goes on behind the page. */
  const adopted = $derived(ui.handoff === pkey && ui.preview?.id === id);
  /** The home video shows through (until it ends: then the page's own backdrop). */
  const through = $derived(adopted && ui.previewPlaying);

  async function load() {
    failed = false;
    try {
      d = await api.game(id);
      sim = await api.similar(id);
      others =
        d && ui.paged
          ? (await api.listGames({ system: d.summary.systemId, sort: "ratingDesc", limit: 24 })).filter(
              (x) => x.id !== id,
            )
          : [];
      hosts = await api.remoteHosts().catch(() => []);
      [choice, discs, resume] = await Promise.all([
        api.emulatorChoice(id).catch(() => null),
        api.discs(id).catch(() => []),
        api.resumeState(id).catch(() => null),
      ]);
      gq = d && hasQuality(d.summary.systemId) ? await api.gameQuality(id).catch(() => null) : null;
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

  async function pickEmulator() {
    if (!g) return;
    const gid = g.id;
    await ui.pickEmulator(gid, g.name, async () => {
      [choice, resume] = await Promise.all([api.emulatorChoice(gid), api.resumeState(gid).catch(() => null)]);
    });
  }

  const changeDisc = () =>
    d &&
    pickDisc(d, discs, async () => {
      d = await api.game(id);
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
    <section class="row">
      <h2>{t("game.similar")}</h2>
      <div class="lane">
        {#each sim as s (s.id)}<Poster g={s} />{/each}
      </div>
    </section>
  {/if}
  {#if g}
    <section class="row">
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
    <section class="row">
      <h2>{t("page.collections")}</h2>
      <div class="chips">{@render collections(d)}</div>
    </section>
  {/if}
{/snippet}

{#if !ui.paged}{@render picture()}{:else if bg}<img class="g-amb" src={bg.url} alt="" />{/if}
<div class="scroller" use:systemAccent={{ system: g?.systemId, accents: ui.theme?.theme.accents }}>
  <!-- One page: the picture goes up with it. -->
  {#if ui.paged}{@render picture()}{/if}
  {#if g && d}
    <div data-gpage data-g={g.id} data-name={g.name}>
      {#if ui.paged}
        <GamePhone {d} {hosts} {choice} {resume} {warn} {facts} {active} reload={load} />
      {:else}
        <div class="g-top">
          <div class="g-main">
            <GameLogo {g} />
            <GameMeta {g} />
            {#if g.hidden}<span class="chip hidden-chip">{t("game.hidden")}</span>{/if}
            {#if remote}
              <span class="chip remote-chip">
                {t("game.remote.on", { host: remoteHost })}
              </span>
            {/if}
            <div class="actions">
              <GamePlay {d} {hosts} {choice} {resume} {active} reload={load} />
              {#if ui.mode === "full"}
                <button
                  class="fx btn"
                  class:lovd={fav}
                  data-act="fav"
                  tabindex="-1"
                  onclick={() => ui.toggleFavorite(g.id, g.name)}
                >
                  <svg viewBox="0 0 24 24"><path d={HEART} /></svg><span>
                    {t(fav ? "game.favorite.on" : "game.favorite.add")}
                  </span>
                </button>
              {/if}
              {#if has(g, "manual")}
                <button
                  class="fx btn"
                  data-act="manual"
                  tabindex="-1"
                  onclick={() => ui.open({ kind: "manual", id: g.id })}
                >
                  {t("game.manual")}
                </button>
              {/if}
              {#if ui.touchOnly}
                <!-- By touch: the options the Menu button gives on a pad. -->
                <button
                  class="fx btn opts-btn"
                  data-act="options"
                  tabindex="-1"
                  aria-label={t("hint.menu")}
                  onclick={() => ui.sendNav?.("menu")}
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5.5v.01M12 12v.01M12 18.5v.01" /></svg><span>
                    {t("hint.menu")}
                  </span>
                </button>
              {/if}
              {#if choice}
                <button class="fx chipb" data-act="emu" tabindex="-1" onclick={pickEmulator}>
                  {t("game.emulator", { name: choice.current ?? "?" })}
                </button>
              {/if}
              {#if discs.length}
                <button class="fx chipb" data-act="disc" tabindex="-1" onclick={changeDisc}>
                  {t("game.disc", {
                    name: discName(currentDisc(d, discs)),
                  })}
                </button>
              {/if}
              {#if gq && ui.mode === "full"}
                <button
                  class="fx chipb"
                  data-act="quality"
                  tabindex="-1"
                  onclick={() =>
                    openGameQuality(g.id, g.name, async () => {
                      gq = await api.gameQuality(g.id).catch(() => gq);
                    })}
                >
                  {t("game.quality", { value: biasLabel(gq.bias) })}
                </button>
              {/if}
            </div>
            {#if ui.mode === "full" && (warn.emulatorMissing || warn.biosMissing)}
              <div class="g-warn">
                {#if warn.emulatorMissing}
                  <button
                    class="fx chipb warn"
                    data-act="warn-emu"
                    tabindex="-1"
                    onclick={() => ui.open({ kind: "emulators" })}
                  >
                    {t("game.warn.emulator", { name: warn.emulatorMissing })}
                  </button>
                {/if}
                {#if warn.biosMissing}
                  <button
                    class="fx chipb warn"
                    data-act="warn-bios"
                    tabindex="-1"
                    onclick={() => ui.open({ kind: "system_files" })}
                  >
                    {t("game.warn.bios")}
                  </button>
                {/if}
              </div>
            {/if}
            {#if d.romIssue}
              <!-- Told before launching: the emulator would only show its own error. -->
              <p class="g-note rom-issue" data-rom-issue={d.romIssue}>
                {t(
                  d.romIssue === "empty"
                    ? "game.warn.rom_empty"
                    : d.romIssue === "installer-3ds"
                      ? "game.warn.rom_installer"
                      : "game.warn.rom_encrypted",
                )}
              </p>
            {/if}
            {#if d.localRunner}<p class="g-note">{t("androidApps.note")}</p>{/if}
            {#if d.description}<p class="desc">{d.description}</p>{/if}
          </div>
          <aside class="g-side">
            {#if has(g, "cover") && !isNativeApp(g.systemId)}
              <img
                class="g-cover"
                class:ld={coverLoaded}
                src={mediaUrl(g.id, "cover", "poster")}
                alt=""
                onload={() => (coverLoaded = true)}
              />
            {/if}
            <dl class="facts">
              {#each facts as [k, v] (k)}<div>
                  <dt>{k}</dt>
                  <dd>{v}</dd>
                </div>{/each}
            </dl>
          </aside>
        </div>
      {/if}
      <div class="g-more">
        {#if ui.paged}{@render shelves()}{:else}<section class="row">
            <h2>{t("game.see_also")}</h2>
            <div class="chips">
              <button
                class="fx chipb"
                data-sys={g.systemId}
                tabindex="-1"
                onclick={() => ui.open({ kind: "system", id: g.systemId })}
              >
                {t("game.all_of", { name: g.systemName })}
              </button>
              {@render collections(d)}
            </div>
          </section>{/if}
        <Achievements progress={cheevos} />
        {#if sim.length && !ui.paged}
          <section class="row">
            <h2>{t("game.similar")}</h2>
            <div class="lane">
              {#each sim as s (s.id)}<Poster g={s} />{/each}
            </div>
          </section>
        {/if}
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
