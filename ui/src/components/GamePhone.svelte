<script lang="ts">
  import type { ClientHostView } from "../lib/bindings/ClientHostView";
  import type { EmulatorChoice } from "../lib/bindings/EmulatorChoice";
  import type { GameDetail } from "../lib/bindings/GameDetail";
  import type { ResumeInfo } from "../lib/bindings/ResumeInfo";
  import { ago, stars } from "../lib/format";
  import { t } from "../lib/i18n";
  import type { Preflight } from "../lib/preflight";
  import { currentSource, sourcesOf } from "../lib/sources";
  import { ui } from "../lib/ui.svelte";
  import FavButton from "./FavButton.svelte";
  import GameLine from "./GameLine.svelte";
  import GameLogo from "./GameLogo.svelte";
  import GamePlay from "./GamePlay.svelte";

  /** A game's page on a phone or a tablet: its logo, one Play, where it plays, then what it is. What is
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
  const sources = $derived(sourcesOf(d, hosts, () => choice?.current));
  const source = $derived(currentSource(sources, g.id, d.playFrom, ui.settings?.remote.prefer ?? "local"));
  const there = $derived(source?.place === "remote");
  const line = $derived(
    [g.year ? String(g.year) : "", g.genre, g.rating ? `★ ${stars(g.rating)}` : ""].filter(Boolean).join(" · "),
  );
  let open = $state(false);
  const list = $derived<[string, string][]>([
    ...facts,
    ...(g.lastPlayed ? [[t("fact.last_played"), ago(g.lastPlayed)] as [string, string]] : []),
  ]);
</script>

<div class="pg-in">
  <div class="pg-top">
    {#key g.id}<GameLogo {g} trim />{/key}
    <h1 class="sr">{g.name}</h1>
    <GameLine {g} rest={line} kind="pg-line" />
    {#if g.hidden}<span class="chip hidden-chip">{t("game.hidden")}</span>{/if}
    {#if sources.length === 1 && there && source}
      <span class="remote-chip">{t("game.remote.on", { host: source.host })}</span>
    {/if}
    <div class="pg-act">
      <GamePlay {d} {hosts} {choice} {resume} {active} {reload} />
      {#if ui.mode === "full"}<FavButton {g} />{/if}
      <button
        class="fx btn round"
        data-act="options"
        tabindex="-1"
        aria-label={t("hint.menu")}
        onclick={() => ui.sendNav?.("menu")}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 7h14M5 12h14M5 17h14" /></svg>
      </button>
    </div>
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
  <div class="pg-body">
    {#if d.description}
      <!-- Cut after a few lines: a press shows the rest. -->
      <button class="fx pg-txt" class:open tabindex="-1" aria-expanded={open} onclick={() => (open = !open)}>
        {d.description}
      </button>
    {/if}
    <dl class="pg-facts">
      {#each list as [k, v] (k)}<div>
          <dt>{k}</dt>
          <dd>{v}</dd>
        </div>{/each}
    </dl>
  </div>
</div>
