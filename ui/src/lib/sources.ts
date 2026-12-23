/** Where a game can be played from: this device or a paired PC (D49), and which copy (D50). */
import type { ClientHostView } from "./bindings/ClientHostView";
import type { GameCopy } from "./bindings/GameCopy";
import type { GameDetail } from "./bindings/GameDetail";
import { splitCopy } from "./format";
import { t } from "./i18n";
import type { ChoiceOption } from "./launch";
import { storeLabel } from "./launch";
import { hostState } from "./remote";

export type Place = "local" | "remote";
export type Source = {
  /** The copy: its own row in the library. */
  game: number;
  place: Place;
  /** Which copy it is: its store, its region; empty when nothing tells it apart. */
  copy: string;
  /** What runs it, whether it is there. */
  detail: string;
  installed: boolean;
  /** Name of the PC, for `remote`. */
  host: string;
};

const PHONE = "M8 3h8a1 1 0 011 1v16a1 1 0 01-1 1H8a1 1 0 01-1-1V4a1 1 0 011-1zM11 18h2";
const SCREEN = "M4 5h16v11H4zM8 20h8M12 16v4";
const DOWN = "M12 4v11M7 10l5 5 5-5M5 20h14";

/** The game alone, as the copy it is. */
function itself(d: GameDetail): GameCopy {
  return {
    id: d.summary.id,
    label: splitCopy(d.summary.name)[1].replace(/^\(|\)$/g, ""),
    installed: d.summary.installed !== false,
    remote: d.remote,
    storeKey: d.storeKey,
    playFrom: d.playFrom,
    localRunner: d.localRunner,
  };
}

/** The places of a game and of its copies, this device first. `emulator`: what runs a copy here. */
export function sourcesOf(
  d: GameDetail,
  hosts: ClientHostView[],
  emulator: (id: number) => string | null | undefined,
): Source[] {
  const pc = d.summary.systemId === "pcgames" || d.summary.systemId === "windows";
  const local: Source[] = [];
  const remote: Source[] = [];
  for (const c of d.copies?.length ? d.copies : [itself(d)]) {
    const copy = pc ? (c.storeKey ? storeLabel(c.storeKey) : "") : c.label;
    const here = !c.remote || c.remote.alt;
    if (here || c.localRunner) {
      const installed = !here || c.installed;
      const runs = c.localRunner ?? emulator(c.id) ?? (pc ? t("game.from.installed") : "");
      local.push({
        game: c.id,
        place: "local",
        copy,
        installed,
        detail: installed ? runs : t("game.from.owned"),
        host: "",
      });
    }
    if (c.remote) {
      const h = hosts.find((x) => x.id === c.remote?.host);
      // The copy here says nothing of whether the PC still has its own.
      const installed = c.remote.alt || c.installed;
      remote.push({
        game: c.id,
        place: "remote",
        copy,
        installed,
        detail: [installed ? "" : t("game.from.owned"), h ? t(`set.remote.client.${hostState(h)}`) : ""]
          .filter(Boolean)
          .join(" · "),
        host: h?.name ?? c.remote.host,
      });
    }
  }
  return [...local, ...remote.sort((a, b) => a.host.localeCompare(b.host))];
}

/** The one Play starts, among the places of the copy shown (`game`): the player's choice, else
 * their setting, else the first. */
export function currentSource(list: Source[], game: number, chosen: Place | null, prefer: Place): Source | undefined {
  const own = list.filter((s) => s.game === game);
  return own.find((s) => s.place === chosen) ?? own.find((s) => s.place === prefer) ?? own[0];
}

/** "This device · Steam", "PC-Salon · Steam". */
export function sourceLabel(s: Source): string {
  return [s.place === "local" ? t("game.from.here") : s.host, s.copy].filter(Boolean).join(" · ");
}

export const sourceId = (s: Source) => `${s.game}:${s.place}`;

/** The lines of "Where to play", under one heading per device. `phone`: this device is one. */
export function sourceOptions(list: Source[], current: Source | undefined, phone: boolean): ChoiceOption[] {
  return list.flatMap((s, i) => {
    const head = i === 0 || list[i - 1].place !== s.place || list[i - 1].host !== s.host;
    const line: ChoiceOption = {
      id: sourceId(s),
      label: s.copy || (s.place === "local" ? t("game.from.here") : s.host),
      sub: s.detail || undefined,
      detail: s.installed ? undefined : t("game.from.to_install"),
      icon: !s.installed ? DOWN : phone && s.place === "local" ? PHONE : SCREEN,
      on: s === current,
    };
    if (!head) return [line];
    return [
      {
        id: `h:${sourceId(s)}`,
        label: s.place === "local" ? t("game.from.on_here") : t("game.from.on_host", { host: s.host }),
        heading: true,
      },
      line,
    ];
  });
}
