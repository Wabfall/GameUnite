import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter-tight/500.css";
import "@fontsource/inter-tight/600.css";
import "@fontsource/inter-tight/700.css";
import "@fontsource/inter-tight/800.css";
import "./styles/salon.css";
import "./styles/redesign.css";
import "./styles/formats.css";
import "./styles/touch.css";
import "./styles/phone.css";
import "./styles/paged.css";
import "./styles/lists.css";
import "./styles/system.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { api } from "./lib/api";
import { applyDisplay } from "./lib/display";
import { loadLanguage, setLanguage, setPlatform, t } from "./lib/i18n";
import { applyFormat } from "./lib/screen";
import { applyTheme } from "./lib/theme";
import { ui } from "./lib/ui.svelte";

async function start(): Promise<void> {
  const [settings, full, theme, map, caps] = await Promise.all([
    api.uiSettings().catch(() => null),
    api.settings().catch(() => null),
    api.theme().catch(() => null),
    api.inputMap().catch(() => null),
    api.capabilities().catch(() => null),
  ]);
  // A file that cannot be read leaves the interface in English rather than without a screen.
  await loadLanguage(settings?.language).catch(() => {});
  setLanguage(settings?.language);
  ui.confirmEast = settings?.nintendoConfirmEast ?? true;
  ui.pauseInterface = settings?.pauseInterface ?? true;
  ui.startHidden = settings?.startHidden ?? false;
  ui.mode = (settings?.mode as typeof ui.mode | undefined) ?? "full";
  ui.saverDelayMin = settings?.screensaverDelayMin ?? 10;
  ui.showHiddenGames = settings?.showHiddenGames ?? false;
  if (full) ui.applySettings(full);
  if (theme) {
    applyTheme(theme);
    ui.theme = theme;
  }
  if (map) ui.inputMap = map;
  if (caps) ui.capabilities = caps;
  setPlatform(caps?.platform);
  const pad = await api.padState().catch(() => null);
  if (pad?.connected) ui.pad = { kind: pad.kind, name: pad.name };
  else
    setTimeout(async () => {
      const p = await api.padState().catch(() => null);
      if (p?.connected) ui.pad = { kind: p.kind, name: p.name };
    }, 1000);
  ui.format = applyFormat();
  // The gallery (e2e/gallery) opens the screens one by one: only the page it loads defines this.
  (window as { __GU_GALLERY__?: (state: typeof ui) => void }).__GU_GALLERY__?.(ui);
  mount(App, { target: document.getElementById("app")! });
  hideSplash();
  if (theme?.warning) ui.notify(t("theme.broken"));
  window.addEventListener("resize", () => {
    ui.format = applyFormat();
    if (ui.settings) applyDisplay(ui.settings.display);
  });
}

/** The loading screen of index.html, once the interface is drawn. */
function hideSplash(): void {
  const s = document.getElementById("splash");
  if (!s) return;
  requestAnimationFrame(() => s.classList.add("out"));
  setTimeout(() => s.remove(), 400);
}

void start().catch(hideSplash);
