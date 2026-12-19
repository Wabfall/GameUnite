// The four tiles of "Partager ce PC" (maquette RemoteHost), from what the host found.

import type { ApolloStatus } from "./bindings/ApolloStatus";
import { t } from "./i18n";

export type HostTile = {
  id: "stream" | "app" | "firewall" | "wake";
  label: string;
  detail: string;
  pill: string;
  state: "ok" | "todo" | "warn";
  /** "Préparer ce PC" does it. */
  todo: boolean;
};

export function hostTiles(st: ApolloStatus): HostTile[] {
  const name = st.name ?? "Apollo";
  const ready = t("set.remote.apollo.present");
  const tiles: HostTile[] = [];
  if (st.installed) {
    tiles.push({
      id: "stream",
      label: t("setup.host.stream"),
      detail: t("setup.host.stream.found", { name }),
      pill: t("setup.host.pill.found"),
      state: "ok",
      todo: false,
    });
  } else if (st.canInstall) {
    tiles.push({
      id: "stream",
      label: t("setup.host.stream"),
      detail: t("setup.host.stream.install"),
      pill: t("setup.host.pill.install"),
      state: "todo",
      todo: true,
    });
  } else {
    tiles.push({
      id: "stream",
      label: t("setup.host.stream"),
      detail: t("setup.host.stream.guide"),
      pill: t("setup.host.pill.missing"),
      state: "warn",
      todo: false,
    });
  }
  // Without a streamer GameUnite can install, nothing else can be done yet.
  const can = st.installed || st.canInstall;
  tiles.push({
    id: "app",
    label: t("setup.host.app"),
    detail: t("setup.host.app.help", { name }),
    pill: st.appPresent ? ready : t("setup.host.pill.todo"),
    state: st.appPresent ? "ok" : "todo",
    todo: can && !st.appPresent,
  });
  // Windows only: the firewall is read there, and Wake-on-LAN is set with it.
  if (st.firewallOpen !== null) {
    tiles.push({
      id: "firewall",
      label: t("setup.host.firewall"),
      detail: t("setup.host.firewall.help"),
      pill: st.firewallOpen ? ready : t("setup.host.pill.todo"),
      state: st.firewallOpen ? "ok" : "todo",
      todo: !st.firewallOpen,
    });
    tiles.push({
      id: "wake",
      label: t("setup.host.wake"),
      detail: t("setup.host.wake.help"),
      pill: st.ready ? ready : t("setup.host.pill.enable"),
      state: st.ready ? "ok" : "todo",
      todo: !st.ready,
    });
  }
  return tiles;
}
