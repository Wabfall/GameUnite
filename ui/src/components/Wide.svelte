<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import { HEART } from "../lib/icons";
  import { t } from "../lib/i18n";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { g, sub }: { g: GameSummary; sub?: string } = $props();
  const a = $derived(art(g, "wide"));
  let loaded = $state(false);
  let failed = $state(false);
  let logoLoaded = $state(false);
  let logoFailed = $state(false);
</script>

<button
  class="fx tile wide"
  class:fav={ui.isFav(g)}
  class:hid={g.hidden}
  class:uninstalled={g.installed === false}
  data-g={g.id}
  data-name={g.name}
  data-video={has(g, "video") ? "1" : undefined}
  aria-label={g.name}
  tabindex="-1"
  onclick={() => ui.open({ kind: "game", id: g.id })}
>
  <div class="clip">
    {#if a && !failed}
      <img class="art" class:soft={a.soft} class:ld={loaded} src={a.url} alt="" loading="lazy"
        onload={() => (loaded = true)} onerror={() => (failed = true)} />
    {/if}
    <div class="shade"></div>
  </div>
  {#if has(g, "marquee") && !logoFailed}
    <img class="tlogo" class:ld={logoLoaded} src={mediaUrl(g.id, "marquee", "wide")} alt="" loading="lazy"
      onload={() => (logoLoaded = true)} onerror={() => (logoFailed = true)} />
  {:else}
    <div class="tname">{g.name}</div>
  {/if}
  <span class="heart"><svg viewBox="0 0 24 24"><path d={HEART} /></svg></span>
  {#if g.installed === false}<span class="not-installed">{t("store.notInstalled")}</span>{/if}
  <div class="glare"></div>
  <div class="cap">{sub || `${g.name} · ${g.systemName}`}</div>
</button>
