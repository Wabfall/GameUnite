// Every screen of the gallery: one entry per view or dialog, and per state worth seeing. It is
// also the list `npm run reference:check` compares with the interface's code, so a new view cannot
// be forgotten. Plain data and functions, no runtime import from Playwright: Node loads it too.
import type { Text } from "./devices.ts";
import * as A from "./answers.ts";

/** What an entry can do to reach its screen (gallery.spec.ts). */
export interface Stage {
  /** The device shown is an Android one. */
  readonly android: boolean;
  readonly touch: boolean;
  /** What the core answers to a command from now on; `byArg` picks the answer from an argument. */
  answer(command: string, value: unknown): Promise<void>;
  answerBy(command: string, arg: string, values: Record<string, unknown>): Promise<void>;
  /** The command fails with this error. */
  fail(command: string, error: unknown): Promise<void>;
  /** The real answer with these fields changed (`summary.installed` reaches inside). */
  patch(command: string, fields: Record<string, unknown>): Promise<void>;
  tab(id: "home" | "systems" | "collections" | "favorites" | "search"): Promise<void>;
  open(page: Record<string, unknown>): Promise<void>;
  /** The settings, on one section. */
  section(id: string): Promise<void>;
  modal(modal: Record<string, unknown>): Promise<void>;
  /** Sets fields of the interface's state. */
  set(fields: Record<string, unknown>): Promise<void>;
  /** Calls a method of the interface's state. */
  call(method: string, ...args: unknown[]): Promise<void>;
  emit(event: string, payload: unknown): Promise<void>;
  /** Waits until it is on screen and nothing moves any more. */
  shown(selector: string): Promise<void>;
  nav(...commands: string[]): Promise<void>;
  click(selector: string): Promise<void>;
  /** The id of a game of the made-up library. */
  game(name: string): Promise<number>;
  collection(index: number): Promise<number>;
}

export interface Screen {
  id: string;
  /** File of the view or dialog in `ui/src` it shows, without its extension. */
  shows: string | string[];
  group: keyof typeof GROUPS;
  title: Text;
  /** Devices it exists on (all of them by default). */
  only?: "pc" | "android";
  /** Only phones have it. */
  phone?: boolean;
  /** Something that must be on screen before the picture. */
  ready: string;
  go: (s: Stage) => Promise<void>;
}

export const GROUPS = {
  browse: { en: "Browse", fr: "Parcourir" },
  game: { en: "A game", fr: "Un jeu" },
  play: { en: "Play", fr: "Jouer" },
  emulators: { en: "Emulators", fr: "Émulateurs" },
  remote: { en: "Remote play", fr: "Jouer à distance" },
  library: { en: "Library", fr: "Bibliothèque" },
  settings: { en: "Settings", fr: "Réglages" },
  setup: { en: "First start", fr: "Premier démarrage" },
  dialogs: { en: "Dialogs", fr: "Fenêtres" },
} satisfies Record<string, Text>;

const VIEW = "#views > .view:not([hidden])";
const GAME = "Lantern Valley";

/** A setup half-way: every screen before this one answered. */
async function setup(s: Stage, screen: string): Promise<void> {
  const order = ["welcome", "profile", "stores", "roms", "emulators", "remote", "host", "startup"];
  const done = order.slice(0, order.indexOf(screen === "summary" ? "startup" : screen));
  const ways = s.android ? ["emulation", "android", "remote"] : ["pc", "emulation", "remote", "host"];
  await s.answer("setup_state", {
    steps: Object.fromEntries(done.map((step) => [step, { status: "done", at: 0 }])),
    answers: {},
  });
  await s.answerBy("setup_step_info", "step", {
    welcome: { language: null, pad: null, padKind: null },
    profile: { chosen: screen === "profile" ? [] : ways },
    existing: s.android
      ? { found: false, location: null, games: 0, import: false, sync: false, frontends: [] }
      : A.setupExisting,
    stores: A.setupStores,
    roms: s.android ? { candidates: [], scratchSystems: [], pickSaf: true } : A.setupRoms,
    emulators: s.android ? A.setupCores : A.setupEmulators,
    bios: A.setupBios,
    remote: { found: A.foundHosts, paired: [A.pairedHosts[0]] },
    host: A.setupHost,
    startup: { startWithWindows: true, fullscreen: true },
    summary: s.android
      ? { ...A.setupSummary, facts: { ...A.setupSummary.facts, stores: [], sharing: false } }
      : A.setupSummary,
  });
  await s.open({ kind: "setup" });
}

