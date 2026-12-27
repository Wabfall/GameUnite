<script lang="ts">
  import { onMount } from "svelte";
  import { api, events } from "../lib/api";
  import { t } from "../lib/i18n";
  import { FIXED, keyName } from "../lib/keymap";
  import { ui, type Modal } from "../lib/ui.svelte";

  let { m }: { m: Extract<Modal, { kind: "capture" }> } = $props();
  let left = $state(8);
  let finished = false;

  /** Closes the dialog, then hands the button (or key) over; null: cancelled. */
  async function finish(v: string | null) {
    if (finished) return;
    finished = true;
    await ui.closeModal();
    if (v) await m.done(v);
  }

  onMount(() => {
    const timer = setInterval(() => {
      left -= 1;
      if (left <= 0) void finish(null);
    }, 1000);
    let unlisten: Promise<() => void> | null = null;
    if (m.target === "pad") {
      void api.inputCapture(true);
      unlisten = events.padButton((p) => void finish(p.btn));
    } else {
      ui.captureKey = (e) => {
        if (e.key === "Escape") void finish(null);
        else if (!FIXED[e.key] && !["Shift", "Control", "Alt", "Meta"].includes(e.key)) void finish(keyName(e));
      };
    }
    return () => {
      clearInterval(timer);
      if (m.target === "pad") void api.inputCapture(false);
      unlisten?.then((f) => f());
      ui.captureKey = null;
    };
  });
</script>

<div class="panel capture-modal" role="dialog" aria-modal="true" aria-label={m.title}>
  <h2>{m.title}</h2>
  <p>{t(m.target === "pad" ? "capture.pad.help" : "capture.key.help", { n: left })}</p>
  <div class="actions">
    <button class="fx chipb" tabindex="-1" onclick={() => finish(null)}>{t("common.cancel")}</button>
  </div>
</div>
