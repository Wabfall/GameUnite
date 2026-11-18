<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import type { Nav } from "../lib/bindings/Nav";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  // Settings › About › Third-party licenses: the license texts built into the core, read with the
  // pad (up / down scroll, the shoulder buttons a screen at a time, B closes).
  let { active }: { active: boolean } = $props();
  let scroller = $state<HTMLElement>();
  let text = $state<string | null>(null);
  let failed = $state(false);

  onMount(() => {
    api
      .thirdPartyLicenses()
      .then((s) => (text = s))
      .catch(() => (failed = true));
  });

  function onNav(n: Nav): boolean {
    const el = scroller;
    if (!el) return n !== "back";
    const by = (screens: number) => el.scrollBy({ top: screens * el.clientHeight, behavior: "smooth" });
    switch (n) {
      case "up":
        by(-0.15);
        return true;
      case "down":
        by(0.15);
        return true;
      case "tab_prev":
      case "page_prev":
        by(-0.9);
        return true;
      case "tab_next":
      case "page_next":
        by(0.9);
        return true;
      case "left":
      case "right":
      case "accept":
        return true;
      default:
        return false;
    }
  }

  $effect(() => {
    if (!active) return;
    ui.navHook = onNav;
    return () => {
      if (ui.navHook === onNav) ui.navHook = null;
    };
  });
</script>

<div class="scroller licenses-scroll" bind:this={scroller}>
  <div class="inner settings licenses">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.about")}</div>
      <h1>{t("set.licenses")}</h1>
    </div>
    {#if text !== null}
      <pre class="licenses-text">{text}</pre>
    {:else}
      <p class="line-faint">{failed ? t("licenses.failed") : t("licenses.loading")}</p>
    {/if}
  </div>
</div>
