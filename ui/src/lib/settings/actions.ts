import { api } from "../api";
import type { Btn } from "../bindings/Btn";
import type { ClientHostView } from "../bindings/ClientHostView";
import type { DeviceView } from "../bindings/DeviceView";
import type { FoundHostView } from "../bindings/FoundHostView";
import type { MoonlightPinAsk } from "../bindings/MoonlightPinAsk";
import type { PadKind } from "../bindings/PadKind";
import type { Step } from "../bindings/Step";
import type { SystemEntry } from "../bindings/SystemEntry";
import { buttonLabel } from "../glyphs";
import { plural, t } from "../i18n";
import { assignKey, keyMap, type KeyAction } from "../keymap";
import { emulatorOptions } from "../launch";
import { applyTheme } from "../theme";
import { reloadInSettings, ui } from "../ui.svelte";

/** The six digits the host shows, then the host is kept. */
async function askRemoteCode(name: string, addr: string, fingerprint: string): Promise<void> {
  await ui.askText(
    t("set.remote.client.code", { host: name }),
    "",
    async (v) => {
      try {
        const host = await api.remotePairFinish(addr, fingerprint, v.trim());
        await ui.closeModal();
        ui.settingsVersion++;
        ui.notify(t("set.remote.client.paired.toast", { name: host.name }));
        await setupMoonlight(host);
      } catch (e) {
        ui.notify(ui.errorText(e));
      }
    },
    { max: 6, hint: t("set.remote.client.code.hint") },
  );
}

/** After pairing (maquette RemoteClient, "C'est prêt"): Moonlight found or installed, then
 *  paired with the host's streamer by GameUnite, nobody types its PIN. Desktop only. */
async function setupMoonlight(host: ClientHostView): Promise<void> {
  if (ui.capabilities?.platform === "android") return;
  ui.notify(t("setup.remote.moonlight.busy"));
  let lines: string[];
  try {
    const r = await api.remoteMoonlightSetup(host.id);
    lines = [
      `✓ ${t("setup.remote.done.paired", { host: host.name })} · ${t("setup.remote.done.paired.help")}`,
      r.installedNow
        ? `✓ ${t("setup.remote.done.ml_installed")} · ${t("setup.remote.done.ml_installed.help")}`
        : `✓ ${t("setup.remote.done.ml_found")} · ${t("setup.remote.done.ml_found.help")}`,
      r.paired
        ? `✓ ${t("setup.remote.done.ml_paired", { host: host.name })} · ${t("setup.remote.done.ml_paired.help")}`
        : `✗ ${t("setup.remote.done.ml_failed")} · ${r.error ?? ""}`,
    ];
  } catch (e) {
    lines = [
      `✓ ${t("setup.remote.done.paired", { host: host.name })} · ${t("setup.remote.done.paired.help")}`,
      `✗ ${t("setup.remote.done.ml_failed")} · ${ui.errorText(e)}`,
    ];
  }
  await ui.openModal({ kind: "report", title: t("setup.remote.done.title"), text: "", lines });
}

/** On the host: a device's Moonlight waits and this PC has no login for the streamer the
 *  player installed (maquette RemoteSunshinePin): give it once, or type the PIN in its page. */
export async function askMoonlightPin(ask: MoonlightPinAsk): Promise<void> {
  const s = ask.streamer;
  await ui.openModal({
    kind: "choice",
    title: t("set.remote.pin.title", { streamer: s, client: ask.client }),
    options: [
      { id: "login", label: t("set.remote.pin.login"), detail: t("set.remote.pin.login.help") },
      {
        id: "page",
        label: t("set.remote.pin.page", { pin: ask.pin, streamer: s }),
        detail: t("set.remote.pin.page.help", { streamer: s, client: ask.client }),
      },
    ],
    pick: async (id) => {
      if (id === "page") {
        await ui.closeModal();
        await api.remoteOpenStreamerPage().catch((e) => ui.notify(ui.errorText(e)));
        return;
      }
      await ui.askText(t("set.remote.pin.user", { streamer: s }), "", async (user) => {
        await ui.askText(
          t("set.remote.pin.password", { streamer: s }),
          "",
          async (password) => {
            try {
              await api.remoteStreamerLogin(user.trim(), password, ask.pin, ask.client);
              await ui.closeModal();
              ui.notify(t("set.remote.pin.saved", { client: ask.client }));
            } catch (e) {
              ui.notify(t("set.remote.pin.refused", { streamer: s }) + " " + ui.errorText(e));
            }
          },
          { secret: true, max: 128 },
        );
      });
    },
  });
}

