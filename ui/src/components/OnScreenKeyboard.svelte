<script lang="ts">
  import { t } from "../lib/i18n";

  let {
    value,
    onchange,
    max = 40,
    shift = false,
    ok,
  }: { value: string; onchange: (v: string) => void; max?: number; shift?: boolean; ok?: () => void } = $props();

  const KEYS = [..."abcdefghijklmnopqrstuvwxyz0123456789"];
  let upper = $state(false);

  function type(k: string) {
    if (k === "⌫") onchange(value.slice(0, -1));
    else if (k === "clear") onchange("");
    else if (k === "shift") upper = !upper;
    else {
      onchange((value + (upper ? k.toUpperCase() : k)).slice(0, max));
      upper = false;
    }
  }

  const label = (k: string) => (shift && !upper ? k : k.toUpperCase());
</script>

<div class="kbd">
  {#each KEYS as k (k)}
    <button class="fx key" data-key={k} tabindex="-1" onclick={() => type(k)}>{label(k)}</button>
  {/each}
  <button class="fx key w4" data-key=" " tabindex="-1" onclick={() => type(" ")}>{t("search.space")}</button>
  <button class="fx key w3" data-key="⌫" tabindex="-1" onclick={() => type("⌫")}>{t("search.delete")}</button>
  <button class="fx key w3" data-key="clear" tabindex="-1" onclick={() => type("clear")}>{t("search.clear")}</button>
  {#if shift}
    <button
      class="fx key w3"
      class:on={upper}
      aria-pressed={upper}
      data-key="shift"
      tabindex="-1"
      onclick={() => type("shift")}
    >
      ⇧ {t("kbd.shift")}
    </button>
  {/if}
  {#if ok}
    <button class="fx key w3 ok" tabindex="-1" onclick={ok}>{t("kbd.ok")}</button>
  {/if}
</div>
