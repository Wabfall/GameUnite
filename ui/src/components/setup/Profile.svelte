<script lang="ts">
  import type { Step } from "../../lib/bindings/Step";
  import { plural, t } from "../../lib/i18n";
  import { availableWays, foundWays, hasExisting, type Way } from "../../lib/setup";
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
  const detected = $derived(new Set(foundWays(infos, ui.capabilities)));
  const found = $derived(
    (infos.existing ?? {}) as { found?: boolean; games?: number; location?: string; sync?: boolean },
  );
  const frontends = $derived((existing?.frontends ?? []) as FrontendEntry[]);
  /** ES-DE or another frontend: taken over whatever the ways chosen (Playnite holds PC games too). */
  const showExisting = $derived(hasExisting(infos.existing));

  const ICONS: Record<Way, string> = {
    android:
      "M5 11a7 7 0 0114 0zM9 7.6a1 1 0 100 2 1 1 0 000-2zM15 7.6a1 1 0 100 2 1 1 0 000-2zM5 12h14v6a2 2 0 01-2 2H7a2 2 0 01-2-2zM8.1 3.7l.9-.5 1.4 2.4-.9.5zM15.9 3.7l-.9-.5-1.4 2.4.9.5z",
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

<div class="ways" class:low={showExisting}>
  {#each offered as way (way)}
    <button
      class="fx way"
      class:on={ways.includes(way)}
      data-way={way}
      tabindex="-1"
      aria-pressed={ways.includes(way)}
      onclick={() => toggle(way)}
    >
      <span class="card">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[way]} /></svg>
        <i class="check" aria-hidden="true"></i>
      </span>
      <span class="text">
        <b>{t(`setup.way.${way}`)}</b>
        <small>{t(`setup.way.${way}.help`)}</small>
        {#if detected.has(way)}<span class="found">{t("setup.way.detected")}</span>{/if}
      </span>
    </button>
  {/each}
</div>

{#if showExisting}
  <div class="setup-label">{t("setup.existing.title")}</div>
  <div class="setup-card">
    {#if found.found || found.games}
      <button
        role="switch"
        aria-checked={!!existing?.import}
        class="fx set-item"
        data-existing="import"
        tabindex="-1"
        onclick={() => toggleImport("import")}
      >
        <span class="setup-row">
          <!-- Android has not counted them yet: the games' folder is chosen on the next screen. -->
          <span>{found.games ? t("setup.existing.found", { n: found.games }) : "ES-DE"}</span>
          {#if found.location}<small>{found.location}</small>{/if}
        </span>
        <i class="toggle" class:on={existing?.import}></i>
      </button>
      {#if existing?.import}
        <button
          role="switch"
          aria-checked={!!existing?.sync}
          class="fx set-item"
          data-existing="sync"
          tabindex="-1"
          onclick={() => toggleImport("sync")}
        >
          <span class="setup-row">
            <span>{t("setup.existing.sync")}</span>
            {#if !found.sync}<small>{t("setup.existing.old")}</small>{/if}
          </span>
          <i class="toggle" class:on={existing?.sync}></i>
        </button>
      {/if}
    {/if}
    {#each frontends as f, i (`${f.kind}:${f.dir}`)}
      <button
        role="switch"
        aria-checked={!!f.import}
        class="fx set-item"
        data-frontend={`${f.kind}:${f.dir}`}
        tabindex="-1"
        onclick={() => toggleFrontend(i)}
      >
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
  /* Cards like Apple TV's: a square, a tick that says what is chosen, the text under it. */
  .ways {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 170px), 1fr));
    gap: 28px;
    width: min(880px, 100%);
    margin: 14px auto 0;
  }
  .way {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg);
    font: inherit;
    text-align: center;
    cursor: pointer;
    outline: none;
  }
  .card {
    position: relative;
    width: 100%;
    aspect-ratio: 1 / 1;
    border-radius: 18px;
    display: grid;
    place-items: center;
    background: var(--glass);
    -webkit-backdrop-filter: blur(30px);
    backdrop-filter: blur(30px);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.06);
    transition:
      transform 0.28s cubic-bezier(0.2, 0.8, 0.2, 1),
      box-shadow 0.28s,
      background 0.2s;
  }
  .way svg {
    width: 52px;
    height: 52px;
    fill: currentColor;
    opacity: 0.6;
  }
  .way.on .card {
    background: var(--glass-hi);
    box-shadow: inset 0 0 0 2px rgba(var(--fg-rgb), 0.55);
  }
  .way.on svg,
  .way:global(.f) svg {
    opacity: 1;
  }
  .way:global(.f) .card {
    transform: scale(1.1);
    background: var(--glass-hi);
    box-shadow:
      0 26px 46px rgba(0, 0, 0, 0.6),
      inset 0 0 0 1px rgba(255, 255, 255, 0.28);
  }
  .text {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .text b {
    font-family: var(--display);
    font-weight: 700;
    font-size: calc(17px * var(--fs));
  }
  .text small {
    max-width: 26ch;
    font-size: calc(13px * var(--fs));
    line-height: 1.4;
    color: var(--fg-dim);
  }
  .found {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: calc(12px * var(--fs));
    font-weight: 600;
    color: #7fe39a;
  }
  .found::before {
    content: "";
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: #34c759;
  }
  .check {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    box-sizing: border-box;
    box-shadow: inset 0 0 0 2px rgba(var(--fg-rgb), 0.38);
  }
  .way.on .check {
    box-shadow: none;
    background: var(--fg)
      url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'%3E%3Cpath fill='none' stroke='%230b0c10' stroke-width='3' stroke-linecap='round' stroke-linejoin='round' d='M5 12.5l4.5 4.5L19 7.5'/%3E%3C/svg%3E")
      center / 13px no-repeat;
  }
  .none {
    margin: 14px 4px 0;
    text-align: center;
  }
  /* Phone held upright: one line per way. */
  @media (max-width: 640px) {
    .ways {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
      margin-top: 4px;
    }
    .way {
      flex-direction: row;
      gap: 14px;
      padding: 8px 52px 8px 8px;
      border-radius: 14px;
      text-align: left;
      background: var(--glass);
    }
    .card {
      position: static;
      width: 48px;
      flex: none;
      border-radius: 12px;
      -webkit-backdrop-filter: none;
      backdrop-filter: none;
    }
    .way svg {
      width: 26px;
      height: 26px;
    }
    .check {
      top: 50%;
      right: 14px;
      transform: translateY(-50%);
    }
    .text {
      align-items: flex-start;
      gap: 2px;
    }
    .text small {
      max-width: none;
    }
    .way:global(.f) .card {
      transform: none;
    }
  }
  /* A TV or a computer with a collection to take over: low cards leave it in sight above Continue. */
  @media (min-height: 641px) {
    :global(:root[data-format="salon"]:not([data-tablet])) .ways.low {
      gap: 20px;
      margin-top: 0;
    }
    :global(:root[data-format="salon"]:not([data-tablet])) .low .way {
      gap: 10px;
    }
    :global(:root[data-format="salon"]:not([data-tablet])) .low .card {
      aspect-ratio: 9 / 4;
    }
    :global(:root[data-format="salon"]:not([data-tablet])) .low .way svg {
      width: 40px;
      height: 40px;
    }
  }
  /* A handheld or a phone held sideways: low cards, all of them on the screen with Continue. */
  @media (max-height: 640px) and (min-width: 641px) {
    .ways {
      grid-template-columns: 1fr 1fr;
      gap: 12px;
      width: min(760px, 100%);
      margin-top: 0;
    }
    .way {
      flex-direction: row;
      gap: 16px;
      min-height: 78px;
      padding: 10px 58px 10px 18px;
      border-radius: 18px;
      text-align: left;
      background: var(--glass);
    }
    .way.on {
      background: var(--glass-hi);
    }
    .way:global(.f) {
      background: var(--accent);
      color: var(--on-accent);
    }
    .way .card,
    .way.on .card,
    .way:global(.f) .card {
      position: static;
      flex: none;
      width: 34px;
      aspect-ratio: auto;
      border-radius: 0;
      background: none;
      -webkit-backdrop-filter: none;
      backdrop-filter: none;
      box-shadow: none;
      transform: none;
    }
    .way svg {
      width: 34px;
      height: 34px;
    }
    .check {
      top: 50%;
      right: 18px;
      transform: translateY(-50%);
    }
    .way:global(.f) .check {
      box-shadow: inset 0 0 0 2px rgba(var(--ink-rgb), 0.4);
    }
    .way.on:global(.f) .check {
      box-shadow: none;
      filter: invert(1);
    }
    .text {
      flex: 1;
      flex-flow: row wrap;
      justify-content: flex-start;
      gap: 2px 12px;
    }
    .text b {
      font-size: calc(19px * var(--fs));
    }
    .text small {
      order: 1;
      flex: 1 1 100%;
      max-width: none;
      font-size: calc(14px * var(--fs));
    }
    .way:global(.f) small {
      color: rgba(var(--ink-rgb), 0.7);
    }
    .way:global(.f) .found {
      color: #146c2e;
    }
  }
  @media (max-height: 520px) and (min-width: 641px) {
    .ways {
      grid-template-columns: minmax(0, 1fr);
      gap: 8px;
      width: 100%;
    }
    .way {
      min-height: 60px;
      padding-top: 6px;
      padding-bottom: 6px;
      border-radius: 16px;
    }
    .way svg {
      width: 28px;
      height: 28px;
    }
    .text b {
      font-size: calc(17px * var(--fs));
    }
  }
</style>
