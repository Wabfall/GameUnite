<script lang="ts">
  import { onMount } from "svelte";
  import { glyph } from "../lib/glyphs";
  import { locale, t } from "../lib/i18n";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  const s = $derived(ui.saver!);
  const g = $derived(s.games[s.i % s.games.length]);
  let clock = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  function next(delay = 0) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (ui.saver) ui.saver = { ...ui.saver, i: ui.saver.i + 1 };
    }, delay);
  }

  // A video plays to its end (45 s at most), an illustration stays 8 s.
  $effect(() => {
    void g;
    next(s.video ? 45_000 : 8_000);
    return () => clearTimeout(timer);
  });

  onMount(() => {
    const tick = () => (clock = new Date().toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }));
    tick();
    const id = setInterval(tick, 15_000);
    return () => clearInterval(id);
  });
</script>

<div class="saver" aria-hidden="true">
  {#key g.id}
    {#if s.video}
      <video
        class="saver-media"
        src={mediaUrl(g.id, "video")}
        autoplay
        muted
        playsinline
        onended={() => next()}
        onerror={() => next(1000)}
      ></video>
    {:else}
      <img class="saver-media kb" src={mediaUrl(g.id, "art", "backdrop")} alt="" onerror={() => next(1000)} />
    {/if}
  {/key}
  <div class="saver-shade"></div>
  <div class="saver-info">
    <div class="saver-name">{g.name}</div>
    <div class="meta">
      <span class="chip">{g.systemName}</span>
      {#if g.year}<span class="dot">{g.year}</span>{/if}
      {#if g.genre}<span class="dot">{g.genre}</span>{/if}
    </div>
  </div>
  <div class="saver-clock">{clock}</div>
  <!-- A tap only wakes the screen: the button is a gamepad's. -->
  {#if !ui.touchOnly}<div class="saver-hint"><b>{glyph(ui.glyphs, "accept")}</b>{t("saver.play")}</div>{/if}
</div>
