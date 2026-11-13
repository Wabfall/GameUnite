<script lang="ts">
  import { api } from "../../lib/api";
  import type { Player } from "../../lib/bindings/Player";
  import { t } from "../../lib/i18n";
  import { ui } from "../../lib/ui.svelte";
  import PlayersList from "../PlayersList.svelte";

  let { info }: { info: any; answers?: any } = $props();
  // Writable derived: follows `info`, overwritten when player one changes.
  let players = $derived(((info ?? {}).players ?? []) as Player[]);

  async function makeFirst(p: Player) {
    try {
      players = await api.setPlayerOne(`${p.pad.guidRaw}|${p.pad.name}`);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }
</script>

<div class="setup-step">
  <div class="setup-found">
    <p>{t("setup.players.found", { n: players.length })}</p>
  </div>
  <div class="set-panel wide">
    <div class="set-items">
      {#if players.length}
        <PlayersList {players} makeFirst={makeFirst} />
      {:else}
        <p class="note">{t("players.none")}</p>
      {/if}
    </div>
  </div>
</div>
