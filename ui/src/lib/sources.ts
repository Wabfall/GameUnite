/** Where a game can be played from: this device, or a paired PC (D49). */
import type { ClientHostView } from "./bindings/ClientHostView";
import type { GameDetail } from "./bindings/GameDetail";
import { splitCopy } from "./format";
import { t } from "./i18n";
import type { ChoiceOption } from "./launch";
import { storeLabel } from "./launch";
import { hostState } from "./remote";

export type Place = "local" | "remote";
export type Source = {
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

/** The places of a game, this device first. */
export function sourcesOf(d: GameDetail, hosts: ClientHostView[], emulator: string | null): Source[] {
  const g = d.summary;
  const pc = g.systemId === "pcgames";
  const copy = pc ? (d.storeKey ? storeLabel(d.storeKey) : "") : splitCopy(g.name)[1].replace(/^\(|\)$/g, "");
  const out: Source[] = [];
  const here = !d.remote || d.remote.alt;
  if (here || d.localRunner) {
    const installed = !here || g.installed !== false;
    out.push({
      place: "local",
      copy,
      installed,
      detail: installed ? (d.localRunner ?? emulator ?? (pc ? t("game.from.installed") : "")) : t("game.from.owned"),
      host: "",
    });
  }
  if (d.remote) {
    const h = hosts.find((x) => x.id === d.remote?.host);
    // The copy here says nothing of whether the PC still has its own.
    const installed = d.remote.alt || g.installed !== false;
    out.push({
      place: "remote",
      copy,
      installed,
      detail: [installed ? "" : t("game.from.owned"), h ? t(`set.remote.client.${hostState(h)}`) : ""]
        .filter(Boolean)
        .join(" · "),
      host: h?.name ?? d.remote.host,
    });
  }
  return out;
}

/** The one Play starts: the player's choice for this game, else their setting, else the first. */
export function currentSource(list: Source[], chosen: Place | null, prefer: Place): Source | undefined {
  return list.find((s) => s.place === chosen) ?? list.find((s) => s.place === prefer) ?? list[0];
}

/** "This device · Steam", "PC-Salon · Steam". */
export function sourceLabel(s: Source): string {
  return [s.place === "local" ? t("game.from.here") : s.host, s.copy].filter(Boolean).join(" · ");
}

/** The lines of "Where to play", under one heading per device. */
export function sourceOptions(list: Source[], current: Source | undefined): ChoiceOption[] {
  return list.flatMap((s) => [
    {
      id: `h:${s.place}`,
      label: s.place === "local" ? t("game.from.on_here") : t("game.from.on_host", { host: s.host }),
      heading: true,
    },
    {
      id: s.place,
      label: s.copy || (s.place === "local" ? t("game.from.here") : s.host),
      sub: s.detail || undefined,
      detail: s.installed ? undefined : t("game.from.to_install"),
      icon: !s.installed ? DOWN : s.place === "local" ? PHONE : SCREEN,
      on: s === current,
    },
  ]);
}
