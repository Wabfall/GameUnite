//! What each setup step found, what it proposes, and where its result lives afterwards.

use crate::setup::{SetupState, Step, StepStatus};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use ts_rs::TS;

// --- Step information ---------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WelcomeInfo {
    /// The language already chosen; `None` follows the system.
    pub language: Option<String>,
    /// The pad just pressed, when one answered.
    pub pad: Option<String>,
    pub pad_kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RomsInfo {
    pub candidates: Vec<crate::setup::probe::Candidate>,
    /// Consoles a new collection can start with.
    pub scratch_systems: Vec<String>,
    /// Android: storage cannot be scanned without a grant, so the step asks for a folder
    /// through the Storage Access Framework instead of probing (spec §7.3).
    pub pick_saf: bool,
}

/// Desktop probes the drives; Android cannot scan storage without a SAF grant.
pub fn roms_info(
    android: bool,
    candidates: Vec<crate::setup::probe::Candidate>,
    scratch_systems: Vec<String>,
) -> RomsInfo {
    if android {
        RomsInfo {
            candidates: Vec::new(),
            scratch_systems,
            pick_saf: true,
        }
    } else {
        RomsInfo {
            candidates,
            scratch_systems,
            pick_saf: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoresInfo {
    pub steam_installed: bool,
    pub gog_galaxy: bool,
    pub heroic: bool,
    pub steam_connected: bool,
    pub steam_id: Option<String>,
    pub steam_owned: u32,
    /// Store key (`steam`, `epic`…) → detected on this machine.
    #[ts(type = "Record<string, boolean>")]
    pub detected: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileInfo {
    /// Ways of playing chosen at the last run (`pc`, `emulation`, `remote`, `host`); empty on
    /// a first run, when the interface pre-ticks what the other steps detected.
    pub chosen: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HostInfo {
    /// The GameUnite server already runs (Settings › Share this PC).
    pub enabled: bool,
    /// Apollo or Sunshine, which streams the games once a device starts one.
    pub apollo: crate::apollo::ApolloStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StartupInfo {
    pub start_with_windows: bool,
    pub fullscreen: bool,
}

// --- Existing ES-DE install ---------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExistingFrontend {
    pub kind: gu_frontends::Kind,
    /// The install folder, the Pegasus metadata file, Playnite's or OpenEmu's library folder.
    pub dir: String,
    pub games: usize,
    /// Most recent modification of its data files, in Unix seconds (0: unknown).
    #[ts(type = "number")]
    pub modified: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExistingInfo {
    pub found: bool,
    pub location: Option<String>,
    pub games: u32,
    pub import: bool,
    /// Keep the ES-DE gamelists in sync only when ES-DE was used in the last 30 days.
    pub sync: bool,
    /// RetroBat, LaunchBox, Pegasus, Playnite and OpenEmu found on this machine.
    pub frontends: Vec<ExistingFrontend>,
}

/// `unread`: ES-DE's games cannot be counted yet (Android asks for their folder at the next step),
/// so a collection found counts as one even without games.
pub fn existing_info(
    location: Option<&Path>,
    games: u32,
    unread: bool,
    last_used: Option<i64>,
    now: i64,
    frontends: Vec<ExistingFrontend>,
) -> ExistingInfo {
    let recent = last_used.is_some_and(|at| now - at <= 30 * 86_400 && now - at >= -86_400);
    let import = games > 0 || (unread && location.is_some());
    ExistingInfo {
        found: location.is_some(),
        location: location.map(|p| p.display().to_string()),
        games,
        import,
        sync: import && recent,
        frontends,
    }
}

// --- Emulators ----------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorSystemInfo {
    pub system: String,
    /// An emulator is found on the machine or installed by GameUnite.
    pub present: bool,
    /// Missing, and installable by GameUnite from the official source.
    pub install: bool,
    /// Missing, and installed through the emulator's own page.
    pub guided: bool,
    /// Never installed by GameUnite: the user must configure an existing one.
    pub configure_only: bool,
    /// Its id in the catalogue, which the answers carry. Never shown: see `emulator_name`.
    pub emulator: Option<String>,
    pub emulator_name: Option<String>,
    pub note: String,
    /// Android's official install channels for the chosen emulator (spec §7.5).
    pub channels: Vec<AndroidChannelInfo>,
    /// Android: the RetroArch core this console lacks, which GameUnite can install.
    pub core: Option<String>,
}

/// One official Android install channel from the catalogue (A2.1).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AndroidChannelInfo {
    /// `playStore`, `fdroid` or `apk`.
    pub channel: String,
    /// Version of the official APK, when the catalogue has one.
    pub version: Option<String>,
}

fn android_channels(entry: &gu_install::Entry) -> Vec<AndroidChannelInfo> {
    let Some(android) = entry.android_arm64.as_ref() else {
        return Vec::new();
    };
    let mut channels = Vec::new();
    if android.play_store {
        channels.push(AndroidChannelInfo {
            channel: "playStore".into(),
            version: None,
        });
    }
    if let Some(apk) = android.apk.as_ref() {
        channels.push(AndroidChannelInfo {
            channel: "apk".into(),
            version: Some(apk.version.clone()),
        });
    }
    // Last: F-Droid opens a web page when the F-Droid app is missing.
    if android.fdroid.is_some() {
        channels.push(AndroidChannelInfo {
            channel: "fdroid".into(),
            version: None,
        });
    }
    channels
}

/// Catalogue emulator ids whose Android package is among `installed`: the package itself or
/// a variant of it (`com.retroarch.aarch64` and `com.retroarch.ra32` are RetroArch).
pub fn android_present(catalog: &gu_install::Catalog, installed: &[String]) -> BTreeSet<String> {
    catalog
        .emulators()
        .filter(|e| {
            e.android_arm64.as_ref().is_some_and(|a| {
                installed
                    .iter()
                    .any(|p| p == &a.package || p.starts_with(&format!("{}.", a.package)))
            })
        })
        .map(|e| e.id.clone())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorsInfo {
    pub systems: Vec<EmulatorSystemInfo>,
}

/// Android: the same, from what the consoles' launch commands can start there. The catalogue
/// only lists the emulators GameUnite installs; the other apps are named, never "none".
pub fn android_emulators_info(
    systems_with_games: &[String],
    emulators: &dyn Fn(&str) -> crate::resolve::AndroidEmulators,
    catalog: &gu_install::Catalog,
) -> EmulatorsInfo {
    let systems = systems_with_games
        .iter()
        .map(|system| {
            let e = emulators(system);
            let entry = catalog
                .emulators()
                .find(|c| c.systems.iter().any(|s| s == system) && !android_channels(c).is_empty())
                .or_else(|| catalog.entry("retroarch").filter(|_| e.retroarch))
                // RetroArch is there and only lacks a core: no other app to install.
                .filter(|_| e.core.is_none());
            let present = e.installed.is_some();
            let guided = entry.is_some_and(|c| c.policy == gu_install::Policy::Guided);
            EmulatorSystemInfo {
                system: system.clone(),
                present,
                install: !present && entry.is_some() && !guided,
                guided: !present && guided,
                configure_only: !present && entry.is_none(),
                emulator: entry.map(|c| c.id.clone()),
                emulator_name: entry.map(|c| c.name.clone()),
                note: match (e.installed, entry) {
                    (Some(name), _) => name,
                    (None, Some(c)) => c.name.clone(),
                    (None, None) if e.core_missing.is_some() => {
                        format!("RetroArch ({})", e.core_missing.unwrap_or_default())
                    }
                    (None, None) => e.apps.into_iter().take(3).collect::<Vec<_>>().join(", "),
                },
                channels: entry.map(android_channels).unwrap_or_default(),
                core: e.core,
            }
        })
        .collect();
    EmulatorsInfo { systems }
}

/// The place of an emulator among those that start a console's games: the first is the one a
/// game starts with when all are there, so the one to propose.
fn rank(system: &str, emulator: &str) -> usize {
    let platform = gu_core::platform::current();
    gu_systems::catalog()
        .systems
        .iter()
        .find(|s| s.id == system)
        .and_then(|s| {
            s.commands_for(platform)
                .iter()
                .position(|c| c.emulator.as_deref() == Some(emulator))
        })
        .unwrap_or(usize::MAX)
}

/// `found`: emulator ids already present (S2 discovery or a GameUnite install).
pub fn emulators_info(
    systems_with_games: &[String],
    found: &BTreeSet<String>,
    catalog: &gu_install::Catalog,
) -> EmulatorsInfo {
    let systems = systems_with_games
        .iter()
        .map(|system| {
            let mut entries: Vec<&gu_install::Entry> = catalog
                .emulators
                .iter()
                .filter(|e| e.systems.iter().any(|s| s == system))
                .collect();
            entries.sort_by_key(|e| rank(system, &e.id));
            if let Some(e) = entries.iter().find(|e| found.contains(&e.id)) {
                return EmulatorSystemInfo {
                    system: system.clone(),
                    present: true,
                    install: false,
                    guided: false,
                    configure_only: false,
                    emulator: Some(e.id.clone()),
                    emulator_name: Some(e.name.clone()),
                    note: e.name.clone(),
                    channels: android_channels(e),
                    core: None,
                };
            }
            if let Some(e) = entries
                .iter()
                .find(|e| e.policy == gu_install::Policy::Direct)
            {
                return EmulatorSystemInfo {
                    system: system.clone(),
                    present: false,
                    install: true,
                    guided: false,
                    configure_only: false,
                    emulator: Some(e.id.clone()),
                    emulator_name: Some(e.name.clone()),
                    note: e.name.clone(),
                    channels: android_channels(e),
                    core: None,
                };
            }
            if let Some(e) = entries
                .iter()
                .find(|e| e.policy == gu_install::Policy::Guided)
            {
                return EmulatorSystemInfo {
                    system: system.clone(),
                    present: false,
                    install: false,
                    guided: true,
                    configure_only: false,
                    emulator: Some(e.id.clone()),
                    emulator_name: Some(e.name.clone()),
                    note: e.policy_note.clone(),
                    channels: android_channels(e),
                    core: None,
                };
            }
            let e = entries.first();
            EmulatorSystemInfo {
                system: system.clone(),
                present: false,
                install: false,
                guided: false,
                configure_only: true,
                emulator: e.map(|e| e.id.clone()),
                emulator_name: e.map(|e| e.name.clone()),
                note: e.map(|e| e.policy_note.clone()).unwrap_or_default(),
                channels: e.map(|e| android_channels(e)).unwrap_or_default(),
                core: None,
            }
        })
        .collect();
    EmulatorsInfo { systems }
}

// --- System files (BIOS) ------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BiosSystemInfo {
    pub system: String,
    /// `ok`, `missing` or `notNeeded`.
    pub state: String,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BiosInfo {
    pub systems: Vec<BiosSystemInfo>,
}

pub fn bios_info(
    systems_with_games: &[String],
    table: &gu_install::bios::BiosTable,
    folder: &dyn Fn(&str) -> Option<PathBuf>,
) -> BiosInfo {
    let systems = systems_with_games
        .iter()
        .map(|system| {
            let Some(def) = table.get(system) else {
                return BiosSystemInfo {
                    system: system.clone(),
                    state: "notNeeded".into(),
                    missing: Vec::new(),
                };
            };
            let Some(dir) = folder(system) else {
                return BiosSystemInfo {
                    system: system.clone(),
                    state: "missing".into(),
                    missing: def.files.iter().map(|f| f.name.clone()).collect(),
                };
            };
            let missing: Vec<String> = gu_install::bios::check(def, &dir)
                .into_iter()
                .filter(|(_, state)| *state != gu_install::bios::State::Ok)
                .map(|(name, _)| name)
                .collect();
            BiosSystemInfo {
                system: system.clone(),
                state: if missing.is_empty() {
                    "ok".into()
                } else {
                    "missing".into()
                },
                missing,
            }
        })
        .collect();
    BiosInfo { systems }
}

// --- Summary ------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryItem {
    pub step: Step,
    /// `done`, `skipped`, `failed`, `running` or `pending`.
    pub status: String,
    /// Settings section showing the result later (`library`, `emulators`…).
    pub section: Option<String>,
}

/// What the setup ended up with, said in the user's terms on the last screen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryFacts {
    /// Games in the library, store games included.
    pub games: u32,
    /// Consoles with at least one game.
    pub systems: u32,
    /// Stores turned on (`steam`, `epic`…).
    pub stores: Vec<String>,
    /// An emulator install is queued or running.
    pub installing: bool,
    /// Hosts this device can play from.
    pub hosts: Vec<String>,
    /// This PC lets other devices play its games.
    pub sharing: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryInfo {
    pub items: Vec<SummaryItem>,
    pub facts: SummaryFacts,
    /// Linux: Steam is installed, so the shortcut can be offered.
    pub steam_installed: bool,
}

/// Where a step's result lives in the settings afterwards.
pub fn section_for_step(step: Step) -> Option<&'static str> {
    match step {
        Step::Welcome => Some("interface"),
        Step::Profile | Step::Summary => None,
        Step::Existing | Step::Roms => Some("library"),
        Step::Stores => Some("stores"),
        Step::Emulators | Step::Bios => Some("emulators"),
        Step::Remote => Some("remote"),
        Step::Host => Some("host"),
        Step::Startup => Some("startup"),
    }
}

pub fn summary(
    state: &SetupState,
    running: &[Step],
    facts: SummaryFacts,
    steam_installed: bool,
) -> SummaryInfo {
    let items = Step::ALL
        .iter()
        .map(|step| {
            let status = match state.status(*step) {
                Some(StepStatus::Done) => "done",
                Some(StepStatus::Skipped) => "skipped",
                Some(StepStatus::Failed) => "failed",
                None if running.contains(step) => "running",
                None => "pending",
            };
            SummaryItem {
                step: *step,
                status: status.into(),
                section: section_for_step(*step).map(String::from),
            }
        })
        .collect();
    SummaryInfo {
        items,
        facts,
        steam_installed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;

    #[test]
    fn existing_esde_is_imported_and_synced_only_when_recent() {
        let dir = Path::new(r"C:\ES-DE");
        let now = 1_000_000_000;
        let old = existing_info(
            Some(dir),
            120,
            false,
            Some(now - 40 * 86_400),
            now,
            Vec::new(),
        );
        assert!(old.found && old.import);
        assert!(!old.sync, "used 40 days ago");

        let recent = existing_info(
            Some(dir),
            120,
            false,
            Some(now - 3 * 86_400),
            now,
            Vec::new(),
        );
        assert!(recent.import && recent.sync);

        let empty = existing_info(Some(dir), 0, false, Some(now - 3 * 86_400), now, Vec::new());
        assert!(empty.found && !empty.import && !empty.sync);

        let none = existing_info(None, 0, false, None, now, Vec::new());
        assert!(!none.found && !none.import && !none.sync);

        // Android: the games' folder is not chosen yet, nothing could be counted.
        let unread = existing_info(Some(dir), 0, true, Some(now - 40 * 86_400), now, Vec::new());
        assert!(unread.import && !unread.sync);
        assert!(!existing_info(None, 0, true, None, now, Vec::new()).import);
    }

    #[test]
    fn android_rom_folders_are_picked_instead_of_probed() {
        let android = roms_info(true, Vec::new(), vec!["snes".to_string()]);
        assert!(android.pick_saf);
        assert!(android.candidates.is_empty());
        let desktop = roms_info(false, Vec::new(), vec![]);
        assert!(!desktop.pick_saf);
    }

    #[test]
    fn an_android_console_names_its_apps_even_outside_the_catalogue() {
        let emulators = |system: &str| match system {
            "nds" => crate::resolve::AndroidEmulators {
                retroarch: true,
                apps: vec!["DraStic".into()],
                ..Default::default()
            },
            // The Play Store's RetroArch, without a core for it.
            "nes" => crate::resolve::AndroidEmulators {
                retroarch: true,
                core_missing: Some("Mesen".into()),
                core: Some("mesen".into()),
                ..Default::default()
            },
            "ps2" => crate::resolve::AndroidEmulators {
                apps: ["A", "B", "C", "D"].map(String::from).to_vec(),
                ..Default::default()
            },
            "gc" => crate::resolve::AndroidEmulators {
                installed: Some("Dolphin".into()),
                ..Default::default()
            },
            _ => Default::default(),
        };
        let wanted: Vec<String> = ["nds", "ps2", "gc", "x", "nes"].map(String::from).to_vec();
        let info =
            android_emulators_info(&wanted, &emulators, &gu_install::Catalog::embedded()).systems;
        assert!(info[0].install && !info[0].channels.is_empty());
        assert_eq!(info[0].emulator.as_deref(), Some("retroarch"));
        assert!(info[1].configure_only && info[1].channels.is_empty());
        assert_eq!(info[1].note, "A, B, C");
        assert!(info[2].present);
        assert_eq!(info[2].note, "Dolphin");
        assert!(info[3].note.is_empty(), "nothing runs it here");
        assert!(info[4].configure_only && !info[4].present && info[4].channels.is_empty());
        assert_eq!(info[4].note, "RetroArch (Mesen)");
        assert_eq!(info[4].core.as_deref(), Some("mesen"), "GameUnite adds it");
    }

    #[test]
    fn installed_android_packages_map_to_emulators() {
        let cat = gu_install::Catalog::embedded();
        let pkgs = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let found = android_present(
            &cat,
            &pkgs(&[
                "com.retroarch",
                "org.azahar_emu.azahar",
                "com.android.chrome",
            ]),
        );
        assert!(
            found.contains("retroarch") && found.contains("azahar"),
            "{found:?}"
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(android_present(&cat, &pkgs(&["com.retroarch.aarch64"])).contains("retroarch"));
        assert!(android_present(&cat, &pkgs(&["com.retroarchfake"])).is_empty());
        assert!(android_present(&cat, &[]).is_empty());
    }

    #[test]
    fn android_channels_put_stores_with_a_page_last() {
        let cat = gu_install::Catalog::embedded();
        let info = emulators_info(&["gba".to_string()], &BTreeSet::new(), &cat);
        let order: Vec<&str> = info.systems[0]
            .channels
            .iter()
            .map(|c| c.channel.as_str())
            .collect();
        assert_eq!(order, ["apk", "fdroid"]);
    }

    #[test]
    fn the_emulator_proposed_is_the_first_a_game_would_start_with() {
        let cat = gu_install::Catalog::embedded();
        let of = |found: &[&str], system: &str| {
            let found = found.iter().map(|s| s.to_string()).collect();
            emulators_info(&[system.to_string()], &found, &cat).systems[0]
                .emulator
                .clone()
                .unwrap()
        };
        // Before ares, first by its name, and mGBA.
        assert_eq!(of(&[], "gba"), "retroarch");
        assert_eq!(of(&[], "snes"), "retroarch");
        assert_eq!(of(&[], "msx"), "openmsx");
        assert_eq!(of(&["ares", "mgba"], "gba"), "mgba", "what is there first");
    }

    #[test]
    fn an_emulator_is_only_proposed_for_consoles_it_starts() {
        use gu_core::Platform;
        for e in gu_install::Catalog::embedded().emulators() {
            for (platform, there) in [
                (Platform::Windows, e.windows_x64.is_some()),
                (Platform::MacOs, e.macos_arm64.is_some()),
                (Platform::Linux, e.linux_x64.is_some()),
            ] {
                for id in e.systems.iter().filter(|_| there) {
                    let console = gu_systems::catalog().systems.iter().find(|s| s.id == *id);
                    assert!(
                        console.is_some_and(|s| s
                            .commands_for(platform)
                            .iter()
                            .any(|c| c.emulator.as_deref() == Some(&e.id))),
                        "{} starts nothing on {id} ({platform:?})",
                        e.name
                    );
                }
            }
        }
    }

    #[test]
    fn android_emulators_carry_their_install_channels() {
        let cat = gu_install::Catalog::embedded();
        let info = emulators_info(&["dreamcast".to_string()], &BTreeSet::new(), &cat);
        let dreamcast = &info.systems[0];
        assert_eq!(dreamcast.emulator.as_deref(), Some("flycast"));
        let channels: Vec<&str> = dreamcast
            .channels
            .iter()
            .map(|c| c.channel.as_str())
            .collect();
        assert!(channels.contains(&"playStore"), "{channels:?}");
        assert!(channels.contains(&"apk"), "{channels:?}");
        assert_eq!(
            dreamcast
                .channels
                .iter()
                .find(|c| c.channel == "apk")
                .and_then(|c| c.version.clone()),
            Some("2.7".to_string())
        );
    }

    #[test]
    fn emulators_are_present_installable_guided_or_manual() {
        let cat = gu_install::Catalog::embedded();
        let found = BTreeSet::from(["pcsx2".to_string()]);
        let info = emulators_info(&["ps2".to_string(), "switch".to_string()], &found, &cat);
        let ps2 = info.systems.iter().find(|s| s.system == "ps2").unwrap();
        assert!(ps2.present && !ps2.install);
        assert_eq!(ps2.emulator.as_deref(), Some("pcsx2"));

        let switch = info.systems.iter().find(|s| s.system == "switch").unwrap();
        assert!(!switch.present && !switch.install);
        assert!(switch.guided || switch.configure_only);
    }

    #[test]
    fn an_emulator_is_named_whoever_installs_it() {
        let cat = gu_install::Catalog::embedded();
        let wanted: Vec<String> = ["gc", "psvita", "switch"].map(String::from).to_vec();
        let info = emulators_info(&wanted, &BTreeSet::new(), &cat);
        let names: Vec<Option<&str>> = info
            .systems
            .iter()
            .map(|s| s.emulator_name.as_deref())
            .collect();
        // Installed by GameUnite, from its own page, or by hand: never the id of the catalogue.
        assert_eq!(names, [Some("Dolphin"), Some("Vita3K"), Some("Eden")]);
    }

    #[test]
    fn bios_are_not_needed_missing_or_ok() {
        let mut table = BTreeMap::new();
        table.insert(
            "psx".to_string(),
            gu_install::bios::SystemBios {
                emulator: "duckstation".into(),
                folder: "%EMU%".into(),
                files: vec![gu_install::bios::BiosFile {
                    name: "scph5501.bin".into(),
                    md5: vec!["d41d8cd98f00b204e9800998ecf8427e".into()],
                    required: true,
                    purpose: gu_install::bios::Purpose {
                        fr: "BIOS".into(),
                        en: "BIOS".into(),
                    },
                }],
            },
        );
        let systems = vec!["psx".to_string(), "snes".to_string()];
        let none = bios_info(&systems, &table, &|_| None);
        assert_eq!(none.systems[0].state, "missing");
        assert_eq!(none.systems[0].missing, vec!["scph5501.bin"]);
        assert_eq!(none.systems[1].state, "notNeeded");

        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("scph5501.bin"), b"").unwrap();
        let dir = tmp.path().to_path_buf();
        let ok = bios_info(&systems, &table, &|s| (s == "psx").then(|| dir.clone()));
        assert_eq!(ok.systems[0].state, "ok");
        assert!(ok.systems[0].missing.is_empty());
    }

    #[test]
    fn summary_lists_done_skipped_failed_and_running_steps() {
        let mut state = SetupState::default();
        state.mark(Step::Welcome, StepStatus::Done, 1);
        state.mark(Step::Existing, StepStatus::Skipped, 2);
        state.mark(Step::Bios, StepStatus::Failed, 3);
        let s = summary(&state, &[Step::Emulators], SummaryFacts::default(), false);
        let get = |step: Step| s.items.iter().find(|i| i.step == step).unwrap();
        assert_eq!(get(Step::Welcome).status, "done");
        assert_eq!(get(Step::Existing).status, "skipped");
        assert_eq!(get(Step::Bios).status, "failed");
        assert_eq!(get(Step::Emulators).status, "running");
        assert_eq!(get(Step::Roms).status, "pending");
        assert_eq!(get(Step::Roms).section.as_deref(), Some("library"));
        assert_eq!(get(Step::Host).section.as_deref(), Some("host"));
        assert_eq!(get(Step::Profile).section, None);
    }
}
