<script lang="ts">
  import { tick } from "svelte";
  import { api } from "../lib/api";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SystemEntry } from "../lib/bindings/SystemEntry";
  import { plural, t } from "../lib/i18n";
  import { dragRow } from "../lib/dragrow";
  import { mediaUrl } from "../lib/media";
  import { moveItem, systemOrder } from "../lib/reorder";
  import { ui } from "../lib/ui.svelte";

  let list = $state<SystemEntry[]>([]);
  let hidden = $state<string[]>([]);
  /** The game whose picture stands for each console. */
  let art = $state<Map<string, number>>(new Map());
  let grab = $state<number | null>(null);
  let focused: number | null = null;
  let root = $state<HTMLElement>();

  async function load() {
    const [all, shown] = await Promise.all([api.systemList().catch(() => []), api.systems().catch(() => [])]);
    list = all;
    art = new Map(shown.flatMap((s) => (s.artGame === null ? [] : [[s.id, s.artGame] as const])));
    hidden = [...(ui.settings?.library.hiddenSystems ?? [])];
    await tick();
    ui.focusFirstIfNone();
  }
  $effect(() => {
    void load();
  });

  async function focusRow(i: number) {
    await tick();
    const el = root?.querySelector<HTMLElement>(`[data-sys-row="${i}"]`);
    if (el) ui.focusEl(el);
  }

  async function saveOrder() {
    await ui.setSetting(
      "library.systemOrder",
      systemOrder(
        list.map((s) => s.id),
        hidden,
      ),
    );
  }

  async function toggle(i: number) {
    const id = list[i].id;
    const next = hidden.includes(id) ? hidden.filter((x) => x !== id) : [...hidden, id];
    if (await ui.setSetting("library.hiddenSystems", next)) hidden = next;
  }

  function step(i: number, d: number) {
    list = moveItem(list, i, d);
    grab = i + d;
  }

  function dropped() {
    grab = null;
    void saveOrder();
  }

  function hook(n: Nav): boolean {
    if (grab !== null) {
      if (n === "up" || n === "down") {
        const d = n === "up" ? -1 : 1;
        const moved = moveItem(list, grab, d);
        if (moved !== list) {
          list = moved;
          grab += d;
          void focusRow(grab);
        }
      } else if (n === "accept" || n === "back") {
        grab = null;
        void saveOrder();
      }
      return true;
    }
    if (n === "favorite" && focused !== null) {
      grab = focused;
      return true;
    }
    return false;
  }

  $effect(() => {
    ui.navHook = hook;
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
    };
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const r = (e.target as HTMLElement).dataset.sysRow;
      focused = r === undefined ? null : Number(r);
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.library")}</div>
      <h1>{t("set.systems")}</h1>
      <p class="note">{t(ui.touchOnly ? "set.systems.help.touch" : "set.systems.help")}</p>
    </div>
    <div class="set-panel wide">
      <div class="set-items">
        {#each list as s, i (s.id)}
          <button
            role="switch"
            aria-checked={!hidden.includes(s.id)}
            class="fx set-item"
            class:grab={grab === i}
            data-sys-row={i}
            tabindex="-1"
            onclick={() => toggle(i)}
          >
            <span class="thumb">
              {#if art.get(s.id) !== undefined}<img
                  src={mediaUrl(art.get(s.id)!, "art", "wide")}
                  alt=""
                  loading="lazy"
                />{/if}
            </span>
            <span class="two">
              <b>{ui.touchOnly ? "" : grab === i ? "⇅ " : "≡ "}{s.fullName}</b>
              <em>{plural("meta.games", s.gameCount)}</em>
            </span>
            <i class="toggle" class:on={!hidden.includes(s.id)}></i>
            {#if ui.touchOnly}<i
                class="grip"
                aria-hidden="true"
                use:dragRow={{ index: i, attr: "data-sys-row", start: (n) => (grab = n), step, end: dropped }}
              ></i>{/if}
          </button>
        {/each}
      </div>
    </div>
  </div>
</div>
