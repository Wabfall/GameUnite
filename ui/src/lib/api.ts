import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { About } from "./bindings/About";
import type { ApolloStatus } from "./bindings/ApolloStatus";
import type { BiosLine } from "./bindings/BiosLine";
import type { Capabilities } from "./bindings/Capabilities";
import type { ClientHostView } from "./bindings/ClientHostView";
import type { CollectionRow } from "./bindings/CollectionRow";
import type { DeviceView } from "./bindings/DeviceView";
import type { FoundHostView } from "./bindings/FoundHostView";
import type { FrontendReport } from "./bindings/FrontendReport";
import type { FrontendRow } from "./bindings/FrontendRow";
import type { DirRow } from "./bindings/DirRow";
import type { DownloadFinished } from "./bindings/DownloadFinished";
import type { EditField } from "./bindings/EditField";
import type { EditValue } from "./bindings/EditValue";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { EmulatorRow } from "./bindings/EmulatorRow";
import type { EmulatorUpdate } from "./bindings/EmulatorUpdate";
import type { Ended } from "./bindings/Ended";
import type { EventScripts } from "./bindings/EventScripts";
import type { GameDetail } from "./bindings/GameDetail";
import type { GameFields } from "./bindings/GameFields";
import type { GameFilter } from "./bindings/GameFilter";
import type { GameProgress } from "./bindings/GameProgress";
import type { GameQuality } from "./bindings/GameQuality";
import type { GameQualityOptions } from "./bindings/GameQualityOptions";
import type { GameQuery } from "./bindings/GameQuery";
import type { GameSummary } from "./bindings/GameSummary";
import type { GenreCount } from "./bindings/GenreCount";
import type { HomeRow } from "./bindings/HomeRow";
import type { HomeSpec } from "./bindings/HomeSpec";
import type { HostDownloadsView } from "./bindings/HostDownloadsView";
import type { InputMap } from "./bindings/InputMap";
import type { InstallFailure } from "./bindings/InstallFailure";
import type { InstallProgress } from "./bindings/InstallProgress";
import type { InstallTarget } from "./bindings/InstallTarget";
import type { Kind } from "./bindings/Kind";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import type { LibraryChanged } from "./bindings/LibraryChanged";
import type { MediaKind } from "./bindings/MediaKind";
import type { ModeChange } from "./bindings/ModeChange";
import type { ModeView } from "./bindings/ModeView";
import type { Nav } from "./bindings/Nav";
import type { OrganisePlanView } from "./bindings/OrganisePlanView";
import type { PadButton } from "./bindings/PadButton";
import type { PadChanged } from "./bindings/PadChanged";
import type { PickedFolder } from "./bindings/PickedFolder";
import type { PairingCode } from "./bindings/PairingCode";
import type { Player } from "./bindings/Player";
import type { QualityInfo } from "./bindings/QualityInfo";
import type { Queue } from "./bindings/Queue";
import type { RemoteLaunchEvent } from "./bindings/RemoteLaunchEvent";
import type { RemoteStatus } from "./bindings/RemoteStatus";
import type { ResumeInfo } from "./bindings/ResumeInfo";
import type { RootRow } from "./bindings/RootRow";
import type { ScriptReport } from "./bindings/ScriptReport";
import type { ScrapeScope } from "./bindings/ScrapeScope";
import type { ScrapeStatus } from "./bindings/ScrapeStatus";
import type { Screensaver } from "./bindings/Screensaver";
import type { Settings } from "./bindings/Settings";
import type { SettingsChanged } from "./bindings/SettingsChanged";
import type { SetupState } from "./bindings/SetupState";
import type { SortBy } from "./bindings/SortBy";
import type { Started } from "./bindings/Started";
import type { Step } from "./bindings/Step";
import type { StoresStatus } from "./bindings/StoresStatus";
import type { SystemEntry } from "./bindings/SystemEntry";
import type { SystemRow } from "./bindings/SystemRow";
import type { ThemeEntry } from "./bindings/ThemeEntry";
import type { ThemeView } from "./bindings/ThemeView";
import type { UiSettings } from "./bindings/UiSettings";
import type { UnrecognisedRow } from "./bindings/UnrecognisedRow";
import type { UpdateInfo } from "./bindings/UpdateInfo";
import type { PhoneFormDone } from "./bindings/PhoneFormDone";
import type { PhoneFormInfo } from "./bindings/PhoneFormInfo";
import type { MoonlightPinAsk } from "./bindings/MoonlightPinAsk";
import type { MoonlightSetupView } from "./bindings/MoonlightSetupView";
import type { MoonlightWaiting } from "./bindings/MoonlightWaiting";
import type { PhonePage } from "./bindings/PhonePage";

