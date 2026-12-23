<script lang="ts">
  import type { ClientHostView } from "../lib/bindings/ClientHostView";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { GameDetail } from "../lib/bindings/GameDetail";
  import type { ResumeInfo } from "../lib/bindings/ResumeInfo";
  import { ago, players } from "../lib/format";
  import { t } from "../lib/i18n";
  import type { Preflight } from "../lib/preflight";
  import { currentSource, sourcesOf } from "../lib/sources";
  import { ui } from "../lib/ui.svelte";
  import GamePlay from "./GamePlay.svelte";

  /** A game's page on a phone: its name once, one Play, where it plays, then what it is. What is
   * rarely changed (emulator, quality, disc, manual) is in Options. */
  let {
    d,
    hosts,
    choice,
    resume,
    warn,
    facts,
    active,
    reload,
  }: {
    d: GameDetail;
    hosts: ClientHostView[];
    choice: EmulatorChoice | null;
    resume: ResumeInfo | null;
    warn: Preflight;
    facts: [string, string][];
    active: boolean;
    reload: () => Promise<void>;
  } = $props();

  const g = $derived(d.summary);
  const fav = $derived(ui.isFav(g));
  const sources = $derived(sourcesOf(d, hosts, () => choice?.current));
  const source = $derived(currentSource(sources, g.id, d.playFrom, ui.settings?.remote.prefer ?? "local"));
  const there = $derived(source?.place === "remote");
  const line = $derived([g.genre, players(g.playersMax)].filter(Boolean));
  const list = $derived<[string, string][]>([
    ...facts.filter(([k]) => k !== t("fact.players")),
    ...(g.lastPlayed ? [[t("fact.last_played"), ago(g.lastPlayed)] as [string, string]] : []),
  ]);
</script>

<div class="pg-in">
  <h1>{g.name}</h1>
  <div class="pg-line">
    <span class="chip">{g.systemName}</span>
    {#each line as x (x)}<span>{x}</span>{/each}
    {#if g.hidden}<span class="chip hidden-chip">{t("game.hidden")}</span>{/if}
    {#if sources.length === 1 && there && source}
      <span class="remote-chip">{t("game.remote.on", { host: source.host })}</span>
    {/if}
  </div>
  <div class="pg-act">
    <GamePlay {d} {hosts} {choice} {resume} {active} {reload} />
    {#if ui.mode === "full"}
      <button
        class="fx btn"
        class:lovd={fav}
        data-act="fav"
        tabindex="-1"
        aria-pressed={fav}
        onclick={() => ui.toggleFavorite(g.id, g.name)}
      >
        <svg class:fill={fav} viewBox="0 0 24 24" aria-hidden="true">
          <path d="M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z" />
        </svg>{t("hint.favorite")}
      </button>
    {/if}
    <button class="fx btn" data-act="options" tabindex="-1" onclick={() => ui.sendNav?.("menu")}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M5 12h14M5 17h14" /></svg>{t("hint.menu")}
    </button>
  </div>
  {#if ui.mode === "full" && !there && (warn.emulatorMissing || warn.biosMissing)}
    <div class="g-warn">
      {#if warn.emulatorMissing}
        <button class="fx chipb warn" data-act="warn-emu" tabindex="-1" onclick={() => ui.open({ kind: "emulators" })}>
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
  {#if d.romIssue && d.romIssue !== "empty"}
    <p class="g-note rom-issue" data-rom-issue={d.romIssue}>
      {t(d.romIssue === "installer-3ds" ? "game.warn.rom_installer" : "game.warn.rom_encrypted")}
    </p>
  {/if}
  {#if d.localRunner && !there}<p class="g-note">{t("androidApps.note")}</p>{/if}
  {#if d.description}<p class="pg-txt">{d.description}</p>{/if}
  <dl class="pg-facts">
    {#each list as [k, v] (k)}<dt>{k}</dt>
      <dd>{v}</dd>{/each}
  </dl>
</div>
