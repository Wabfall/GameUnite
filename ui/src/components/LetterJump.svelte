<script lang="ts">
  import { t } from "../lib/i18n";
  import { letterAt, rulerLetters, type Mark } from "../lib/letters";
  import { ui } from "../lib/ui.svelte";

  let {
    marks,
    current,
    big,
    pick,
  }: {
    marks: Mark[];
    current: string | null;
    big: string | null;
    /** A finger is on this letter: the list goes there. */
    pick: (m: Mark) => void;
  } = $props();

  /** On a phone or a tablet the whole alphabet, the letters without a game dimmed: each keeps its place. */
  const letters = $derived(ui.paged ? rulerLetters(marks) : marks.map((m) => m.letter));
  const known = $derived(new Set(marks.map((m) => m.letter)));
  /** The letter under the finger, and how high the finger is. */
  let held = $state<{ letter: string; y: number } | null>(null);

  function slide(e: PointerEvent) {
    if (!ui.touchOnly && e.pointerType === "mouse") return;
    const box = e.currentTarget as HTMLElement;
    const { top, height } = box.getBoundingClientRect();
    const mark = letterAt(marks, letters, (e.clientY - top) / height);
    if (!mark) return;
    const y = Math.max(56, Math.min(innerHeight - 56, e.clientY));
    if (held?.letter !== mark.letter) pick(mark);
    held = { letter: mark.letter, y };
  }

  function start(e: PointerEvent) {
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    slide(e);
  }
</script>

{#if marks.length > 1}
  <!-- By touch only (touch.css): a pad jumps with its triggers, a keyboard with Page Up and Down. -->
  <div
    class="ruler"
    role="slider"
    tabindex="-1"
    aria-label={t("menu.letter")}
    aria-valuenow={Math.max(0, letters.indexOf(current ?? ""))}
    aria-valuemin="0"
    aria-valuemax={letters.length - 1}
    aria-valuetext={current ?? ""}
    onpointerdown={start}
    onpointermove={(e) => held && slide(e)}
    onpointerup={() => (held = null)}
    onpointercancel={() => (held = null)}
  >
    {#each letters as l (l)}<span class:on={l === (held?.letter ?? current)} class:none={!known.has(l)}>
        {l}
      </span>{/each}
  </div>
{/if}
{#if held}
  <div class="bigletter held" style:top="{held.y}px" aria-hidden="true">{held.letter}</div>
{:else if big}
  {#key big}<div class="bigletter" aria-live="polite">{big}</div>{/key}
{/if}