const setupScreen = (id: string, title: Text, only?: Screen["only"]): Screen => ({
  id: `setup.${id}`,
  shows: ["views/Setup", `components/setup/${id[0].toUpperCase()}${id.slice(1)}`],
  group: "setup",
  title,
  only,
  ready: `.setup-body[data-screen="${id}"] .setup-main > *`,
  go: (s) => setup(s, id),
});

const section = (id: string, title: Text, only?: Screen["only"]): Screen => ({
  id: `settings.${id}`,
  shows: "views/Settings",
  group: "settings",
  title,
  only,
  ready: `${VIEW} .set-panel .set-item`,
  go: (s) => s.section(id),
});

export const SCREENS: Screen[] = [
  // Browse
  {
    id: "home",
    shows: "views/Home",
    group: "browse",
    title: { en: "Home", fr: "Accueil" },
    ready: `${VIEW}.home .fx[data-g]`,
    go: (s) => s.tab("home"),
  },
  {
    id: "systems",
    shows: "views/Systems",
    group: "browse",
    title: { en: "Consoles", fr: "Consoles" },
    ready: `${VIEW} .fx[data-sys]`,
    go: (s) => s.tab("systems"),
  },
  {
    id: "system",
    shows: "views/SystemPage",
    group: "browse",
    title: { en: "A console", fr: "Une console" },
    ready: `${VIEW} .fx[data-g]`,
    go: (s) => s.open({ kind: "system", id: "snes" }),
  },
  {
    id: "collections",
    shows: "views/Collections",
    group: "browse",
    title: { en: "Collections", fr: "Collections" },
    ready: `${VIEW} .fx[data-col]`,
    go: (s) => s.tab("collections"),
  },
  {
    id: "collection",
    shows: "views/CollectionPage",
    group: "browse",
    title: { en: "A collection", fr: "Une collection" },
    ready: `${VIEW} .fx[data-g]`,
    go: async (s) => s.open({ kind: "collection", id: await s.collection(0) }),
  },
  {
    id: "favorites",
    shows: "views/Favorites",
    group: "browse",
    title: { en: "Favourites", fr: "Favoris" },
    ready: `${VIEW} .fx[data-g]`,
    go: (s) => s.tab("favorites"),
  },
  {
    id: "favorites.empty",
    shows: "views/Favorites",
    group: "browse",
    title: { en: "Favourites, none yet", fr: "Favoris, aucun" },
    ready: `${VIEW} .empty`,
    go: async (s) => {
      await s.answer("list_games", []);
      await s.answer("count_games", 0);
      await s.tab("favorites");
    },
  },
  {
    id: "search",
    shows: "views/Search",
    group: "browse",
    title: { en: "Search", fr: "Recherche" },
    ready: VIEW,
    go: (s) => s.tab("search"),
  },
  {
    id: "search.results",
    shows: "views/Search",
    group: "browse",
    title: { en: "Search, results", fr: "Recherche, résultats" },
    ready: `${VIEW} .fx[data-g]`,
    go: async (s) => {
      await s.set({ query: "co" });
      await s.tab("search");
    },
  },
  {
    id: "search.none",
    shows: "views/Search",
    group: "browse",
    title: { en: "Search, nothing found", fr: "Recherche, rien trouvé" },
    ready: VIEW,
    go: async (s) => {
      await s.set({ query: "zzzz" });
      await s.tab("search");
    },
  },
  {
    id: "screensaver",
    shows: "components/Screensaver",
    group: "browse",
    title: { en: "Screensaver", fr: "Écran de veille" },
    ready: ".saver .saver-name",
    go: async (s) => {
      await s.call("startSaver");
    },
  },

  // A game
  {
    id: "game",
    shows: "views/Game",
    group: "game",
    title: { en: "Game page", fr: "Page d'un jeu" },
    ready: `${VIEW} [data-act="play"]`,
    go: async (s) => s.open({ kind: "game", id: await s.game(GAME) }),
  },
  {
    id: "game.achievements",
    shows: "components/Achievements",
    group: "game",
    title: { en: "Game page, achievements", fr: "Page d'un jeu, succès" },
    ready: `${VIEW} .cheevos`,
    go: async (s) => {
      await s.answer("game_cheevos", A.achievements);
      await s.open({ kind: "game", id: await s.game(GAME) });
      await s.shown(`${VIEW} .ach-badge`);
      await s.click(`${VIEW} .ach-badge`);
    },
  },
  {
    id: "game.install",
    shows: "components/InstallPanel",
    group: "game",
    title: { en: "Game page, to install", fr: "Page d'un jeu, à installer" },
    only: "pc",
    ready: `${VIEW} [data-gpage]`,
    go: async (s) => {
      const id = await s.game(GAME);
      await s.answer("install_target", A.installTarget);
      await s.answer("downloads", A.noDownloads);
      await s.patch("game", {
        "summary.installed": false,
        "summary.systemId": "pcgames",
        "summary.key": "epic:other",
        path: "epic:other",
        storeKey: "epic:other",
      });
      await s.open({ kind: "game", id });
    },
  },
  {
    id: "game.downloading",
    shows: "components/InstallPanel",
    group: "game",
    title: { en: "Game page, downloading", fr: "Page d'un jeu, en téléchargement" },
    only: "pc",
    ready: `${VIEW} [data-gpage]`,
    go: async (s) => {
      const id = await s.game(GAME);
      await s.patch("game", {
        "summary.installed": false,
        "summary.systemId": "pcgames",
        "summary.key": "epic:lantern",
        path: "epic:lantern",
        storeKey: "epic:lantern",
      });
      await s.set({ downloads: A.downloads });
      await s.open({ kind: "game", id });
    },
  },
  {
    id: "game.remote",
    shows: "components/RemoteInstallPanel",
    group: "game",
    title: { en: "Game page, on another PC", fr: "Page d'un jeu, sur un autre PC" },
    ready: `${VIEW} [data-gpage]`,
    go: async (s) => {
      const id = await s.game(GAME);
      await s.answer("remote_hosts", A.pairedHosts);
      await s.patch("game", {
        "summary.installed": false,
        "summary.systemId": "pcgames",
        "summary.remoteHost": "PC-Salon",
        "summary.remoteGame": "steam:1003",
        remote: { host: "pc-salon", game: "steam:1003", alt: false },
      });
      await s.open({ kind: "game", id });
    },
  },
  {
    id: "game.where",
    shows: "components/GamePlay",
    group: "game",
    title: { en: "Where to play a game", fr: "D'où jouer à un jeu" },
    ready: "#modal button.opt",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.answer("remote_hosts", A.pairedHosts);
      const remote = { host: "pc-salon", game: "12", alt: true };
      const copy = { installed: true, remote: null, storeKey: null, playFrom: null, localRunner: null };
      await s.patch("game", {
        remote,
        copies: [
          { ...copy, id, label: "Europe", remote },
          { ...copy, id: id + 1, label: "USA" },
        ],
      });
      await s.open({ kind: "game", id });
      await s.shown(`${VIEW} [data-act="from"]`);
      await s.click(`${VIEW} [data-act="from"]`);
    },
  },
  {
    id: "game.copies",
    shows: "components/GamePlay",
    group: "game",
    title: { en: "Game page, several copies", fr: "Page d'un jeu, plusieurs copies" },
    ready: `${VIEW} [data-act="from"]`,
    go: async (s) => {
      const id = await s.game(GAME);
      const copy = { installed: true, remote: null, storeKey: null, playFrom: null, localRunner: null };
      await s.patch("game", {
        copies: [
          { ...copy, id, label: "Europe" },
          { ...copy, id: id + 1, label: "USA" },
        ],
      });
      await s.open({ kind: "game", id });
    },
  },
  {
    id: "game.empty-file",
    shows: "views/Game",
    group: "game",
    title: { en: "Game page, empty file", fr: "Page d'un jeu, fichier vide" },
    ready: `${VIEW} [data-gpage]`,
    go: async (s) => {
      const id = await s.game(GAME);
      await s.patch("game", { romIssue: "empty" });
      await s.open({ kind: "game", id });
    },
  },
  {
    id: "edit",
    shows: "views/Editor",
    group: "game",
    title: { en: "Edit a game", fr: "Modifier la fiche" },
    ready: `${VIEW} .fx`,
    go: async (s) => s.open({ kind: "edit", id: await s.game(GAME) }),
  },
  {
    id: "manual",
    shows: "views/Manual",
    group: "game",
    title: { en: "Manual", fr: "Manuel" },
    ready: `${VIEW} canvas`,
    go: async (s) => s.open({ kind: "manual", id: await s.game(GAME) }),
  },
  {
    id: "game.options",
    shows: "components/ChoiceModal",
    group: "game",
    title: { en: "Options of a game", fr: "Options d'un jeu" },
    ready: "#modal button.opt",
    go: async (s) => {
      await s.open({ kind: "game", id: await s.game(GAME) });
      await s.shown(`${VIEW} [data-gpage]`);
      await s.nav("menu");
    },
  },
  {
    id: "game.emulator",
    shows: "components/ChoiceModal",
    group: "game",
    title: { en: "Emulator of a game", fr: "Émulateur d'un jeu" },
    ready: "#modal button.opt",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.open({ kind: "game", id });
      await s.call("pickEmulator", id, GAME);
    },
  },

  // Play
  {
    id: "play.running",
    shows: "components/GameScreen",
    group: "play",
    title: { en: "A game runs", fr: "Un jeu tourne" },
    ready: ".game-screen .body",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.set({ session: { id, name: GAME, emulator: "Snes9x" }, inGame: true });
    },
  },
  {
    id: "play.ended",
    shows: "components/SessionEnd",
    group: "play",
    title: { en: "Back from a game", fr: "Fin de partie" },
    ready: ".session-end.on",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.open({ kind: "game", id });
      await s.set({ ended: { ...A.endedWell, id } });
    },
  },
  {
    id: "play.no-emulator",
    shows: "components/LaunchError",
    group: "play",
    title: { en: "Emulator not found", fr: "Émulateur introuvable" },
    ready: "#modal .panel",
    go: async (s) => {
      const id = await s.game("Echo Forge");
      await s.open({ kind: "game", id });
      await s.call("launchFailed", { ...A.failureNotFound, id });
    },
  },
  {
    id: "play.remote-failed",
    shows: "components/LaunchError",
    group: "play",
    title: { en: "The PC did not wake up", fr: "Le PC ne s'est pas réveillé" },
    ready: "#modal .panel",
    go: async (s) => {
      const id = await s.game("Echo Forge");
      await s.open({ kind: "game", id });
      await s.call("launchFailed", { ...A.failureRemote, id });
    },
  },
  {
    id: "play.remote-away",
    shows: "components/LaunchError",
    group: "play",
    title: { en: "The PC is on another network", fr: "Le PC est sur un autre réseau" },
    ready: "#modal .panel",
    go: async (s) => {
      const id = await s.game("Echo Forge");
      await s.open({ kind: "game", id });
      await s.call("launchFailed", { ...A.failureAway, id });
    },
  },
  {
    id: "play.crash",
    shows: "components/LaunchError",
    group: "play",
    title: { en: "Closed right away", fr: "Fermé tout de suite" },
    only: "pc",
    ready: "#modal .panel",
    go: async (s) => {
      const id = await s.game("Cloud Courier");
      await s.open({ kind: "game", id });
      await s.emit("game_ended", { ...A.endedCrash, id });
    },
  },
  {
    id: "play.core",
    shows: "components/ChoiceModal",
    group: "play",
    title: { en: "RetroArch core missing", fr: "Cœur RetroArch manquant" },
    only: "android",
    ready: "#modal button.opt",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.open({ kind: "game", id });
      await s.call("launchFailed", { ...A.failureCore, id });
    },
  },

  // Emulators
  {
    id: "emulators",
    shows: "views/Emulators",
    group: "emulators",
    title: { en: "Emulators", fr: "Émulateurs" },
    ready: `${VIEW} [data-emu]`,
    go: (s) => s.open({ kind: "emulators" }),
  },
  {
    id: "emulator",
    shows: "views/Emulators",
    group: "emulators",
    title: { en: "One emulator", fr: "Un émulateur" },
    ready: `${VIEW} [data-emu-action]`,
    go: (s) => s.open({ kind: "emulator", id: "dolphin" }),
  },
  {
    id: "system-files",
    shows: "views/SystemFiles",
    group: "emulators",
    title: { en: "System files", fr: "Fichiers système" },
    ready: `${VIEW} .inner`,
    go: (s) => s.open({ kind: "system_files" }),
  },
  {
    id: "players",
    shows: "views/Players",
    group: "emulators",
    title: { en: "Players", fr: "Joueurs" },
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "players" }),
  },

  // Remote play
  {
    id: "remote.connecting",
    shows: "components/GameScreen",
    group: "remote",
    title: { en: "Waking the PC", fr: "Réveil du PC" },
    ready: ".game-screen .body",
    go: async (s) => {
      const id = await s.game(GAME);
      await s.emit("remote_launch_step", { id, name: GAME, host: "PC-Salon", state: { step: "waking" } });
    },
  },
  {
    id: "remote.code",
    shows: "components/RemoteCode",
    group: "remote",
    title: { en: "Pairing code, on the PC", fr: "Code d'association, sur le PC" },
    only: "pc",
    ready: ".remote-code .panel",
    go: (s) => s.emit("remote_pairing_code", { code: "482913", client: "Téléphone" }),
  },
  {
    id: "remote.moonlight-pin",
    shows: "components/ChoiceModal",
    group: "remote",
    title: { en: "Moonlight waits for its PIN", fr: "Moonlight attend son code" },
    only: "pc",
    ready: "#modal button.opt",
    go: (s) => s.emit("remote_moonlight_pin", { pin: "4821", client: "Portable", streamer: "Sunshine" }),
  },

  // Library
  {
    id: "downloads",
    shows: "views/Downloads",
    group: "library",
    title: { en: "Downloads", fr: "Téléchargements" },
    ready: `${VIEW} .inner`,
    go: async (s) => {
      await s.answer("remote_downloads", A.hostDownloads);
      // Their pages in the library, for the pictures.
      const pages: Record<string, unknown[]> = {};
      const there = A.hostDownloads.flatMap((h) => h.downloads.items);
      for (const d of [...A.downloads.items, ...A.downloads.completed, ...there]) {
        const id = await s.game(d.name).catch(() => null);
        pages[d.name] = id === null ? [] : [{ id, key: d.key, name: d.name, media: ["cover", "fanart"] }];
      }
      await s.answerBy("search", "text", pages);
      await s.answer("install_target", { ...A.installTarget, free: 24 * 1024 ** 3 });
      await s.set({ downloads: s.android ? A.noDownloads : A.downloads, hostDownloads: A.hostDownloads });
      await s.open({ kind: "downloads" });
    },
  },
  {
    id: "downloads.empty",
    shows: "views/Downloads",
    group: "library",
    title: { en: "Downloads, none", fr: "Téléchargements, aucun" },
    ready: `${VIEW} .inner`,
    go: (s) => s.open({ kind: "downloads" }),
  },
  {
    id: "roots",
    shows: "views/Roots",
    group: "library",
    title: { en: "Game folders", fr: "Dossiers de jeux" },
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "roots" }),
  },
  {
    id: "folder-picker",
    shows: "views/FolderPicker",
    group: "library",
    title: { en: "Choose a folder", fr: "Choisir un dossier" },
    only: "pc",
    ready: `${VIEW} .fx`,
    go: async (s) => {
      await s.open({ kind: "roots" });
      await s.click(`${VIEW} [data-roots-action="add"]`);
    },
  },
  {
    id: "unrecognised",
    shows: "views/Unrecognised",
    group: "library",
    title: { en: "Not recognised", fr: "Non reconnus" },
    ready: `${VIEW} .inner`,
    go: (s) => s.open({ kind: "unrecognised" }),
  },
  {
    id: "organise",
    shows: "views/Organise",
    group: "library",
    title: { en: "Tidy my ROMs", fr: "Ranger mes ROM" },
    only: "pc",
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "organise", rootId: "r1" }),
  },
  {
    id: "import-frontend",
    shows: "views/ImportFrontend",
    group: "library",
    title: { en: "Import from another launcher", fr: "Importer d'un autre lanceur" },
    only: "pc",
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "import_frontend" }),
  },
  {
    id: "scraper",
    shows: "views/Scraper",
    group: "library",
    title: { en: "Info and images", fr: "Infos et images" },
    ready: `${VIEW} .fx`,
    go: async (s) => {
      await s.answer("scraper_status", A.scraperRunning);
      await s.open({ kind: "scraper" });
    },
  },
  {
    id: "add-game",
    shows: "views/AddGame",
    group: "library",
    title: { en: "Add a PC game", fr: "Ajouter un jeu PC" },
    only: "pc",
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "add_game" }),
  },
  {
    id: "home-editor",
    shows: "views/HomeEditor",
    group: "library",
    title: { en: "Rows of the home", fr: "Rangées de l'accueil" },
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "home_editor" }),
  },
  {
    id: "systems-editor",
    shows: "views/SystemsEditor",
    group: "library",
    title: { en: "Order and hide consoles", fr: "Ordre et masquage des consoles" },
    ready: `${VIEW} .fx`,
    go: (s) => s.open({ kind: "systems_editor" }),
  },

  // Settings
  {
    id: "settings",
    shows: "views/Settings",
    group: "settings",
    title: { en: "Settings, the list", fr: "Réglages, la liste" },
    phone: true,
    ready: `${VIEW} .set-sec`,
    go: (s) => s.open({ kind: "settings" }),
  },
  section("emulators", { en: "Emulators", fr: "Émulateurs" }),
  section("quality", { en: "Image quality", fr: "Qualité d'image" }),
  section("gamepads", { en: "Gamepads in games", fr: "Manettes en jeu" }),
  section("launch", { en: "Launching", fr: "Lancement" }),
  section("cheevos", { en: "Achievements", fr: "Succès" }),
  section("library", { en: "Folders and consoles", fr: "Dossiers et consoles" }),
  section("stores", { en: "Stores", fr: "Boutiques" }, "pc"),
  section("scraper", { en: "Info and images", fr: "Infos et images" }),
  section("interface", { en: "Language and interface", fr: "Langue et interface" }),
  section("theme", { en: "Theme and home", fr: "Thème et accueil" }),
  section("controls", { en: "Controls", fr: "Commandes" }),
  section("saver", { en: "Screensaver", fr: "Écran de veille" }),
  section("parental", { en: "Parental control", fr: "Contrôle parental" }),
  section("startup", { en: "Start-up", fr: "Démarrage" }),
  section("remote", { en: "Remote play", fr: "Jouer à distance" }),
  section("host", { en: "Share this PC", fr: "Partager ce PC" }, "pc"),
  section("advanced", { en: "Advanced", fr: "Avancé" }, "pc"),
  section("about", { en: "About", fr: "À propos" }),
  {
    id: "settings.keyboard",
    shows: "views/SettingsSub",
    group: "settings",
    title: { en: "Keyboard keys", fr: "Touches du clavier" },
    only: "pc",
    ready: `${VIEW} .set-item`,
    go: (s) => s.open({ kind: "settings_sub", sub: "keyboard", title: "Clavier" }),
  },
  {
    id: "licenses",
    shows: "views/Licenses",
    group: "settings",
    title: { en: "Licences", fr: "Licences" },
    ready: `${VIEW}`,
    go: async (s) => {
      await s.answer(
        "third_party_licenses",
        "Inter\nCopyright 2016 The Inter Project Authors\nSIL Open Font License 1.1\n",
      );
      await s.open({ kind: "licenses" });
    },
  },

  // First start
  setupScreen("welcome", { en: "Welcome", fr: "Bienvenue" }),
  setupScreen("profile", { en: "How you play", fr: "Comment tu joues" }),
  setupScreen("stores", { en: "Your stores", fr: "Tes boutiques" }, "pc"),
  setupScreen("roms", { en: "Your games", fr: "Tes jeux" }),
  setupScreen("emulators", { en: "Your consoles", fr: "Tes consoles" }),
  setupScreen("remote", { en: "Your PC, from here", fr: "Ton PC, d'ici" }),
  setupScreen("host", { en: "Share this PC", fr: "Partager ce PC" }, "pc"),
  setupScreen("summary", { en: "Ready", fr: "C'est prêt" }),

  // Dialogs
  {
    id: "dialog.filter",
    shows: "components/FilterModal",
    group: "dialogs",
    title: { en: "Filter and sort", fr: "Filtrer et trier" },
    ready: "#modal .panel .fx",
    go: async (s) => {
      await s.open({ kind: "system", id: "snes" });
      await s.click(`${VIEW} .chipb >> nth=-2`);
    },
  },
  {
    id: "dialog.text",
    shows: "components/TextModal",
    group: "dialogs",
    title: { en: "Type a text", fr: "Saisir un texte" },
    ready: ".text-modal",
    go: (s) => s.call("askText", "Nom de la collection", "Soirée"),
  },
  {
    id: "dialog.code",
    shows: "components/CodeModal",
    group: "dialogs",
    title: { en: "Parental code", fr: "Code parental" },
    ready: "#modal .panel",
    go: (s) => s.call("askCode", "Mode Enfant", "Entre le code"),
  },
  {
    id: "dialog.capture",
    shows: "components/CaptureModal",
    group: "dialogs",
    title: { en: "Change a key", fr: "Changer une touche" },
    only: "pc",
    ready: "#modal .panel",
    go: (s) => s.modal({ kind: "capture", title: "Favori", target: "key" }),
  },
  {
    id: "dialog.phone",
    shows: "components/PhoneModal",
    group: "dialogs",
    title: { en: "Sign in with the phone", fr: "Se connecter avec le téléphone" },
    only: "pc",
    ready: "#modal .panel",
    go: (s) => s.modal({ kind: "phone", form: "steam", title: "Steam", info: A.phoneForm }),
  },
  {
    id: "dialog.report",
    shows: "components/ReportModal",
    group: "dialogs",
    title: { en: "Report", fr: "Compte rendu" },
    ready: "#modal .panel",
    go: (s) =>
      s.modal({
        kind: "report",
        title: "C'est prêt",
        text: "",
        lines: ["✓ PC-Salon est associé", "✓ Moonlight trouvé", "✗ Moonlight n'a pas pu s'associer"],
      }),
  },
  {
    id: "dialog.quit",
    shows: "components/ChoiceModal",
    group: "dialogs",
    title: { en: "Quit?", fr: "Quitter ?" },
    only: "pc",
    ready: "#modal button.opt",
    go: (s) => s.call("quitApp"),
  },
];
