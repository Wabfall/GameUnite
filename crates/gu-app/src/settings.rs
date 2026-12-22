//! `settings.json`: every setting of GameUnite (spec §11), exported to TypeScript.

use crate::resolve::PlayLocation;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct Settings {
    #[ts(type = "string | null")]
    pub esde_data_dir: Option<PathBuf>,
    #[ts(type = "string | null")]
    pub esde_install_dir: Option<PathBuf>,
    #[ts(type = "string | null")]
    pub rom_dir: Option<PathBuf>,
    pub pc_games: PcGamesSettings,
    pub android_apps: crate::android_apps::AndroidAppsSettings,
    /// An interface language id (`fr`, `en`, `ja`…, `ui/src/lib/i18n/languages.ts`); `None` follows
    /// the system language. An id the interface does not know shows English.
    pub language: Option<String>,
    pub input: InputSettings,
    pub library: LibrarySettings,
    pub systems: SystemsSettings,
    /// Emulators already on the machine (S2): the user's choice and extra folders to search.
    pub emulators: EmulatorSettings,
    pub esde: EsdeCompat,
    pub launch: LaunchSettings,
    pub events: EventSettings,
    pub interface: InterfaceSettings,
    pub kid: KidSettings,
    pub screensaver: ScreensaverSettings,
    pub display: DisplaySettings,
    pub quality: QualitySettings,
    pub updates: UpdateSettings,
    pub scraper: ScraperSettings,
    pub cheevos: CheevosSettings,
    pub remote: RemoteSettings,
    pub secrets: SecretsSettings,
}

/// Credentials that cannot reach the platform keyring (Linux).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct SecretsSettings {
    /// The user accepted an encrypted file in the config folder when no keyring is unlocked.
    pub allow_file_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct LibrarySettings {
    /// A game missing from its folder is deleted, with its data, after this many days.
    pub purge_missing_after_days: u32,
    /// Hidden games come back in lists, greyed (Full mode only).
    pub show_hidden_games: bool,
    /// Consoles not shown, games included.
    pub hidden_systems: Vec<String>,
    /// Consoles shown first, in this order; the others follow in ES-DE's order.
    pub system_order: Vec<String>,
    /// Folders that contain games (spec 5.1). Empty: `romDir`, ES-DE's ROMDirectory or ~/ROMs,
    /// as before, through `roots::effective_roots`.
    pub roots: Vec<crate::roots::LibraryRoot>,
    /// Folder name (folded, see `gu_systems::recognise::folder_key`) → system, written by the
    /// "Not recognised" screen.
    pub folder_systems: std::collections::BTreeMap<String, String>,
    /// Network roots are rescanned this often (minutes); 0 = only on demand.
    pub rescan_minutes: u32,
    /// Absolute paths the user told "Not recognised" to ignore.
    pub ignored: Vec<String>,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            purge_missing_after_days: 30,
            show_hidden_games: false,
            hidden_systems: Vec::new(),
            system_order: Vec::new(),
            roots: Vec::new(),
            folder_systems: std::collections::BTreeMap::new(),
            rescan_minutes: 60,
            ignored: Vec::new(),
        }
    }
}

/// GameUnite's own system definitions (S0).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct SystemsSettings {
    /// The one-time conversion of an ES-DE setup's differences to overrides was done.
    pub migrated_from_esde: bool,
}

/// Emulators already on the machine (S2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct EmulatorSettings {
    /// Emulator id → executable the user chose when several installs were found.
    #[ts(type = "Record<string, string>")]
    pub paths: BTreeMap<String, PathBuf>,
    /// Folders searched in addition to the common ones.
    #[ts(type = "string[]")]
    pub extra_dirs: Vec<PathBuf>,
    /// Android: RetroArch cores the player said are installed; GameUnite cannot see them.
    pub retroarch_cores: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct EsdeCompat {
    /// Write favorites, play counts, play time and emulator choices back to ES-DE gamelists.
    pub write_back: bool,
}

