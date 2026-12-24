<script lang="ts">
  import { glyph, type Action } from "../lib/glyphs";
  import { t } from "../lib/i18n";
  import { navForAction, touchHints } from "../lib/touch";
  import { ui } from "../lib/ui.svelte";

  const items = $derived.by(() => {
    const all = inDialog() ?? allItems();
    if (ui.phone && ui.padOnly) return inDialog() ?? onPhone(all);
    if (ui.roomy && !ui.touchOnly) return inDialog() ?? fewer(all);
    if (!ui.touchOnly) return all;
    // A phone's manual is read by its gestures: nothing over the page.
    if (ui.phone && !ui.modal && ui.top?.kind === "manual") return [];
    return touchHints(all, {
      setup: !ui.modal && ui.top?.kind === "setup",
      special: !ui.modal && ["edit", "manual", "licenses", "scraper"].includes(ui.top?.kind ?? ""),
      own: ui.extraHints.map(([a]) => a),
    });
  });

  /** A menu and the code have two or one buttons of their own: nothing of the page under them. */
  function inDialog(): [Action, string][] | null {
    if (ui.touchOnly) return null;
    if (ui.modal?.kind === "code") return [["back", t("common.cancel")]];
    if (ui.modal?.kind !== "choice") return null;
    return [
      ["accept", t("hint.choose")],
      ["back", t("hint.close")],
    ];
  }

  /** A phone's bar holds four of them: the ones a player looks for on this screen. */
  function onPhone(all: [Action, string][]): [Action, string][] {
    const top = ui.top?.kind;
    if (!ui.modal && top === "settings") {
      if (ui.focus.adjust)
        return [
          ["adjust", t("hint.adjust")],
          ["back", t("hint.list")],
        ];
      const list = ui.format === "narrow" && !ui.settingsIn;
      return [
        ["accept", t("hint.open")],
        ["back", t("hint.back")],
        ["tabs", t(list ? "hint.group" : "hint.sections")],
      ];
    }
    if (!ui.modal && top === "manual") {
      return [
        ["tabs", t("hint.page")],
        ["accept", t("hint.zoom")],
        ["back", t("hint.close")],
      ];
    }
    return fewer(all);
  }

  /** What a player looks for first. The rest is in the options, and its buttons still work. */
  function fewer(all: [Action, string][]): [Action, string][] {
    const top = ui.top?.kind;
    if (!ui.modal && ["setup", "edit", "manual", "licenses", "scraper"].includes(top ?? "")) return all;
    const own = new Set<Action>(ui.extraHints.map(([a]) => a));
    const drop = new Set<Action>(["letters"]);
    // On a TV the video of what is selected plays: its sound is one press away.
    const heard = ui.roomy && (ui.focus.hasVideo || top === "game");
    if (!ui.focus.key && ui.modal?.kind !== "text" && !heard) drop.add("sound");
    if (!ui.modal && !ui.pages.length) drop.add("back").add("favorite");
    const order: Action[] = ["accept", "favorite", "menu", "sound", "tabs", "back"];
    return all
      .filter(([a]) => own.has(a) || !drop.has(a))
      .map(([a, label]): [Action, string] => [a, a === "accept" && ui.focus.plays ? t("game.play") : label])
      .sort(([a], [b]) => order.indexOf(a) - order.indexOf(b));
  }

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
    if (ui.padOnly && (ui.focus.key || ui.modal?.kind === "text")) out.push([g("sound"), t("search.delete")]);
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
{#if !ui.touchOnly && !ui.roomy}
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
      {#if !ui.touchOnly}{#if ui.paged}{#each glyph(ui.glyphs, action).split(" ") as key, i (i)}<b>
              {key}
            </b>{/each}{:else}<b>{glyph(ui.glyphs, action)}</b>{/if}{/if}{label}
    </button>
  {/each}
</div>
