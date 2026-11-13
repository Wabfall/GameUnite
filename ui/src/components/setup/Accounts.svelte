<script lang="ts">
  import { t } from "../../lib/i18n";

  let { info }: { info: any; answers?: any } = $props();
  const found = $derived(info ?? {});
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.accounts.optional")}</p>
    <p class="note">ScreenScraper · {found.scraper ?? t("setup.accounts.none")}</p>
    <p class="note">RetroAchievements · {found.cheevos ?? t("setup.accounts.none")}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      <div class="set-item info">
        <span>{t("setup.accounts.later")}</span>
        <small class="note">{t("setup.accounts.settings")}</small>
      </div>
    </div>
  </div>
</div>
