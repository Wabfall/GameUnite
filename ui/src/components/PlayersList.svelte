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
  <button class="fx set-item" data-player={p.n} tabindex="-1" onclick={() => makeFirst(p)}>
    <span>{t("players.player", { n: p.n })} · {p.pad.name}</span>
    <small>
      <span>{BADGES[p.pad.kind]}</span>
      {#if p.pad.sensors}<span class="dot">· {t("players.gyro")}</span>{/if}
      {#if p.n !== 1}<span class="dot">· {t("players.make_first")}</span>{/if}
    </small>
  </button>
{/each}
