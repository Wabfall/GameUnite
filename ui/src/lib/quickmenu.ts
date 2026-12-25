import { api } from "./api";
import type { CollectionRow } from "./bindings/CollectionRow";
import { collectionName } from "./collections";
import { currentDisc, pickDisc } from "./disc";
import { sortLabel } from "./filters";
import { plural, t } from "./i18n";
import { MENU_ICONS } from "./icons";
import { discName, type ChoiceOption } from "./launch";
import { listOf, type ListCtl } from "./listctl";
import { biasLabel, hasQuality, openGameQuality } from "./gamequality";
import { has } from "./media";
import { menuGroups, type MenuAction, type MenuCtx } from "./menu";
import { ui } from "./ui.svelte";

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
  const [cols, gameDetail, systems, sysEmu] = await Promise.all([
    api.collections(true).catch(() => [] as CollectionRow[]),
    target.game ? api.game(target.game.id).catch(() => null) : Promise.resolve(null),
    top?.kind === "system" ? api.systems().catch(() => []) : Promise.resolve([]),
    top?.kind === "system" ? api.systemEmulatorChoice(top.id).catch(() => null) : Promise.resolve(null),
  ]);
  // A game's page leaves these to its options, with what they are set to.
  const page = top?.kind === "game" && gameDetail?.summary.id === top.id ? gameDetail : null;
  const id = page?.summary.id ?? 0;
  const [emu, discs, quality] = page
    ? await Promise.all([
        api.emulatorChoice(id).catch(() => null),
        api.discs(id).catch(() => [] as string[]),
        hasQuality(page.summary.systemId) ? api.gameQuality(id).catch(() => null) : null,
      ])
    : [null, [] as string[], null];
  const now: Partial<Record<MenuAction, string>> = page
    ? {
        emulator: emu?.current ?? undefined,
        disc: discs.length ? discName(currentDisc(page, discs)) : undefined,
        game_quality: quality ? biasLabel(quality.bias) : undefined,
      }
    : { system_emulator: sysEmu?.current ?? undefined };
  const isPc = gameDetail?.summary.systemId === "pcgames";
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
          quality: page ? quality !== null : !isPc,
          phone: page ? { manual: has(page.summary, "manual"), discs: discs.length > 0 } : undefined,
        }
      : undefined,
    system:
      top?.kind === "system"
        ? {
            id: top.id,
            name: systems.find((s) => s.id === top.id)?.name ?? top.id,
            emulator: !!sysEmu?.current,
          }
        : undefined,
    inCollection:
      target.game && pageCol?.kind === "custom" && gameCols.includes(pageCol.id)
        ? { id: pageCol.id, name: pageCol.name }
        : undefined,
    collection: collection
      ? { id: collection.id, kind: collection.kind, hidden: collection.hidden, name: collection.name }
      : undefined,
    list: ctl ? { sort: ctl.sort } : undefined,
    collectionsTab: ui.pages.length === 0 && ui.tab === "collections",
    showHidden: ui.showHiddenCollections,
    // Android lets no app close another: the player closes the emulator from the recent apps.
    playing: ui.capabilities?.canKillGame === false ? undefined : ui.session?.name,
    downloads: ui.downloads.items.length > 0,
  };
  const title = target.game?.name ?? (collection ? collectionName(collection) : t("menu.title"));
  const options: ChoiceOption[] = menuGroups(ctx).flatMap((g) => [
    ...(g.id === "top" ? [] : [{ id: `h:${g.id}`, label: t(`menu.group.${g.id}`), heading: true }]),
    ...g.entries
      // Nothing to choose from: a store's game has no emulator.
      .filter((id) => !page || id !== "emulator" || emu !== null)
      .map((id) => ({
        id,
        label: page ? (NOW[id]?.() ?? label(id, ctx)) : label(id, ctx),
        detail: now[id] ?? hint(id, ctx),
        icon: page ? MENU_ICONS[id] : undefined,
      })),
  ]);
  await ui.openModal({
    kind: "choice",
    menu: true,
    title,
    options,
    pick: async (a) => {
      if (page && a === "disc") {
        await pickDisc(page, discs, () => {
          ui.edited(id);
        });
        return;
      }
      await run(a as MenuAction, ctx, ctl, collection);
    },
  });
}

/** Named after what they are, not after changing them: their value is beside. */
const NOW: Partial<Record<MenuAction, () => string>> = {
  manual: () => t("game.manual"),
  emulator: () => t("menu.emulator_now"),
  disc: () => t("menu.disc_now"),
  game_quality: () => t("quality.game"),
};

function label(id: MenuAction, c: MenuCtx): string {
  if (id === "remove_from_collection") return t("menu.remove_from_collection", { name: c.inCollection?.name ?? "" });
  if (id === "scrape_system") return t("menu.scrape_system", { name: c.system?.name ?? "" });
  if (id === "system_emulator") return t("choice.emulator.title", { name: c.system?.name ?? "" });
  if (id === "stop_game") return t("menu.stop_game", { name: c.playing ?? "" });
  if (id === "downloads") return t("download.title");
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
    case "manual":
      await ui.closeModal();
      if (c.game) await ui.open({ kind: "manual", id: c.game.id });
      return;
    case "disc":
      return;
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
    case "game_quality":
      if (c.game) await openGameQuality(c.game.id, c.game.name);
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
    case "system_emulator":
      if (c.system) await ui.pickSystemEmulator(c.system.id, c.system.name);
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
    case "stop_game":
      await ui.closeModal();
      if (!(await api.stopGame().catch(() => false))) ui.notify(t("menu.stop_game.none"));
      return;
    case "downloads":
      await ui.closeModal();
      await ui.open({ kind: "downloads" });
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
    const from = ui.modal;
    const [cols, d] = await Promise.all([api.collections(true).catch(() => [] as CollectionRow[]), api.game(gameId)]);
    // Closed while the list was read: it stays closed.
    if (ui.modal !== from) return;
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
