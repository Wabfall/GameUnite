<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { GameProgress } from "../lib/bindings/GameProgress";
  import { badgeUrl, ordered, summary } from "../lib/cheevos";
  import { formatDate } from "../lib/format";
  import { t } from "../lib/i18n";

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

{#if progress && progress.achievements.length}
  <section class="sect cheevos" bind:this={root}>
    <div class="head">
      <h2>{t("cheevos.title")}</h2>
      <span class="sum">{summary(progress)}</span>
    </div>
    <div class="bar"><i style:width={`${progress.total ? (progress.earned / progress.total) * 100 : 0}%`}></i></div>
    <div class="lane badges">
      {#each list as a (a.id)}
        <button
          class="fx ach-badge"
          class:locked={!a.earned}
          data-ach={a.id}
          tabindex="-1"
          aria-label={a.title}
          onclick={() => (selectedId = a.id)}
        >
          {#if badges[a.id]}
            <img src={badgeUrl(badges[a.id])} alt="" />
          {:else}
            <span class="badge-ph"></span>
          {/if}
        </button>
      {/each}
    </div>
    {#if selected}
      <div class="detail">
        <div class="top">
          <strong>{selected.title}</strong>
          <span class="pts">{selected.points} points</span>
        </div>
        {#if selected.description}<p>{selected.description}</p>{/if}
        <span class="date">{selected.earned ? formatDate(selected.earned) : t("cheevos.locked")}</span>
      </div>
    {/if}
  </section>
{/if}

<style>
  .cheevos {
    gap: 10px;
  }
  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
    padding: 0 var(--gr) 0 var(--gl);
  }
  .head h2 {
    padding: 0;
  }
  .sum {
    color: var(--fg-dim);
    font-size: calc(13px * var(--fs));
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
    width: clamp(56px, 5.6vw, 80px);
    height: clamp(56px, 5.6vw, 80px);
    padding: 0;
    border: 0;
    border-radius: calc(12px * var(--rk));
    background: var(--glass);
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
  .badge-ph {
    display: block;
    width: 100%;
    height: 100%;
  }
  .detail {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 64px;
    padding: 0 var(--gr) 0 var(--gl);
  }
  .detail .top {
    display: flex;
    align-items: baseline;
    gap: 12px;
  }
  .detail strong {
    font-family: var(--display);
    font-size: calc(16px * var(--fs));
  }
  .detail .pts {
    color: var(--fg-dim);
    font-size: calc(13px * var(--fs));
    font-variant-numeric: tabular-nums;
  }
  .detail p {
    margin: 0;
    max-width: 70ch;
    color: var(--fg-dim);
    font-size: calc(13.5px * var(--fs));
    line-height: 1.45;
  }
  .detail .date {
    color: var(--fg-faint);
    font-size: calc(12px * var(--fs));
  }
</style>
