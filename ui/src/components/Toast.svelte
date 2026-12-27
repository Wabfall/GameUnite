<script lang="ts">
  import { ui } from "../lib/ui.svelte";

  let on = $state(false);
  let hide: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!ui.toast) return;
    void ui.toast.n;
    on = true;
    clearTimeout(hide);
    hide = setTimeout(() => (on = false), 2600);
  });

  function act() {
    const a = ui.toast?.action;
    on = false;
    a?.run();
  }
</script>

<div class="toast" class:on role="status">
  {#if ui.toast}
    <span>{ui.toast.text}</span>
    {#if ui.toast.action}
      <button class="fx toast-action" tabindex="-1" onclick={act}>{ui.toast.action.label}</button>
    {/if}
  {/if}
</div>
