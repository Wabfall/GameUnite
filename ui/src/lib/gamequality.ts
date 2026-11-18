import { api } from "./api";
import type { GameQuality } from "./bindings/GameQuality";
import type { GameQualityOptions } from "./bindings/GameQualityOptions";
import { t } from "./i18n";
import { ui } from "./ui.svelte";

export type QualityLine = "quality" | "widescreen" | "fps60";
export type QualityEntry = { id: QualityLine; label: string; value: string };

/** Native Android apps: their icon is both their cover and their logo. */
export function isNativeApp(systemId: string): boolean {
  return systemId === "androidgames" || systemId === "androidapps";
}

/** Store games and native Android apps run without an emulator: no quality to choose. */
export function hasQuality(systemId: string): boolean {
  return systemId !== "pcgames" && !isNativeApp(systemId);
}

const onOff = (v: boolean) => t(v ? "common.on" : "common.off");

/** Smoother / Automatic / Prettier. */
export function biasLabel(bias: number): string {
  return t(bias > 0 ? "quality.prettier" : bias < 0 ? "quality.smoother" : "quality.auto");
}

/** Lines of a game's quality dialog. `widescreenDefault` is Settings › Default quality › Widescreen,
 * which a game without its own choice (`null`) follows. */
export function qualityEntries(q: GameQuality, has: GameQualityOptions, widescreenDefault: boolean): QualityEntry[] {
  const def = (value: string) => t("quality.default", { value });
  const out: QualityEntry[] = [
    { id: "quality", label: t("quality.game"), value: q.bias === 0 ? def(biasLabel(0)) : biasLabel(q.bias) },
  ];
  if (has.widescreen) {
    out.push({
      id: "widescreen",
      label: t("quality.widescreen"),
      value: q.widescreen === null ? def(onOff(widescreenDefault)) : onOff(q.widescreen),
    });
  }
  if (has.fps60) out.push({ id: "fps60", label: t("quality.fps60"), value: onOff(q.fps60) });
  return out;
}

/** The dialog "Quality: <game>" (quick menu and game page). It opens again on the changed line;
 * `after` runs after each saved change (the game page refreshes its chip). */
export async function openGameQuality(
  id: number,
  name: string,
  after?: () => void | Promise<void>,
  keep?: QualityLine,
): Promise<void> {
  let q: GameQuality;
  let has: GameQualityOptions;
  try {
    [q, has] = await Promise.all([
      api.gameQuality(id),
      // An emulator GameUnite does not know offers no patches: Quality alone.
      api.gameQualityOptions(id).catch(() => ({ widescreen: false, fps60: false })),
    ]);
  } catch (e) {
    ui.notify(ui.errorText(e));
    return;
  }
  const wsDefault = !!ui.settings?.quality.widescreen;
  const save = async (next: GameQuality, line: QualityLine) => {
    try {
      await api.setGameQuality(id, next);
      ui.edited(id);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
    try {
      await after?.();
    } catch {
      /* refresh only: a failed refresh does not make the save fail */
    }
    await openGameQuality(id, name, after, line);
  };
  await ui.openModal({
    kind: "choice",
    title: t("quality.title", { name }),
    keep,
    options: qualityEntries(q, has, wsDefault).map((e) => ({ id: e.id, label: e.label, detail: e.value })),
    pick: async (line) => {
      if (line === "quality") {
        await ui.openModal({
          kind: "choice",
          title: t("quality.game"),
          options: [-1, 0, 1].map((b) => ({ id: String(b), label: biasLabel(b), on: q.bias === b })),
          pick: (v) => save({ ...q, bias: Number(v) }, "quality"),
        });
      } else if (line === "widescreen") {
        const choices: [string, boolean | null, string][] = [
          ["default", null, t("quality.widescreen.default_choice", { value: onOff(wsDefault) })],
          ["on", true, onOff(true)],
          ["off", false, onOff(false)],
        ];
        await ui.openModal({
          kind: "choice",
          title: t("quality.widescreen"),
          options: choices.map(([cid, v, label]) => ({ id: cid, label, on: q.widescreen === v })),
          pick: (cid) => save({ ...q, widescreen: choices.find((c) => c[0] === cid)?.[1] ?? null }, "widescreen"),
        });
      } else if (line === "fps60") {
        if (!q.fps60 && !(await ui.confirm(t("quality.fps60.warning"), t("quality.fps60")))) {
          await openGameQuality(id, name, after, "fps60");
          return;
        }
        await save({ ...q, fps60: !q.fps60 }, "fps60");
      }
    },
  });
}
