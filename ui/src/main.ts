import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter-tight/500.css";
import "@fontsource/inter-tight/600.css";
import "@fontsource/inter-tight/700.css";
import "@fontsource/inter-tight/800.css";
import "./styles/salon.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { api } from "./lib/api";
import { setLanguage } from "./lib/i18n";
import { ui } from "./lib/ui.svelte";

async function start(): Promise<void> {
  const settings = await api.uiSettings().catch(() => null);
  setLanguage(settings?.language);
  ui.confirmEast = settings?.nintendoConfirmEast ?? true;
  ui.pauseInterface = settings?.pauseInterface ?? true;
  ui.startHidden = settings?.startHidden ?? false;
  ui.mode = (settings?.mode as typeof ui.mode | undefined) ?? "full";
  ui.saverDelayMin = settings?.screensaverDelayMin ?? 10;
  ui.showHiddenGames = settings?.showHiddenGames ?? false;
  const pad = await api.padState().catch(() => null);
  if (pad?.connected) ui.pad = { kind: pad.kind, name: pad.name };
  else
    setTimeout(async () => {
      const p = await api.padState().catch(() => null);
      if (p?.connected) ui.pad = { kind: p.kind, name: p.name };
    }, 1000);
  mount(App, { target: document.getElementById("app")! });
}

void start();
