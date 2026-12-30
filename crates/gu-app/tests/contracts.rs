//! `catalog/contracts.json`: what GameUnite expects of each outside app (its files, the settings
//! it writes in them, its command-line options, its Android intent).
//!
//! The list is taken from the code that talks to the app, so it cannot be out of date: this test
//! fails when the file differs. To rewrite the file after a change in an adapter:
//!
//! ```sh
//! UPDATE_CONTRACTS=1 cargo test -p gu-app --test contracts
//! ```
//!
//! `scripts/contracts/check.mjs` then looks for each of these names in the apps themselves, and
//! tells which ones a new version no longer has (`docs/reference/apps.md`).

#![allow(clippy::unwrap_used)] // The helpers of the tests, as the tests.

use gu_app::android::{StreamApp, STREAM_CLIENTS};
use gu_app::moonlight::{Moonlight, MoonlightKind, Screen};
use gu_cheevos::emulators::Account;
use gu_core::Platform;
use gu_emu::{Domain, Intent, KeyPath, SandboxDirs, Value, KNOWN};
use gu_esde::find_rules::{parse_find_rules, RuleKind};
use gu_launcher::{window, Resolved, WindowMode};
use gu_pads::adapters::PadCtx;
use gu_pads::{Hotkeys, Pad, PadType, Player};
use gu_quality::presets::QualityCtx;
use gu_quality::{Display, GpuVendor, Tier};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/contracts.json");

type Names = BTreeSet<String>;

/// What GameUnite expects of one app.
#[derive(Debug, Default, Serialize)]
struct Contract {
    name: String,
    /// The files GameUnite reads and writes, by role.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, Vec<String>>,
    /// Role, then section, then the settings written there. `*` stands for a number (a player, a
    /// port, a profile).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    settings: BTreeMap<String, BTreeMap<String, Names>>,
    /// Command-line options and commands.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    options: Names,
    #[serde(skip_serializing_if = "Option::is_none")]
    android: Option<Android>,
}

#[derive(Debug, Default, Serialize)]
struct Android {
    /// `package/activity`, by order of preference.
    components: Vec<String>,
    actions: Names,
    extras: Names,
}

#[derive(Serialize)]
struct Contracts {
    about: &'static str,
    apps: BTreeMap<String, Contract>,
}

/// The number of a player, a port or a profile becomes `*`, so that four players make one line:
/// `Pad1`, `input_player3_a_btn`, `player_0_button_a`, and `0` alone in a list. Other numbers
/// stay (`draw_resolution_scale_16`, `layout2`).
fn numbered(name: &str) -> String {
    const COUNTED: [&str; 8] = [
        "player_",
        "player",
        "Player ",
        "Pad",
        "port",
        "Wiimote",
        "SIDevice",
        "profiles\\",
    ];
    if name.len() == 1 && name.starts_with(|c: char| c.is_ascii_digit()) {
        return "*".into();
    }
    for word in COUNTED {
        if let Some(at) = name.find(word) {
            let digit = at + word.len();
            let rest = &name[digit..];
            let one_digit = rest.starts_with(|c: char| c.is_ascii_digit())
                && !rest[1..].starts_with(|c: char| c.is_ascii_digit());
            if one_digit {
                return format!("{}*{}", &name[..digit], &rest[1..]);
            }
        }
    }
    name.to_string()
}

fn add_settings(c: &mut Contract, intents: Vec<Intent>) {
    for i in intents {
        let Some((key, sections)) = i.key.0.split_last() else {
            continue; // the whole file is one value
        };
        let section: Vec<String> = sections.iter().map(|s| numbered(s)).collect();
        c.settings
            .entry(i.role.to_string())
            .or_default()
            .entry(section.join(" › "))
            .or_default()
            .insert(numbered(key));
    }
}

/// Four players holding pads of one kind.
fn players(kind: PadType, apple: bool) -> Vec<Player> {
    (1..=4)
        .map(|n| Player {
            n,
            pad: Pad {
                name: "Controller".into(),
                guid_raw: "030000005e040000ff02000010010000".into(),
                guid_xinput: "030000005e040000ff02000000007801".into(),
                vendor: 0x045e,
                product: 0x02ff,
                kind,
                sensors: true,
                index: u32::from(n) - 1,
                xinput_slot: Some(u32::from(n) - 1),
                apple,
                mapping: "a:b0,b:b1,x:b2,y:b3,back:b4,start:b6,leftshoulder:b9,rightshoulder:b10,\
                          dpup:b11,dpdown:b12,dpleft:b13,dpright:b14,"
                    .into(),
            },
        })
        .collect()
}