export type AndroidInstallChannel = "playStore" | "fdroid" | "apk";

/** What `android-install-result` carries when Android's installer is done. */
export type AndroidInstallResult = { package: string; status: "pendingUserAction" | "installed" | "failed" };

export const api = {
  uiSettings: () => invoke<UiSettings>("ui_settings"),
  padState: () => invoke<PadChanged | null>("pad_state"),
  capabilities: () => invoke<Capabilities>("capabilities"),
  pads: () => invoke<Player[]>("pads"),
  setPlayerOne: (key: string) => invoke<Player[]>("set_player_one", { key }),
  homeRows: () => invoke<HomeRow[]>("home_rows"),
  listGames: (query: Partial<GameQuery>) => invoke<GameSummary[]>("list_games", { query }),
  countGames: (query: Partial<GameQuery>) => invoke<number>("count_games", { query }),
  game: (id: number) => invoke<GameDetail | null>("game", { id }),
  similar: (id: number) => invoke<GameSummary[]>("similar", { id }),
  cheevosAccount: () => invoke<string | null>("cheevos_account"),
  cheevosLogin: (user: string, key: string, password: string) => invoke<void>("cheevos_login", { user, key, password }),
  cheevosLogout: () => invoke<void>("cheevos_logout"),
  gameCheevos: (id: number, force = false) => invoke<GameProgress | null>("game_cheevos", { id, force }),
  cheevosBadge: (url: string) => invoke<string>("cheevos_badge", { url }),
  storesStatus: () => invoke<StoresStatus>("stores_status"),
  /** `account`: a profile link, SteamID64 or custom name, when no Steam client is signed in here. */
  steamConnect: (key: string, account: string | null = null) => invoke<number>("steam_connect", { key, account }),
  /** A one-time page on the local network the phone fills in (Steam key, RetroAchievements). */
  phoneFormStart: (kind: "steam" | "cheevos", page: PhonePage) =>
    invoke<PhoneFormInfo>("phone_form_start", { kind, page }),
  phoneFormStop: () => invoke<void>("phone_form_stop"),
  steamDisconnect: () => invoke<void>("steam_disconnect"),
  /** Linux: add GameUnite to Steam as a non-Steam game (L3). */
  steamAddShortcut: () => invoke<number>("steam_add_shortcut"),
  /** Opens the store's sign-in window (D2): "epic" or "gog". */
  storeConnect: (store: string) => invoke<void>("store_connect", { store }),
  /** The phone fallback: a code typed on the on-screen keyboard. */
  storeConnectCode: (store: string, code: string) => invoke<void>("store_connect_code", { store, code }),
  /** The sign-in page to open on a phone; the QR would encode it. */
  storeLoginUrl: (store: string) => invoke<string>("store_login_url", { store }),
  storeDisconnect: (store: string) => invoke<void>("store_disconnect", { store }),
  installStoreGame: (id: number) => invoke<void>("install_store_game", { id }),
  downloads: () => invoke<Queue>("downloads"),
  /** Queues the install; the store's own window opens. */
  installGame: (id: number) => invoke<Queue>("install_game", { id }),
  /** Queues the update of a tool-installed game (D2). */
  updateGame: (id: number) => invoke<Queue>("update_game", { id }),
  downloadMoveToFront: (key: string) => invoke<Queue>("download_move_to_front", { key }),
  downloadRemove: (key: string) => invoke<Queue>("download_remove", { key }),
  downloadPause: (key: string) => invoke<Queue>("download_pause", { key }),
  downloadResume: (key: string) => invoke<Queue>("download_resume", { key }),
  manageDownload: (key: string) => invoke<void>("manage_download", { key }),
  installTarget: (id: number) => invoke<InstallTarget>("install_target", { id }),
  uninstallGame: (id: number) => invoke<void>("uninstall_game", { id }),
  /** Folder the next installs of this store go to (Y on the install panel). */
  setLibraryDir: (store: string, folder: string) => invoke<void>("set_library_dir", { store, folder }),
  systems: () => invoke<SystemRow[]>("systems"),
  collections: (includeHidden = false) => invoke<CollectionRow[]>("collections", { includeHidden }),
  genres: (query: Partial<GameQuery>) => invoke<GenreCount[]>("genres", { query }),
  createCollection: (name: string) => invoke<number>("create_collection", { name }),
  renameCollection: (id: number, name: string) => invoke<void>("rename_collection", { id, name }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  setInCollection: (collection: number, game: number, on: boolean) =>
    invoke<void>("set_in_collection", { collection, game, on }),
  moveCollection: (id: number, delta: number) => invoke<void>("move_collection", { id, delta }),
  setCollectionGroup: (id: number, group: string | null) => invoke<void>("set_collection_group", { id, group }),
  setCollectionHidden: (id: number, hidden: boolean) => invoke<void>("set_collection_hidden", { id, hidden }),
  collectionGroups: () => invoke<string[]>("collection_groups"),
  saveFilter: (name: string, filter: GameFilter, sort: SortBy) => invoke<number>("save_filter", { name, filter, sort }),
  modeState: () => invoke<ModeView>("mode_state"),
  setMode: (mode: string, code: string[] | null) => invoke<ModeChange>("set_mode", { mode, code }),
  setCode: (code: string[]) => invoke<void>("set_code", { code }),
  screensaver: () => invoke<Screensaver>("screensaver"),
  screensaverEvent: (start: boolean) => invoke<void>("screensaver_event", { start }),
  search: (text: string, offset = 0, limit = 60) => invoke<GameSummary[]>("search", { text, offset, limit }),
  toggleFavorite: (id: number) => invoke<boolean>("toggle_favorite", { id }),
  /** Rejects with a `LaunchFailure`. `emulator`: for this launch only. */
  launch: (
    id: number,
    emulator: string | null = null,
    mode: "play" | "new" | "continue" = "play",
    location: "local" | "remote" | null = null,
  ) => invoke<void>("launch", { id, emulator, mode, location }),
  launchRemote: (id: number) => invoke<void>("launch_remote", { id }),
  /** The state "Continue" would load, or null. */
  resumeState: (id: number) => invoke<ResumeInfo | null>("resume_state", { id }),
  stopGame: () => invoke<boolean>("stop_game"),
  emulatorChoice: (id: number) => invoke<EmulatorChoice | null>("emulator_choice", { id }),
  setGameEmulator: (id: number, label: string | null) => invoke<void>("set_game_emulator", { id, label }),
  systemEmulatorChoice: (system: string) => invoke<EmulatorChoice | null>("system_emulator_choice", { system }),
  setSystemEmulator: (system: string, label: string | null) => invoke<void>("set_system_emulator", { system, label }),
  discs: (id: number) => invoke<string[]>("discs", { id }),
  setPlayFrom: (id: number, location: "local" | "remote" | null) => invoke<void>("set_play_from", { id, location }),
  setDisc: (id: number, disc: string | null) => invoke<void>("set_disc", { id, disc }),
  qualityInfo: () => invoke<QualityInfo>("quality_info"),
  gameQuality: (id: number) => invoke<GameQuality>("game_quality", { id }),
  setGameQuality: (id: number, q: GameQuality) => invoke<void>("set_game_quality", { id, q }),
  gameQualityOptions: (id: number) => invoke<GameQualityOptions>("game_quality_options", { id }),
  openLog: () => invoke<void>("open_log"),
  reimport: () => invoke<void>("reimport"),
  settings: () => invoke<Settings>("settings_get"),
  /** One setting by its path in settings.json (`launch.killAfterS`). */
  setSetting: (path: string, value: unknown) => invoke<SettingsChanged>("settings_set", { path, value }),
  resetSettings: () => invoke<SettingsChanged>("settings_reset"),
  inputMap: () => invoke<InputMap>("input_map"),
  inputCapture: (on: boolean) => invoke<void>("input_capture", { on }),
  /** Android: enables or disables the home-screen alias, then opens the system home setting. */
  setImmersive: (on: boolean) => invoke<void>("set_immersive", { on }),
  setOrientation: (mode: string) => invoke<void>("set_orientation", { mode }),
  setHomeApp: (on: boolean) => invoke<void>("set_home_app", { on }),
  /** Android: the app came back to the front; an intent game has ended. */
  androidResumed: () => invoke<void>("android_resumed"),
  remapPad: (kind: string, action: string, btn: string) => invoke<InputMap>("remap_pad", { kind, action, btn }),
  resetPad: (kind: string) => invoke<InputMap>("reset_pad", { kind }),
  systemList: () => invoke<SystemEntry[]>("system_list"),
  /** Id → full name of every console, with games or not. */
  systemNames: () => invoke<Record<string, string>>("system_names"),
  rootsList: () => invoke<RootRow[]>("roots_list"),
  /** RetroBat, LaunchBox, Pegasus and Playnite found on this PC. */
  frontendsDetect: () => invoke<FrontendRow[]>("frontends_detect"),
  /** Dry run: the preview report; a real run merges the other frontend's library. */
  frontendImport: (kind: Kind, dir: string, dryRun: boolean) =>
    invoke<FrontendReport>("frontend_import", { kind, dir, dryRun }),
  rootAdd: (path: string, system: string | null) => invoke<string>("root_add", { path, system }),
  /** Android: opens the system folder picker and keeps the SAF permission. */
  pickRomFolder: () => invoke<PickedFolder>("pick_rom_folder"),
  /** Android: adds a root read through its `content://` tree. */
  rootAddSaf: (path: string, tree: string, system: string | null) =>
    invoke<string>("root_add_saf", { path, tree, system }),
  rootRemove: (id: string) => invoke<void>("root_remove", { id }),
  rootSetWatch: (id: string, on: boolean) => invoke<void>("root_set_watch", { id, on }),
  unrecognisedList: () => invoke<UnrecognisedRow[]>("unrecognised_list"),
  unrecognisedFix: (path: string, system: string, scope: "folder" | "root") =>
    invoke<void>("unrecognised_fix", { path, system, scope }),
  unrecognisedIgnore: (path: string) => invoke<void>("unrecognised_ignore", { path }),
  listDirs: (path: string | null) => invoke<DirRow[]>("list_dirs", { path }),
  listFiles: (path: string) => invoke<DirRow[]>("list_files", { path }),
  organisePlan: (rootId: string) => invoke<OrganisePlanView>("organise_plan", { rootId }),
  organiseApply: (rootId: string) => invoke<void>("organise_apply", { rootId }),
  organiseUndo: (rootId: string) => invoke<boolean>("organise_undo", { rootId }),
  homeSpec: () => invoke<HomeSpec>("home_spec"),
  setHomeSpec: (spec: HomeSpec) => invoke<void>("set_home_spec", { spec }),
  resetHome: () => invoke<void>("reset_home"),
  themes: () => invoke<ThemeEntry[]>("themes"),
  theme: () => invoke<ThemeView>("theme"),
  duplicateTheme: (from: string, name: string) => invoke<string>("duplicate_theme", { from, name }),
  setThemeValue: (id: string, path: string, value: unknown) =>
    invoke<ThemeView>("set_theme_value", { id, path, value }),
  deleteTheme: (id: string) => invoke<void>("delete_theme", { id }),
  eventScripts: () => invoke<EventScripts[]>("event_scripts"),
  testEvent: (event: string) => invoke<ScriptReport[]>("test_event", { event }),
  about: () => invoke<About>("about"),
  thirdPartyLicenses: () => invoke<string>("third_party_licenses"),
  openFolder: (which: "config" | "logs" | "scripts" | "themes") => invoke<void>("open_folder", { which }),
  importWarnings: () => invoke<string[]>("import_warnings"),
  checkUpdate: () => invoke<UpdateInfo | null>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  gameFields: (id: number) => invoke<GameFields | null>("game_fields", { id }),
  editGame: (id: number, field: EditField, value: EditValue) => invoke<void>("edit_game", { id, field, value }),
  resetField: (id: number, field: EditField) => invoke<void>("reset_field", { id, field }),
  setGameHidden: (id: number, hidden: boolean) => invoke<void>("set_game_hidden", { id, hidden }),
  coverFrom: (id: number, kind: MediaKind) => invoke<void>("cover_from", { id, kind }),
  scrape: (scope: ScrapeScope, overwrite: boolean | null = null, kinds: MediaKind[] | null = null) =>
    invoke<number>("scrape", { scope, overwrite, kinds }),
  scraperStatus: () => invoke<ScrapeStatus>("scraper_status"),
  scraperPause: (paused: boolean) => invoke<void>("scraper_pause", { paused }),
  scraperClear: () => invoke<number>("scraper_clear"),
  scraperSetAccount: (login: string, password: string) => invoke<void>("scraper_set_account", { login, password }),
  scraperSetOverwrite: (on: boolean) => invoke<void>("scraper_set_overwrite", { on }),
  emulators: () => invoke<EmulatorRow[]>("emulators"),
  discoverNow: () => invoke<number>("discover_now"),
  chooseEmulatorPath: (id: string, path: string | null) => invoke<void>("choose_emulator_path", { id, path }),
  addEmulatorDir: (path: string) => invoke<number>("add_emulator_dir", { path }),
  installEmulator: (id: string) => invoke<void>("install_emulator", { id }),
  checkEmulatorUpdates: () => invoke<EmulatorUpdate[]>("check_emulator_updates"),
  updateAllEmulators: () => invoke<number>("update_all_emulators"),
  /** Android: Play Store, F-Droid or the official APK, through the install thread. */
  androidInstall: (id: string, channel: AndroidInstallChannel) => invoke<void>("android_install", { id, channel }),
  /** Android: opens the "install unknown apps" screen for GameUnite. */
  localNetwork: (ask: boolean) => invoke<boolean>("local_network", { ask }),
  androidOpenAppSettings: () => invoke<void>("android_open_app_settings"),
  androidOpenRetroarch: () => invoke<void>("android_open_retroarch"),
  /** Whether GameUnite may add cores to RetroArch; `ask` shows Android's question, once. */
  retroarchAllowed: (ask: boolean) => invoke<boolean>("retroarch_allowed", { ask }),
  /** The core a game waits for, or (null) every core the consoles lack. */
  retroarchInstallCores: (core: string | null) => invoke<boolean>("retroarch_install_cores", { core }),
  retroarchCoreReady: (core: string) => invoke<void>("retroarch_core_ready", { core }),
  androidDropWaitingInstalls: () => invoke<void>("android_drop_waiting_installs"),
  androidOpenUnknownSources: () => invoke<void>("android_open_unknown_sources"),
  /** Desktop: ends GameUnite (Menu › Quit). */
  quitApp: () => invoke<void>("quit_app"),
  showMainWindow: () => invoke<void>("show_main_window"),
  /** Android: sends the app to the background (Back at the root). */
  moveToBack: () => invoke<void>("android_move_to_back"),
  /** Android: opens the usage-access screen, optional and used for exact play time. */
  openUsageAccess: () => invoke<void>("android_open_usage_access"),
  uninstallEmulator: (id: string, keepData: boolean) => invoke<void>("uninstall_emulator", { id, keepData }),
  guidedInstall: (id: string) => invoke<void>("guided_install", { id }),
  installCore: (core: string) => invoke<void>("install_core", { core }),
  installProgress: () => invoke<InstallProgress>("install_progress"),
  setEmulatorDomain: (id: string, domain: "pads" | "quality" | "cheevos", on: boolean) =>
    invoke<void>("set_emulator_domain", { id, domain, on }),
  releaseEmulator: (id: string) => invoke<string>("release_emulator", { id }),
  systemFiles: () => invoke<BiosLine[]>("system_files"),
  importSystemFiles: (from: string) => invoke<string[]>("import_system_files", { from }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  remoteStatus: () => invoke<RemoteStatus>("remote_status"),
  remoteDevices: () => invoke<DeviceView[]>("remote_devices"),
  /** The pairing code waiting on this host, if any. */
  importRunning: () => invoke<boolean>("import_running"),
  remotePairingPending: () => invoke<PairingCode | null>("remote_pairing_pending"),
  remoteRevoke: (id: string) => invoke<void>("remote_revoke", { id }),
  remoteApolloStatus: () => invoke<ApolloStatus>("remote_apollo_status"),
  remoteAddApollo: () => invoke<ApolloStatus>("remote_add_apollo"),
  remoteStreamerLogin: (user: string, password: string, pin: string, client: string) =>
    invoke<void>("remote_streamer_login", { user, password, pin, client }),
  remoteOpenStreamerPage: () => invoke<void>("remote_open_streamer_page"),
  remoteMoonlightSetup: (id: string) => invoke<MoonlightSetupView>("remote_moonlight_setup", { id }),
  remoteDiscovered: () => invoke<FoundHostView[]>("remote_discovered"),
  remoteHosts: () => invoke<ClientHostView[]>("remote_hosts"),
  remoteFingerprint: (addr: string) => invoke<string>("remote_fingerprint", { addr }),
  remotePairStart: (addr: string, fingerprint: string) => invoke<void>("remote_pair_start", { addr, fingerprint }),
  remotePairFinish: (addr: string, fingerprint: string, code: string) =>
    invoke<ClientHostView>("remote_pair_finish", { addr, fingerprint, code }),
  remoteForget: (id: string) => invoke<void>("remote_forget", { id }),
  remoteDownloads: () => invoke<HostDownloadsView[]>("remote_downloads"),
  remoteInstall: (host: string, game: string) => invoke<void>("remote_install", { host, game }),
  remoteResync: () => invoke<void>("remote_resync"),
  setupState: () => invoke<SetupState>("setup_state"),
  setupStepInfo: (step: Step) => invoke<unknown>("setup_step_info", { step }),
  setupStepApply: (step: Step, answers: Record<string, unknown>) => invoke<void>("setup_step_apply", { step, answers }),
  setupStepSkip: (step: Step) => invoke<void>("setup_step_skip", { step }),
  setupReset: () => invoke<void>("setup_reset"),
};

const on =
  <T>(name: string) =>
  (f: (payload: T) => void): Promise<UnlistenFn> =>
    listen<T>(name, (e) => f(e.payload));

export const events = {
  nav: on<Nav>("nav"),
  padChanged: on<PadChanged>("pad_changed"),
  libraryChanged: on<LibraryChanged>("library_changed"),
  gameStarted: on<Started>("game_started"),
  gameEnded: on<Ended>("game_ended"),
  gameAbandoned: on<string>("game_abandoned"),
  launchFailed: on<LaunchFailure>("launch_failed"),
  toast: on<string>("toast"),
  padButton: on<PadButton>("pad_button"),
  homeChanged: on<null>("home_changed"),
  updateAvailable: on<UpdateInfo>("update_available"),
  emulatorUpdates: on<EmulatorUpdate[]>("emulator_updates"),
  scrapeProgress: on<ScrapeStatus>("scrape_progress"),
  installProgress: on<InstallProgress>("install_progress"),
  remotePairingCode: on<PairingCode>("remote_pairing_code"),
  remoteMoonlightPin: on<MoonlightPinAsk>("remote_moonlight_pin"),
  remoteMoonlightWaiting: on<MoonlightWaiting>("remote_moonlight_waiting"),
  remoteDevicesChanged: on<null>("remote_devices_changed"),
  remoteHostsChanged: on<null>("remote_hosts_changed"),
  remoteLaunchStep: on<RemoteLaunchEvent>("remote_launch_step"),
  downloadsChanged: on<Queue>("downloads-changed"),
  downloadFinished: on<DownloadFinished>("download-finished"),
  /** Android's own Back gesture or key: what B does, without a pad (`GuAndroidPlugin`). */
  systemBack: on<null>("system-back"),
  appPaused: on<null>("app-paused"),
  appResumed: on<null>("app-resumed"),
  installPermission: on<string[]>("install-permission"),
  installFailed: on<InstallFailure>("install-failed"),
  androidInstallResult: on<AndroidInstallResult>("android-install-result"),
  phoneFormDone: on<PhoneFormDone>("phone_form_done"),
};
