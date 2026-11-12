import { api } from "../api";
import { t } from "../i18n";
import { ui } from "../ui.svelte";

/** What the lines of the settings screen do besides changing a value. */
export const actions = {
  changeMode: () => ui.changeMode(),
  newCode: () => ui.newCode(),
  startSaver: () => ui.startSaver(),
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
  t,
};

export type Actions = typeof actions;
