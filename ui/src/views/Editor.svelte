<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api } from "../lib/api";
  import type { EditField } from "../lib/bindings/EditField";
  import type { EditValue } from "../lib/bindings/EditValue";
  import type { GameFields } from "../lib/bindings/GameFields";
  import type { MediaKind } from "../lib/bindings/MediaKind";
  import type { Nav } from "../lib/bindings/Nav";
  import {
    coverChoices,
    dateInput,
    fieldRows,
    PLAYER_CHOICES,
    playersId,
    playersText,
    ratingChoices,
    ratingText,
    textOf,
    type FieldRow,
  } from "../lib/edit";
  import { t } from "../lib/i18n";
  import type { ChoiceOption } from "../lib/launch";
  import { has, mediaUrl } from "../lib/media";
  import { ui } from "../lib/ui.svelte";

  let { id, active }: { id: number; active: boolean } = $props();
  let f = $state<GameFields | null>(null);
  let failed = $state(false);
  let focused = $state<EditField | null>(null);
  let root = $state<HTMLElement>();

  async function load() {
    failed = false;
    try {
      f = await api.gameFields(id);
      failed = !f;
    } catch {
      failed = true;
    }
    await tick();
    ui.focusFirstIfNone();
  }

  $effect(() => {
    void id;
    untrack(() => void load());
  });

  const rows = $derived(f ? fieldRows(f) : []);
  const covers = $derived(f ? coverChoices(f.media) : []);

  async function save(field: EditField, value: EditValue): Promise<boolean> {
    try {
      await api.editGame(id, field, value);
      await load();
      ui.edited(id);
      return true;
    } catch (e) {
      ui.notify(ui.errorText(e));
      return false;
    }
  }

  async function choose(title: string, options: ChoiceOption[], pick: (o: string) => Promise<void>) {
    await ui.openModal({
      kind: "choice",
      title,
      options,
      pick: async (o) => {
        await ui.closeModal();
        await pick(o);
      },
    });
  }

  async function typeText(r: FieldRow, opts: { max: number; multiline?: boolean; hint?: string; value?: string }) {
    if (!f) return;
    await ui.askText(
      r.label,
      opts.value ?? textOf(f, r.field) ?? "",
      async (v) => {
        if (await save(r.field, { kind: "text", value: v || null })) await ui.closeModal();
      },
      { allowEmpty: r.field !== "name", max: opts.max, multiline: opts.multiline, hint: opts.hint },
    );
  }

  async function change(r: FieldRow) {
    if (!f) return;
    const g = f;
    switch (r.kind) {
      case "flag":
        await save(r.field, { kind: "flag", value: !r.on });
        return;
      case "text":
        await typeText(r, { max: 200 });
        return;
      case "long":
        await typeText(r, { max: 4000, multiline: true });
        return;
      case "date":
        await typeText(r, { max: 10, hint: t("edit.date.hint"), value: dateInput(g.releaseDate) });
        return;
      case "players":
        await choose(
          r.label,
          PLAYER_CHOICES.map((p) => ({
            id: playersId(p),
            label: p ? playersText(p) : t("edit.unknown"),
            on: playersId(p) === playersId(g.players),
          })),
          async (o) => {
            await save("players", { kind: "players", value: PLAYER_CHOICES.find((p) => playersId(p) === o) ?? null });
          },
        );
        return;
      case "rating":
        await choose(
          r.label,
          ratingChoices().map((x) => ({
            id: x === null ? "none" : String(x),
            label: x === null ? t("edit.none") : ratingText(x),
            on: x === null ? g.rating === null : g.rating !== null && Math.abs(g.rating - x) < 0.05,
          })),
          async (o) => {
            await save("rating", { kind: "rating", value: o === "none" ? null : Number(o) });
          },
        );
        return;
      case "genre": {
        const genres = await api.genres({}).catch(() => []);
        await choose(
          r.label,
          [
            { id: "", label: t("edit.none"), on: !g.genre },
            ...genres.map((x) => ({ id: `g:${x.name}`, label: x.name, on: x.name === g.genre })),
            { id: "other", label: t("edit.other") },
          ],
          async (o) => {
            if (o === "other") await typeText(r, { max: 200 });
            else await save("genre", { kind: "text", value: o ? o.slice(2) : null });
          },
        );
        return;
      }
    }
  }

  async function reset(field: EditField) {
    if (!f?.locked.includes(field)) return;
    try {
      await api.resetField(id, field);
      await load();
      ui.edited(id);
      ui.notify(t("edit.reset_done", { field: t(`edit.field.${field}`) }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  }

  async function changeCover() {
    await choose(
      t("edit.cover.title"),
      covers.map((k) => ({ id: k, label: t(`media.kind.${k}`) })),
      async (k) => {
        try {
          await api.coverFrom(id, k as MediaKind);
          ui.edited(id);
          await load();
          ui.notify(t("toast.cover"));
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    );
  }

  // The focused row, for X (reset).
  $effect(() => {
    const el = root;
    if (!el) return;
    const on = (e: Event) => {
      const field = (e.target as HTMLElement).dataset.field;
      focused = (field as EditField | undefined) ?? null;
    };
    el.addEventListener("gu-focus", on);
    return () => el.removeEventListener("gu-focus", on);
  });

  // By touch the reset is a button of its own: only there when it has something to do.
  $effect(() => {
    if (!active) return;
    ui.canReset = focused !== null && !!f?.locked.includes(focused);
    return () => (ui.canReset = false);
  });

  // X resets the focused field instead of toggling the preview sound.
  $effect(() => {
    if (!active) return;
    const hook = (n: Nav) => {
      if (n !== "sound") return false;
      if (focused) void reset(focused);
      return true;
    };
    ui.navHook = hook;
    return () => {
      if (ui.navHook === hook) ui.navHook = null;
    };
  });
</script>

<div class="editor" bind:this={root}>
  {#if f}
    <header class="editor-head">
      <div class="eyebrow soft">{t("edit.eyebrow")}</div>
      <h1>{f.name}</h1>
      <div class="soft">{f.systemName}</div>
    </header>
    <div class="editor-body">
      <div class="panel form">
        {#each rows as r (r.field)}
          <button
            role={r.kind === "flag" ? "switch" : undefined}
            aria-checked={r.kind === "flag" ? !!r.on : undefined}
            class="fx mi"
            class:locked={r.locked}
            data-field={r.field}
            tabindex="-1"
            onclick={() => change(r)}
          >
            <span>
              {r.label}{#if r.locked}<em>{t("edit.locked")}</em>{/if}
            </span>
            {#if r.kind === "flag"}
              <span class="toggle" class:on={r.on}></span>
            {:else}
              <span class="val">{r.value}</span>
            {/if}
          </button>
        {/each}
      </div>
      <div class="panel images">
        <div class="eyebrow soft">{t("edit.images")}</div>
        <div class="thumbs">
          {#if has(f, "cover")}<img class="poster-img" src={mediaUrl(id, "cover", "poster")} alt="" />{/if}
          {#if covers.length}<img class="wide-img" src={mediaUrl(id, "art", "wide")} alt="" />{/if}
        </div>
        {#if covers.length}
          <button class="fx mi" tabindex="-1" onclick={changeCover}>
            <span>{t("edit.cover.change")}</span><span class="val">
              {t("edit.cover.choices", { n: covers.length })}
            </span>
          </button>
        {/if}
        <button
          class="fx mi"
          tabindex="-1"
          onclick={() => ui.scrape({ kind: "game", id }, f?.name ?? "", { overwrite: true, kinds: ["cover"] })}
        >
          <span>{t("edit.cover.scrape")}</span>
        </button>
        <p class="note">{t(ui.touchOnly ? "edit.locked_note.touch" : "edit.locked_note")}</p>
      </div>
    </div>
  {:else if failed}
    <div class="panel form">
      <p>{t("error.load")}</p>
      <button class="fx btn" tabindex="-1" onclick={load}>{t("error.retry")}</button>
    </div>
  {/if}
</div>
