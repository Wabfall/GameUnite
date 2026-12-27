<script lang="ts">
  import { t } from "../lib/i18n";

  let { code, client }: { code: string; client: string } = $props();
  const shown = $derived(code.length === 6 ? `${code.slice(0, 3)} ${code.slice(3)}` : code);
</script>

<div class="remote-code" role="alertdialog" aria-modal="true" aria-label={t("set.remote.code.title", { client })}>
  <div class="panel">
    <p>{t("set.remote.code.title", { client })}</p>
    <strong>{shown}</strong>
    <span>{t("set.remote.code.hint")}</span>
  </div>
</div>

<style>
  .remote-code {
    position: fixed;
    inset: 0;
    z-index: 90;
    display: grid;
    place-items: center;
    background: rgba(4, 6, 10, 0.82);
    backdrop-filter: blur(10px);
  }
  .panel {
    min-width: min(34rem, 80vw);
    padding: 2.5rem 3rem;
    border-radius: 1.4rem;
    background: var(--surface, #161a22);
    border: 1px solid var(--line, #2a3040);
    text-align: center;
    box-shadow: 0 2rem 6rem rgba(0, 0, 0, 0.55);
  }
  p {
    margin: 0 0 1.2rem;
    color: var(--muted, #a7b0c0);
    font-size: calc(19.2px * var(--fs));
  }
  strong {
    display: block;
    letter-spacing: 0.35em;
    font-size: clamp(3rem, 8vw, 5.5rem);
    line-height: 1;
    color: var(--text, #f4f5f7);
    font-variant-numeric: tabular-nums;
  }
  span {
    display: block;
    margin-top: 1.4rem;
    color: var(--muted, #a7b0c0);
    font-size: calc(16px * var(--fs));
  }
</style>
