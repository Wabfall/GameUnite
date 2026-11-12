<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { Btn } from "../lib/bindings/Btn";
  import type { PadBtn } from "../lib/bindings/PadBtn";
  import type { PadKind } from "../lib/bindings/PadKind";
  import type { PadType } from "../lib/bindings/PadType";
  import type { Player } from "../lib/bindings/Player";
  import { buttonLabel } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { memoLines } from "../lib/players";
  import { ui } from "../lib/ui.svelte";

  let players = $state<Player[]>([]);
  let failed = $state(false);

  const BADGES: Record<PadType, string> = {
    xbox: "Xbox",
    ps4: "PS4",
    ps5: "PS5",
    switch_pro: "Switch",
    other: "Pad",
  };

  const kindOf = (k: PadType): PadKind =>
    k === "xbox" ? "xbox" : k === "ps4" || k === "ps5" ? "playstation" : k === "switch_pro" ? "nintendo" : "generic";

  const labels = $derived.by<PadKind>(() => {
    const style = ui.settings?.input.glyphs ?? "auto";
    return style === "auto" ? kindOf(players[0]?.pad.kind ?? "other") : style;
  });

  const memo = $derived(
    ui.settings
      ? memoLines(ui.settings.input.gameHotkeys, (b: PadBtn) => buttonLabel(labels, (b === "back" ? "select" : b) as Btn))
      : [],
  );

  async function load() {
    try {
      players = await api.pads();
      failed = false;
    } catch (e) {
      failed = true;
      ui.notify(ui.errorText(e));
    }
    await tick();
    ui.focusFirstIfNone();
  }

  async function makeFirst(p: Player) {
    try {
      players = await api.setPlayerOne(`${p.pad.guidRaw}|${p.pad.name}`);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
    await tick();
    ui.focusFirstIfNone();
  }

  onMount(() => {
    void load();
  });
</script>

<div class="scroller">
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.controls")}</div>
      <h1>{t("players.title")}</h1>
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        {#if failed}
          <div class="empty">
            {t("error.load")}
            <button class="fx chipb" tabindex="-1" onclick={load}>{t("error.retry")}</button>
          </div>
        {:else if players.length}
          {#each players as p (p.n)}
            <button class="fx set-item" data-player={p.n} tabindex="-1" onclick={() => makeFirst(p)}>
              <span>{t("players.player", { n: p.n })} · {p.pad.name}</span>
              <small>
                <span>{BADGES[p.pad.kind]}</span>
                {#if p.pad.sensors}<span class="dot">· {t("players.gyro")}</span>{/if}
                {#if p.n !== 1}<span class="dot">· {t("players.make_first")}</span>{/if}
              </small>
            </button>
          {/each}
        {:else}
          <p class="note">{t("players.none")}</p>
        {/if}
        <div class="set-sep"></div>
        <button class="fx set-item" data-player-action="refresh" tabindex="-1" onclick={load}>
          <span>{t("players.refresh")}</span>
        </button>
      </div>
    </div>
    {#if memo.length}
      <div class="set-panel wide">
        <div class="set-items">
          {#each memo as line (line)}
            <div class="set-item info"><span>{line}</span></div>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>
