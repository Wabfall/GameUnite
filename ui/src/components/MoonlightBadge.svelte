<script lang="ts">
  import { t } from "../lib/i18n";

  let { small = false }: { small?: boolean } = $props();
</script>

<span class="moonlight" class:small role="img" aria-label={t("remote.via")} title={t("remote.via")}>
  <svg viewBox="0 0 24 24" aria-hidden="true">
    <rect x="2" y="4" width="20" height="13" rx="2" />
    <path class="fill" d="M7 21h10v-2H7zM10 14l7-4-7-4z" />
  </svg>
</span>

<style>
  .moonlight {
    position: absolute;
    right: 0.55rem;
    bottom: 0.55rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.9rem;
    height: 1.9rem;
    border-radius: 999px;
    background: rgba(10, 10, 14, 0.82);
    color: #cfe4ff;
    box-shadow: 0 1px 6px rgba(0, 0, 0, 0.55);
    pointer-events: none;
    z-index: 3;
  }
  .moonlight.small {
    width: 1.35rem;
    height: 1.35rem;
    opacity: 0.85;
  }
  svg {
    width: 68%;
    height: 68%;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .fill {
    fill: currentColor;
    stroke: none;
  }
</style>
