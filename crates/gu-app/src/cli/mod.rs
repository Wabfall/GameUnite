//! Command line of `gameunite.exe` (spec §6.4), shared with `gameunite-cli`.

mod emulators;
mod games;
mod remote;
mod stores;

use crate::credentials::{self, KeyringSecrets};
use crate::emulators::with_installed;
use crate::pipeline::{load_sources, run_import, Sources, PC_SYSTEM};
use crate::play::{start, Ended, PlayConfig};
use crate::prepare::{IntentSource, PrepareCtx};
use crate::resolve::{alternatives, prepare};
use crate::scrape_run::{
    build_engine, parse_scope, run_next, JobResult, LineStatus, ScrapeCtx, ScrapeLine,
};
use crate::settings::Settings;
use anyhow::{anyhow, bail, Context};
use gu_core::locked;
use gu_core::{AppPaths, GameId, MediaKind};
use gu_launcher::RealEnv;
use gu_library::{GameQuery, GameSummary, Library, SortBy};
use gu_pads::sdl::PadSource;
use gu_scraper::http::{Http, ReqwestHttp};
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Import,
    Resolve(String),
    List {
        what: String,
        limit: u32,
    },
    Launch(String),
    Continue,
    /// `all`, `system:<id>` or a game.
    Scrape {
        scope: String,
        overwrite: bool,
    },
    /// Reads a login and a password on two lines of the standard input.
    ScraperLogin {
        dev: bool,
    },
    /// Emulators found for the systems of the library, with their data folders.
    Emulators,
    Prepare {
        game: String,
        dry_run: bool,
    },
    Release {
        id: String,
        domain: Option<String>,
    },
    Install(String),
    Update(Option<String>),
    Uninstall {
        id: String,
        keep_data: bool,
    },
    Bios(Option<String>),
    BiosImport(String),
    /// Pads seen by SDL now, in player order.
    Pads,
    /// Screen a script wants the game on: `WxH[@Hz]`, or `clear`.
    Display(String),
    /// Hardware, screen and tiers, for the console.
    Quality,
    /// Reads user name, web API key and password on three lines of the standard input.
    CheevosLogin,
    /// Forgets the RetroAchievements account and token.
    CheevosLogout,
    /// Account and, for each installed emulator, whether its file is up to date.
    CheevosStatus,
    /// Saves the Steam Web API key and asks Steam once.
    SteamConnect(String),
    /// Forgets the Steam key and the cached owned games.
    SteamDisconnect,
    /// Refreshes the owned lists, then imports.
    StoresRefresh,
    /// Paired remote-play hosts and whether they answer.
    RemoteHosts,
    /// Finds a host on the network, asks its code on the standard input and pairs.
    RemotePair(String),
    /// Prints the library a paired host shares, as JSON.
    RemoteLibrary(String),
    /// Firewall, the streamer's "GameUnite" app and Wake-on-LAN, when one is missing (the
    /// installer runs it; at most one administrator prompt).
    PrepareHost,
    /// Writes the "GameUnite" app into the streamer's `apps.json` (run as administrator by
    /// "Prepare this PC", once the streamer is installed); `--icon` gives its tile image.
    WriteStreamApp {
        icon: Option<std::path::PathBuf>,
    },
    /// Forgets the setup progress and opens the first-run setup.
    Setup,
}

impl CliCommand {
    /// Runs without the interface, output on the console.
    pub fn is_console(&self) -> bool {
        !matches!(
            self,
            CliCommand::Launch(_) | CliCommand::Continue | CliCommand::Setup
        )
    }
}

fn value(it: &mut std::slice::Iter<'_, String>, flag: &str) -> anyhow::Result<String> {
    it.next()
        .cloned()
        .ok_or_else(|| anyhow!("{flag} needs a value"))
}

