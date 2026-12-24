<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import type { GameProgress } from "../lib/bindings/GameProgress";
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { ago, duration } from "../lib/format";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  /** What was done of a game, beside Play. `wait`: the selection moves fast, its achievements are
   * read once it stops. */
  let { g, wait = 0 }: { g: GameSummary; wait?: number } = $props();

  let cheevos = $state<{ id: number; p: GameProgress } | null>(null);
  $effect(() => {
    const id = g.id;
    void ui.libraryVersion;
    return untrack(() => {
      const timer = setTimeout(() => {
        api
          .gameCheevos(id, false)
          .then((p) => (cheevos = p ? { id, p } : null))
          .catch(() => (cheevos = null));
      }, wait);
      return () => clearTimeout(timer);
    });
  });
  const progress = $derived(cheevos && cheevos.id === g.id && cheevos.p.total ? cheevos.p : null);

  /** Only what is known: a game never played has none. */
  const stats = $derived(
    (
      [
        [t("fact.last_played"), ago(g.lastPlayed)],
        [t("fact.playtime"), duration(g.playtimeS)],
        [t("fact.launched"), g.playCount ? t("fact.launched_n", { n: g.playCount }) : ""],
      ] as [string, string][]
    ).filter(([, v]) => v),
  );
</script>

{#if stats.length || progress}
  <dl class="nstats">
    {#each stats as [k, v] (k)}<div>
        <dt>{k}</dt>
        <dd>{v}</dd>
      </div>{/each}
    {#if progress}
      <div>
        <dt>{t("cheevos.title")}</dt>
        <dd>
          {t("cheevos.count", { earned: progress.earned, total: progress.total })}
          <i aria-hidden="true"><b style:width="{(progress.earned / progress.total) * 100}%"></b></i>
        </dd>
      </div>
    {/if}
  </dl>
{/if}