/// Every setting GameUnite may write for this emulator: all pads, systems, tiers and graphics
/// cards. The emulator is an empty file in a temporary folder.
fn written(c: &mut Contract, id: &str, exe_start: &str) {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join(format!("{exe_start}.exe"));
    std::fs::write(&exe, b"").unwrap();
    let det = gu_emu::detect(&exe, &SandboxDirs::windows(dir.path())).unwrap();
    let hotkeys = Hotkeys::default();
    let systems: Vec<&str> = gu_systems::catalog()
        .systems
        .iter()
        .map(|s| s.id.as_str())
        .collect();
    let account = Account {
        user: "player".into(),
        token: "token".into(),
        login_at: 0,
        hardcore: false,
    };
    add_settings(c, gu_cheevos::emulators::intents(id, &account));
    for &system in &systems {
        for kind in [
            PadType::Xbox,
            PadType::Ps4,
            PadType::Ps5,
            PadType::SwitchPro,
            PadType::Other,
        ] {
            for apple in [false, true] {
                add_settings(
                    c,
                    gu_pads::adapters::intents(&PadCtx {
                        players: &players(kind, apple),
                        hotkeys: &hotkeys,
                        system,
                        det: &det,
                    }),
                );
            }
        }
        for tier in [Tier::Light, Tier::Medium, Tier::High, Tier::VeryHigh] {
            for vendor in [
                GpuVendor::Nvidia,
                GpuVendor::Amd,
                GpuVendor::Intel,
                GpuVendor::Other,
            ] {
                for widescreen in [false, true] {
                    for (width, height) in [(1280, 800), (1920, 1080), (3440, 1440), (3840, 2160)] {
                        add_settings(
                            c,
                            gu_quality::presets::intents(&QualityCtx {
                                det: &det,
                                system,
                                display: Display {
                                    width,
                                    height,
                                    hz: 60,
                                },
                                tier,
                                vendor,
                                widescreen,
                            }),
                        );
                    }
                }
            }
        }
    }
}

/// `-batch`, `--fullscreen=true` -> `--fullscreen`. Values, paths and variables are not options.
fn option_of(token: &str) -> Option<String> {
    let name = token.split('=').next()?;
    let ok = name.starts_with('-')
        && name.len() > 1
        && name
            .trim_start_matches('-')
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
        && !name
            .trim_start_matches('-')
            .starts_with(|c: char| c.is_ascii_digit());
    ok.then(|| name.to_string())
}

/// The options of a command line. What is between quotes is a value, or the command line that
/// RetroArch hands to its MAME core.
fn options_of(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split('"')
        .step_by(2)
        .flat_map(str::split_whitespace)
        .filter_map(option_of)
}

fn options(c: &mut Contract, id: &str, exe_start: &str) {
    for system in &gu_systems::catalog().systems {
        for platform in [Platform::Windows, Platform::MacOs, Platform::Linux] {
            for command in system.commands_for(platform) {
                if command.emulator.as_deref() == Some(id) {
                    c.options.extend(options_of(&command.template));
                }
            }
        }
    }
    for mode in [WindowMode::Fullscreen, WindowMode::Windowed] {
        let mut r = Resolved {
            label: None,
            program: PathBuf::from(format!("{exe_start}.exe")),
            args: String::new(),
            start_dir: None,
            hide_window: false,
            run_in_background: false,
            emulator: None,
            core: None,
            command_line: String::new(),
        };
        window::apply(&mut r, mode, Some(Path::new("window.cfg")));
        c.options.extend(options_of(&r.args));
    }
}

/// The variables of an Android template: `%EXTRA_ROM%=…` gives `("EXTRA", "ROM")`.
fn android_variables(template: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in template.split_whitespace() {
        let Some((variable, value)) = part.strip_prefix('%').and_then(|p| p.split_once("%="))
        else {
            continue;
        };
        if variable == "ACTION" {
            out.push(("ACTION".into(), value.to_string()));
        } else if let Some((kind, name)) = variable.split_once('_') {
            if kind.starts_with("EXTRA") {
                out.push(("EXTRA".into(), name.to_string()));
            }
        }
    }
    out
}

fn android(c: &mut Contract, id: &str, rule_names: &[&str]) {
    let rules = parse_find_rules(gu_systems::find_rules_xml(Platform::Android)).unwrap();
    let mut a = Android::default();
    for rule in rule_names {
        for r in rules.emulators.get(*rule).into_iter().flatten() {
            if r.kind == RuleKind::AndroidPackage {
                a.components.extend(r.entries.iter().cloned());
            }
        }
    }
    for system in &gu_systems::catalog().systems {
        for command in system.commands_for(Platform::Android) {
            if command.emulator.as_deref() != Some(id) {
                continue;
            }
            for (kind, name) in android_variables(&command.template) {
                if kind == "ACTION" {
                    a.actions.insert(name);
                } else {
                    a.extras.insert(name);
                }
            }
        }
    }
    if !a.components.is_empty() {
        c.android = Some(a);
    }
}

