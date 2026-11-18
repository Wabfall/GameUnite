<script lang="ts">
  import { percent as pct, ringDash } from "../lib/downloads";

  let {
    fraction = null,
    size = 44,
    label = "",
    showPercent = false,
  }: { fraction?: number | null; size?: number; label?: string; showPercent?: boolean } = $props();

  const stroke = $derived(Math.max(2, Math.round(size / 14)));
  const r = $derived(size / 2 - stroke / 2 - 1);
  const [dash, circumference] = $derived(ringDash(fraction ?? 0, r));
</script>

<span class="dl-ring-wrap" style="width: {size}px; height: {size}px">
  <svg
    class="dl-ring"
    width={size}
    height={size}
    viewBox="0 0 {size} {size}"
    role="img"
    aria-label={label || "download"}
  >
    <circle class="bg" cx={size / 2} cy={size / 2} {r} fill="none" stroke-width={stroke} />
    {#if fraction === null}
      <circle
        class="fg spin"
        cx={size / 2}
        cy={size / 2}
        {r}
        fill="none"
        stroke-width={stroke}
        stroke-linecap="round"
        stroke-dasharray="{Math.round(circumference * 0.25)} {circumference}"
      />
    {:else}
      <circle
        class="fg"
        cx={size / 2}
        cy={size / 2}
        {r}
        fill="none"
        stroke-width={stroke}
        stroke-linecap="round"
        stroke-dasharray="{dash} {circumference}"
      />
    {/if}
  </svg>
  {#if showPercent && fraction !== null}
    <span class="dl-pct">{pct(fraction)}%</span>
  {/if}
</span>
