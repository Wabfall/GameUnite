<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  /** Plays a game from the home. It stands for the game: ☰ and Y are about it, as on its tile. */
  let { g }: { g: GameSummary } = $props();
</script>

<button
  class="fx btn play"
  data-act="play"
  data-g={g.id}
  data-name={g.name}
  aria-label="{t('game.play')}, {g.name}"
  tabindex="-1"
  onclick={() => ui.playGame(g)}
>
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>{t("game.play")}
</button>