/// Flags of `gameunite` (program name excluded). `Ok(None)`: just open the interface.
pub fn parse_flags(args: &[String]) -> anyhow::Result<Option<CliCommand>> {
    let mut cmd = None;
    let mut limit = 50;
    let mut overwrite = false;
    let mut icon: Option<std::path::PathBuf> = None;
    let mut dev = false;
    let mut dry_run = false;
    let mut domain = None;
    let mut keep_data = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--import" => cmd = Some(CliCommand::Import),
            "--continue" => cmd = Some(CliCommand::Continue),
            "--launch" => cmd = Some(CliCommand::Launch(value(&mut it, a)?)),
            "--resolve" => cmd = Some(CliCommand::Resolve(value(&mut it, a)?)),
            "--list" => {
                cmd = Some(CliCommand::List {
                    what: value(&mut it, a)?,
                    limit: 0,
                })
            }
            "--scrape" => {
                cmd = Some(CliCommand::Scrape {
                    scope: value(&mut it, a)?,
                    overwrite: false,
                })
            }
            "--overwrite" => overwrite = true,
            "--scraper-login" => cmd = Some(CliCommand::ScraperLogin { dev: false }),
            "--dev" => dev = true,
            "--emulators" => cmd = Some(CliCommand::Emulators),
            "--prepare" => {
                cmd = Some(CliCommand::Prepare {
                    game: value(&mut it, a)?,
                    dry_run: false,
                })
            }
            "--dry-run" => dry_run = true,
            "--release" => {
                cmd = Some(CliCommand::Release {
                    id: value(&mut it, a)?,
                    domain: None,
                })
            }
            "--domain" => domain = Some(value(&mut it, a)?),
            "--install" => cmd = Some(CliCommand::Install(value(&mut it, a)?)),
            "--update" => {
                let next = it.clone().next().filter(|n| !n.starts_with("--")).cloned();
                if next.is_some() {
                    it.next();
                }
                cmd = Some(CliCommand::Update(next));
            }
            "--uninstall" => {
                cmd = Some(CliCommand::Uninstall {
                    id: value(&mut it, a)?,
                    keep_data: false,
                })
            }
            "--keep-data" => keep_data = true,
            "--bios" => {
                let next = it.clone().next().filter(|n| !n.starts_with("--")).cloned();
                if next.is_some() {
                    it.next();
                }
                cmd = Some(CliCommand::Bios(next));
            }
            "--bios-import" => cmd = Some(CliCommand::BiosImport(value(&mut it, a)?)),
            "--pads" => cmd = Some(CliCommand::Pads),
            "--display" => cmd = Some(CliCommand::Display(value(&mut it, a)?)),
            "--quality" => cmd = Some(CliCommand::Quality),
            "--cheevos-login" => cmd = Some(CliCommand::CheevosLogin),
            "--cheevos-logout" => cmd = Some(CliCommand::CheevosLogout),
            "--cheevos-status" => cmd = Some(CliCommand::CheevosStatus),
            "--steam-connect" => cmd = Some(CliCommand::SteamConnect(value(&mut it, a)?)),
            "--steam-disconnect" => cmd = Some(CliCommand::SteamDisconnect),
            "--stores-refresh" => cmd = Some(CliCommand::StoresRefresh),
            "--remote-hosts" => cmd = Some(CliCommand::RemoteHosts),
            "--remote-pair" => cmd = Some(CliCommand::RemotePair(value(&mut it, a)?)),
            "--remote-library" => cmd = Some(CliCommand::RemoteLibrary(value(&mut it, a)?)),
            "--prepare-host" => cmd = Some(CliCommand::PrepareHost),
            "--write-stream-app" => cmd = Some(CliCommand::WriteStreamApp { icon: None }),
            "--icon" => icon = Some(value(&mut it, a)?.into()),
            "--setup" => cmd = Some(CliCommand::Setup),
            "--limit" => limit = value(&mut it, a)?.parse().context("--limit")?,
            "--json" => {}
            "--hidden" => {}
            other if other.starts_with("--") => bail!("unknown option {other}"),
            _ => {}
        }
    }
    if let Some(CliCommand::List { limit: l, .. }) = &mut cmd {
        *l = limit;
    }
    match &mut cmd {
        Some(CliCommand::Scrape { overwrite: o, .. }) => *o = overwrite,
        Some(CliCommand::ScraperLogin { dev: d }) => *d = dev,
        Some(CliCommand::Prepare { dry_run: d, .. }) => *d = dry_run,
        Some(CliCommand::Release { domain: d, .. }) => *d = domain.clone(),
        Some(CliCommand::Uninstall { keep_data: k, .. }) => *k = keep_data,
        Some(CliCommand::WriteStreamApp { icon: i }) => *i = icon,
        _ => {}
    }
    Ok(cmd)
}

/// `<system>/<file>`, or `steam:<appid>`, `epic:<app>`, `gog:<id>`…
pub fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"].contains(&store) {
            return Ok((PC_SYSTEM, arg));
        }
    }
    arg.split_once('/')
        .ok_or_else(|| anyhow!("expected <system>/<file>, got {arg}"))
}

