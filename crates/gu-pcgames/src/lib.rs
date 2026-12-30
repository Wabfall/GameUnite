//! Installed and owned PC games: Steam, Epic Games, Ubisoft Connect, GOG, EA app,
//! Battle.net, the Xbox app, Riot Games, the Ankama Launcher and Minecraft.

pub mod amazon;
pub mod battlenet;
pub mod custom;
pub mod ea;
pub mod epic;
pub mod gog;
pub mod heroic;
pub mod itch;
pub mod launchers;
pub mod legendary_games;
pub mod local;
pub mod lutris;
pub mod pe;
pub mod platform;
pub mod riot;
pub mod rockstar;
pub mod shortcut;
pub mod standalone;
pub mod steam;
pub mod ubisoft;
pub mod uninstall;
pub mod vdf;
pub mod vdf_binary;
pub mod xbox;

use gu_core::{GameMeta, MediaKind};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Store {
    Steam,
    Epic,
    Ubisoft,
    Gog,
    Ea,
    Battlenet,
    Xbox,
    Riot,
    Ankama,
    Minecraft,
    Amazon,
    Itch,
    Rockstar,
    Hoyoverse,
    Wargaming,
    Roblox,
    Lutris,
    Launcher,
    /// Installed without a store (`local`).
    Local,
    Custom,
}

impl Store {
    pub fn prefix(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Ubisoft => "ubisoft",
            Store::Gog => "gog",
            Store::Ea => "ea",
            Store::Battlenet => "battlenet",
            Store::Xbox => "xbox",
            Store::Riot => "riot",
            Store::Ankama => "ankama",
            Store::Minecraft => "minecraft",
            Store::Amazon => "amazon",
            Store::Itch => "itch",
            Store::Rockstar => "rockstar",
            Store::Hoyoverse => "hoyoverse",
            Store::Wargaming => "wargaming",
            Store::Roblox => "roblox",
            Store::Lutris => "lutris",
            Store::Launcher => "launcher",
            Store::Local => "local",
            Store::Custom => "custom",
        }
    }

    /// Name shown in the interface ("Install on Steam").
    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Ubisoft => "Ubisoft Connect",
            Store::Gog => "GOG",
            Store::Ea => "EA app",
            Store::Battlenet => "Battle.net",
            Store::Xbox => "Xbox",
            Store::Riot => "Riot Games",
            Store::Ankama => "Ankama",
            Store::Minecraft => "Minecraft",
            Store::Amazon => "Amazon Games",
            Store::Itch => "itch.io",
            Store::Rockstar => "Rockstar Games",
            Store::Hoyoverse => "HoYoPlay",
            Store::Wargaming => "Wargaming Game Center",
            Store::Roblox => "Roblox",
            Store::Lutris => "Lutris",
            Store::Launcher => "Other launchers",
            Store::Local => "Outside stores",
            Store::Custom => "Added by hand",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PcGame {
    pub store: Store,
    pub id: String,
    pub name: String,
    pub install_dir: Option<PathBuf>,
    pub launch_uri: String,
    /// Opens the store client on this game to install it (`steam://install/<appid>`…).
    pub install_uri: Option<String>,
    /// False for a game the user owns but has not installed.
    pub installed: bool,
    /// Play time and last session known by the store (seed for a new library entry).
    pub playtime_s: Option<u64>,
    pub last_played: Option<i64>,
    /// Local images (Steam's library cache); empty for the other stores.
    pub images: Vec<(MediaKind, PathBuf)>,
    /// Description and facts from the store (Steam `appdetails`), when known.
    pub meta: Option<GameMeta>,
}

impl PcGame {
    /// Identity in the library: `steam:<appid>`, `epic:<app>`, `gog:<id>`…
    pub fn key(&self) -> String {
        format!("{}:{}", self.store.prefix(), self.id)
    }
}

