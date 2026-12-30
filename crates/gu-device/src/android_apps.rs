//! Native Android games: the installed apps the library lists in the `androidgames` system.
//! Pure: the plugin (`src-tauri`) lists the apps and exports their icons, this module selects
//! and shapes them.

use gu_core::{MediaKind, SystemInfo};
use gu_esde::find_rules::{FindRules, RuleKind};
use gu_launcher::IntentSpec;
use gu_library::{ImportGame, ImportSystem};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use ts_rs::TS;

/// System id of the native Android games (also an ES-DE system with `.app` files).
pub const SYSTEM: &str = "androidgames";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct AndroidAppsSettings {
    /// List the installed apps Android classifies as games.
    pub games: bool,
    /// List every launchable app, not only games.
    pub all_apps: bool,
    /// Package names never listed.
    pub exclude: Vec<String>,
}

impl Default for AndroidAppsSettings {
    fn default() -> Self {
        Self {
            games: true,
            all_apps: false,
            exclude: Vec::new(),
        }
    }
}

/// A launchable app, as listed by the Android plugin (which gu-app does not depend on).
#[derive(Debug, Clone, PartialEq)]
pub struct AppEntry {
    pub package: String,
    pub activity: String,
    pub label: String,
    pub is_game: bool,
    pub icon: Option<PathBuf>,
    pub banner: Option<PathBuf>,
}

