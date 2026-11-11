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
</script>

<div class="toast" class:on>
  {#if ui.toast}<span>{ui.toast.text}</span>{/if}
</div>