pub fn game_ref(lib: &Library, arg: &str) -> anyhow::Result<GameId> {
    let (system, path) = split_game(arg)?;
    lib.game_id(system, path)?
        .ok_or_else(|| anyhow!("{arg} is not in the library"))
}

/// The game of `--launch` or `--continue`.
pub fn launch_target(lib: &Library, cmd: &CliCommand) -> anyhow::Result<GameId> {
    match cmd {
        CliCommand::Launch(arg) => game_ref(lib, arg),
        CliCommand::Continue => lib
            .last_played()?
            .ok_or_else(|| anyhow!("no game played yet")),
        _ => bail!("not a launch command"),
    }
}

/// One game of `--list`, for outside tools (Apollo tiles).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    pub id: GameId,
    pub name: String,
    pub system: String,
    /// Argument for `--launch`.
    pub launch: String,
    pub cover: Option<String>,
}

/// `favorites`, `recent`, `collection:<name>`, `search:<text>`.
pub fn list(lib: &Library, what: &str, limit: u32) -> anyhow::Result<Vec<ListItem>> {
    let games: Vec<GameSummary> = match what.split_once(':') {
        Some(("collection", name)) => {
            let col = lib
                .collections(false)?
                .into_iter()
                .find(|c| c.name == name)
                .ok_or_else(|| anyhow!("no collection {name}"))?;
            lib.list_games(&GameQuery {
                collection: Some(col.id),
                sort: SortBy::Position,
                limit,
                ..GameQuery::default()
            })?
        }
        Some(("search", text)) => lib.search(text, 0, limit)?,
        _ => match what {
            "favorites" => lib.list_games(&GameQuery {
                favorites_only: true,
                limit,
                ..GameQuery::default()
            })?,
            "recent" => lib.list_games(&GameQuery {
                played_only: true,
                sort: SortBy::LastPlayedDesc,
                limit,
                ..GameQuery::default()
            })?,
            other => bail!("unknown list {other}"),
        },
    };
    games
        .into_iter()
        .map(|g| {
            let d = lib.game(g.id)?.context("game vanished")?;
            let launch = if g.system_id == PC_SYSTEM {
                d.path.clone()
            } else {
                format!("{}/{}", g.system_id, d.path)
            };
            Ok(ListItem {
                id: g.id,
                cover: lib
                    .media_path(g.id, MediaKind::Cover)?
                    .map(|p| p.to_string_lossy().into_owned()),
                name: g.name,
                system: g.system_id,
                launch,
            })
        })
        .collect()
}

/// What a console command works on.
struct Console<'a> {
    paths: &'a AppPaths,
    settings: &'a Settings,
    home: &'a Path,
}

impl Console<'_> {
    fn library(&self) -> anyhow::Result<Library> {
        Ok(Library::open(&self.paths.db_path())?)
    }

    /// What ES-DE and GameUnite know of the emulators, those GameUnite installed first.
    fn sources(&self) -> Sources {
        with_installed(
            load_sources(self.settings, self.home, &self.paths.systems_dir()),
            self.paths,
        )
    }
}

fn http() -> anyhow::Result<ReqwestHttp> {
    ReqwestHttp::new().map_err(|e| anyhow!(e))
}

/// One line of the standard input, its end of line kept.
fn read_line() -> anyhow::Result<String> {
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(line)
}