/// The package part of every Android `androidpackage` entry of every emulator.
pub fn emulator_packages(rules: &FindRules) -> HashSet<String> {
    rules
        .emulators
        .values()
        .flatten()
        .filter(|r| r.kind == RuleKind::AndroidPackage)
        .flat_map(|r| &r.entries)
        .filter_map(|e| e.split('/').next())
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// Launchers and streaming clients their authors declare as games: ES-DE, Daijishō, Pegasus,
/// Beacon, and Moonlight with its variants (Artemis…), which GameUnite uses itself.
const NOT_GAMES: [&str; 6] = [
    "org.es_de.frontend",
    "com.magneticchen.daijishou",
    "org.pegasus_frontend.android",
    "com.radikal.gamelauncher",
    "com.limelight",
    // FullRoid, an emulator GameUnite does not start (also its `.pro`).
    "com.fulldive.extension.fullroid",
];

fn is_tool(package: &str) -> bool {
    NOT_GAMES
        .iter()
        .any(|t| package == *t || package.starts_with(&format!("{t}.")))
}

/// The apps to list: games (or every app), never GameUnite, an emulator or an excluded package.
pub fn select(
    apps: &[AppEntry],
    settings: &AndroidAppsSettings,
    emulators: &HashSet<String>,
    own_package: &str,
) -> Vec<AppEntry> {
    if !settings.games && !settings.all_apps {
        return Vec::new();
    }
    apps.iter()
        .filter(|a| (a.is_game && !is_tool(&a.package)) || settings.all_apps)
        .filter(|a| a.package != own_package && !a.package.starts_with("app.gameunite"))
        .filter(|a| !emulators.contains(&a.package))
        .filter(|a| !settings.exclude.contains(&a.package))
        .cloned()
        .collect()
}

/// The `androidgames` system for these apps, games sorted by label.
pub fn import_system(apps: &[AppEntry], order: usize) -> ImportSystem {
    ImportSystem {
        info: SystemInfo {
            id: SYSTEM.into(),
            name: "Android".into(),
            full_name: "Android Games".into(),
            manufacturer: Some("Google".into()),
            year: None,
            rom_dir: PathBuf::new(),
            extensions: Vec::new(),
            platform_ids: vec!["android".into()],
            sort_order: order as i64,
            hidden: false,
        },
        alt_emulator: None,
        games: games(apps),
    }
}

/// The import rows of these apps, sorted by label (case-insensitive).
pub fn games(apps: &[AppEntry]) -> Vec<ImportGame> {
    let mut sorted: Vec<&AppEntry> = apps.iter().collect();
    sorted.sort_by_key(|a| a.label.to_lowercase());
    sorted
        .into_iter()
        .map(|a| {
            let mut g =
                ImportGame::new(format!("android:{}", a.package), a.label.clone(), "android");
            g.launch_uri = Some(format!("android:{}/{}", a.package, a.activity));
            g.installed = true;
            if let Some(icon) = &a.icon {
                g.media.push((MediaKind::Cover, icon.clone()));
                g.media.push((MediaKind::Marquee, icon.clone()));
            }
            if let Some(banner) = &a.banner {
                g.media.push((MediaKind::Fanart, banner.clone()));
            }
            g
        })
        .collect()
}

/// The intent that opens `android:<package>/<activity>`.
pub fn app_plan(launch_uri: &str) -> Option<IntentSpec> {
    let (package, activity) = launch_uri.strip_prefix("android:")?.split_once('/')?;
    if package.is_empty() || activity.is_empty() {
        return None;
    }
    Some(IntentSpec {
        package: package.into(),
        activity: Some(activity.into()),
        action: Some("android.intent.action.MAIN".into()),
        category: Some("android.intent.category.LAUNCHER".into()),
        mime: None,
        data: None,
        extras: BTreeMap::new(),
        flags: Vec::new(),
        grant_read: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_esde::find_rules::parse_find_rules;

    fn app(package: &str, label: &str, is_game: bool) -> AppEntry {
        AppEntry {
            package: package.into(),
            activity: format!("{package}.Main"),
            label: label.into(),
            is_game,
            icon: None,
            banner: None,
        }
    }

    fn emus() -> HashSet<String> {
        ["com.retroarch.aarch64".to_string()].into()
    }

    #[test]
    fn games_are_kept_and_other_apps_dropped() {
        let apps = [app("a.game", "G", true), app("a.tool", "T", false)];
        let got = select(
            &apps,
            &AndroidAppsSettings::default(),
            &emus(),
            "app.gameunite.x",
        );
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].package, "a.game");
    }

    #[test]
    fn launchers_and_streaming_clients_are_not_games() {
        let apps = [
            app("org.es_de.frontend", "ES-DE", true),
            app("com.limelight.noir", "Artemis", true),
            app("com.fulldive.extension.fullroid.pro", "FullRoid X", true),
            app("com.limelightgames.run", "Another", true),
        ];
        let got = select(&apps, &AndroidAppsSettings::default(), &emus(), "x");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].label, "Another");
    }

    #[test]
    fn all_apps_keeps_everything_but_the_exceptions() {
        let apps = [
            app("a.game", "G", true),
            app("a.tool", "T", false),
            app("app.gameunite.beta", "Me", true),
            app("com.me", "Mine", true),
            app("com.retroarch.aarch64", "RetroArch", true),
            app("a.hidden", "H", true),
        ];
        let s = AndroidAppsSettings {
            all_apps: true,
            exclude: vec!["a.hidden".into()],
            ..Default::default()
        };
        let got: Vec<_> = select(&apps, &s, &emus(), "com.me")
            .into_iter()
            .map(|a| a.package)
            .collect();
        assert_eq!(got, vec!["a.game", "a.tool"]);
    }

    #[test]
    fn nothing_when_both_switches_are_off() {
        let s = AndroidAppsSettings {
            games: false,
            all_apps: false,
            exclude: vec![],
        };
        assert!(select(&[app("a", "A", true)], &s, &emus(), "x").is_empty());
    }

    #[test]
    fn emulator_packages_come_from_android_rules() {
        let rules = parse_find_rules(
            r#"<ruleList>
              <emulator name="RETROARCH"><rule type="androidpackage"><entry>com.retroarch.aarch64/com.x.Main</entry><entry>com.retroarch/.Main</entry></rule></emulator>
              <emulator name="DOLPHIN"><rule type="systempath"><entry>dolphin</entry></rule></emulator>
            </ruleList>"#,
        )
        .unwrap();
        let got = emulator_packages(&rules);
        assert_eq!(
            got,
            HashSet::from([
                "com.retroarch.aarch64".to_string(),
                "com.retroarch".to_string()
            ])
        );
    }

    #[test]
    fn import_system_shape_order_and_media() {
        let mut b = app("b.pkg", "banana", true);
        b.icon = Some("/m/b.png".into());
        b.banner = Some("/m/b-banner.png".into());
        let a = app("a.pkg", "Apple", true);
        let sys = import_system(&[b, a], 7);
        assert_eq!(sys.info.id, SYSTEM);
        assert_eq!(sys.info.name, "Android");
        assert_eq!(sys.info.full_name, "Android Games");
        assert_eq!(sys.info.manufacturer.as_deref(), Some("Google"));
        assert_eq!(sys.info.sort_order, 7);
        assert_eq!(sys.games[0].meta.name, "Apple");
        let g = &sys.games[1];
        assert_eq!(g.path, "android:b.pkg");
        assert_eq!(g.launch_uri.as_deref(), Some("android:b.pkg/b.pkg.Main"));
        assert_eq!(g.source, "android");
        assert!(g.installed);
        assert_eq!(
            g.media,
            vec![
                (MediaKind::Cover, "/m/b.png".into()),
                (MediaKind::Marquee, "/m/b.png".into()),
                (MediaKind::Fanart, "/m/b-banner.png".into()),
            ]
        );
        assert!(sys.games[0].media.is_empty());
    }

    #[test]
    fn the_app_plan_opens_the_launcher_activity() {
        let spec = app_plan("android:com.foo/com.foo.Main").unwrap();
        assert_eq!(spec.package, "com.foo");
        assert_eq!(spec.activity.as_deref(), Some("com.foo.Main"));
        assert_eq!(spec.action.as_deref(), Some("android.intent.action.MAIN"));
        assert_eq!(
            spec.category.as_deref(),
            Some("android.intent.category.LAUNCHER")
        );
        assert!(spec.flags.is_empty() && spec.extras.is_empty() && spec.data.is_none());
        assert!(app_plan("steam://x").is_none());
        assert!(app_plan("android:com.foo").is_none());
    }
}
