import { api } from "./api";
import type { CollectionRow } from "./bindings/CollectionRow";
import type { GameQuality } from "./bindings/GameQuality";
import type { GameQualityOptions } from "./bindings/GameQualityOptions";
import { collectionName } from "./collections";
import { sortLabel } from "./filters";
import { plural, t } from "./i18n";
import type { ChoiceOption } from "./launch";
import { listOf, type ListCtl } from "./listctl";
import { menuEntries, type MenuAction, type MenuCtx } from "./menu";
import { ui } from "./ui.svelte";

export type QualityEntry = { id: "quality" | "widescreen" | "fps60"; label: string; value: string };

export function qualityEntries(q: GameQuality, has: { widescreen: boolean; fps60: boolean }): QualityEntry[] {
  const out: QualityEntry[] = [
    {
      id: "quality",
      label: t("quality.game"),
      value: t(q.bias > 0 ? "quality.prettier" : q.bias < 0 ? "quality.smoother" : "quality.auto"),
    },
  ];
  if (has.widescreen) {
    out.push({
      id: "widescreen",
      label: t("quality.widescreen"),
      value: t(q.widescreen === false ? "common.off" : "common.on"),
    });
  }
  if (has.fps60) {
    out.push({ id: "fps60", label: t("quality.fps60"), value: t(q.fps60 ? "common.on" : "common.off") });
  }
  return out;
}

/** What has the focus when Menu is pressed. */
export type MenuTarget = {
  game?: { id: number; name: string };
  /** Collection tile with the focus. */
  colId?: number;
  view: HTMLElement | null;
};

export async function openQuickMenu(target: MenuTarget): Promise<void> {
  const ctl = listOf(target.view);
  const top = ui.top;
  const [cols, mode, gameDetail, systems] = await Promise.all([
    api.collections(true).catch(() => [] as CollectionRow[]),
    api.modeState().catch(() => null),
    target.game ? api.game(target.game.id).catch(() => null) : Promise.resolve(null),
    top?.kind === "system" ? api.systems().catch(() => []) : Promise.resolve([]),
  ]);
  const isPc = gameDetail?.summary.systemId === "pcgames";
  let gq: GameQuality | null = null;
  let gqo: GameQualityOptions | null = null;
  if (target.game && !isPc) {
    [gq, gqo] = await Promise.all([
      api.gameQuality(target.game.id).catch(() => null),
      api.gameQualityOptions(target.game.id).catch(() => null),
    ]);
  }
  const pageCol = top?.kind === "collection" ? cols.find((c) => c.id === top.id) : undefined;
  const focusedCol = target.colId !== undefined ? cols.find((c) => c.id === target.colId) : undefined;
  const gameCols = gameDetail?.collections.map((c) => c.id) ?? [];
  const collection = focusedCol ?? (target.game ? undefined : pageCol);
  const ctx: MenuCtx = {
    mode: ui.mode,
    game: target.game
      ? {
          ...target.game,
          collections: gameCols.length,
          hidden: gameDetail?.summary.hidden ?? false,
          pc: gameDetail?.summary.systemId === "pcgames" ? gameDetail.path : undefined,
        }
      : undefined,
    system:
      top?.kind === "system" ? { id: top.id, name: systems.find((s) => s.id === top.id)?.name ?? top.id } : undefined,
    showHiddenGames: ui.showHiddenGames,
    inCollection:
      target.game && pageCol?.kind === "custom" && gameCols.includes(pageCol.id)
        ? { id: pageCol.id, name: pageCol.name }
        : undefined,
    collection: collection ? { id: collection.id, kind: collection.kind, hidden: collection.hidden } : undefined,
    list: ctl ? { sort: ctl.sort } : undefined,
    collectionsTab: ui.pages.length === 0 && ui.tab === "collections",
    showHidden: ui.showHiddenCollections,
    hasCode: mode?.hasCode ?? false,
    playing: ui.session?.name,
  };
  const title = target.game?.name ?? (collection ? collectionName(collection) : t("menu.title"));
  const options: ChoiceOption[] = menuEntries(ctx).map((id) => ({ id, label: label(id, ctx), detail: hint(id, ctx) }));
  if (gq && gqo) {
    options.push(...qualityEntries(gq, gqo).map((e) => ({ id: e.id, label: e.label, detail: e.value })));
  }
  const gameId = target.game?.id;
  await ui.openModal({
    kind: "choice",
    title,
    options,
    pick: (id) => {
      if (gameId !== undefined && gq && (id === "quality" || id === "widescreen" || id === "fps60")) {
        return runQuality(id, gameId, gq);
      }
      return run(id as MenuAction, ctx, ctl, collection);
    },
  });
}