impl Default for EsdeCompat {
    fn default() -> Self {
        Self { write_back: true }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum GlyphStyle {
    /// From the gamepad plugged in.
    #[default]
    Auto,
    Xbox,
    Playstation,
    Nintendo,
    Generic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct InputSettings {
    /// Nintendo pads: the right button (A) confirms and the bottom one (B) goes back.
    pub nintendo_confirm_east: bool,
    pub glyphs: GlyphStyle,
    /// Pad kind (`xbox`…) → whole profile `button → action`; absent: the default.
    pub profiles: BTreeMap<String, BTreeMap<String, String>>,
    /// Action → keys (`Enter`, `Shift+Tab`, `f`…); absent: the default keys.
    pub keyboard: BTreeMap<String, Vec<String>>,
    /// Pressed together twice within 3 s: leave the game.
    pub exit_buttons: Vec<String>,
    /// Common shortcuts written in the emulators (spec emulation §6.3).
    pub game_hotkeys: gu_pads::Hotkeys,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            nintendo_confirm_east: true,
            glyphs: GlyphStyle::Auto,
            profiles: BTreeMap::new(),
            keyboard: BTreeMap::new(),
            exit_buttons: vec!["select".into(), "start".into()],
            game_hotkeys: gu_pads::Hotkeys::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct PcGamesSettings {
    pub steam: bool,
    pub epic: bool,
    pub ubisoft: bool,
    pub gog: bool,
    pub ea: bool,
    pub battlenet: bool,
    pub xbox: bool,
    pub riot: bool,
    pub ankama: bool,
    pub minecraft: bool,
    pub amazon: bool,
    pub itch: bool,
    pub rockstar: bool,
    pub hoyoverse: bool,
    pub wargaming: bool,
    pub roblox: bool,
    pub lutris: bool,
    /// Launchers of single games and publishers (Jagex, RSI, Warframe…).
    pub launchers: bool,
    /// Games of no store, found in the games folders, the shortcuts and the menus.
    pub local: bool,
    /// Games added by hand (Réglages › Magasins › Ajouter un jeu).
    pub custom_games: Vec<CustomGame>,
    /// List owned games that are not installed (Steam account, GOG Galaxy, Heroic).
    pub show_owned: bool,
    /// SteamID64 to use instead of the one read from the Steam client.
    pub steam_id: Option<String>,
    /// Keys like `steam:1145360`.
    pub exclude: Vec<String>,
    /// Skip ES-DE `windows` entries that launch a detected store game.
    pub hide_esde_duplicates: bool,
    /// D2: folders Epic and GOG installs go to (proposed on first install).
    pub library_dirs: crate::pc_library::PcGameDirs,
    /// D2: stop tool downloads while a game runs (default on).
    pub pause_while_playing: bool,
}

impl Default for PcGamesSettings {
    fn default() -> Self {
        Self {
            steam: true,
            epic: true,
            ubisoft: true,
            gog: true,
            ea: true,
            battlenet: true,
            xbox: true,
            riot: true,
            ankama: true,
            minecraft: true,
            amazon: true,
            itch: true,
            rockstar: true,
            hoyoverse: true,
            wargaming: true,
            roblox: true,
            lutris: true,
            launchers: true,
            local: true,
            show_owned: true,
            custom_games: Vec::new(),
            steam_id: None,
            exclude: Vec::new(),
            hide_esde_duplicates: true,
            library_dirs: crate::pc_library::PcGameDirs::default(),
            pause_while_playing: true,
        }
    }
}

impl PcGamesSettings {
    pub fn pc_sources(&self) -> gu_pcgames::PcSources {
        gu_pcgames::PcSources {
            steam: self.steam,
            epic: self.epic,
            ubisoft: self.ubisoft,
            gog: self.gog,
            ea: self.ea,
            battlenet: self.battlenet,
            xbox: self.xbox,
            riot: self.riot,
            ankama: self.ankama,
            minecraft: self.minecraft,
            amazon: self.amazon,
            itch: self.itch,
            rockstar: self.rockstar,
            hoyoverse: self.hoyoverse,
            wargaming: self.wargaming,
            roblox: self.roblox,
            lutris: self.lutris,
            launchers: self.launchers,
        }
    }
}

/// A game added by hand: a program, an app, a shortcut or a link.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct CustomGame {
    pub id: String,
    pub name: String,
    pub target: String,
    pub args: Vec<String>,
    pub start_dir: Option<String>,
}

impl PcGamesSettings {
    /// The games added by hand, as the import lists them.
    pub fn custom(&self) -> Vec<gu_pcgames::PcGame> {
        let list: Vec<gu_pcgames::custom::CustomGame> = self
            .custom_games
            .iter()
            .map(|c| gu_pcgames::custom::CustomGame {
                id: c.id.clone(),
                name: c.name.clone(),
                target: c.target.clone(),
                args: c.args.clone(),
                start_dir: c.start_dir.clone(),
            })
            .collect();
        gu_pcgames::custom::custom_games(&list)
    }
}

/// Full screen or window for emulators, by their command-line options.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum EmulatorWindow {
    /// Command and emulator settings left as they are.
    Emulator,
    #[default]
    Fullscreen,
    Windowed,
}

impl EmulatorWindow {
    pub fn mode(self) -> Option<gu_launcher::WindowMode> {
        match self {
            EmulatorWindow::Emulator => None,
            EmulatorWindow::Fullscreen => Some(gu_launcher::WindowMode::Fullscreen),
            EmulatorWindow::Windowed => Some(gu_launcher::WindowMode::Windowed),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct LaunchSettings {
    pub emulator_window: EmulatorWindow,
    pub minimize_on_launch: bool,
    /// Videos stopped and gamepads ignored by the interface during a game.
    pub pause_interface: bool,
    pub return_to_front: bool,
    pub track_playtime: bool,
    /// Select + Start twice closes the game.
    pub exit_combo: bool,
    /// Seconds between the close request and the forced stop.
    #[ts(type = "number")]
    pub kill_after_s: u64,
    #[ts(type = "number")]
    pub pc_kill_after_s: u64,
    /// Executable names (start, lower case) of emulators that handle the exit themselves.
    pub self_exit_emulators: Vec<String>,
    /// Added to the built-in emulator log table (key: start of the executable name).
    pub emulator_logs: BTreeMap<String, Vec<String>>,
}

impl Default for LaunchSettings {
    fn default() -> Self {
        Self {
            emulator_window: EmulatorWindow::Fullscreen,
            minimize_on_launch: false,
            pause_interface: true,
            return_to_front: true,
            track_playtime: true,
            exit_combo: true,
            kill_after_s: 6,
            pc_kill_after_s: 12,
            self_exit_emulators: vec!["retroarch".into()],
            emulator_logs: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct EventSettings {
    /// A script still running after this many seconds is stopped.
    #[ts(type = "number")]
    pub timeout_s: u64,
}

impl Default for EventSettings {
    fn default() -> Self {
        Self { timeout_s: 10 }
    }
}

/// How GameUnite turns on Android (games keep their emulator's choice).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Orientation {
    /// Follows the device and the system rotation lock.
    #[default]
    Auto,
    Landscape,
    Portrait,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum UiMode {
    #[default]
    Full,
    Kiosk,
    Kid,
}

impl UiMode {
    pub fn as_str(self) -> &'static str {
        match self {
            UiMode::Full => "full",
            UiMode::Kiosk => "kiosk",
            UiMode::Kid => "kid",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [UiMode::Full, UiMode::Kiosk, UiMode::Kid]
            .into_iter()
            .find(|m| m.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum PreviewSound {
    /// Muted until the first action (WebView rule), then on.
    #[default]
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct InterfaceSettings {
    pub mode: UiMode,
    /// Four of `up`, `down`, `left`, `right`, `accept`, `favorite`, `sound`, `tab_prev`, `tab_next`.
    pub code: Vec<String>,
    pub start_fullscreen: bool,
    pub start_with_windows: bool,
    /// Preview videos on the home and the game page.
    pub previews: bool,
    pub preview_delay_ms: u32,
    pub preview_sound: PreviewSound,
    /// Short console-like sounds when moving, confirming, going back, launching.
    pub ui_sounds: bool,
    /// Their volume, 0 to 100.
    pub ui_sound_volume: u32,
    /// Android: auto (default), landscape or portrait.
    pub orientation: Orientation,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            mode: UiMode::Full,
            code: Vec::new(),
            start_fullscreen: true,
            start_with_windows: false,
            previews: true,
            preview_delay_ms: 1300,
            preview_sound: PreviewSound::Auto,
            ui_sounds: true,
            ui_sound_volume: 60,
            orientation: Orientation::default(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct KidSettings {
    /// Games rated for this age or less are allowed too (when the scraper filled the rating).
    pub max_age: Option<u8>,
    /// Collections shown in Kid mode, by name; empty: all.
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ScreensaverKind {
    #[default]
    Video,
    Slideshow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ScreensaverSettings {
    /// Minutes without any action; 0: never.
    pub delay_min: u32,
    pub kind: ScreensaverKind,
    /// `all`, `favorites` or `collection:<name>`.
    pub source: String,
}

impl Default for ScreensaverSettings {
    fn default() -> Self {
        Self {
            delay_min: 10,
            kind: ScreensaverKind::Video,
            source: "all".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Density {
    /// Compact under 820 px of height, normal otherwise.
    #[default]
    Auto,
    Compact,
    Normal,
    Large,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct DisplaySettings {
    /// `salon` or a folder of `<configuration>\themes\`.
    pub theme: String,
    pub density: Density,
    /// Percent, 80 to 140.
    pub text_scale: u32,
    /// Safe margins for TVs that crop the picture, percent, 0 to 5.
    pub overscan: u32,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            theme: "salon".into(),
            density: Density::Auto,
            text_scale: 100,
            overscan: 0,
        }
    }
}

/// RetroAchievements in the emulators (spec emulation E4).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct CheevosSettings {
    /// No save states nor rewind; achievements counted apart.
    pub hardcore: bool,
}

/// The GameUnite link on this PC (R1): other devices can play its games through Moonlight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteSettings {
    /// Off by default: no server, no announcement on the network.
    pub host_enabled: bool,
    /// Name clients show; `None` uses the computer name.
    pub host_name: Option<String>,
    /// HTTPS port; Sunshine uses 47984-48010, so 47800 stays clear of it.
    pub port: u16,
    /// Systems whose games are shared (`pcgames` shares installed store games).
    pub shared_systems: Vec<String>,
    /// Copy started by default when a game is both here and on a host.
    pub prefer: PlayLocation,
    /// Pass this screen's resolution and frame rate to Moonlight.
    pub pass_resolution: bool,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            host_enabled: false,
            host_name: None,
            port: 47800,
            shared_systems: ["pcgames", "ps3", "switch", "wiiu", "xbox360"]
                .map(String::from)
                .to_vec(),
            prefer: PlayLocation::Local,
            pass_resolution: true,
        }
    }
}

/// Graphics quality of the emulators.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct QualitySettings {
    /// `None`: automatic from the GPU.
    pub forced_tier: Option<gu_quality::Tier>,
    /// Widescreen patches on where they exist, unless the game says no.
    pub widescreen: bool,
}

impl Default for QualitySettings {
    fn default() -> Self {
        Self {
            forced_tier: None,
            widescreen: true,
        }
    }
}

/// The `latest.json` the release workflow attaches to every GitHub release.
pub const DEFAULT_UPDATE_ENDPOINT: &str = concat!(
    env!("CARGO_PKG_REPOSITORY"),
    "/releases/latest/download/latest.json"
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateSettings {
    /// Checks at startup and from Settings › About.
    pub enabled: bool,
    /// `https://…/latest.json` of the updater; empty: the official GitHub release.
    pub endpoint: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            endpoint: String::new(),
        }
    }
}

impl UpdateSettings {
    /// The address the updater reads: the one set by hand, else [`DEFAULT_UPDATE_ENDPOINT`].
    pub fn effective_endpoint(&self) -> &str {
        if self.endpoint.is_empty() {
            DEFAULT_UPDATE_ENDPOINT
        } else {
            &self.endpoint
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct ScraperSettings {
    /// `screenscraper`, `launchbox`, `libretro`, asked in this order.
    pub sources: Vec<String>,
    /// `fr`, `eu`, `us`, `wor`, `jp`: names, dates and images.
    pub regions: Vec<String>,
    /// Descriptions and genres.
    pub languages: Vec<String>,
    pub media: Vec<gu_core::MediaKind>,
    pub fields: Vec<gu_library::ScrapeField>,
    /// Replace values already there (never locked ones).
    pub overwrite: bool,
    /// Fetch details for new games on its own after an import (without ScreenScraper when
    /// there is no developer account: the other sources need none).
    pub auto: bool,
    /// Also work while a game runs.
    pub during_game: bool,
    /// A source that did not find a game is asked again after this many days.
    pub retry_days: u32,
}

impl Default for ScraperSettings {
    fn default() -> Self {
        use gu_core::MediaKind as K;
        Self {
            sources: ["screenscraper", "launchbox", "libretro"]
                .map(String::from)
                .to_vec(),
            regions: ["fr", "eu", "us", "wor", "jp"].map(String::from).to_vec(),
            languages: ["fr", "en"].map(String::from).to_vec(),
            media: vec![
                K::Cover,
                K::Screenshot,
                K::Titlescreen,
                K::Marquee,
                K::Fanart,
                K::Box3d,
                K::Video,
                K::Manual,
            ],
            fields: gu_library::ScrapeField::ALL.to_vec(),
            overwrite: false,
            auto: true,
            during_game: false,
            retry_days: 30,
        }
    }
}

/// Actions of the remappable keyboard (`input.keyboard`).
pub const KEY_ACTIONS: [&str; 11] = [
    "accept",
    "back",
    "favorite",
    "sound",
    "tab_prev",
    "tab_next",
    "page_prev",
    "page_next",
    "menu",
    "select",
    "fullscreen",
];

/// A theme folder name: 1 to 40 of `a-z`, `0-9`, `-`.
pub fn valid_theme_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Values out of range: `setting_invalid:<path>` with the path of `settings.json`.
pub fn validate(s: &Settings) -> Result<(), String> {
    let bad = |what: &str| Err(format!("setting_invalid:{what}"));
    if s.language
        .as_deref()
        .is_some_and(|l| !(2..=3).contains(&l.len()) || !l.chars().all(|c| c.is_ascii_lowercase()))
    {
        return bad("language");
    }
    if !(1..=120).contains(&s.launch.kill_after_s) {
        return bad("launch.killAfterS");
    }
    if !(1..=300).contains(&s.launch.pc_kill_after_s) {
        return bad("launch.pcKillAfterS");
    }
    if !(1..=600).contains(&s.events.timeout_s) {
        return bad("events.timeoutS");
    }
    if !(1..=3650).contains(&s.library.purge_missing_after_days) {
        return bad("library.purgeMissingAfterDays");
    }
    if s.screensaver.delay_min > 240 {
        return bad("screensaver.delayMin");
    }
    let src = s.screensaver.source.as_str();
    if !(src == "all"
        || src == "favorites"
        || src
            .strip_prefix("collection:")
            .is_some_and(|n| !n.trim().is_empty()))
    {
        return bad("screensaver.source");
    }
    if s.kid.max_age.is_some_and(|a| a > 18) {
        return bad("kid.maxAge");
    }
    if s.interface.preview_delay_ms > 10_000 {
        return bad("interface.previewDelayMs");
    }
    if s.interface.ui_sound_volume > 100 {
        return bad("interface.uiSoundVolume");
    }
    if !valid_theme_id(&s.display.theme) {
        return bad("display.theme");
    }
    if !(80..=140).contains(&s.display.text_scale) {
        return bad("display.textScale");
    }
    if s.display.overscan > 5 {
        return bad("display.overscan");
    }
    if !(1024..=65535).contains(&s.remote.port) {
        return bad("remote.port");
    }
    if s.remote
        .host_name
        .as_deref()
        .is_some_and(|n| n.trim().is_empty() || n.chars().count() > 60)
    {
        return bad("remote.hostName");
    }
    if gu_input::check_exit_buttons(&s.input.exit_buttons).is_err() {
        return bad("input.exitButtons");
    }
    if s.input.profiles.iter().any(|(kind, p)| {
        gu_input::PadKind::parse(kind).is_none() || gu_input::Profile::check(p).is_err()
    }) {
        return bad("input.profiles");
    }
    let mut keys: Vec<&String> = Vec::new();
    for (action, list) in &s.input.keyboard {
        if !KEY_ACTIONS.contains(&action.as_str())
            || list.iter().any(|k| k.is_empty() || keys.contains(&k))
        {
            return bad("input.keyboard");
        }
        keys.extend(list);
    }
    if !(1..=365).contains(&s.scraper.retry_days) {
        return bad("scraper.retryDays");
    }
    if !s.updates.endpoint.is_empty() && !s.updates.endpoint.starts_with("https://") {
        return bad("updates.endpoint");
    }
    Ok(())
}

/// What the gamepad thread needs from the settings.
pub fn input_config(s: &Settings) -> gu_input::InputConfig {
    gu_input::InputConfig::new(
        s.input.nintendo_confirm_east,
        &s.input.profiles,
        &s.input.exit_buttons,
    )
}

pub fn load_settings(path: &Path) -> anyhow::Result<Settings> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(serde_json::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save_settings(path: &Path, settings: &Settings) -> anyhow::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(settings)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_defaults_to_auto_and_reads_its_three_values() {
        assert_eq!(Settings::default().interface.orientation, Orientation::Auto);
        for (json, want) in [
            ("\"auto\"", Orientation::Auto),
            ("\"landscape\"", Orientation::Landscape),
            ("\"portrait\"", Orientation::Portrait),
        ] {
            let s: Settings =
                serde_json::from_str(&format!("{{\"interface\":{{\"orientation\":{json}}}}}"))
                    .unwrap();
            assert_eq!(s.interface.orientation, want);
        }
    }

    #[test]
    fn interface_settings_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.language, None);
        assert!(s.input.nintendo_confirm_east);
        let s: Settings =
            serde_json::from_str(r#"{"language":"en","input":{"nintendoConfirmEast":false}}"#)
                .unwrap();
        assert_eq!(s.language.as_deref(), Some("en"));
        assert!(!s.input.nintendo_confirm_east);
    }

    #[test]
    fn missing_file_gives_defaults_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        let s = load_settings(&p).unwrap();
        assert!(s.pc_games.steam);
        let s = Settings {
            rom_dir: Some(PathBuf::from(r"D:\Games\roms")),
            ..s
        };
        save_settings(&p, &s).unwrap();
        assert_eq!(load_settings(&p).unwrap(), s);
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"romDir\""));
    }

    #[test]
    fn partial_file_keeps_defaults() {
        let s: Settings = serde_json::from_str(r#"{"pcGames":{"epic":false}}"#).unwrap();
        assert!(s.pc_games.steam && !s.pc_games.epic);
        assert!(s.pc_games.hide_esde_duplicates);
    }

    #[test]
    fn library_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.library.purge_missing_after_days, 30);
        assert!(!s.library.show_hidden_games);
        assert!(s.esde.write_back);
    }

    #[test]
    fn scraper_defaults() {
        use gu_core::MediaKind;
        let s: Settings =
            serde_json::from_str(r#"{"scraper":{"overwrite":true,"fields":["genre"]}}"#).unwrap();
        assert_eq!(
            s.scraper.sources,
            vec!["screenscraper", "launchbox", "libretro"]
        );
        assert_eq!(s.scraper.regions[0], "fr");
        assert_eq!(s.scraper.languages, vec!["fr", "en"]);
        assert!(s.scraper.media.contains(&MediaKind::Video));
        assert!(!s.scraper.media.contains(&MediaKind::Miximage));
        assert_eq!(s.scraper.fields, vec![gu_library::ScrapeField::Genre]);
        assert!(s.scraper.overwrite && !s.scraper.during_game && s.scraper.auto);
        assert_eq!(s.scraper.retry_days, 30);
    }

    #[test]
    fn modes_kid_and_screensaver_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.interface.mode, UiMode::Full);
        assert!(s.interface.code.is_empty());
        assert_eq!(s.kid, KidSettings::default());
        assert_eq!(
            (
                s.screensaver.delay_min,
                s.screensaver.kind,
                s.screensaver.source.as_str()
            ),
            (10, ScreensaverKind::Video, "all")
        );
        let s: Settings = serde_json::from_str(
            r#"{"interface":{"mode":"kid","code":["up","up","down","accept"]},
                "kid":{"maxAge":7},"screensaver":{"kind":"slideshow","source":"favorites"}}"#,
        )
        .unwrap();
        assert_eq!(s.interface.mode, UiMode::Kid);
        assert_eq!(s.kid.max_age, Some(7));
        assert_eq!(s.screensaver.delay_min, 10);
        assert_eq!(s.screensaver.kind, ScreensaverKind::Slideshow);
        assert_eq!(UiMode::parse("kiosk"), Some(UiMode::Kiosk));
        assert_eq!(UiMode::Kid.as_str(), "kid");
        assert_eq!(UiMode::parse("x"), None);
    }

    #[test]
    fn launch_defaults_and_partial_json() {
        let s: Settings =
            serde_json::from_str(r#"{"launch":{"killAfterS":3},"events":{"timeoutS":5}}"#).unwrap();
        assert_eq!(s.launch.kill_after_s, 3);
        assert_eq!(s.launch.pc_kill_after_s, 12);
        assert!(s.launch.exit_combo && s.launch.return_to_front && !s.launch.minimize_on_launch);
        assert_eq!(s.launch.self_exit_emulators, vec!["retroarch"]);
        assert_eq!(s.events.timeout_s, 5);
        assert_eq!(s.launch.emulator_window, EmulatorWindow::Fullscreen);
    }

    #[test]
    fn milestone_5_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.display.theme, "salon");
        assert_eq!(s.display.density, Density::Auto);
        assert_eq!((s.display.text_scale, s.display.overscan), (100, 0));
        assert!(
            s.interface.previews && s.interface.start_fullscreen && !s.interface.start_with_windows
        );
        assert_eq!(s.interface.preview_delay_ms, 1300);
        assert_eq!(s.interface.preview_sound, PreviewSound::Auto);
        assert!(s.interface.ui_sounds);
        assert_eq!(s.interface.ui_sound_volume, 60);
        assert_eq!(s.input.glyphs, GlyphStyle::Auto);
        assert_eq!(s.input.exit_buttons, vec!["select", "start"]);
        assert!(s.input.profiles.is_empty() && s.input.keyboard.is_empty());
        assert!(s.library.hidden_systems.is_empty() && s.library.system_order.is_empty());
        assert!(s.updates.enabled && s.updates.endpoint.is_empty());
        assert_eq!(validate(&s), Ok(()));
    }

    #[test]
    fn update_endpoint_defaults_to_the_github_release() {
        let mut u = UpdateSettings::default();
        assert_eq!(
            u.effective_endpoint(),
            "https://github.com/Wabfall/GameUnite/releases/latest/download/latest.json"
        );
        u.endpoint = "https://example.org/latest.json".into();
        assert_eq!(u.effective_endpoint(), "https://example.org/latest.json");
    }

    #[test]
    fn quality_defaults() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.quality, QualitySettings::default());
        assert_eq!(s.quality.forced_tier, None);
        assert!(s.quality.widescreen);
        let s: Settings =
            serde_json::from_str(r#"{"quality":{"forcedTier":"high","widescreen":false}}"#)
                .unwrap();
        assert_eq!(s.quality.forced_tier, Some(gu_quality::Tier::High));
        assert!(!s.quality.widescreen);
    }

    #[test]
    fn emulator_discovery_settings_default_and_partial() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(s.emulators.paths.is_empty() && s.emulators.extra_dirs.is_empty());
        let s: Settings = serde_json::from_str(
            r#"{"emulators":{"paths":{"pcsx2":"D:\\PCSX2\\pcsx2-qt.exe"},"extraDirs":["D:\\Emu"]}}"#,
        )
        .unwrap();
        assert_eq!(
            s.emulators.paths.get("pcsx2").unwrap(),
            &PathBuf::from(r"D:\PCSX2\pcsx2-qt.exe")
        );
        assert_eq!(s.emulators.extra_dirs, vec![PathBuf::from(r"D:\Emu")]);
    }

    #[test]
    fn cheevos_defaults_and_partial_json() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.cheevos.hardcore);
        let s: Settings = serde_json::from_str(r#"{"cheevos":{"hardcore":true}}"#).unwrap();
        assert!(s.cheevos.hardcore);
        let s: Settings = serde_json::from_str(r#"{"cheevos":{}}"#).unwrap();
        assert!(!s.cheevos.hardcore);
    }

    #[test]
    fn remote_defaults_are_off_and_clear_of_sunshine() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(!s.remote.host_enabled);
        assert_eq!(s.remote.host_name, None);
        assert_eq!(s.remote.port, 47800);
        assert!(s.remote.shared_systems.contains(&"pcgames".to_string()));
        let s: Settings =
            serde_json::from_str(r#"{"remote":{"hostEnabled":true,"port":47998}}"#).unwrap();
        assert!(s.remote.host_enabled);
        assert_eq!(s.remote.port, 47998);
        assert_eq!(validate(&s), Ok(()));
    }

    #[test]
    fn validation_refuses_out_of_range_values() {
        let ok = Settings::default();
        let bad = |f: &dyn Fn(&mut Settings), what: &str| {
            let mut s = ok.clone();
            f(&mut s);
            assert_eq!(validate(&s), Err(format!("setting_invalid:{what}")));
        };
        bad(&|s| s.language = Some("../en".into()), "language");
        bad(&|s| s.language = Some("EN".into()), "language");
        // Every language the interface offers can be saved.
        for id in crate::steam::tests::ui_languages() {
            let mut s = ok.clone();
            s.language = Some(id.clone());
            assert_eq!(validate(&s), Ok(()), "{id}");
        }
        bad(&|s| s.launch.kill_after_s = 0, "launch.killAfterS");
        bad(&|s| s.display.overscan = 6, "display.overscan");
        bad(&|s| s.remote.port = 80, "remote.port");
        bad(&|s| s.display.text_scale = 200, "display.textScale");
        bad(&|s| s.display.theme = "../x".into(), "display.theme");
        bad(
            &|s| s.screensaver.source = "collection:".into(),
            "screensaver.source",
        );
        bad(
            &|s| s.input.exit_buttons = vec!["start".into()],
            "input.exitButtons",
        );
        bad(
            &|s| {
                s.input.profiles.insert(
                    "xbox".into(),
                    [("south".to_string(), "accept".to_string())].into(),
                );
            },
            "input.profiles",
        );
        bad(
            &|s| {
                s.input.keyboard.insert("jump".into(), vec!["j".into()]);
            },
            "input.keyboard",
        );
        bad(
            &|s| s.updates.endpoint = "http://x".into(),
            "updates.endpoint",
        );
    }

    #[test]
    fn input_config_follows_the_settings() {
        let mut s = Settings::default();
        s.input.exit_buttons = vec!["lb".into(), "rb".into()];
        s.input.nintendo_confirm_east = false;
        let c = input_config(&s);
        assert_eq!(c.exit, [gu_input::Btn::Lb, gu_input::Btn::Rb]);
        assert_eq!(
            c.profile(gu_input::PadKind::Nintendo)
                .nav(gu_input::Btn::South),
            Some(gu_input::Nav::Accept)
        );
    }

    #[test]
    fn theme_ids() {
        assert!(valid_theme_id("salon") && valid_theme_id("mon-theme-2"));
        assert!(!valid_theme_id("") && !valid_theme_id("Salon") && !valid_theme_id("a.b"));
        assert!(!valid_theme_id(&"x".repeat(41)));
    }
}
