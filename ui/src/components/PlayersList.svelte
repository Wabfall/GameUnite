<script lang="ts">
  import type { PadType } from "../lib/bindings/PadType";
  import type { Player } from "../lib/bindings/Player";
  import { t } from "../lib/i18n";

  let { players, makeFirst }: { players: Player[]; makeFirst: (p: Player) => void | Promise<void> } = $props();

  const BADGES: Record<PadType, string> = {
    xbox: "Xbox",
    ps4: "PS4",
    ps5: "PS5",
    switch_pro: "Switch",
    other: "Pad",
  };
</script>

{#each players as p (p.n)}
  <button class="fx set-item player" data-player={p.n} tabindex="-1" onclick={() => makeFirst(p)}>
    <b class="player-n" aria-label={t("players.player", { n: p.n })}>{p.n}</b>
    <span class="player-name">
      {p.pad.name}
      <small>
        {[BADGES[p.pad.kind], ...(p.pad.sensors ? [t("players.gyro")] : [])].join(" · ")}
      </small>
    </span>
    {#if p.n !== 1}
      <span class="player-first">
        <em>{t("players.make_first")}</em>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5h14M12 20V9M7.5 13.5L12 9l4.5 4.5" /></svg>
      </span>
    {/if}
  </button>
{/each}