async function runQuality(kind: "quality" | "widescreen" | "fps60", id: number, q: GameQuality): Promise<void> {
  try {
    if (kind === "quality") {
      await ui.openModal({
        kind: "choice",
        title: t("quality.game"),
        options: [
          { id: "-1", label: t("quality.smoother"), on: q.bias < 0 },
          { id: "0", label: t("quality.auto"), on: q.bias === 0 },
          { id: "1", label: t("quality.prettier"), on: q.bias > 0 },
        ],
        pick: async (v) => {
          try {
            await api.setGameQuality(id, { ...q, bias: Number(v) });
            await ui.closeModal();
            ui.edited(id);
          } catch (e) {
            ui.notify(ui.errorText(e));
          }
        },
      });
      return;
    }
    if (kind === "widescreen") {
      await api.setGameQuality(id, { ...q, widescreen: q.widescreen === false ? null : false });
      ui.edited(id);
      return;
    }
    if (!q.fps60 && !(await ui.confirm(t("quality.fps60.warning"), t("quality.fps60")))) return;
    await api.setGameQuality(id, { ...q, fps60: !q.fps60 });
    ui.edited(id);
  } catch (e) {
    ui.notify(ui.errorText(e));
  }
}

function label(id: MenuAction, c: MenuCtx): string {
  if (id === "remove_from_collection") return t("menu.remove_from_collection", { name: c.inCollection?.name ?? "" });
  if (id === "scrape_system") return t("menu.scrape_system", { name: c.system?.name ?? "" });
  if (id === "code") return t(c.hasCode ? "menu.code.change" : "menu.code.set");
  if (id === "stop_game") return t("menu.stop_game", { name: c.playing ?? "" });
  return t(`menu.${id}`);
}

function hint(id: MenuAction, c: MenuCtx): string | undefined {
  if (id === "filter" && c.list) return sortLabel(c.list.sort);
  if (id === "add_to_collection" && c.game?.collections) return plural("meta.collections", c.game.collections);
  if (id === "mode") return t(`mode.${c.mode}`);
  return undefined;
}

/** An edit of collections: views reload, a message says it worked or why not. */
async function edit(p: Promise<unknown>, ok?: string): Promise<boolean> {
  try {
    await p;
    ui.collectionsVersion++;
    if (ok) ui.notify(ok);
    return true;
  } catch (e) {
    ui.notify(ui.errorText(e));
    return false;
  }
}

async function run(a: MenuAction, c: MenuCtx, ctl: ListCtl | null, col: CollectionRow | undefined): Promise<void> {
  switch (a) {
    case "surprise":
      await ui.closeModal();
      if (ctl) ctl.surprise();
      else await ui.surprise(null);
      return;
    case "filter":
      if (ctl) await ui.openModal({ kind: "filter", ctl });
      return;
    case "letter":
      if (ctl) await pickLetter(ctl);
      return;
    case "add_to_collection":
      if (c.game) await addToCollection(c.game.id, c.game.name);
      return;
    case "remove_from_collection":
      await ui.closeModal();
      if (c.game && c.inCollection) {
        await edit(
          api.setInCollection(c.inCollection.id, c.game.id, false),
          t("toast.col.removed", { name: c.game.name, col: c.inCollection.name }),
        );
      }
      return;
    case "emulator":
      if (c.game) await ui.pickEmulator(c.game.id, c.game.name);
      return;
    case "edit":
      await ui.closeModal();
      if (c.game) await ui.open({ kind: "edit", id: c.game.id });
      return;
    case "scrape_game":
      await ui.closeModal();
      if (c.game) await ui.scrape({ kind: "game", id: c.game.id }, c.game.name);
      return;
    case "hide_game":
    case "unhide_game":
      await ui.closeModal();
      if (c.game) {
        const top = ui.top;
        await ui.setHidden(c.game.id, c.game.name, a === "hide_game");
        if (a === "hide_game" && !ui.showHiddenGames && top?.kind === "game" && top.id === c.game.id) await ui.back();
      }
      return;
    case "scrape_system":
      await ui.closeModal();
      if (c.system) await ui.scrape({ kind: "system", id: c.system.id }, c.system.name);
      return;
    case "scraper":
      await ui.closeModal();
      await ui.open({ kind: "scraper" });
      return;
    case "show_hidden_games":
    case "hide_hidden_games":
      await ui.closeModal();
      await ui.setShowHiddenGames(a === "show_hidden_games");
      return;
    case "rename":
      if (col) await rename(col);
      return;
    case "delete":
      if (col) await remove(col);
      return;
    case "move_up":
    case "move_down":
      await ui.closeModal();
      if (col) await edit(api.moveCollection(col.id, a === "move_up" ? -1 : 1));
      return;
    case "group":
      if (col) await pickGroup(col);
      return;
    case "hide":
    case "unhide":
      await ui.closeModal();
      if (col) {
        await edit(
          api.setCollectionHidden(col.id, a === "hide"),
          t(a === "hide" ? "toast.col.hidden" : "toast.col.shown", { name: collectionName(col) }),
        );
      }
      return;
    case "show_hidden":
    case "hide_hidden":
      await ui.closeModal();
      ui.showHiddenCollections = a === "show_hidden";
      return;
    case "settings":
      await ui.closeModal();
      await ui.open({ kind: "settings" });
      return;
    case "exclude_pc": {
      await ui.closeModal();
      const g = c.game;
      if (!g?.pc || !ui.settings) return;
      if (!(await ui.confirm(t("menu.exclude_pc.confirm", { name: g.name }), t("menu.exclude_pc.yes")))) return;
      if (await ui.setSetting("pcGames.exclude", [...ui.settings.pcGames.exclude, g.pc])) {
        ui.notify(t("menu.exclude_pc.done", { name: g.name }));
      }
      return;
    }
    case "screensaver":
      await ui.closeModal();
      ui.startSaver();
      return;
    case "mode":
      await ui.changeMode();
      return;
    case "code":
      await ui.newCode();
      return;
    case "stop_game":
      await ui.closeModal();
      if (!(await api.stopGame().catch(() => false))) ui.notify(t("menu.stop_game.none"));
      return;
    case "quit":
      await ui.closeModal();
      await ui.quitApp();
      return;
  }
}

