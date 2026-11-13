<script lang="ts">
  import { untrack } from "svelte";
  import { PreviewPlayer } from "../lib/preview";
  import { ui } from "../lib/ui.svelte";
  import { themeFile, imageLuminance, onImage } from "../lib/theme";

  type Layer = { key: number; url: string; soft: boolean; on: boolean };
  let layers = $state<Layer[]>([]);
  let video = $state<HTMLVideoElement>();
  let videoOn = $state(false);
  let player = $state<PreviewPlayer>();
  let n = 0;
  let wanted = "";
  let timer: ReturnType<typeof setTimeout> | undefined;

  const layer = $derived(ui.theme?.theme.backdrop.layer ?? null);
  const layerVideo = $derived(!!layer && /\.(webm|mp4)$/i.test(layer.file));
  const autoText = $derived(ui.theme?.theme.textOnImage === "auto");

  $effect(() => {
    if (!autoText) document.documentElement.style.removeProperty("--on-image");
  });

  // New background: preload, add on top, fade in, drop the old layers (prototype setBg).
  $effect(() => {
    const b = ui.backdrop;
    if (!b) return;
    const k = `${b.url}|${b.soft}`;
    if (k === wanted) return;
    wanted = k;
    clearTimeout(timer);
    timer = setTimeout(() => {
      const img = new Image();
      img.onload = () => {
        if (wanted !== k) return;
        if (untrack(() => autoText)) {
          const lum = imageLuminance(img);
          if (lum !== null) document.documentElement.style.setProperty("--on-image", onImage(lum));
        }
        const key = ++n;
        layers = [...layers, { key, url: b.url, soft: b.soft, on: false }];
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            layers = layers.map((l) => ({ ...l, on: l.key === key }));
            setTimeout(() => (layers = layers.filter((l) => l.key >= key)), 900);
          }),
        );
      };
      if (untrack(() => autoText)) img.crossOrigin = "anonymous";
      img.src = b.url;
    }, 140);
  });

  $effect(() => {
    if (!video) return;
    const p = new PreviewPlayer(video, (on) => {
      videoOn = on;
      ui.previewPlaying = on;
    });
    player = p;
    return () => p.release();
  });

  $effect(() => {
    const p = ui.preview;
    const blocked = ui.inGame;
    const pl = player;
    if (!pl) return;
    untrack(() => {
      if (!p || blocked) pl.stop();
      else pl.play(p.id, p.delay, ui.audible);
    });
  });

  $effect(() => {
    const s = ui.audible;
    untrack(() => player)?.setSound(s);
  });
</script>

<div class="stage" class:replace={layer?.place === "replace"}>
  {#each layers as l (l.key)}
    <img src={l.url} alt="" class:on={l.on} class:soft={l.soft} />
  {/each}
  <video bind:this={video} class:on={videoOn} muted playsinline preload="auto"></video>
  {#if layer && !layerVideo}
    <img class="layer" src={themeFile(layer.file)} alt="" style:opacity={layer.opacity} />
  {:else if layer && !ui.theme?.reducedMotion}
    <video class="layer" src={themeFile(layer.file)} style:opacity={layer.opacity} autoplay loop muted playsinline></video>
  {/if}
  <div class="lift"></div>
</div>
