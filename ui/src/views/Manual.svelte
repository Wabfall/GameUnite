<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { PDFDocumentProxy, RenderTask } from "pdfjs-dist";
  import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
  import type { Nav } from "../lib/bindings/Nav";
  import { takesFocus } from "../lib/a11y";
  import { t } from "../lib/i18n";
  import { CLOSER, keepUnder, ManualNav, swipe } from "../lib/manual";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  /** The PDF reader, a third of the interface's code: read when a manual opens. */
  async function openPdf(url: string): Promise<PDFDocumentProxy> {
    const pdfjs = await import("pdfjs-dist");
    pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
    return pdfjs.getDocument({ url, isEvalSupported: false }).promise;
  }

  let { id, active }: { id: number; active: boolean } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let scroller = $state<HTMLElement>();
  let failed = $state(false);
  /** Bumped when the page, fit or zoom changes: the page is drawn again. */
  let rev = $state(0);
  let nav: ManualNav | null = null;
  let doc: PDFDocumentProxy | null = null;
  const phone = () => (ui.format === "narrow" ? "upright" : ui.format === "pocket" ? "sideways" : null);
  let task: RenderTask | null = null;

  onMount(() => {
    let dead = false;
    openPdf(mediaUrl(id, "manual"))
      .then((d) => {
        if (dead) {
          void d.destroy();
          return;
        }
        doc = d;
        nav = new ManualNav(d.numPages);
        nav.phone = phone();
        rev++;
      })
      .catch(() => (failed = true));
    const onResize = () => {
      if (nav) nav.phone = phone();
      rev++;
    };
    window.addEventListener("resize", onResize);
    return () => {
      dead = true;
      window.removeEventListener("resize", onResize);
      task?.cancel();
      void doc?.destroy();
    };
  });

  /** `at`: the point that stays in place (a pinch, a double tap), from the view's corner. */
  async function render(at?: { x: number; y: number }) {
    if (!doc || !nav || !canvas || !scroller) return;
    task?.cancel();
    const before = canvas.clientWidth;
    const page = await doc.getPage(nav.page);
    const base = page.getViewport({ scale: 1 });
    const vp = page.getViewport({
      scale: nav.scale(base.width, base.height, scroller.clientWidth, scroller.clientHeight),
    });
    // Sharp on a phone's screen, within what a WebView can hold when zoomed in.
    const dpr = Math.min(window.devicePixelRatio || 1, Math.sqrt(16e6 / (vp.width * vp.height)));
    canvas.width = Math.floor(vp.width * dpr);
    canvas.height = Math.floor(vp.height * dpr);
    canvas.style.width = `${Math.floor(vp.width)}px`;
    canvas.style.height = `${Math.floor(vp.height)}px`;
    canvas.style.transform = "";
    if (at && before) {
      const ratio = vp.width / before;
      scroller.scrollTo(keepUnder(scroller.scrollLeft, at.x, ratio), keepUnder(scroller.scrollTop, at.y, ratio));
    }
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    task = page.render({ canvasContext: ctx, viewport: vp, transform: dpr === 1 ? undefined : [dpr, 0, 0, dpr, 0, 0] });
    try {
      await task.promise;
    } catch {
      // Cancelled by a newer page.
    }
  }

  $effect(() => {
    void rev;
    untrack(() => void render());
  });

  const label = $derived.by(() => {
    void rev;
    if (failed) return t("manual.failed");
    return nav ? t("manual.page", { page: nav.page, pages: nav.pages }) : t("manual.loading");
  });

  function turn(step: number) {
    if (!nav?.go(step)) return;
    scroller?.scrollTo(0, 0);
    rev++;
  }

  // Fingers: across = another page, two fingers or two taps = closer; the view scrolls by itself.
  function gestures(el: HTMLElement) {
    let x = 0;
    let y = 0;
    let at = 0;
    let one = false;
    let pinch: { gap: number; from: number; x: number; y: number } | null = null;
    let tap = { x: 0, y: 0, at: -1000 };
    const wide = () => el.scrollWidth > el.clientWidth + 1;
    const gap = (t: TouchList) => Math.hypot(t[0].clientX - t[1].clientX, t[0].clientY - t[1].clientY);
    const start = (e: TouchEvent) => {
      const t = e.touches;
      one = t.length === 1;
      if (one) {
        [x, y, at] = [t[0].clientX, t[0].clientY, e.timeStamp];
      } else if (t.length === 2 && nav) {
        e.preventDefault();
        const b = el.getBoundingClientRect();
        pinch = {
          gap: gap(t),
          from: nav.factor,
          x: (t[0].clientX + t[1].clientX) / 2 - b.left,
          y: (t[0].clientY + t[1].clientY) / 2 - b.top,
        };
      }
    };
    const move = (e: TouchEvent) => {
      if (!canvas || !nav) return;
      if (pinch && e.touches.length === 2) {
        e.preventDefault();
        nav.zoomTo((pinch.from * gap(e.touches)) / pinch.gap);
        const c = canvas.getBoundingClientRect();
        const b = el.getBoundingClientRect();
        if (!canvas.style.transform)
          canvas.style.transformOrigin = `${pinch.x + b.left - c.left}px ${pinch.y + b.top - c.top}px`;
        canvas.style.transform = `scale(${nav.factor / pinch.from})`;
      } else if (one && !wide()) {
        const dx = e.touches[0].clientX - x;
        if (Math.abs(dx) > 1.5 * Math.abs(e.touches[0].clientY - y)) canvas.style.transform = `translateX(${dx}px)`;
      }
    };
    const end = (e: TouchEvent) => {
      if (pinch) {
        if (e.touches.length) return;
        const p = pinch;
        pinch = null;
        void render(p);
        return;
      }
      if (!one || !canvas) return;
      one = false;
      canvas.style.transform = "";
      const t = e.changedTouches[0];
      const [dx, dy] = [t.clientX - x, t.clientY - y];
      const step = e.type === "touchcancel" || wide() ? 0 : swipe(dx, dy, e.timeStamp - at);
      if (step) {
        turn(step);
        return;
      }
      if (Math.hypot(dx, dy) > 10) return;
      const again = e.timeStamp - tap.at < 320 && Math.hypot(t.clientX - tap.x, t.clientY - tap.y) < 32;
      tap = { x: t.clientX, y: t.clientY, at: again ? -1000 : e.timeStamp };
      if (!again || !nav) return;
      const b = el.getBoundingClientRect();
      nav.zoomTo(nav.factor > 1 ? 1 : CLOSER);
      void render({ x: t.clientX - b.left, y: t.clientY - b.top });
    };
    el.addEventListener("touchstart", start, { passive: false });
    el.addEventListener("touchmove", move, { passive: false });
    el.addEventListener("touchend", end);
    el.addEventListener("touchcancel", end);
    return {
      destroy() {
        el.removeEventListener("touchstart", start);
        el.removeEventListener("touchmove", move);
        el.removeEventListener("touchend", end);
        el.removeEventListener("touchcancel", end);
      },
    };
  }

  function onNav(n: Nav): boolean {
    const v = nav;
    const el = scroller;
    if (!v || !el) return n !== "back";
    // A phone's page is wider or taller than the view, or not: the directions follow.
    const across = v.phone ? el.scrollWidth > el.clientWidth + 1 : v.scrolls;
    const along = v.phone ? el.scrollHeight > el.clientHeight + 1 : v.scrolls;
    const scroll = (dx: number, dy: number) =>
      el.scrollBy({ left: dx * el.clientWidth * 0.2, top: dy * el.clientHeight * 0.2, behavior: "smooth" });
    switch (n) {
      case "tab_prev":
        turn(-1);
        return true;
      case "tab_next":
        turn(1);
        return true;
      case "left":
        if (across) scroll(-1, 0);
        else turn(-1);
        return true;
      case "right":
        if (across) scroll(1, 0);
        else turn(1);
        return true;
      case "up":
        if (along) scroll(0, -1);
        return true;
      case "down":
        if (along) scroll(0, 1);
        return true;
      case "page_prev":
        if (v.zoomBy(-1)) rev++;
        return true;
      case "page_next":
        if (v.zoomBy(1)) rev++;
        return true;
      case "accept":
        v.toggleFit();
        rev++;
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

<div class="manual" class:phone={ui.phone}>
  {#if ui.phone}
    <header class="ps-hd">
      <button class="hd-back" aria-label={t("hint.close")} title={t("hint.close")} onclick={() => ui.sendNav?.("back")}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7" /></svg>
      </button>
      <h1>{t("game.manual")}</h1>
      <span class="manual-bar" aria-live="polite">{label}</span>
    </header>
  {/if}
  <!-- What a screen reader stops on: the page number is all it can say of a picture. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="manual-scroll"
    role="region"
    aria-label="{t('game.manual')}, {label}"
    tabindex="0"
    bind:this={scroller}
    use:takesFocus
    use:gestures
  >
    <canvas bind:this={canvas}></canvas>
  </div>
  {#if !ui.phone}<div class="manual-bar">{label}</div>{/if}
</div>
