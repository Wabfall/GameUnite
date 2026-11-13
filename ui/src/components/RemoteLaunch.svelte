<script lang="ts">
  import { t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  const order = ["connecting", "waking", "starting", "streaming"];
  const current = $derived(order.indexOf(ui.remoteLaunch?.state.step ?? "connecting"));
  const wildcard = $derived(ui.remoteLaunch);

  function state(i: number, step: string): "done" | "now" | "wait" {
    const at = order.indexOf(step);
    if (at < 0) return "wait";
    if (at < current) return "done";
    return at === current ? "now" : "wait";
  }
</script>

{#if wildcard}
  <div class="remote-launch" role="dialog" aria-label={t("remote.launch.title", { name: wildcard.name })}>
    <div class="art">
      <img src={mediaUrl(wildcard.id, "cover", "wide")} alt="" />
    </div>
    <div class="body">
      <p class="eyebrow">{t("remote.launch.eyebrow", { host: wildcard.host })}</p>
      <h2>{wildcard.name}</h2>
      <ol>
        <li class={state(0, "connecting")}>
          <span class="mark"></span>{t("remote.launch.connecting", { host: wildcard.host })}
        </li>
        {#if wildcard.state.step === "waking" || current > order.indexOf("waking")}
          <li class={state(1, "waking")}>
            <span class="mark"></span>{t("remote.launch.waking", { host: wildcard.host })}
          </li>
        {/if}
        <li class={state(2, "starting")}>
          <span class="mark"></span>{t("remote.launch.starting", { name: wildcard.name })}
        </li>
        <li class={state(3, "streaming")}>
          <span class="mark"></span>{t("remote.launch.streaming")}
        </li>
      </ol>
      <button class="fx btn cancel" tabindex="-1" onclick={() => ui.cancelRemote()}>
        {t("common.cancel")}
      </button>
    </div>
  </div>
{/if}

<style>
  .remote-launch {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 2rem;
    background: rgba(6, 8, 12, 0.86);
    backdrop-filter: blur(8px);
    padding: 2rem;
  }
  .art {
    width: min(46vw, 42rem);
    aspect-ratio: 16 / 9;
    border-radius: 0.9rem;
    overflow: hidden;
    background: #111;
    box-shadow: 0 1.5rem 4rem rgba(0, 0, 0, 0.6);
  }
  .art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .body {
    max-width: 26rem;
  }
  .eyebrow {
    text-transform: uppercase;
    letter-spacing: 0.12em;
    font-size: 0.78rem;
    opacity: 0.7;
    margin: 0 0 0.4rem;
  }
  h2 {
    margin: 0 0 1.4rem;
    font-size: 2rem;
  }
  ol {
    list-style: none;
    margin: 0 0 1.6rem;
    padding: 0;
    display: grid;
    gap: 0.7rem;
    font-size: 1.05rem;
  }
  li {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    opacity: 0.45;
  }
  li.now,
  li.done {
    opacity: 1;
  }
  .mark {
    width: 1rem;
    height: 1rem;
    border-radius: 999px;
    border: 2px solid currentColor;
    flex: none;
  }
  li.done .mark {
    background: currentColor;
  }
  li.now .mark {
    border-right-color: transparent;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .cancel {
    background: rgba(255, 255, 255, 0.12);
  }
</style>
