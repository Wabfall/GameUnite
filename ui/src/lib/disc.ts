import { api } from "./api";
import type { GameDetail } from "./bindings/GameDetail";
import { discName } from "./launch";
import { t } from "./i18n";
import { ui } from "./ui.svelte";

/** The disc Play starts; null: the whole playlist. */
export function currentDisc(d: GameDetail, discs: string[]): string | null {
  // Without a playlist there is no "all discs": the game starts with its own file.
  return d.discChoice ?? (d.path.toLowerCase().endsWith(".m3u") ? null : (discs[0] ?? null));
}

/** The dialog that picks the disc; `after` once it is saved. */
export async function pickDisc(d: GameDetail, discs: string[], after: () => void | Promise<void>): Promise<void> {
  const current = currentDisc(d, discs);
  const playlist = d.path.toLowerCase().endsWith(".m3u");
  await ui.openModal({
    kind: "choice",
    title: t("choice.disc.title"),
    options: [
      ...(playlist ? [{ id: "", label: discName(null), on: !current }] : []),
      ...discs.map((x) => ({ id: x, label: discName(x), on: x === current })),
    ],
    pick: async (disc) => {
      try {
        await api.setDisc(d.summary.id, disc || null);
        await after();
      } catch (e) {
        ui.notify(String(e));
      }
      await ui.closeModal();
    },
  });
}
