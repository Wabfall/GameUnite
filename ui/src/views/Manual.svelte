<script lang="ts">
  import { onMount, untrack } from "svelte";
  import * as pdfjs from "pdfjs-dist";
  import type { PDFDocumentProxy, RenderTask } from "pdfjs-dist";
  import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
  import type { Nav } from "../lib/bindings/Nav";
  import { t } from "../lib/i18n";
  import { ManualNav } from "../lib/manual";
  import { mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

  let { id, active }: { id: number; active: boolean } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let scroller = $state<HTMLElement>();
  let failed = $state(false);
  /** Bumped when the page, fit or zoom changes: the page is drawn again. */
  let rev = $state(0);
  let nav: ManualNav | null = null;
  let doc: PDFDocumentProxy | null = null;
  let task: RenderTask | null = null;

  onMount(() => {
    let dead = false;
    pdfjs
      .getDocument({ url: mediaUrl(id, "manual"), isEvalSupported: false })
      .promise.then((d) => {
        if (dead) {
          void d.destroy();
          return;
        }
        doc = d;
        nav = new ManualNav(d.numPages);
        rev++;
      })
      .catch(() => (failed = true));
    const onResize = () => rev++;
    window.addEventListener("resize", onResize);
    return () => {
      dead = true;
      window.removeEventListener("resize", onResize);
      task?.cancel();
      void doc?.destroy();
    };
  });

  async function render() {
    if (!doc || !nav || !canvas || !scroller) return;
    task?.cancel();
    const page = await doc.getPage(nav.page);
    const base = page.getViewport({ scale: 1 });
    const vp = page.getViewport({
      scale: nav.scale(base.width, base.height, scroller.clientWidth, scroller.clientHeight),
    });
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.floor(vp.width * dpr);
    canvas.height = Math.floor(vp.height * dpr);
    canvas.style.width = `${Math.floor(vp.width)}px`;
    canvas.style.height = `${Math.floor(vp.height)}px`;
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

  function onNav(n: Nav): boolean {
    const v = nav;
    const el = scroller;
    if (!v || !el) return n !== "back";
    const turn = (step: number) => {
      if (v.go(step)) {
        el.scrollTo(0, 0);
        rev++;
      }
    };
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
        if (v.scrolls) scroll(-1, 0);
        else turn(-1);
        return true;
      case "right":
        if (v.scrolls) scroll(1, 0);
        else turn(1);
        return true;
      case "up":
        if (v.scrolls) scroll(0, -1);
        return true;
      case "down":
        if (v.scrolls) scroll(0, 1);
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

<div class="manual">
  <div class="manual-scroll" bind:this={scroller}><canvas bind:this={canvas}></canvas></div>
  <div class="manual-bar">{label}</div>
</div>
