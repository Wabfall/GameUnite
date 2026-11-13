<script lang="ts">
  import type { GameSummary } from "../lib/bindings/GameSummary";
  import type { RemoteRef } from "../lib/bindings/RemoteRef";
  import { hostDownload, statusLine } from "../lib/downloads";
  import { lang, t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";
  import DownloadRing from "./DownloadRing.svelte";

  let { g, remote, hostName }: { g: GameSummary; remote: RemoteRef; hostName: string } = $props();

  const dl = $derived(hostDownload(g, ui.hostDownloads));
  const fraction = $derived(
    dl?.state.kind === "running" && dl.progress.total ? dl.progress.done / dl.progress.total : null,
  );
</script>

{#if dl}
  <div class="install-panel downloading" data-download={dl.key}>
    <div class="ip-head">
      <DownloadRing fraction={fraction} size={40} label={dl.name} showPercent />
      <span>{statusLine(dl, lang())}</span>
    </div>
    {#if dl.backend === "steam" && dl.state.kind === "waitingForClient"}
      <span class="ip-target">{t("download.confirm_on_host", { host: hostName })}</span>
    {/if}
  </div>
{:else}
  <button
    class="fx btn"
    data-act="remote-install"
    tabindex="-1"
    onclick={() => ui.installOnHost(remote.host, remote.game, hostName)}
  >
    {t("download.install_on_host", { host: hostName })}
  </button>
{/if}
