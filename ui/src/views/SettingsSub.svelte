<script lang="ts">
  import { t } from "../lib/i18n";
  import { actions } from "../lib/settings/actions";
  import { subItems } from "../lib/settings/sections";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  let { sub, title }: { sub: string; title: string } = $props();
  const items = $derived(ui.settings ? subItems(sub, ui.settings, ui.inputMap, actions) : []);
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.controls")}</div>
      <h1>{title}</h1>
      <p class="note">{t(sub === "keyboard" ? "set.keyboard.help" : "set.pad.help")}</p>
    </div>
    <div class="set-panel wide"><SettingItems {items} /></div>
  </div>
</div>
