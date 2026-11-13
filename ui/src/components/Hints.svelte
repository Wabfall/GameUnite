<script lang="ts">
  import { glyph } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { ui } from "../lib/ui.svelte";

  const items = $derived.by(() => {
    const g = (a: Parameters<typeof glyph>[1]) => glyph(ui.glyphs, a);
    const top = ui.top;
    if (!ui.modal && top?.kind === "edit") {
      const out: [string, string][] = [
        [g("accept"), t("hint.edit")],
        [g("sound"), t("hint.reset")],
        [g("back"), t("hint.close")],
      ];
      return out;
    }
    if (!ui.modal && top?.kind === "manual") {
      const out: [string, string][] = [
        [g("tabs"), t("hint.page")],
        [g("letters"), t("hint.zoom")],
        [g("accept"), t("hint.fit")],
        [g("back"), t("hint.close")],
      ];
      return out;
    }
    if (!ui.modal && top?.kind === "scraper") {
      const out: [string, string][] = [
        [g("accept"), t("hint.choose")],
        [g("back"), t("hint.scraper_back")],
      ];
      return out;
    }
    const out: [string, string][] = [
      [g("accept"), t(ui.focus.key ? "hint.type" : "hint.open")],
      [g("back"), t("hint.back")],
    ];
    const onGamePage = ui.top?.kind === "game";
    if (ui.mode === "full" && (ui.focus.game !== undefined || onGamePage))
      out.push([g("favorite"), t("hint.favorite")]);
    if (ui.focus.hasVideo || onGamePage) out.push([g("sound"), t(ui.sound ? "hint.sound.off" : "hint.sound.on")]);
    if (!ui.modal) {
      out.push([g("menu"), t("hint.menu")]);
      if (ui.letters) out.push([g("letters"), t("hint.letters")]);
      out.push([g("select"), t("hint.surprise")]);
    }
    if (!ui.pages.length) out.push([g("tabs"), t("hint.tabs")]);
    if (ui.top?.kind === "settings") out.push([g("tabs"), t("hint.sections")]);
    for (const [a, label] of ui.extraHints) out.push([g(a), label]);
    return out;
  });
</script>

<div class="bottom-shade"></div>
<div class="pad">{ui.pad ? t("pad.connected", { name: ui.pad.name }) : t("pad.keyboard")}</div>
<div class="hints">
  {#each items as [key, label] (label)}
    <span><b>{key}</b>{label}</span>
  {/each}
</div>
