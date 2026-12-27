<script lang="ts">
  import { percent as pct, ringDash } from "../lib/downloads";
  import { t } from "../lib/i18n";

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

<span class="dl-ring-wrap" style="width: {size / 16}rem; height: {size / 16}rem">
  <svg
    class="dl-ring"
    width="100%"
    height="100%"
    viewBox="0 0 {size} {size}"
    role="img"
    aria-label={label || t("download.title")}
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