/** What the lines of the settings screen do besides changing a value. */
export const actions = {
  changeMode: () => ui.changeMode(),
  newCode: () => ui.newCode(),
  addToSteam: async () => {
    try {
      const n = await api.steamAddShortcut();
      ui.settingsVersion++;
      ui.notify(t("set.addToSteam.done", { n }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  startSaver: () => ui.startSaver(),
  /** Android: enables or disables the home-screen alias, then lets the system confirm. */
  setHomeApp: async () => {
    await ui.openModal({
      kind: "choice",
      title: t("set.homeApp"),
      options: [
        { id: "on", label: t("set.homeApp.on") },
        { id: "off", label: t("set.homeApp.off") },
      ],
      pick: async (id) => {
        await ui.closeModal();
        try {
          await api.setHomeApp(id === "on");
          ui.notify(t("set.homeApp.done"));
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    });
  },
  /** A dialog with lines of text (scripts report, unreadable files). */
  report: (title: string, text: string, lines: string[]) => ui.openModal({ kind: "report", title, text, lines }),
  openFolder: async (which: "config" | "logs" | "scripts" | "themes") => {
    try {
      await api.openFolder(which);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  notify: (text: string) => ui.notify(text),
  openSystemsEditor: () => ui.open({ kind: "systems_editor" }),
  openHomeEditor: () => ui.open({ kind: "home_editor" }),
  openScraper: () => ui.open({ kind: "scraper" }),
  openEmulators: () => ui.open({ kind: "emulators" }),
  openSystemFiles: () => ui.open({ kind: "system_files" }),
  openRoots: () => ui.open({ kind: "roots" }),
  openImportFrontend: () => ui.open({ kind: "import_frontend" }),
  openUnrecognised: () => ui.open({ kind: "unrecognised" }),
  openOrganise: (rootId: string) => ui.open({ kind: "organise", rootId }),
  openPlayers: () => ui.open({ kind: "players" }),
  openSetup: (step: Step) => ui.open({ kind: "setup", only: step }),
  /** Forgets the setup progress, then opens the setup from the first step. */
  resetSetup: async () => {
    if (!(await ui.confirm(t("setup.run.confirm"), t("setup.run.yes")))) return;
    try {
      await api.setupReset();
      ui.settingsVersion++;
      await ui.open({ kind: "setup" });
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** An ordered list (sources, regions, languages): A moves the entry picked to the top. */
  reorderList: async (path: string, title: string, current: string[], label: (v: string) => string) => {
    const show = async (list: string[]): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        options: list.map((v, i) => ({
          id: v,
          label: `${i + 1}. ${label(v)}`,
          detail: i ? t("set.list.top") : undefined,
        })),
        pick: async (id) => {
          const next = [id, ...list.filter((x) => x !== id)];
          if (await ui.setSetting(path, next)) await show(next);
        },
      });
    };
    await show(current);
  },
  /** A set of words (media kinds, fields): A ticks or unticks. */
  toggleList: async (path: string, title: string, all: { value: string; label: string }[], current: string[]) => {
    const show = async (cur: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        keep,
        options: all.map((o) => ({ id: o.value, label: o.label, on: cur.includes(o.value) })),
        pick: async (id) => {
          const next = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id];
          if (await ui.setSetting(path, next)) await show(next, id);
        },
      });
    };
    await show(current);
  },
  resetHome: async () => {
    if (!(await ui.confirm(t("homeedit.reset.confirm"), t("homeedit.reset")))) return;
    try {
      await api.resetHome();
      ui.homeVersion++;
      ui.settingsVersion++;
      ui.notify(t("homeedit.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  openSub: (sub: string, title: string) => ui.open({ kind: "settings_sub", sub, title }),
  openLicenses: () => ui.open({ kind: "licenses" }),
  /** A copy of the active theme, then switched to it. */
  duplicateTheme: (from: string, name: string) =>
    ui.askText(
      t("theme.dup.title"),
      t("theme.dup.name", { name }),
      async (v) => {
        try {
          const id = await api.duplicateTheme(from, v);
          await ui.closeModal();
          if (await ui.setSetting("display.theme", id)) {
            ui.settingsVersion++;
            ui.notify(t("theme.dup.done", { name: v }));
          }
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
      40,
    ),
  /** One value of the active (user) theme; the interface follows at once. */
  themeValue: async (path: string, value: unknown) => {
    const id = ui.theme?.id;
    if (!id) return;
    try {
      const v = await api.setThemeValue(id, path, value);
      applyTheme(v);
      ui.theme = v;
      ui.homeVersion++;
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** A list of values for a theme line; `set` applies the one picked. */
  themeChoice: (
    title: string,
    options: { value: unknown; label: string; on: boolean }[],
    set: (v: unknown) => Promise<void>,
  ) =>
    ui.openModal({
      kind: "choice",
      title,
      options: options.map((o, i) => ({ id: String(i), label: o.label, on: o.on })),
      pick: async (id) => {
        await ui.closeModal();
        await set(options[Number(id)].value);
      },
    }),
  deleteTheme: async (id: string, name: string) => {
    if (!(await ui.confirm(t("theme.delete.confirm", { name }), t("theme.delete.yes")))) return;
    try {
      await api.deleteTheme(id);
      ui.applySettings(await api.settings());
      await ui.reloadTheme();
      ui.settingsVersion++;
      ui.notify(t("theme.delete.done", { name }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** The next button pressed on any pad does `action` on this kind of pad (swapped). */
  capturePad: (kind: PadKind, action: string) =>
    ui.openModal({
      kind: "capture",
      title: t("capture.pad", { action: t(`set.action.${action}`) }),
      target: "pad",
      done: async (btn) => {
        try {
          ui.inputMap = await api.remapPad(kind, action, btn);
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
    }),
  resetPad: async (kind: PadKind) => {
    try {
      ui.inputMap = await api.resetPad(kind);
      ui.notify(t("set.pad.reset.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** The next key typed does `action` alone. */
  captureKey: (action: KeyAction) =>
    ui.openModal({
      kind: "capture",
      title: t("capture.key", { action: t(`set.action.${action}`) }),
      target: "key",
      done: async (key) => {
        await ui.setSetting("input.keyboard", assignKey(keyMap(ui.settings?.input.keyboard), action, key));
      },
    }),
  resetKeys: () => ui.setSetting("input.keyboard", {}),
  /** Two distinct buttons, one after the other. */
  pickExitButtons: async (labels: PadKind, buttons: Btn[]) => {
    const pick = (title: string, without: Btn | null, done: (b: Btn) => void | Promise<void>) =>
      ui.openModal({
        kind: "choice",
        title,
        options: buttons.filter((b) => b !== without).map((b) => ({ id: b, label: buttonLabel(labels, b) })),
        pick: (id) => done(id as Btn),
      });
    await pick(t("set.exitButtons.first"), null, (a) =>
      pick(t("set.exitButtons.second"), a, async (b) => {
        await ui.closeModal();
        await ui.setSetting("input.exitButtons", [a, b]);
      }),
    );
  },
  reimport: async () => {
    await api.reimport();
    ui.importing = true;
    ui.notify(t("set.reimport.started"));
  },
  /** The name other devices see; empty puts the computer name back. */
  editRemoteName: async (current: string | null) => {
    await ui.askText(
      t("set.remote.name"),
      current ?? "",
      async (v) => {
        if (await ui.setSetting("remote.hostName", v.trim() || null)) await ui.closeModal();
      },
      { max: 60, allowEmpty: true, hint: t("set.remote.name.default") },
    );
  },
  removeRemoteDevice: async (d: DeviceView) => {
    if (!(await ui.confirm(t("set.remote.remove.confirm", { name: d.name }), t("set.remote.remove")))) return;
    try {
      await api.remoteRevoke(d.id);
      ui.settingsVersion++;
      ui.notify(t("set.remote.removed", { name: d.name }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  openAppSettings: async () => {
    await api.androidOpenAppSettings().catch((e) => ui.notify(ui.errorText(e)));
  },
  /** Paired host found on the network: ask its code, then keep it. */
  pairRemoteHost: async (host: FoundHostView) => {
    try {
      await api.remotePairStart(host.addr, host.fingerprint);
      await askRemoteCode(host.name, host.addr, host.fingerprint);
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** A host on a network without multicast: address, then fingerprint, then code. */
  addRemoteByAddress: async () => {
    await ui.askText(
      t("set.remote.client.address"),
      "",
      async (v) => {
        const addr = v.trim().includes(":") ? v.trim() : `${v.trim()}:47800`;
        try {
          const fingerprint = await api.remoteFingerprint(addr);
          await api.remotePairStart(addr, fingerprint);
          await ui.closeModal();
          await askRemoteCode(addr, addr, fingerprint);
        } catch (e) {
          ui.notify(ui.errorText(e));
        }
      },
      { max: 80 },
    );
  },
  forgetRemoteHost: async (host: ClientHostView) => {
    if (!(await ui.confirm(t("set.remote.client.forget.confirm", { name: host.name }), t("set.remote.client.forget"))))
      return;
    try {
      await api.remoteForget(host.id);
      ui.settingsVersion++;
      ui.notify(t("set.remote.client.forgot", { name: host.name }));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** Prepares this PC (firewall, the app in Apollo/Sunshine, Wake-on-LAN): one Windows administrator prompt. */
  addToApollo: async () => {
    const before = await api.remoteApolloStatus().catch(() => null);
    const confirm =
      before && !before.installed && before.canInstall
        ? "set.remote.apollo.confirm_install"
        : "set.remote.apollo.confirm";
    if (!(await ui.confirm(t(confirm), t("set.remote.apollo.add")))) return;
    try {
      const st = await api.remoteAddApollo();
      ui.settingsVersion++;
      ui.notify(t(st.ready ? "set.remote.apollo.done" : "set.remote.apollo.notdone"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  /** A list of words in settings.json (`launch.selfExitEmulators`): A removes, "Add…" types. */
  editList: async (path: string, title: string, current: string[], canAdd = true) => {
    const show = async (list: string[]): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title,
        options: [
          ...list.map((v) => ({ id: `x:${v}`, label: v, detail: t("set.list.remove") })),
          ...(canAdd ? [{ id: "add", label: t("set.list.add") }] : []),
        ],
        pick: async (id) => {
          if (id === "add") {
            await ui.askText(title, "", async (v) => {
              const next = [...list.filter((x) => x !== v.toLowerCase()), v.toLowerCase()];
              if (await ui.setSetting(path, next)) await show(next);
            });
            return;
          }
          const next = list.filter((x) => x !== id.slice(2));
          if (await ui.setSetting(path, next)) await show(next);
        },
      });
    };
    await show(current);
  },
  /** A folder typed with the keyboard, or "detect automatically" (null). */
  editPath: async (path: string, title: string, current: string | null) => {
    await ui.openModal({
      kind: "choice",
      title,
      options: [
        { id: "type", label: t("set.path.type"), detail: current ?? undefined },
        { id: "auto", label: t("set.path.auto"), on: current === null },
      ],
      pick: async (id) => {
        if (id === "auto") {
          await ui.closeModal();
          await ui.setSetting(path, null);
          return;
        }
        await ui.askText(
          title,
          current ?? "",
          async (v) => {
            if (await ui.setSetting(path, v)) await ui.closeModal();
          },
          260,
        );
      },
    });
  },
  /** Settings › Emulators › Emulator per system: a console, then its emulator. */
  systemEmulators: async (systems: SystemEntry[]) => {
    await ui.openModal({
      kind: "choice",
      title: t("set.emulators"),
      options: systems.filter((s) => !s.hidden).map((s) => ({ id: s.id, label: s.fullName })),
      pick: async (id) => {
        const choice = await api.systemEmulatorChoice(id).catch(() => null);
        if (!choice) {
          ui.notify(t("set.emulators.none"));
          return;
        }
        await ui.openModal({
          kind: "choice",
          title: t("set.emulators.for", { name: systems.find((s) => s.id === id)?.fullName ?? id }),
          options: emulatorOptions(choice),
          pick: async (label) => {
            try {
              await api.setSystemEmulator(id, label || null);
            } catch (e) {
              ui.notify(ui.errorText(e));
            }
            await ui.closeModal();
          },
        });
      },
    });
  },
  /** Collections shown in Kid mode: A ticks or unticks; none ticked = all. */
  kidCollections: async (all: { name: string; label: string }[], current: string[]) => {
    const show = async (list: string[], keep?: string): Promise<void> => {
      await ui.openModal({
        kind: "choice",
        title: t("set.kid.collections"),
        keep,
        options: all.map((c) => ({ id: c.name, label: c.label, on: list.includes(c.name) })),
        pick: async (name) => {
          const next = list.includes(name) ? list.filter((x) => x !== name) : [...list, name];
          if (await ui.setSetting("kid.collections", next)) await show(next, name);
        },
      });
    };
    await show(current);
  },
  /** Runs the scripts of an event now (after a confirmation) and shows what they did. */
  testEvent: async (event: string, scripts: string[]) => {
    if (!scripts.length) {
      ui.notify(t("set.events.none"));
      return;
    }
    if (!(await ui.confirm(t("set.events.confirm", { n: scripts.length, event }), t("set.events.run")))) return;
    try {
      const runs = await api.testEvent(event);
      const lines = runs.map((r) =>
        [
          r.script,
          r.error
            ? t("set.events.error", { e: r.error })
            : r.timedOut
              ? t("set.events.timeout")
              : t("set.events.code", { c: r.exitCode ?? "?" }),
          ...r.toasts.map((m) => `  « ${m} »`),
        ].join(" · "),
      );
      await ui.openModal({ kind: "report", title: t("set.events.report", { event }), text: "", lines });
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  checkUpdate: async () => {
    let u: Awaited<ReturnType<typeof api.checkUpdate>>;
    try {
      u = await api.checkUpdate();
    } catch (e) {
      // The network's own words (English, technical) are in the log: here, what to do.
      const text = ui.errorText(e);
      ui.notify(text === String(e) ? t("error.update_check") : text);
      return;
    }
    try {
      if (!u) {
        ui.notify(t("error.update_none"));
        return;
      }
      const android = ui.capabilities?.platform === "android";
      const found = android ? t("android.update.found", { v: u.version }) : t("set.update.found", { v: u.version });
      if (await ui.confirm(found, t("set.update.install"))) {
        ui.notify(t(android ? "android.update.installing" : "set.update.installing"));
        await api.installUpdate();
      }
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  resetSettings: async () => {
    if (!(await ui.confirm(t("set.reset.confirm"), t("set.reset.yes")))) return;
    try {
      const before = ui.settings?.language;
      const r = await api.resetSettings();
      ui.applySettings(r.settings);
      ui.inputMap = await api.inputMap();
      await ui.reloadTheme();
      if (r.reimport) ui.importing = true;
      ui.notify(t("set.reset.done"));
      if (before !== r.settings.language) reloadInSettings();
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  },
  plural,
  t,
};

export type Actions = typeof actions;