/// Output of a console command (`is_console`).
pub fn run_console(
    cmd: &CliCommand,
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
) -> anyhow::Result<String> {
    let c = Console {
        paths,
        settings,
        home,
    };
    match cmd {
        CliCommand::Import => c.import(),
        CliCommand::Resolve(game) => c.resolve(game),
        CliCommand::List { what, limit } => c.list(what, *limit),
        CliCommand::Scrape { scope, overwrite } => c.scrape(scope, *overwrite),
        CliCommand::ScraperLogin { dev } => c.scraper_login(*dev),
        CliCommand::Emulators => c.emulators(),
        CliCommand::Prepare { game, dry_run } => c.prepare(game, *dry_run),
        CliCommand::Release { id, domain } => c.release(id, domain.as_deref()),
        CliCommand::Install(id) => c.install(id),
        CliCommand::Update(only) => c.update(only.as_deref()),
        CliCommand::Uninstall { id, keep_data } => c.uninstall(id, *keep_data),
        CliCommand::Bios(system) => Ok(crate::emulators::bios_report(
            paths,
            settings,
            home,
            system.as_deref(),
        )),
        CliCommand::BiosImport(dir) => Ok(crate::emulators::bios_import(
            paths,
            settings,
            home,
            Path::new(dir),
        )),
        CliCommand::Pads => c.pads(),
        CliCommand::Display(target) => c.display(target),
        CliCommand::Quality => c.quality(),
        CliCommand::CheevosLogin => c.cheevos_login(),
        CliCommand::CheevosLogout => c.cheevos_logout(),
        CliCommand::CheevosStatus => c.cheevos_status(),
        CliCommand::SteamConnect(key) => c.steam_connect(key),
        CliCommand::SteamDisconnect => c.steam_disconnect(),
        CliCommand::StoresRefresh => c.stores_refresh(),
        CliCommand::RemoteHosts => c.remote_hosts(),
        CliCommand::RemotePair(host) => c.remote_pair(host),
        CliCommand::RemoteLibrary(host) => c.remote_library(host),
        CliCommand::PrepareHost => c.prepare_host(),
        CliCommand::WriteStreamApp { icon } => c.write_stream_app(icon.as_deref()),
        CliCommand::Launch(_) | CliCommand::Continue => bail!("this command opens the interface"),
        CliCommand::Setup => Ok(String::new()),
    }
}

