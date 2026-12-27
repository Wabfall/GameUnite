<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { GameProgress } from "../lib/bindings/GameProgress";
  import { badgeUrl, ordered, summary } from "../lib/cheevos";
  import { formatDate } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  const CUP = "M8 4h8v6a4 4 0 01-8 0zM12 14v5M8 20h8M8 6H4.5v1.5A3.5 3.5 0 008 11M16 6h3.5v1.5A3.5 3.5 0 0116 11";

  let { progress }: { progress: GameProgress | null } = $props();
  let root = $state<HTMLElement>();
  let selectedId = $state(0);
  let badges = $state<Record<number, string>>({});
  const pending = new Set<number>();

  const list = $derived(progress ? ordered(progress.achievements) : []);
  const selected = $derived(list.find((a) => a.id === selectedId) ?? list[0] ?? null);

  $effect(() => {
    const p = progress;
    if (!p) return;
    untrack(() => {
      for (const a of p.achievements) {
        if (!a.badgeUrl || badges[a.id] || pending.has(a.id)) continue;
        pending.add(a.id);
        api
          .cheevosBadge(a.badgeUrl)
          .then((name) => (badges = { ...badges, [a.id]: name }))
          .catch(() => {})
          .finally(() => pending.delete(a.id));
      }
    });
  });

  /** How far right the detail starts: right under the medal it speaks of. */
  let under = $state(0);
  let lane = $state<HTMLElement>();
  let detail = $state<HTMLElement>();

  function place() {
    const medal = lane?.querySelector<HTMLElement>(`[data-ach="${selected?.id}"]`);
    if (!lane || !medal || !detail) return;
    const start = parseFloat(getComputedStyle(lane).paddingLeft) || 0;
    const end = lane.clientWidth - start - detail.offsetWidth;
    under = Math.max(start, Math.min(end, medal.offsetLeft - lane.offsetLeft - lane.scrollLeft));
  }
  $effect(() => {
    void selected;
    void ui.format;
    place();
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const b = (e.target as HTMLElement).closest<HTMLElement>("[data-ach]");
      if (b) selectedId = Number(b.dataset.ach);
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<svelte:window onresize={place} />

{#if progress && progress.achievements.length}
  <section class="sect cheevos" bind:this={root}>
    <div class="head">
      <h2>{t("cheevos.title")}</h2>
      <span class="sum">{summary(progress)}</span>
    </div>
    <div class="bar"><i style:width={`${progress.total ? (progress.earned / progress.total) * 100 : 0}%`}></i></div>
    <div class="lane badges" bind:this={lane} onscroll={place}>
      {#each list as a (a.id)}
        <button
          class="fx ach-badge"
          class:sel={selected?.id === a.id}
          class:locked={!a.earned}
          data-ach={a.id}
          tabindex="-1"
          aria-label="{a.title}, {a.earned
            ? t('cheevos.earned_on', { date: formatDate(a.earned) })
            : t('cheevos.locked')}"
          aria-pressed={selected?.id === a.id}
          onclick={() => (selectedId = a.id)}
        >
          {#if badges[a.id]}
            <img src={badgeUrl(badges[a.id])} alt="" />
          {:else}
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={CUP} /></svg>
          {/if}
        </button>
      {/each}
    </div>
    {#if selected}
      <div class="detail" bind:this={detail} style:margin-left="{under}px">
        <strong>{selected.title} · <span class="pts">{t("cheevos.points", { n: selected.points })}</span></strong>
        {#if selected.description}<p>{selected.description}</p>{/if}
        <span class="date">
          {selected.earned ? t("cheevos.earned_on", { date: formatDate(selected.earned) }) : t("cheevos.locked")}
        </span>
      </div>
    {/if}
  </section>
{/if}

<style>
  .cheevos {
    gap: 10px;
    padding-bottom: 28px;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 20px;
    padding: 0 var(--gr) 0 var(--gl);
  }
  .head h2 {
    padding: 0;
    font-size: calc(clamp(18px, 2.125vw, 27px) * var(--fs));
  }
  .sum {
    color: var(--fg-dim);
    font-size: calc(clamp(14px, 1.375vw, 18px) * var(--fs));
    font-variant-numeric: tabular-nums;
  }
  .bar {
    height: 6px;
    margin: 0 var(--gr) 0 var(--gl);
    border-radius: calc(999px * var(--rk));
    background: var(--glass);
    overflow: hidden;
  }
  .bar > i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--accent);
    transition: width 0.35s;
  }
  .badges {
    padding-top: 10px;
    padding-bottom: 14px;
  }
  .ach-badge {
    flex: none;
    width: clamp(60px, 6.5vw, 83px);
    height: clamp(60px, 6.5vw, 83px);
    padding: 0;
    border: 0;
    border-radius: 21%;
    background: var(--glass);
    color: var(--fg);
    cursor: pointer;
    outline: none;
    overflow: hidden;
    transition:
      transform 0.2s,
      box-shadow 0.2s,
      background 0.2s;
  }
  .ach-badge:global(.f) {
    transform: scale(1.08);
    background: var(--glass-hi);
    box-shadow:
      0 10px 22px rgba(0, 0, 0, 0.45),
      inset 0 0 0 1px rgba(255, 255, 255, 0.3);
  }
  .ach-badge.locked {
    filter: grayscale(1);
    opacity: 0.45;
  }
  .ach-badge img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ach-badge svg {
    width: 50%;
    height: 50%;
    margin: 25%;
    display: block;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .detail {
    display: flex;
    flex-direction: column;
    gap: 6px;
    box-sizing: border-box;
    width: min(56vw, 900px);
    min-height: 64px;
  }
  .detail strong {
    font: 700 calc(clamp(17px, 1.875vw, 24px) * var(--fs)) / 1.2 var(--display);
  }
  .detail p {
    margin: 0;
    font-size: calc(clamp(15px, 1.375vw, 18px) * var(--fs));
    line-height: 1.45;
    color: rgba(var(--fg-rgb), 0.86);
  }
  .detail .date {
    font-size: calc(clamp(14px, 1.25vw, 16px) * var(--fs));
    color: rgba(var(--fg-rgb), 0.72);
  }
  /* On a phone the whole width, wherever the medal is. */
  :global(:root:is([data-format="narrow"], [data-format="pocket"])) .detail {
    width: auto;
    margin: 0 var(--gr) 0 var(--gl) !important;
  }
</style>
