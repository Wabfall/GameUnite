<script lang="ts">
  import type { Step } from "../../lib/bindings/Step";
  import { plural, t } from "../../lib/i18n";
  import { availableWays, detectedWays, hasExisting, type Way } from "../../lib/setup";
  import { ui } from "../../lib/ui.svelte";

  type FrontendEntry = { kind: string; dir: string; games: number; modified: number; import: boolean };

  let {
    infos,
    searching = false,
    ways = $bindable([]),
    existing = $bindable({}),
    ontouch,
  }: {
    infos: Record<string, any>;
    /** Drives, stores and network are still being looked at. */
    searching?: boolean;
    ways: Way[];
    existing: any;
    ontouch: (step: Step) => void;
  } = $props();

  const offered = $derived(availableWays(ui.capabilities));
  const detected = $derived(new Set(detectedWays(infos, ui.capabilities)));
  const found = $derived(
    (infos.existing ?? {}) as { found?: boolean; games?: number; location?: string; sync?: boolean },
  );
  const frontends = $derived((existing?.frontends ?? []) as FrontendEntry[]);
  /** ES-DE or another frontend: taken over whatever the ways chosen (Playnite holds PC games too). */
  const showExisting = $derived(hasExisting(infos.existing));

  const ICONS: Record<Way, string> = {
    pc: "M3 4h18a1 1 0 011 1v11a1 1 0 01-1 1h-7v2h3v2H7v-2h3v-2H3a1 1 0 01-1-1V5a1 1 0 011-1zm1 2v9h16V6H4z",
    emulation:
      "M7 7h10a5 5 0 014.9 6l-.9 4.2A2.5 2.5 0 0116.6 18l-2.1-2.5h-5L7.4 18A2.5 2.5 0 013 17.2L2.1 13A5 5 0 017 7zm0 3v1.5H5.5v1H7V14h1v-1.5h1.5v-1H8V10H7zm9.5.5a1 1 0 100 2 1 1 0 000-2zm-2 2a1 1 0 100 2 1 1 0 000-2z",
    remote:
      "M12 18.5a1.5 1.5 0 110 3 1.5 1.5 0 010-3zM12 13a7 7 0 015 2.1l-1.4 1.4a5 5 0 00-7.2 0L7 15.1A7 7 0 0112 13zm0-5a12 12 0 018.5 3.5l-1.4 1.4a10 10 0 00-14.2 0l-1.4-1.4A12 12 0 0112 8zm0-5a17 17 0 0112 5l-1.4 1.4a15 15 0 00-21.2 0L0 8a17 17 0 0112-5z",
    host: "M4 3h16a1 1 0 011 1v9a1 1 0 01-1 1h-7v2h3v2H8v-2h3v-2H4a1 1 0 01-1-1V4a1 1 0 011-1zm1 2v7h14V5H5zm6.3 1.3L14 9l-2.7 2.7-1.4-1.4L11.2 9 9.9 7.7l1.4-1.4z",
  };

  function toggle(way: Way) {
    ontouch("profile");
    ways = ways.includes(way) ? ways.filter((w) => w !== way) : [...ways, way];
  }

  function toggleImport(key: "import" | "sync") {
    ontouch("existing");
    existing = { ...existing, [key]: !existing?.[key] };
  }

  function toggleFrontend(index: number) {
    ontouch("existing");
    existing = { ...existing, frontends: frontends.map((f, i) => (i === index ? { ...f, import: !f.import } : f)) };
  }
</script>

<div class="ways">
  {#each offered as way (way)}
    <button
      class="fx way"
      class:on={ways.includes(way)}
      data-way={way}
      tabindex="-1"
      aria-pressed={ways.includes(way)}
      onclick={() => toggle(way)}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[way]} /></svg>
      <span class="text">
        <b>{t(`setup.way.${way}`)}</b>
        <small>{t(`setup.way.${way}.help`)}</small>
        {#if detected.has(way)}<span class="pill ok">{t("setup.way.detected")}</span>{/if}
      </span>
      <i class="check" aria-hidden="true"></i>
    </button>
  {/each}
</div>

{#if showExisting}
  <div class="setup-label">{t("setup.existing.title")}</div>
  <div class="setup-card">
    {#if found.found || found.games}
      <button class="fx set-item" data-existing="import" tabindex="-1" onclick={() => toggleImport("import")}>
        <span class="setup-row">
          <span>{t("setup.existing.found", { n: found.games ?? 0 })}</span>
          {#if found.location}<small>{found.location}</small>{/if}
        </span>
        <i class="toggle" class:on={existing?.import}></i>
      </button>
      {#if existing?.import}
        <button class="fx set-item" data-existing="sync" tabindex="-1" onclick={() => toggleImport("sync")}>
          <span class="setup-row">
            <span>{t("setup.existing.sync")}</span>
            {#if !found.sync}<small>{t("setup.existing.old")}</small>{/if}
          </span>
          <i class="toggle" class:on={existing?.sync}></i>
        </button>
      {/if}
    {/if}
    {#each frontends as f, i (`${f.kind}:${f.dir}`)}
      <button class="fx set-item" data-frontend={`${f.kind}:${f.dir}`} tabindex="-1" onclick={() => toggleFrontend(i)}>
        <span class="setup-row">
          <span>{t(`frontends.kind.${f.kind}`)} · {plural("frontends.games", f.games ?? 0)}</span>
          <small>{f.dir}</small>
        </span>
        <i class="toggle" class:on={f.import}></i>
      </button>
    {/each}
  </div>
{/if}

{#if searching}
  <p class="note none">{t("setup.way.searching")}</p>
{:else if !ways.length}
  <p class="note none">{t("setup.way.none")}</p>
{/if}

<style>
  .ways {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 280px), 1fr));
    gap: 12px;
  }
  .way {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: start;
    gap: 14px;
    padding: 18px;
    min-height: 112px;
    border: 2px solid transparent;
    border-radius: calc(20px * var(--rk));
    background: var(--glass);
    backdrop-filter: blur(30px);
    -webkit-backdrop-filter: blur(30px);
    color: var(--fg);
    font: inherit;
    text-align: left;
    cursor: pointer;
    outline: none;
    transition:
      background 0.2s,
      border-color 0.2s,
      transform 0.2s;
  }
  .way.on {
    border-color: rgba(var(--fg-rgb), 0.55);
    background: var(--glass-hi);
  }
  .way:global(.f) {
    background: var(--accent);
    color: var(--on-accent);
    transform: scale(1.02);
  }
  .way svg {
    width: 32px;
    height: 32px;
    fill: currentColor;
    opacity: 0.9;
  }
  .text {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    min-width: 0;
  }
  .text b {
    font-family: var(--display);
    font-size: calc(18px * var(--fs));
  }
  .text small {
    font-size: calc(13px * var(--fs));
    line-height: 1.4;
    color: var(--fg-dim);
  }
  .way:global(.f) .text small {
    color: rgba(var(--ink-rgb), 0.7);
  }
  .check {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 2px solid rgba(var(--fg-rgb), 0.35);
    box-sizing: border-box;
  }
  .way:global(.f) .check {
    border-color: rgba(var(--ink-rgb), 0.5);
  }
  .way.on .check {
    border: 0;
    background: #34c759
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath fill='white' d='M9.5 16.2L5.3 12l-1.4 1.4 5.6 5.6 11-11-1.4-1.4z'/%3E%3C/svg%3E")
      center / 16px no-repeat;
  }
  .none {
    margin: 14px 4px 0;
  }
</style>