/// Plays a game without the interface (`gameunite-cli launch|continue`), with the emulator
/// labelled `with` instead of the usual one.
pub fn play_blocking(
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
    cmd: &CliCommand,
    with: Option<&str>,
) -> anyhow::Result<Ended> {
    let lib = Mutex::new(Library::open(&paths.db_path())?);
    let src = with_installed(load_sources(settings, home, &paths.systems_dir()), paths);
    let mut cfg = PlayConfig::from_settings(settings, paths, Arc::new(KeyringSecrets));
    cfg.mode = match cmd {
        CliCommand::Continue => crate::save_state::LaunchMode::Continue,
        _ => crate::save_state::LaunchMode::Play,
    };
    let (id, target) = {
        let l = locked(&lib);
        let id = launch_target(&l, cmd)?;
        (id, prepare(&src, &l, id, with, &RealEnv)?)
    };
    let (running, _) =
        start(&lib, &cfg, target).map_err(|f| anyhow!("{}: {}", f.name, f.message))?;
    Ok(running.wait(&lib, &cfg, |used| {
        let l = locked(&lib);
        alternatives(&src, &l, id, used, &RealEnv)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> anyhow::Result<Option<CliCommand>> {
        parse_flags(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn remote_client_flags_are_console_commands() {
        assert_eq!(
            parse(&["--remote-hosts"]).unwrap(),
            Some(CliCommand::RemoteHosts)
        );
        assert_eq!(
            parse(&["--remote-pair", "Wabfall-PC"]).unwrap(),
            Some(CliCommand::RemotePair("Wabfall-PC".into()))
        );
        assert_eq!(
            parse(&["--remote-library", "Wabfall-PC"]).unwrap(),
            Some(CliCommand::RemoteLibrary("Wabfall-PC".into()))
        );
        assert!(CliCommand::RemoteHosts.is_console());
        assert_eq!(
            parse(&["--prepare-host"]).unwrap(),
            Some(CliCommand::PrepareHost)
        );
        assert!(CliCommand::PrepareHost.is_console());
        assert_eq!(
            parse(&["--write-stream-app", "--icon", "C:/gu/remote/gameunite.png"]).unwrap(),
            Some(CliCommand::WriteStreamApp {
                icon: Some("C:/gu/remote/gameunite.png".into())
            })
        );
        assert!(CliCommand::WriteStreamApp { icon: None }.is_console());
    }

    #[test]
    fn flags() {
        assert_eq!(parse(&[]).unwrap(), None);
        assert_eq!(parse(&["--continue"]).unwrap(), Some(CliCommand::Continue));
        assert_eq!(
            parse(&["--launch", "snes/Super Metroid (Europe).zip"]).unwrap(),
            Some(CliCommand::Launch("snes/Super Metroid (Europe).zip".into()))
        );
        assert_eq!(
            parse(&["--list", "recent", "--json", "--limit", "12"]).unwrap(),
            Some(CliCommand::List {
                what: "recent".into(),
                limit: 12
            })
        );
        assert_eq!(
            parse(&["--list", "favorites"]).unwrap(),
            Some(CliCommand::List {
                what: "favorites".into(),
                limit: 50
            })
        );
        assert!(parse(&["--launch"]).is_err());
        assert!(parse(&["--nope"]).is_err());
        assert_eq!(parse(&["--setup"]).unwrap(), Some(CliCommand::Setup));
        assert!(!CliCommand::Setup.is_console());
        assert!(CliCommand::Import.is_console());
        assert!(!CliCommand::Continue.is_console());
    }

    #[test]
    fn game_arguments() {
        assert_eq!(
            split_game("steam:1145360").unwrap(),
            (PC_SYSTEM, "steam:1145360")
        );
        assert_eq!(split_game("snes/sub/A.zip").unwrap(), ("snes", "sub/A.zip"));
        assert!(split_game("nothing").is_err());
    }

    #[test]
    fn scraper_flags() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a(&["--scrape", "system:snes", "--overwrite"])).unwrap(),
            Some(CliCommand::Scrape {
                scope: "system:snes".into(),
                overwrite: true
            })
        );
        assert_eq!(
            parse_flags(&a(&["--scrape", "all"])).unwrap(),
            Some(CliCommand::Scrape {
                scope: "all".into(),
                overwrite: false
            })
        );
        assert_eq!(
            parse_flags(&a(&["--scraper-login", "--dev"])).unwrap(),
            Some(CliCommand::ScraperLogin { dev: true })
        );
        assert!(CliCommand::Scrape {
            scope: "all".into(),
            overwrite: false
        }
        .is_console());
    }

    #[test]
    fn parses_the_install_flags() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a("--install pcsx2")).unwrap(),
            Some(CliCommand::Install("pcsx2".into()))
        );
        assert_eq!(
            parse_flags(&a("--update")).unwrap(),
            Some(CliCommand::Update(None))
        );
        assert_eq!(
            parse_flags(&a("--update xemu")).unwrap(),
            Some(CliCommand::Update(Some("xemu".into())))
        );
        assert_eq!(
            parse_flags(&a("--uninstall xemu --keep-data")).unwrap(),
            Some(CliCommand::Uninstall {
                id: "xemu".into(),
                keep_data: true
            })
        );
        assert_eq!(
            parse_flags(&a("--bios")).unwrap(),
            Some(CliCommand::Bios(None))
        );
        assert_eq!(
            parse_flags(&a("--bios-import D:\\Bios")).unwrap(),
            Some(CliCommand::BiosImport("D:\\Bios".into()))
        );
    }

    #[test]
    fn parses_the_emulation_flags() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a("--emulators")).unwrap(),
            Some(CliCommand::Emulators)
        );
        assert_eq!(
            parse_flags(&a("--prepare ps2/Okami.chd --dry-run")).unwrap(),
            Some(CliCommand::Prepare {
                game: "ps2/Okami.chd".into(),
                dry_run: true
            })
        );
        assert_eq!(
            parse_flags(&a("--release pcsx2 --domain quality")).unwrap(),
            Some(CliCommand::Release {
                id: "pcsx2".into(),
                domain: Some("quality".into())
            })
        );
        assert_eq!(parse_flags(&a("--pads")).unwrap(), Some(CliCommand::Pads));
        assert!(CliCommand::Pads.is_console());
    }

    #[test]
    fn parses_the_cheevos_flags() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a("--cheevos-login")).unwrap(),
            Some(CliCommand::CheevosLogin)
        );
        assert_eq!(
            parse_flags(&a("--cheevos-logout")).unwrap(),
            Some(CliCommand::CheevosLogout)
        );
        assert_eq!(
            parse_flags(&a("--cheevos-status")).unwrap(),
            Some(CliCommand::CheevosStatus)
        );
        assert!(CliCommand::CheevosLogin.is_console());
    }

    #[test]
    fn parses_the_quality_flags() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(
            parse_flags(&a("--display 1920x1080@60")).unwrap(),
            Some(CliCommand::Display("1920x1080@60".into()))
        );
        assert_eq!(
            parse_flags(&a("--display clear")).unwrap(),
            Some(CliCommand::Display("clear".into()))
        );
        assert_eq!(
            parse_flags(&a("--quality")).unwrap(),
            Some(CliCommand::Quality)
        );
        assert!(parse_flags(&a("--display")).is_err());
        assert!(CliCommand::Display("clear".into()).is_console());
        assert!(CliCommand::Quality.is_console());
    }
}
