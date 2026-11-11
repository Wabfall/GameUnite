import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { CollectionRow } from "./bindings/CollectionRow";
import type { GameDetail } from "./bindings/GameDetail";
import type { GameQuery } from "./bindings/GameQuery";
import type { GameStarted } from "./bindings/GameStarted";
import type { GameSummary } from "./bindings/GameSummary";
import type { HomeRow } from "./bindings/HomeRow";
import type { LibraryChanged } from "./bindings/LibraryChanged";
import type { Nav } from "./bindings/Nav";
import type { PadChanged } from "./bindings/PadChanged";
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
  launch: (id: number) => invoke<void>("launch", { id }),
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
  gameStarted: on<GameStarted>("game_started"),
};