/// Moonlight, from the functions that build its command lines and its intent.
fn moonlight() -> Contract {
    let app = Moonlight {
        kind: MoonlightKind::Exe(PathBuf::from("moonlight")),
    };
    let screen = Screen {
        width: 1920,
        height: 1080,
        fps: 60,
    };
    let mut c = Contract {
        name: "Moonlight".into(),
        ..Contract::default()
    };
    for (_, args) in [
        app.command("host", "app", Some(screen), true, Some(30_000)),
        app.list_command("host"),
        app.pair_command("host", "0000"),
    ] {
        c.options.insert(args[0].clone());
        c.options.extend(args.iter().filter_map(|a| option_of(a)));
    }
    let host = gu_app::android::MoonlightHost {
        uuid: "uuid".into(),
        name: "name".into(),
    };
    let stream = StreamApp {
        name: "app".into(),
        id: Some(1),
        uuid: Some("uuid".into()),
    };
    let mut a = Android::default();
    // Moonlight first: the catalogue installs it. Artemis is a fork that takes the same intent.
    for client in STREAM_CLIENTS.iter().rev() {
        let intent = gu_app::moonlight::android_intent(client.package, &host, &stream);
        a.components.push(format!(
            "{}/{}",
            intent.package,
            intent.activity.unwrap_or_default()
        ));
        a.actions.extend(intent.action);
        a.extras.extend(intent.extras.into_keys());
    }
    c.android = Some(a);
    c
}

/// The names GameUnite writes in the streamer's `apps.json`.
fn apollo() -> Contract {
    let mut c = Contract {
        name: "Apollo".into(),
        files: BTreeMap::from([("apps".into(), vec!["apps.json".into()])]),
        ..Contract::default()
    };
    let json = gu_app::apollo::ensure_app_with_icon(
        r#"{"apps": []}"#,
        Path::new("gameunite.exe"),
        Some(Path::new("icon.png")),
    )
    .expect("an app is added to an empty list");
    let root: serde_json::Value = serde_json::from_str(&json).unwrap();
    let app = root["apps"][0].as_object().unwrap();
    c.settings.insert(
        "apps".into(),
        BTreeMap::from([("apps".into(), app.keys().cloned().collect())]),
    );
    c
}

fn contracts() -> Contracts {
    let mut apps = BTreeMap::new();
    for def in KNOWN {
        let mut c = Contract {
            name: def.name.into(),
            files: def
                .files
                .iter()
                .map(|f| {
                    let names = f
                        .rel
                        .iter()
                        .map(|r| r.trim_start_matches("mac:").replace('\\', "/"))
                        .collect();
                    (f.role.to_string(), names)
                })
                .collect(),
            ..Contract::default()
        };
        if let Some(start) = def.exe_starts.first() {
            written(&mut c, def.id, start);
            if let Some(first) = gu_emu::first_start(def.id) {
                add_settings(
                    &mut c,
                    vec![Intent::new(
                        first.role,
                        KeyPath::new(first.key),
                        Value::Str(first.value.into()),
                        Domain::Quality,
                        "first start",
                    )],
                );
            }
            options(&mut c, def.id, start);
        }
        android(&mut c, def.id, def.esde_rules);
        // RetroArch only stores the options of its cores: the cores are what must know them.
        if let Some(options) = c.settings.remove("core-options") {
            let cores = Contract {
                name: "RetroArch's cores".into(),
                settings: BTreeMap::from([("core-options".into(), options)]),
                ..Contract::default()
            };
            apps.insert("retroarch-cores".into(), cores);
        }
        apps.insert(def.id.to_string(), c);
    }
    apps.insert("moonlight".into(), moonlight());
    apps.insert("apollo".into(), apollo());
    Contracts {
        about: "Generated: UPDATE_CONTRACTS=1 cargo test -p gu-app --test contracts. See docs/reference/apps.md.",
        apps,
    }
}

#[test]
fn the_contracts_file_says_what_the_code_writes() {
    let text = serde_json::to_string_pretty(&contracts()).unwrap() + "\n";
    if std::env::var_os("UPDATE_CONTRACTS").is_some() {
        std::fs::write(FILE, &text).unwrap();
        return;
    }
    let saved = std::fs::read_to_string(FILE)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    let changed: Vec<&str> = text
        .lines()
        .filter(|l| !saved.lines().any(|s| s == *l))
        .chain(saved.lines().filter(|l| !text.lines().any(|t| t == *l)))
        .collect();
    assert!(
        saved == text,
        "catalog/contracts.json is out of date. Run: UPDATE_CONTRACTS=1 cargo test -p gu-app --test contracts\nLines that differ:\n{}",
        changed.join("\n")
    );
}

#[test]
fn every_app_of_the_catalogue_that_gameunite_configures_has_a_contract() {
    let all = contracts();
    for id in ["retroarch", "pcsx2", "dolphin", "rpcs3", "eden", "xemu"] {
        let c = &all.apps[id];
        assert!(!c.settings.is_empty(), "{id}: no setting");
        assert!(!c.options.is_empty(), "{id}: no option");
    }
    assert!(all.apps["retroarch"].android.is_some());
    assert!(all.apps["moonlight"].options.contains("--resolution"));
}
