// The devices the gallery shows every screen on: the formats of `ui/src/lib/screen.ts`, the salon
// one on a TV, a tablet (used with the fingers), a handheld and the screens of computers. Plain data, no runtime import: the reference
// scripts (`scripts/reference/`) load it with Node.
import type { Capabilities } from "../../ui/src/lib/bindings/Capabilities";

export interface Text {
  en: string;
  fr: string;
}

export interface Device {
  id: string;
  name: Text;
  width: number;
  height: number;
  /** Used with the fingers: the hints are buttons and no pad is plugged in. */
  touch: boolean;
  /** A touch screen with a pad plugged in: the pad is what was used last. */
  pad?: boolean;
  /** Only these screens (all of them by default). */
  screens?: string[];
  capabilities: Capabilities;
}

/** As `Capabilities::of` in crates/gu-device/src/capabilities.rs. */
const WINDOWS: Capabilities = {
  platform: "windows",
  canKillGame: true,
  hasExitCombo: true,
  canWatchProcess: true,
  canInstallEmulators: true,
  canConfigureEmulators: true,
  launchesByIntent: false,
  canAutostart: true,
  canAddToSteam: false,
  hasHomeApp: false,
  hasUsageAccess: false,
  stores: ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox", "riot", "ankama", "minecraft", "itch"],
};
const LINUX: Capabilities = {
  ...WINDOWS,
  platform: "linux",
  canAddToSteam: true,
  stores: ["steam", "heroic", "ankama", "minecraft", "itch", "lutris"],
};
const ANDROID: Capabilities = {
  platform: "android",
  canKillGame: false,
  hasExitCombo: false,
  canWatchProcess: false,
  canInstallEmulators: true,
  canConfigureEmulators: true,
  launchesByIntent: true,
  canAutostart: false,
  canAddToSteam: false,
  hasHomeApp: true,
  hasUsageAccess: true,
  stores: [],
};

/** The pages the shape of a computer's screen changes (D57). */
const DESKTOP = ["home", "system", "game", "settings.interface", "dialog.filter"];

/** The screens a pad changes on a phone (D48). */
const WITH_PAD = [
  "home",
  "system",
  "game",
  "game.where",
  "game.options",
  "settings",
  "settings.interface",
  "manual",
  "remote.connecting",
  "setup.profile",
  "setup.remote",
  "dialog.code",
];

export const DEVICES: Device[] = [
  {
    id: "tv",
    name: { en: "PC, TV", fr: "PC, télé" },
    width: 1600,
    height: 900,
    touch: false,
    capabilities: WINDOWS,
  },
  {
    id: "handheld",
    name: { en: "Handheld", fr: "Console portable" },
    width: 960,
    height: 540,
    touch: true,
    pad: true,
    capabilities: ANDROID,
  },
  {
    id: "deck",
    name: { en: "Steam Deck", fr: "Steam Deck" },
    width: 1280,
    height: 800,
    touch: false,
    screens: DESKTOP,
    capabilities: LINUX,
  },
  {
    id: "window",
    name: { en: "PC, small window", fr: "PC, petite fenêtre" },
    width: 960,
    height: 540,
    touch: false,
    screens: DESKTOP,
    capabilities: WINDOWS,
  },
  {
    id: "superwide",
    name: { en: "PC, 32:9 screen", fr: "PC, écran 32:9" },
    width: 5120,
    height: 1440,
    touch: false,
    screens: DESKTOP,
    capabilities: WINDOWS,
  },
  {
    id: "tablet",
    name: { en: "Tablet", fr: "Tablette" },
    width: 1280,
    height: 800,
    touch: true,
    capabilities: ANDROID,
  },
  {
    id: "tablet-tall",
    name: { en: "Tablet, upright", fr: "Tablette debout" },
    width: 800,
    height: 1280,
    touch: true,
    screens: ["home", "systems", "system", "game"],
    capabilities: ANDROID,
  },
  {
    id: "phone-wide",
    name: { en: "Phone, sideways", fr: "Téléphone couché" },
    width: 832,
    height: 384,
    touch: true,
    capabilities: ANDROID,
  },
  {
    id: "phone",
    name: { en: "Phone, upright", fr: "Téléphone debout" },
    width: 384,
    height: 832,
    touch: true,
    capabilities: ANDROID,
  },
  {
    id: "phone-wide-pad",
    name: { en: "Phone, sideways, with a pad", fr: "Téléphone couché, manette" },
    width: 832,
    height: 384,
    touch: true,
    pad: true,
    screens: WITH_PAD,
    capabilities: ANDROID,
  },
  {
    id: "phone-pad",
    name: { en: "Phone, upright, with a pad", fr: "Téléphone debout, manette" },
    width: 384,
    height: 832,
    touch: true,
    pad: true,
    screens: WITH_PAD,
    capabilities: ANDROID,
  },
];
