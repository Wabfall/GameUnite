<script lang="ts">
  import { glyph, type Action } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { navForAction, touchHints } from "../lib/touch";
  import { ui } from "../lib/ui.svelte";

  const items = $derived.by(() => {
    const all = allItems();
    if (!ui.touchOnly) return all;
    return touchHints(all, {
      setup: !ui.modal && ui.top?.kind === "setup",
      special: !ui.modal && ["edit", "manual", "licenses", "scraper"].includes(ui.top?.kind ?? ""),
      own: ui.extraHints.map(([a]) => a),
    });
  });

  function allItems(): [Action, string][] {
    const g = (a: Action): Action => a;
    const top = ui.top;
    // The setup has its own commands only: Options or Surprise me make no sense there.
    if (!ui.modal && top?.kind === "setup" && ui.extraHints.length) {
      // By touch, the setup's own Back, Skip and Continue buttons are on screen already.
      const own = ui.touchOnly ? [] : ui.extraHints;
      return own.map(([a, label]): [Action, string] => [g(a), label]);
    }
    if (!ui.modal && top?.kind === "edit") {
      const out: [Action, string][] = [
        [g("accept"), t("hint.edit")],
        ...(ui.touchOnly && !ui.canReset ? [] : [[g("sound"), t("hint.reset")] as [Action, string]]),
        [g("back"), t("hint.close")],
      ];
      return out;
    }
    if (!ui.modal && top?.kind === "manual") {
      const out: [Action, string][] = [
        [g("tabs"), t("hint.page")],
        [g("letters"), t("hint.zoom")],
        [g("accept"), t("hint.fit")],
        [g("back"), t("hint.close")],
      ];
      return out;
    }
    if (!ui.modal && top?.kind === "licenses") {
      const out: [Action, string][] = [
        [g("tabs"), t("hint.page")],
        [g("back"), t("hint.close")],
      ];
      return out;
    }
    if (!ui.modal && top?.kind === "scraper") {
      const out: [Action, string][] = [
        [g("accept"), t("hint.choose")],
        [g("back"), t("hint.scraper_back")],
      ];
      return out;
    }
    const out: [Action, string][] = [
      [g("accept"), t(ui.focus.key ? "hint.type" : "hint.open")],
      [g("back"), t("hint.back")],
    ];
    if (ui.pad && (ui.focus.key || ui.modal?.kind === "text")) out.push([g("sound"), t("search.delete")]);
    const onGamePage = ui.top?.kind === "game";
    if (ui.mode === "full" && (ui.focus.game !== undefined || onGamePage))
      out.push([g("favorite"), t("hint.favorite")]);
    if (ui.focus.hasVideo || onGamePage) out.push([g("sound"), t(ui.sound ? "hint.sound.off" : "hint.sound.on")]);
    if (!ui.modal) {
      out.push([g("menu"), t("hint.menu")]);
      // Surprise me keeps its button (Select) and its menu entry, but leaves the bar: at most
      // five or six hints stay readable from the couch (UX audit 2026-11-17).
      if (ui.letters) out.push([g("letters"), t("hint.letters")]);
    }
    if (!ui.pages.length) out.push([g("tabs"), t("hint.tabs")]);
    if (ui.top?.kind === "settings") out.push([g("tabs"), t("hint.sections")]);
    // A screen's own hints replace the generic ones on the same button (Do it, not Open).
    const own = new Set(ui.extraHints.map(([a]) => a));
    return [...out.filter(([a]) => !own.has(a)), ...ui.extraHints.map(([a, label]): [Action, string] => [g(a), label])];
  }
</script>

{#if !ui.touchOnly || items.length}<div class="bottom-shade"></div>{/if}
{#if !ui.touchOnly}
  <div class="pad">{ui.pad ? t("pad.connected", { name: ui.pad.name }) : t("pad.keyboard")}</div>
{/if}
<!-- Each hint is also a button: a tap sends the same command as the gamepad (phones, tablets). -->
<div class="hints" class:touch={ui.touchOnly}>
  {#each items as [action, label] (label)}
    <button
      type="button"
      class="hint"
      data-hint={action}
      tabindex="-1"
      onclick={() => ui.sendNav?.(navForAction(action))}
    >
      {#if !ui.touchOnly}<b>{glyph(ui.glyphs, action)}</b>{/if}{label}
    </button>
  {/each}
</div>