/// Installed games plus owned ones not installed. An installed game keeps its fields and
/// takes the owned entry's install URI and play data.
pub fn merge_owned(installed: Vec<PcGame>, owned: Vec<PcGame>) -> Vec<PcGame> {
    let mut out = installed;
    for o in owned {
        match out.iter_mut().find(|g| g.key() == o.key()) {
            Some(g) => {
                g.install_uri = g.install_uri.take().or(o.install_uri);
                g.playtime_s = g.playtime_s.or(o.playtime_s);
                g.last_played = g.last_played.or(o.last_played);
            }
            None => out.push(PcGame {
                installed: false,
                install_dir: None,
                ..o
            }),
        }
    }
    drop_companions(&mut out);
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

/// What stores sell or install beside a game, named after it, and that is not one.
const COMPANIONS: &[&str] = &[
    "pre-game editor",
    "pregame editor",
    "level editor",
    "map editor",
    "resource archiver",
    "mod tools",
    "modding tools",
    "mod kit",
    "sdk",
    "authoring tools",
    "dedicated server",
    "soundtrack",
    "original soundtrack",
    "ost",
    "artbook",
    "digital artbook",
];

/// Removes "Football Manager 2024 Pre-game editor" when Football Manager 2024 is there: only a
/// name made of another entry's name and of one of `COMPANIONS`, whatever the store.
fn drop_companions(games: &mut Vec<PcGame>) {
    let names: std::collections::HashSet<String> =
        games.iter().map(|g| g.name.trim().to_lowercase()).collect();
    games.retain(|g| {
        let name = g.name.trim().to_lowercase();
        !COMPANIONS.iter().any(|c| {
            name.strip_suffix(c)
                .filter(|base| base.ends_with([' ', '-', ':']))
                .map(|base| base.trim_end_matches([' ', '-', ':', '\u{2013}']))
                .is_some_and(|base| names.contains(base))
        })
    });
}

/// Same folder, whatever the case and the separators.
pub(crate) fn same_dir(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// Launch URI of a program started directly: `exec:` + a JSON array `[program, args…]`. No
/// shell reads it, so spaces and quotes in paths need no escaping.
pub fn exec_uri(program: &Path, args: &[String]) -> String {
    exec_uri_in(program, args, None)
}

/// Same, started in `dir` (`exec:{"program","args","dir"}`); without it, the array form.
pub fn exec_uri_in(program: &Path, args: &[String], dir: Option<&Path>) -> String {
    let json = match dir {
        Some(d) => serde_json::json!({
            "program": program.to_string_lossy(),
            "args": args,
            "dir": d.to_string_lossy(),
        }),
        None => {
            let mut v = vec![program.to_string_lossy().into_owned()];
            v.extend(args.iter().cloned());
            serde_json::json!(v)
        }
    };
    format!("exec:{json}")
}

/// What an `exec:` launch URI starts.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Working folder chosen by the user; `None`: the program's own.
    pub dir: Option<PathBuf>,
}

pub fn parse_exec_uri(uri: &str) -> Option<ExecSpec> {
    let v: serde_json::Value = serde_json::from_str(uri.strip_prefix("exec:")?).ok()?;
    let strings = |v: &serde_json::Value| -> Option<Vec<String>> {
        v.as_array()?
            .iter()
            .map(|x| x.as_str().map(String::from))
            .collect()
    };
    if v.is_array() {
        let all = strings(&v)?;
        let (program, args) = all.split_first()?;
        return Some(ExecSpec {
            program: program.into(),
            args: args.to_vec(),
            dir: None,
        });
    }
    Some(ExecSpec {
        program: v.get("program")?.as_str()?.into(),
        args: v.get("args").map(strings).unwrap_or(Some(Vec::new()))?,
        dir: v.get("dir").and_then(|d| d.as_str()).map(PathBuf::from),
    })
}

/// Which stores to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PcSources {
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
    /// Launchers of single games and publishers (`standalone::KNOWN`).
    pub launchers: bool,
}

/// JSON answers of Legendary and gogdl, cached on disk by `gu-app` (the network and processes
/// stay there); the import itself reads files only.
#[derive(Debug, Clone, Copy, Default)]
pub struct ToolOutputs<'a> {
    /// `legendary list --json`.
    pub legendary_owned: Option<&'a str>,
    /// `legendary list-installed --json`.
    pub legendary_installed: Option<&'a str>,
    /// Heroic's `gog_store/installed.json` (gogdl installs live there).
    pub gog_installed: Option<&'a str>,
}

/// Installed games of the enabled stores, plus the owned lists the caller already has
/// (Steam Web API cache: the network stays in `gu-app`). Offline owned lists (Epic through
/// Legendary, GOG Galaxy) are read here.
pub fn detect_all(sources: PcSources, owned: &[PcGame]) -> Vec<PcGame> {
    detect_all_tools(sources, owned, &ToolOutputs::default())
}