async function pickLetter(ctl: ListCtl): Promise<void> {
  const letters = await ctl.byName();
  if (!letters.length) {
    await ui.closeModal();
    return;
  }
  await ui.openModal({
    kind: "choice",
    title: t("menu.letter"),
    options: letters.map((l) => ({ id: l, label: l })),
    pick: async (l) => {
      await ui.closeModal();
      await ctl.jumpTo(l);
    },
  });
}

/** The custom collections, ticked when they hold the game; A adds or removes it. */
async function addToCollection(gameId: number, gameName: string): Promise<void> {
  const show = async (keep?: string): Promise<void> => {
    const [cols, d] = await Promise.all([api.collections(true).catch(() => [] as CollectionRow[]), api.game(gameId)]);
    const inIds = new Set(d?.collections.map((c) => c.id) ?? []);
    await ui.openModal({
      kind: "choice",
      title: t("collection.add.title", { name: gameName }),
      keep,
      options: [
        ...cols
          .filter((c) => c.kind === "custom")
          .map((c) => ({ id: String(c.id), label: c.name, on: inIds.has(c.id) })),
        { id: "new", label: t("collection.new") },
      ],
      pick: async (id) => {
        if (id === "new") {
          await ui.askText(t("collection.new.title"), "", async (name) => {
            try {
              const cid = await api.createCollection(name);
              await api.setInCollection(cid, gameId, true);
              ui.collectionsVersion++;
              ui.notify(t("toast.col.added", { name: gameName, col: name }));
              await show(String(cid));
            } catch (e) {
              ui.notify(ui.errorText(e));
            }
          });
          return;
        }
        const col = cols.find((c) => c.id === Number(id));
        const on = !inIds.has(Number(id));
        const ok = await edit(
          api.setInCollection(Number(id), gameId, on),
          t(on ? "toast.col.added" : "toast.col.removed", { name: gameName, col: col?.name ?? "" }),
        );
        if (ok) await show(id);
      },
    });
  };
  await show();
}

async function rename(col: CollectionRow): Promise<void> {
  await ui.askText(t("collection.rename.title", { name: collectionName(col) }), col.name, async (name) => {
    if (await edit(api.renameCollection(col.id, name), t("toast.col.renamed", { name }))) await ui.closeModal();
  });
}

async function remove(col: CollectionRow): Promise<void> {
  const name = collectionName(col);
  if (!(await ui.confirm(t("collection.delete.confirm", { name }), t("collection.delete.yes")))) return;
  const ok = await edit(api.deleteCollection(col.id), t("toast.col.deleted", { name }));
  const top = ui.top;
  if (ok && top?.kind === "collection" && top.id === col.id) await ui.back();
}

async function pickGroup(col: CollectionRow): Promise<void> {
  const groups = await api.collectionGroups().catch(() => [] as string[]);
  const set = async (g: string | null) => {
    await ui.closeModal();
    await edit(api.setCollectionGroup(col.id, g));
  };
  await ui.openModal({
    kind: "choice",
    title: t("collection.group.title", { name: collectionName(col) }),
    options: [
      { id: "", label: t("collection.group.none"), on: !col.groupName },
      ...groups.map((g) => ({ id: `g:${g}`, label: g, on: col.groupName === g })),
      { id: "new", label: t("collection.group.new") },
    ],
    pick: async (id) => {
      if (id === "new") {
        await ui.askText(t("collection.group.new.title"), "", (g) => set(g));
        return;
      }
      await set(id ? id.slice(2) : null);
    },
  });
}
