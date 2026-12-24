export const HEART =
  "M12 21s-7.5-4.6-9.6-9.3C.9 8.2 3 4.5 6.6 4.5c2.1 0 3.6 1.2 5.4 3.2 1.8-2 3.3-3.2 5.4-3.2 3.6 0 5.7 3.7 4.2 7.2C19.5 16.4 12 21 12 21z";
export const SEARCH = "M10 3a7 7 0 015.6 11.2l5 5-1.4 1.4-5-5A7 7 0 1110 3zm0 2a5 5 0 100 10 5 5 0 000-10z";
export const PLAY = "M3 2l10 6-10 6z";
/** Settings: three sliders. */
export const SLIDERS =
  "M3 5h10v2H3zM17 5h4v2h-4zM14 3h2v6h-2zM3 11h4v2H3zM11 11h10v2H11zM8 9h2v6H8zM3 17h12v2H3zM19 17h2v2h-2zM16 15h2v6h-2z";

/** Section tabs, outline icons (24 × 24, stroke drawn by CSS). */
export const TAB_ICONS = {
  home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
  systems: "M7 7h10a4 4 0 014 4v3a4 4 0 01-4 4H7a4 4 0 01-4-4v-3a4 4 0 014-4zM8 11v3M6.5 12.5h3",
  collections: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  favorites: "M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z",
  search: "M11 5a6 6 0 110 12 6 6 0 010-12zM20 20l-4.5-4.5",
} as const;
/** Settings gear, outline. */
export const GEAR =
  "M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 11-2.83 2.83l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 11-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 11-2.83-2.83l.06-.06A1.65 1.65 0 004.6 15a1.65 1.65 0 00-1.51-1H3a2 2 0 110-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 112.83-2.83l.06.06A1.65 1.65 0 009 4.6a1.65 1.65 0 001-1.51V3a2 2 0 114 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 112.83 2.83l-.06.06A1.65 1.65 0 0019.4 9a1.65 1.65 0 001.51 1H21a2 2 0 110 4h-.09a1.65 1.65 0 00-1.51 1z";
/** One icon per settings section (outline). */
export const SECTION_ICONS: Record<string, string> = {
  emulators:
    "M7 7h10a4 4 0 014 4v3a4 4 0 01-4 4H7a4 4 0 01-4-4v-3a4 4 0 014-4zM8 11v3M6.5 12.5h3M16 11.5v.01M18 13.5v.01",
  quality: "M4 5h16v11H4zM8 20h8M12 16v4M8 12l2-3 2 2 2-3 2 4",
  gamepads: "M9 4h6v6l-3 2-3-2zM4 14h6v6H4zM14 14h6v6h-6z",
  launch: "M5 19c2-6 6-12 14-14-2 8-8 12-14 14zM9 15l-3 3M14 6l4 4",
  cheevos: "M8 4h8v5a4 4 0 01-8 0zM8 6H5a3 3 0 003 4M16 6h3a3 3 0 01-3 4M12 13v4M9 20h6",
  library: "M3 7a2 2 0 012-2h4l2 2h8a2 2 0 012 2v8a2 2 0 01-2 2H5a2 2 0 01-2-2z",
  stores: "M3 4h18v12H3zM8 20h8M12 16v4",
  scraper: "M4 5h16v14H4zM4 15l4-4 5 5 3-3 4 4M15 9.5v.01",
  interface: "M4 9h4l5-4v14l-5-4H4zM16.5 8.5a5 5 0 010 7M19 6a8.5 8.5 0 010 12",
  theme:
    "M12 3a9 9 0 000 18c1.1 0 1.6-.8 1.6-1.6 0-.5-.2-.8-.4-1.1-.3-.3-.4-.7-.4-1.1 0-.9.7-1.6 1.6-1.6H16a5 5 0 005-5c0-4.1-4-7.6-9-7.6zM7.5 11v.01M10 7.2v.01M14.6 7.2v.01",
  controls: "M12 3v18M3 12h18M8 7l4-4 4 4M8 17l4 4 4-4",
  saver: "M20 14.5A8 8 0 019.5 4a8 8 0 1010.5 10.5z",
  parental: "M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6z",
  startup: "M12 3v9M6.3 6.8a8 8 0 1011.4 0",
  remote: "M2 9a15 15 0 0120 0M5.5 12.5a10 10 0 0113 0M9 16a5 5 0 016 0M12 19.5v.01",
  host: "M4 4h16v11H4zM8 20h8M12 15v5M12 7v5M9.5 9.5L12 7l2.5 2.5",
  advanced: "M8 9l-3 3 3 3M16 9l3 3-3 3M13.5 6l-3 12",
  about: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 11v6M12 7.5v.01",
};
/** The options of a game on a phone (outline). */
export const MENU_ICONS: Record<string, string> = {
  game: "M4 5h16v14H4zM8 9h8M8 13h5",
  manual: "M5 4h6a2 2 0 012 2v14a2 2 0 00-2-2H5zM19 4h-4a2 2 0 00-2 2v14a2 2 0 012-2h4z",
  emulator: "M7 7h10a4 4 0 014 4v3a4 4 0 01-4 4H7a4 4 0 01-4-4v-3a4 4 0 014-4zM8 11v3M6.5 12.5h3",
  disc: "M12 3a9 9 0 100 18 9 9 0 000-18zM12 9.5a2.5 2.5 0 100 5 2.5 2.5 0 000-5z",
  game_quality: "M4 5h16v11H4zM8 20h8M12 16v4",
  add_to_collection: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM16.5 13v7M13 16.5h7",
  remove_from_collection: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 16.5h7",
  edit: "M4 20h4L19 9l-4-4L4 16z",
  scrape_game: "M12 4v11M7 10l5 5 5-5M5 20h14",
  hide_game: "M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM4 4l16 16",
  unhide_game: "M3 12s3.5-6 9-6 9 6 9 6-3.5 6-9 6-9-6-9-6zM12 9.5a2.5 2.5 0 100 5 2.5 2.5 0 000-5z",
  exclude_pc: "M12 3a9 9 0 100 18 9 9 0 000-18zM5.7 5.7l12.6 12.6",
  stop_game: "M7 7h10v10H7z",
};