/// Same, with the cached answers of the stores' tools (D2).
pub fn detect_all_tools(sources: PcSources, owned: &[PcGame], tools: &ToolOutputs) -> Vec<PcGame> {
    let mut installed = Vec::new();
    let mut local_owned = Vec::new();
    if sources.steam {
        if let Some(dir) = platform::steam_dir() {
            installed.extend(steam::steam_games(&dir));
        }
    }
    if sources.epic {
        installed.extend(epic::epic_games(&platform::epic_manifests_dir()));
        local_owned.extend(epic::epic_owned(&platform::legendary_metadata_dirs()));
        if let Some(json) = tools.legendary_owned {
            local_owned.extend(legendary_games::epic_owned_list(json));
        }
    }
    if sources.ubisoft {
        installed.extend(ubisoft::ubisoft_games(&platform::ubisoft_installs()));
    }
    if sources.gog {
        installed.extend(gog::gog_installed(&platform::gog_installs()));
        local_owned.extend(gog::gog_owned(&platform::galaxy_db()));
        if let Some(json) = tools.gog_installed {
            installed.extend(legendary_games::gog_installed_list(json));
        }
        // Linux: Heroic keeps installs outside Galaxy, which does not exist there.
        #[cfg(target_os = "linux")]
        if let Some(dir) = platform::heroic_config_dir() {
            installed.extend(heroic::heroic_games(&dir));
            local_owned.extend(heroic::heroic_owned(&dir));
        }
    }
    if sources.ea || sources.battlenet || sources.rockstar || sources.launchers {
        let entries = platform::uninstall_entries();
        if sources.launchers {
            let env = |v: &str| std::env::var(v).ok();
            installed.extend(standalone::standalone_launchers(&entries, &env));
        }
        if sources.rockstar {
            let launcher = platform::rockstar_launcher();
            installed.extend(rockstar::rockstar_games(&entries, launcher.as_deref()));
        }
        if sources.ea {
            installed.extend(ea::ea_games(&entries));
        }
        if sources.battlenet {
            installed.extend(battlenet::battlenet_games(&entries));
        }
    }
    if sources.xbox {
        installed.extend(xbox::xbox_games(
            &platform::xbox_roots(),
            &platform::appx_packages(),
        ));
    }
    installed.extend(launcher_games(&sources));
    // An Epic game the launcher shows installed keeps the launcher's entry: Legendary only
    // adds the ones the launcher does not know.
    if sources.epic {
        if let Some(json) = tools.legendary_installed {
            add_missing_installed(&mut installed, legendary_games::epic_installed_list(json));
        }
    }
    local_owned.extend(owned.iter().cloned());
    merge_owned(installed, local_owned)
}

/// The stores whose own launcher starts the games, or is all there is to start.
fn launcher_games(sources: &PcSources) -> Vec<PcGame> {
    let mut installed = Vec::new();
    if sources.riot {
        if let Some(dir) = platform::riot_data_dir() {
            installed.extend(riot::riot_games(&dir));
        }
    }
    if sources.ankama {
        installed.extend(launchers::ankama(
            &platform::ankama_candidates(),
            &platform::ankama_repositories(),
        ));
    }
    if sources.minecraft {
        installed.extend(launchers::minecraft_launcher(
            &platform::minecraft_candidates(),
        ));
        for (data, program, args) in platform::prism_installs() {
            installed.extend(launchers::prism_instances(&data, &program, &args));
        }
    }
    if sources.amazon {
        if let Some(db) = platform::amazon_db() {
            installed.extend(amazon::amazon_games(&db));
        }
    }
    if sources.itch {
        for db in platform::itch_dbs() {
            installed.extend(itch::itch_games(&db));
        }
    }
    if sources.hoyoverse {
        installed.extend(launchers::launcher_entry(
            Store::Hoyoverse,
            "HoYoPlay",
            &platform::hoyoplay_candidates(),
        ));
    }
    if sources.wargaming {
        installed.extend(launchers::launcher_entry(
            Store::Wargaming,
            "Wargaming Game Center",
            &platform::wargaming_candidates(),
        ));
    }
    if sources.lutris {
        for (db, program, args) in platform::lutris_installs() {
            installed.extend(lutris::lutris_games(&db, &program, &args));
        }
    }
    if sources.roblox {
        installed.extend(launchers::launcher_entry(
            Store::Roblox,
            "Roblox",
            &platform::roblox_candidates(),
        ));
    }
    installed
}

