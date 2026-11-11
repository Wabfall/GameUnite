import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CollectionRow } from "./bindings/CollectionRow";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { GameDetail } from "./bindings/GameDetail";
import type { GameQuery } from "./bindings/GameQuery";
import type { GameSummary } from "./bindings/GameSummary";
import type { HomeRow } from "./bindings/HomeRow";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import type { LibraryChanged } from "./bindings/LibraryChanged";
import type { Nav } from "./bindings/Nav";
import type { PadChanged } from "./bindings/PadChanged";
import type { Started } from "./bindings/Started";
import type { SystemRow } from "./bindings/SystemRow";
import type { UiSettings } from "./bindings/UiSettings";

export const api = {
  uiSettings: () => invoke<UiSettings>("ui_settings"),
  homeRows: () => invoke<HomeRow[]>("home_rows"),
  listGames: (query: Partial<GameQuery>) => invoke<GameSummary[]>("list_games", { query }),
  countGames: (query: Partial<GameQuery>) => invoke<number>("count_games", { query }),
  game: (id: number) => invoke<GameDetail | null>("game", { id }),
  similar: (id: number) => invoke<GameSummary[]>("similar", { id }),
  systems: () => invoke<SystemRow[]>("systems"),
  collections: () => invoke<CollectionRow[]>("collections"),
  search: (text: string, offset = 0, limit = 60) => invoke<GameSummary[]>("search", { text, offset, limit }),
  toggleFavorite: (id: number) => invoke<boolean>("toggle_favorite", { id }),
  /** Rejects with a `LaunchFailure`. `emulator`: for this launch only. */
  launch: (id: number, emulator: string | null = null) => invoke<void>("launch", { id, emulator }),
  emulatorChoice: (id: number) => invoke<EmulatorChoice | null>("emulator_choice", { id }),
  setGameEmulator: (id: number, label: string | null) => invoke<void>("set_game_emulator", { id, label }),
  systemEmulatorChoice: (system: string) => invoke<EmulatorChoice | null>("system_emulator_choice", { system }),
  setSystemEmulator: (system: string, label: string | null) =>
    invoke<void>("set_system_emulator", { system, label }),
  discs: (id: number) => invoke<string[]>("discs", { id }),
  setDisc: (id: number, disc: string | null) => invoke<void>("set_disc", { id, disc }),
  openLog: () => invoke<void>("open_log"),
  reimport: () => invoke<void>("reimport"),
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
  launchFailed: on<LaunchFailure>("launch_failed"),
  toast: on<string>("toast"),
};
