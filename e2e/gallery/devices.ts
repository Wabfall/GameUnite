// The devices the gallery shows every screen on: the four formats of `ui/src/lib/screen.ts`, plus a
// tablet (the salon format used with the fingers). Plain data, no runtime import: the reference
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
  capabilities: Capabilities;
}

/** As `Capabilities::of` in crates/gu-app/src/capabilities.rs. */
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
    touch: false,
    capabilities: ANDROID,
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
];