/// Adds the entries whose key is not installed yet (the launcher wins over the tool).
fn add_missing_installed(installed: &mut Vec<PcGame>, extra: Vec<PcGame>) {
    for g in extra {
        if !installed.iter().any(|x| x.key() == g.key()) {
            installed.push(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(store: Store, id: &str, installed: bool) -> PcGame {
        PcGame {
            store,
            id: id.into(),
            name: format!("Game {id}"),
            install_dir: installed.then(|| PathBuf::from(format!("C:/g/{id}"))),
            launch_uri: format!("{}://run/{id}", store.prefix()),
            install_uri: None,
            installed,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        }
    }

    #[test]
    fn what_comes_beside_a_game_is_not_a_game() {
        let named = |id: &str, name: &str| PcGame {
            name: name.into(),
            ..game(Store::Epic, id, false)
        };
        let all = merge_owned(
            Vec::new(),
            vec![
                named("1", "Football Manager 2024"),
                named("2", "Football Manager 2024 Pre-game editor"),
                named("3", "Football Manager 2024 Resource archiver"),
                named("4", "Hades - Soundtrack"),
                named("5", "Lost"),
                named("6", "The Lost"),
                named("7", "Level Editor"),
            ],
        );
        let names: Vec<&str> = all.iter().map(|g| g.name.as_str()).collect();
        // A name of its own stays: nothing says it goes with a game of the library.
        assert_eq!(
            names,
            [
                "Football Manager 2024",
                "Hades - Soundtrack",
                "Level Editor",
                "Lost",
                "The Lost"
            ]
        );
    }

    #[test]
    fn installed_games_win_and_take_the_owned_play_data() {
        let installed = vec![game(Store::Steam, "1", true)];
        let mut owned_1 = game(Store::Steam, "1", false);
        owned_1.playtime_s = Some(3600);
        owned_1.last_played = Some(1_700_000_000);
        owned_1.install_uri = Some("steam://install/1".into());
        let owned_2 = game(Store::Steam, "2", false);
        let all = merge_owned(installed, vec![owned_1, owned_2]);
        assert_eq!(all.len(), 2);
        let one = all.iter().find(|g| g.id == "1").unwrap();
        assert!(one.installed);
        assert_eq!(one.install_dir, Some(PathBuf::from("C:/g/1")));
        assert_eq!(one.playtime_s, Some(3600));
        assert_eq!(one.last_played, Some(1_700_000_000));
        assert_eq!(one.install_uri.as_deref(), Some("steam://install/1"));
        let two = all.iter().find(|g| g.id == "2").unwrap();
        assert!(!two.installed);
    }

    #[test]
    fn new_store_prefixes() {
        assert_eq!(Store::Gog.prefix(), "gog");
        assert_eq!(Store::Ea.prefix(), "ea");
        assert_eq!(Store::Battlenet.prefix(), "battlenet");
        assert_eq!(Store::Xbox.prefix(), "xbox");
    }

    #[test]
    fn nothing_is_read_when_every_source_is_off() {
        let none = PcSources::default();
        assert!(detect_all(none, &[]).is_empty());
    }

    #[test]
    fn owned_lists_are_merged_and_sorted() {
        let owned = vec![
            game(Store::Steam, "2", false),
            game(Store::Steam, "1", false),
        ];
        let all = detect_all(PcSources::default(), &owned);
        let ids: Vec<_> = all.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2"]);
    }

    #[test]
    fn a_launcher_install_wins_over_the_tools_entry() {
        let mut from_launcher = game(Store::Epic, "Min", true);
        from_launcher.launch_uri = "com.epicgames.launcher://apps/Min?action=launch".into();
        let mut from_tool = game(Store::Epic, "Min", true);
        from_tool.launch_uri = "legendary:Min".into();
        let other = game(Store::Epic, "Sun", true);
        let mut installed = vec![from_launcher];
        add_missing_installed(&mut installed, vec![from_tool, other]);
        assert_eq!(installed.len(), 2);
        assert_eq!(
            installed[0].launch_uri,
            "com.epicgames.launcher://apps/Min?action=launch"
        );
    }
}
