//! What the running platform can do, so that the interface hides what it cannot instead of
//! failing (spec macOS/Android section 4.4).

use gu_core::platform::Platform;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Capabilities {
    pub platform: Platform,
    /// Closing a game GameUnite started (job objects on Windows, signals elsewhere).
    pub can_kill_game: bool,
    /// The two exit buttons pressed together leave the game.
    pub has_exit_combo: bool,
    /// Following the launched process to know when the game ends.
    pub can_watch_process: bool,
    pub can_install_emulators: bool,
    pub can_configure_emulators: bool,
    /// Games start through an Android intent rather than a process.
    pub launches_by_intent: bool,
    /// Start with the system (Run key, Login Item, XDG autostart, home app).
    pub can_autostart: bool,
    /// Linux: add GameUnite to Steam as a non-Steam game (L3).
    pub can_add_to_steam: bool,
    /// Android: GameUnite can be chosen as the home app (A0.3).
    pub has_home_app: bool,
    /// Android: the user can grant usage access for exact play time (A1.2).
    pub has_usage_access: bool,
    /// The stores whose games can be found and launched on this platform.
    pub stores: Vec<&'static str>,
}

const WINDOWS_STORES: [&str; 17] = [
    "steam",
    "epic",
    "gog",
    "ubisoft",
    "ea",
    "battlenet",
    "xbox",
    "riot",
    "ankama",
    "minecraft",
    "amazon",
    "itch",
    "rockstar",
    "hoyoverse",
    "wargaming",
    "roblox",
    "launchers",
];
const MACOS_STORES: [&str; 9] = [
    "steam",
    "epic",
    "gog",
    "riot",
    "ankama",
    "minecraft",
    "itch",
    "roblox",
    "launchers",
];
const LINUX_STORES: [&str; 6] = ["steam", "heroic", "ankama", "minecraft", "itch", "lutris"];

impl Capabilities {
    pub fn of(platform: Platform) -> Self {
        match platform {
            Platform::Windows => Self {
                platform,
                can_kill_game: true,
                has_exit_combo: true,
                can_watch_process: true,
                can_install_emulators: true,
                can_configure_emulators: true,
                launches_by_intent: false,
                can_autostart: true,
                can_add_to_steam: false,
                has_home_app: false,
                has_usage_access: false,
                stores: WINDOWS_STORES.to_vec(),
            },
            Platform::MacOs => Self {
                platform,
                can_kill_game: true,
                has_exit_combo: true,
                can_watch_process: true,
                can_install_emulators: true,
                can_configure_emulators: true,
                launches_by_intent: false,
                can_autostart: true,
                can_add_to_steam: false,
                has_home_app: false,
                has_usage_access: false,
                stores: MACOS_STORES.to_vec(),
            },
            Platform::Linux => Self {
                platform,
                can_kill_game: true,
                has_exit_combo: true,
                can_watch_process: true,
                can_install_emulators: true,
                can_configure_emulators: true,
                launches_by_intent: false,
                can_autostart: true,
                can_add_to_steam: true,
                has_home_app: false,
                has_usage_access: false,
                stores: LINUX_STORES.to_vec(),
            },
            Platform::Android => Self {
                platform,
                can_kill_game: false,
                has_exit_combo: false,
                can_watch_process: false,
                can_install_emulators: true,
                // The screen is reachable: writable emulators show their automatic setup,
                // the others show the manual checklist (spec §7.5).
                can_configure_emulators: true,
                launches_by_intent: true,
                // Starting with the session is the home app's job on Android (`has_home_app`).
                can_autostart: false,
                can_add_to_steam: false,
                has_home_app: true,
                has_usage_access: true,
                stores: Vec::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_can_do_everything_android_cannot_watch_games() {
        let w = Capabilities::of(Platform::Windows);
        assert!(
            w.can_kill_game
                && w.has_exit_combo
                && w.can_install_emulators
                && w.can_configure_emulators
        );
        assert_eq!(
            w.stores,
            vec![
                "steam",
                "epic",
                "gog",
                "ubisoft",
                "ea",
                "battlenet",
                "xbox",
                "riot",
                "ankama",
                "minecraft",
                "amazon",
                "itch",
                "rockstar",
                "hoyoverse",
                "wargaming",
                "roblox",
                "launchers"
            ]
        );
        let a = Capabilities::of(Platform::Android);
        assert!(!a.can_kill_game && !a.has_exit_combo && !a.can_watch_process);
        assert!(
            a.can_install_emulators,
            "the store, F-Droid and the system installer"
        );
        assert!(
            a.can_configure_emulators,
            "writable emulators are configured, the others show a checklist"
        );
        assert!(a.stores.is_empty());
        assert!(a.launches_by_intent);
        assert!(a.has_home_app && a.has_usage_access);
        assert!(
            !a.can_autostart,
            "the home app replaces starting with the session"
        );
        assert!(!w.has_home_app && !w.has_usage_access);
    }
}
