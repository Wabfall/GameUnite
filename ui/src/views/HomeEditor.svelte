<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "../lib/api";
  import type { CollectionRow } from "../lib/bindings/CollectionRow";
  import type { HomeSpec } from "../lib/bindings/HomeSpec";
  import type { Nav } from "../lib/bindings/Nav";
  import type { SystemRow } from "../lib/bindings/SystemRow";
  import { collectionName } from "../lib/collections";
  import {
    choicesFor,
    newRow,
    optionRaw,
    optionValue,
    rowLabel,
    rowOptions,
    setOption,
    typeLabel,
    ROW_TYPES,
    type Names,
    type RowOption,
  } from "../lib/homeedit";
  import { t } from "../lib/i18n";
  import { dragRow } from "../lib/dragrow";
  import { moveItem } from "../lib/reorder";
  import type { Item } from "../lib/settings/items";
  import { ui } from "../lib/ui.svelte";
  import SettingItems from "../components/SettingItems.svelte";

  type Opt = { value: unknown; label: string };

  let spec = $state<HomeSpec>({ rows: [] });
  let cols = $state<CollectionRow[]>([]);
  let systems = $state<SystemRow[]>([]);
  let sel = $state(0);
  let grab = $state<number | null>(null);
  let focusedRow: number | null = null;
  let root = $state<HTMLElement>();
  let options = $state<HTMLElement>();

  const names = $derived<Names>({
    collections: new Map(cols.map((c) => [c.name, collectionName(c)])),
    systems: new Map(systems.map((s) => [s.id, s.fullName])),
  });

  onMount(() => {
    void (async () => {
      [spec, cols, systems] = await Promise.all([
        api.homeSpec(),
        api.collections(true).catch(() => [] as CollectionRow[]),
        api.systems().catch(() => [] as SystemRow[]),
      ]);
      await tick();
      ui.focusFirstIfNone();
    })();
  });

  /** Saves home.json; the home behind follows. False when the core refused. */
  async function save(next: HomeSpec, focus?: number): Promise<boolean> {
    try {
      await api.setHomeSpec(next);
    } catch (e) {
      ui.notify(ui.errorText(e));
      return false;
    }
    spec = next;
    ui.homeVersion++;
    if (focus !== undefined) {
      await tick();
      const el = root?.querySelector<HTMLElement>(`[data-row="${focus}"]`);
      if (el) ui.focusEl(el);
    }
    return true;
  }

  async function remove(i: number) {
    if (spec.rows.length <= 1) {
      ui.notify(t("error.home_empty"));
      return;
    }
    if (
      !(await ui.confirm(t("homeedit.delete.confirm", { name: rowLabel(spec.rows[i], names) }), t("homeedit.delete")))
    )
      return;
    const rows = spec.rows.filter((_, j) => j !== i);
    sel = Math.min(i, rows.length - 1);
    await save({ rows }, sel);
  }

  /** While a row is held, ↑ ↓ move it and A or B put it down; Y deletes the focused row. */
  function hook(n: Nav): boolean {
    if (grab !== null) {
      if (n === "up" || n === "down") {
        const d = n === "up" ? -1 : 1;
        const rows = moveItem(spec.rows, grab, d);
        if (rows !== spec.rows) {
          grab += d;
          sel = grab;
          void save({ rows }, grab);
        }
      } else if (n === "accept" || n === "back") {
        grab = null;
      }
      return true;
    }
    if (n === "favorite" && focusedRow !== null) {
      void remove(focusedRow);
      return true;
    }
    return false;
  }

  /** One step of the finger; the home is saved when the row is let go. */
  function step(i: number, d: number) {
    spec = { rows: moveItem(spec.rows, i, d) };
    grab = sel = i + d;
  }

  function dropped() {
    grab = null;
    void save({ rows: spec.rows });
  }

  /** A tap shows the row's options; with a pad or a mouse, it holds the row to move it. */
  function press(i: number) {
    if (!ui.touchOnly) {
      grab = grab === i ? null : i;
      return;
    }
    sel = i;
    void tick().then(() => options?.scrollIntoView({ block: "start", behavior: "smooth" }));
  }

  $effect(() => {
    ui.navHook = hook;
    // By touch, deleting is among the row's options.
    ui.extraHints = ui.touchOnly ? [] : [["favorite", t("homeedit.delete")]];
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
      ui.extraHints = [];
    };
  });

  $effect(() => {
    const el = root;
    if (!el) return;
    const onFocus = (e: Event) => {
      const r = (e.target as HTMLElement).dataset.row;
      focusedRow = r === undefined ? null : Number(r);
      if (focusedRow !== null) sel = focusedRow;
    };
    el.addEventListener("gu-focus", onFocus);
    return () => el.removeEventListener("gu-focus", onFocus);
  });

  const collectionChoices = (): Opt[] =>
    cols.filter((c) => c.kind !== "auto").map((c) => ({ value: c.name, label: collectionName(c) }));
  const systemChoices = (): Opt[] => systems.map((s) => ({ value: s.id, label: s.fullName }));
  const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

  function pickFrom(title: string, list: Opt[], done: (v: unknown) => Promise<unknown>, current?: unknown) {
    return ui.openModal({
      kind: "choice",
      title,
      options: list.map((o, i) => ({ id: String(i), label: o.label, on: same(o.value, current) })),
      pick: async (id) => {
        await done(list[Number(id)].value);
      },
    });
  }

  /** A list where A ticks or unticks (genres, consoles of a filter row). */
  async function multi(
    title: string,
    list: { value: string; label: string }[],
    current: string[],
    set: (v: string[]) => Promise<boolean>,
  ) {
    const show = async (cur: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        keep,
        options: list.map((o) => ({ id: o.value, label: o.label, on: cur.includes(o.value) })),
        pick: async (id) => {
          const next = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id];
          if (await set(next)) await show(next, id);
        },
      });
    };
    await show(current);
  }

  async function add() {
    await ui.openModal({
      kind: "choice",
      title: t("homeedit.add"),
      options: ROW_TYPES.map((ty) => ({ id: ty, label: typeLabel(ty) })),
      pick: async (ty) => {
        const finish = async (subject?: unknown) => {
          await ui.closeModal();
          const rows = [...spec.rows, newRow(ty, subject as string | undefined)];
          sel = rows.length - 1;
          await save({ rows }, sel);
        };
        if (ty === "collection") await pickFrom(t("homeedit.opt.collection"), collectionChoices(), finish);
        else if (ty === "system") await pickFrom(t("homeedit.opt.system"), systemChoices(), finish);
        else await finish();
      },
    });
  }

  async function resetAll() {
    if (!(await ui.confirm(t("homeedit.reset.confirm"), t("homeedit.reset")))) return;
    try {
      await api.resetHome();
      spec = await api.homeSpec();
      sel = 0;
      ui.homeVersion++;
      ui.notify(t("homeedit.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function editOption(i: number, opt: RowOption) {
    const row = spec.rows[i];
    const apply = (v: unknown) => save({ rows: spec.rows.map((r, j) => (j === i ? setOption(r, opt, v) : r)) });
    const close = async (v: unknown) => {
      await ui.closeModal();
      await apply(v);
    };
    switch (opt) {
      case "title":
        await ui.openModal({
          kind: "choice",
          title: t("homeedit.opt.title"),
          options: [
            { id: "default", label: t("homeedit.title.default"), on: !row.title },
            { id: "type", label: t("homeedit.title.type"), detail: row.title ?? undefined },
          ],
          pick: async (id) => {
            if (id === "default") return close(null);
            await ui.askText(t("homeedit.opt.title"), row.title ?? rowLabel(row, names), async (v) => {
              if (await apply(v)) await ui.closeModal();
            });
          },
        });
        return;
      case "excludePlayed":
      case "visibleInKidMode":
        await apply(!row[opt]);
        return;
      case "collection":
        await pickFrom(t("homeedit.opt.collection"), collectionChoices(), close, row.collection);
        return;
      case "system":
        await pickFrom(t("homeedit.opt.system"), systemChoices(), close, row.system);
        return;
      case "genres": {
        const genres = await api.genres({}).catch(() => []);
        await multi(
          t("homeedit.opt.genres"),
          genres.slice(0, 40).map((g) => ({ value: g.name, label: g.name })),
          row.filter?.genre ?? [],
          apply,
        );
        return;
      }
      case "systems":
        await multi(
          t("homeedit.opt.systems"),
          systems.map((s) => ({ value: s.id, label: s.fullName })),
          row.filter?.system ?? [],
          apply,
        );
        return;
      default:
        await pickFrom(t(`homeedit.opt.${opt}`), choicesFor(opt), close, optionRaw(row, opt));
    }
  }

  const optItems = $derived.by((): Item[] => {
    const r = spec.rows[sel];
    if (!r) return [];
    const out: Item[] = rowOptions(r.type).map((o) => ({
      kind: "action",
      id: `opt:${o}`,
      label: t(`homeedit.opt.${o}`),
      value: optionValue(r, o, names),
      run: () => editOption(sel, o),
    }));
    if (ui.touchOnly)
      out.push({ kind: "action", id: "delete", label: t("homeedit.delete"), danger: true, run: () => remove(sel) });
    return out;
  });
</script>

<div class="scroller" bind:this={root}>
  <div class="inner settings home-editor">
    <div class="p-head">
      <div class="eyebrow soft">{t("settings.title")} › {t("settings.sec.theme")}</div>
      <h1>{t("homeedit.title")}</h1>
      <p class="note">{t(ui.touchOnly ? "homeedit.help.touch" : "homeedit.help")}</p>
    </div>
    <div class="set-cols even">
      <div class="set-panel">
        <div class="set-items">
          {#each spec.rows as r, i (i)}
            <button
              class="fx set-item"
              class:grab={grab === i}
              class:sel={sel === i}
              aria-pressed={grab === i}
              data-row={i}
              tabindex="-1"
              onclick={() => press(i)}
            >
              {#if ui.touchOnly}<i
                  class="grip"
                  aria-hidden="true"
                  use:dragRow={{ index: i, attr: "data-row", start: (n) => (grab = sel = n), step, end: dropped }}
                ></i>{/if}
              <span>{ui.touchOnly ? "" : grab === i ? "⇅ " : "≡ "}{rowLabel(r, names)}</span>
              <small>{typeLabel(r.type)}{r.shape ? ` · ${t(`homeedit.shape.${r.shape}`)}` : ""}</small>
            </button>
          {/each}
          <div class="set-sep"></div>
          <button class="fx set-item" data-item="add" tabindex="-1" onclick={add}>
            <span>＋ {t("homeedit.add")}</span>
          </button>
          <button class="fx set-item" data-item="reset" tabindex="-1" onclick={resetAll}>
            <span>{t("homeedit.reset")}</span>
          </button>
        </div>
      </div>
      <div class="set-panel options" bind:this={options}>
        {#if spec.rows[sel]}
          <div class="eyebrow soft">{t("homeedit.selected")}</div>
          <h2 class="set-h">{rowLabel(spec.rows[sel], names)}</h2>
          <SettingItems items={optItems} />
        {/if}
      </div>
    </div>
  </div>
</div>
