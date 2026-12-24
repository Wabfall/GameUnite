<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  /** The heart beside Play, on phones and tablets: a round button without a word. */
  let { g }: { g: GameSummary } = $props();
  const fav = $derived(ui.isFav(g));
</script>

<button
  class="fx btn round"
  class:lovd={fav}
  data-act="fav"
  data-g={g.id}
  data-name={g.name}
  tabindex="-1"
  aria-pressed={fav}
  aria-label={t("hint.favorite")}
  onclick={() => ui.toggleFavorite(g.id, g.name)}
>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <path d="M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z" />
  </svg>
</button>
