<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import DownloadRing from "./DownloadRing.svelte";
  import MoonlightBadge from "./MoonlightBadge.svelte";
  import { hostDownload, hostDownloadPlace, queued, tileState } from "../lib/downloads";
  import { HEART } from "../lib/icons";
  import { gameLabel } from "../lib/a11y";
  import { t } from "../lib/i18n";
  import { art, has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { g, sub }: { g: GameSummary; sub?: string } = $props();
  const a = $derived(art(g, "wide"));
  const remoteDl = $derived(hostDownload(g, ui.hostDownloads));
  const dl = $derived(queued(ui.downloads, g.key) ?? remoteDl);
  const tile = $derived(tileState(g, dl));
  const fraction = $derived(
    dl?.state.kind === "running" && dl.progress.total ? dl.progress.done / dl.progress.total : null,
  );
  const localIndex = $derived(ui.downloads.items.findIndex((d) => d.key === g.key));
  const place = $derived(localIndex >= 0 ? localIndex + 1 : hostDownloadPlace(g, ui.hostDownloads));
  let loaded = $state(false);
  let failed = $state(false);
  /** What the tile shows over its picture, in words. */
  const said = $derived(
    tile === "downloading"
      ? t("download.title")
      : tile === "queued"
        ? t("download.in_queue", { n: place })
        : tile === "failed"
          ? t("download.failed")
          : g.installed === false
            ? t("store.notInstalled")
            : g.updateAvailable
              ? t("download.update")
              : undefined,
  );
  let logoLoaded = $state(false);
  let logoFailed = $state(false);
</script>

<button
  class="fx tile wide"
  class:fav={ui.isFav(g)}
  class:hid={g.hidden}
  class:uninstalled={g.installed === false}
  class:downloading={tile === "downloading"}
  class:queued={tile === "queued"}
  class:dlfailed={tile === "failed"}
  data-g={g.id}
  data-name={g.name}
  data-video={has(g, "video") ? "1" : undefined}
  aria-label={gameLabel(g, ui.isFav(g), [said, sub].filter(Boolean).join(", "))}
  tabindex="-1"
  onclick={() => ui.open({ kind: "game", id: g.id })}
>
  <div class="clip">
    {#if a && !failed}
      <img
        class="art"
        class:soft={a.soft}
        class:ld={loaded}
        src={a.url}
        alt=""
        loading="lazy"
        onload={() => (loaded = true)}
        onerror={() => (failed = true)}
      />
    {/if}
    <div class="shade"></div>
  </div>
  {#if has(g, "marquee") && !logoFailed}
    <img
      class="tlogo"
      class:ld={logoLoaded}
      src={mediaUrl(g.id, "marquee", "wide")}
      alt=""
      loading="lazy"
      onload={() => (logoLoaded = true)}
      onerror={() => (logoFailed = true)}
    />
  {:else}
    <div class="tname">{g.name}</div>
  {/if}
  <span class="heart"><svg viewBox="0 0 24 24" aria-hidden="true"><path d={HEART} /></svg></span>
  {#if g.remoteHost || g.remoteAltHost}<MoonlightBadge small={!!g.remoteAltHost} />{/if}
  {#if tile === "downloading"}
    <div class="dl-veil"></div>
    <span class="dl-ring"><DownloadRing {fraction} size={54} label={t("download.title")} showPercent /></span>
  {:else if tile === "queued"}
    <span class="dl-queue">{t("download.in_queue", { n: place })}</span>
  {:else if tile === "failed"}
    <span class="dl-failed">{t("download.failed")}</span>
  {:else if g.installed === false}
    <span class="not-installed">{t("store.notInstalled")}</span>
  {/if}
  {#if g.updateAvailable && tile === "installed"}
    <span class="dl-update">{t("download.update")}</span>
  {/if}
  <div class="glare"></div>
  <div class="cap">{sub || `${g.name} · ${g.systemName}`}</div>
</button>
