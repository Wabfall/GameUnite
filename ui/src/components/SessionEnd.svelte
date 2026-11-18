<script lang="ts">
  import { sessionLines } from "../lib/launch";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let on = $state(false);
  let coverOk = $state(true);
  let hide: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    if (!ui.ended) return;
    coverOk = true;
    on = true;
    clearTimeout(hide);
    hide = setTimeout(() => (on = false), 6000);
  });

  const lines = $derived(ui.ended ? sessionLines(ui.ended) : ["", ""]);
</script>

<div class="session-end" class:on aria-live="polite">
  {#if ui.ended}
    {#if coverOk}
      <img src={mediaUrl(ui.ended.id, "cover", "poster")} alt="" onerror={() => (coverOk = false)} />
    {/if}
    <div>
      <b>{lines[0]}</b>{#if lines[1]}<span>{lines[1]}</span>{/if}
    </div>
  {/if}
</div>
