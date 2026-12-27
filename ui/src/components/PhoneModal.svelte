<script lang="ts">
  import { onMount } from "svelte";
  import { api, events } from "../lib/api";
  import { t } from "../lib/i18n";
  import { doneText } from "../lib/phonelogin";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "phone" }> } = $props();

  onMount(() => {
    // The phone's answer was accepted: the dialog closes and says so.
    const unlisten = events.phoneFormDone(async (d) => {
      if (d.kind !== m.form) return;
      await ui.closeModal();
      ui.settingsVersion++;
      ui.notify(doneText(m.form, d.games));
      m.done?.();
    });
    return () => {
      void unlisten.then((f) => f());
      // Closed by B, by a tap beside it or after the answer: the page stops listening.
      void api.phoneFormStop();
    };
  });

  async function typeHere() {
    await ui.closeModal();
    await m.typeHere();
  }
</script>

<div class="panel phone-modal" role="dialog" aria-modal="true" aria-label={m.title}>
  <h2>{m.title}</h2>
  <div class="phone-body">
    <!-- The SVG comes from the core (qrcode crate), built from our own URL. -->
    <!-- eslint-disable-next-line svelte/no-at-html-tags -->
    <div class="qr">{@html m.info.qrSvg}</div>
    <div class="phone-text">
      <p>{t("phone.scan")}</p>
      <p class="note">{t("phone.same_network")}</p>
      <p class="url">{m.info.url}</p>
      <p class="waiting">{t("phone.waiting")}</p>
    </div>
  </div>
  <div class="actions">
    <button class="fx btn" data-act="type-here" tabindex="-1" onclick={() => void typeHere()}>
      {t("phone.type_here")}
    </button>
    <button class="fx btn" data-act="close" tabindex="-1" onclick={() => ui.closeModal()}>{t("common.close")}</button>
  </div>
</div>

<style>
  .phone-body {
    display: flex;
    gap: 28px;
    align-items: center;
    flex-wrap: wrap;
  }
  .qr {
    flex: none;
    width: min(260px, 60vw);
    border-radius: 16px;
    overflow: hidden;
    background: #fff;
    line-height: 0;
  }
  .qr :global(svg) {
    width: 100%;
    height: auto;
  }
  .phone-text {
    flex: 1 1 240px;
    min-width: 0;
  }
  .phone-text p {
    margin: 0 0 12px;
  }
  .url {
    font-size: calc(13px * var(--fs));
    color: var(--fg-faint);
    word-break: break-all;
  }
  .waiting {
    color: var(--fg-dim);
    animation: pulse 1.6s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.45;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .waiting {
      animation: none;
    }
  }
</style>
