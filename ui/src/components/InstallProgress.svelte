<script lang="ts">
  import { onMount } from "svelte";
  import { api, events } from "../lib/api";
  import type { InstallProgress } from "../lib/bindings/InstallProgress";
  import { t } from "../lib/i18n";

  let progress = $state<InstallProgress | null>(null);

  onMount(() => {
    void api.installProgress().then((p) => (progress = p));
    const off = events.installProgress((p) => (progress = p));
    return () => void off.then((f) => f());
  });

  const name = $derived(
    progress?.job ? (progress.job.kind === "core" ? progress.job.core : progress.job.id) : "",
  );
  const percent = $derived(Math.round((progress?.fraction ?? 0) * 100));
</script>

{#if progress?.job}
  <span class="scrape-dot" title={t("emu.progress", { name, percent })}>
    ⟳ {t("emu.progress", { name, percent })}{#if progress.queued}<span> +{progress.queued}</span>{/if}
  </span>
{/if}
