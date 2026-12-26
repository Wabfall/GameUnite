//! Command line of `gameunite.exe` (spec §6.4), shared with `gameunite-cli`.

use crate::credentials::{self, KeyringSecrets};
use crate::pipeline::{load_sources, run_import, PC_SYSTEM};
use crate::play::{start, Ended, PlayConfig};
use crate::prepare::{IntentSource, PrepareCtx};
use crate::resolve::{alternatives, prepare};
use crate::scrape_run::{
    build_engine, parse_scope, run_next, JobResult, LineStatus, ScrapeCtx, ScrapeLine,
};
use crate::settings::Settings;
use anyhow::{anyhow, bail, Context};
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

fn tier_name(t: gu_quality::Tier) -> &'static str {
    match t {
        gu_quality::Tier::Light => "Léger",
        gu_quality::Tier::Medium => "Moyen",
        gu_quality::Tier::High => "Élevé",
        gu_quality::Tier::VeryHigh => "Très élevé",
    }
}

/// Output of a console command (`is_console`).
pub fn run_console(
    cmd: &CliCommand,
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
) -> anyhow::Result<String> {
    match cmd {
        CliCommand::Import => {
            let started = std::time::Instant::now();
            let (r, warnings) = run_import(paths, settings, home)?;
            let mut out: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
            out.push_str(&format!(
                "added {} · updated {} · missing {} · reattached {} · purged {} · {:.1} s\n",
                r.added,
                r.updated,
                r.removed,
                r.reattached,
                r.purged,
                started.elapsed().as_secs_f32()
            ));
            Ok(out)
        }
        CliCommand::Resolve(arg) => {
            let lib = Library::open(&paths.db_path())?;
            let mut src = load_sources(settings, home, &paths.systems_dir());
            crate::emulators::add_installed(
                &mut src.rules,
                &crate::emulators::installed(paths),
                &paths.emulators_dir(),
            );
            let id = game_ref(&lib, arg)?;
            let target = prepare(&src, &lib, id, None, &RealEnv)?;
            Ok(serde_json::to_string_pretty(&target)? + "\n")
        }
        CliCommand::List { what, limit } => {
            let lib = Library::open(&paths.db_path())?;
            Ok(serde_json::to_string_pretty(&list(&lib, what, *limit)?)? + "\n")
        }
        CliCommand::Scrape { scope, overwrite } => {
            let lib = Mutex::new(Library::open(&paths.db_path())?);
            let now = || chrono::Utc::now().timestamp();
            let scope = parse_scope(&lib.lock().unwrap_or_else(|e| e.into_inner()), scope)?;
            let queued = lib
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .enqueue_scrape(&scope, *overwrite, None, now())?;
            let http: Arc<dyn Http> = Arc::new(ReqwestHttp::new().map_err(|e| anyhow!(e))?);
            let (mut engine, warnings) = build_engine(
                &settings.scraper,
                http.clone(),
                &paths.scraper_cache_dir(),
                &KeyringSecrets,
            );
            for w in warnings {
                println!("warning: {w}");
            }
            println!("{queued} game(s) queued");
            let ctx = ScrapeCtx {
                settings: settings.scraper.clone(),
                write_back: settings.esde.write_back,
                sources: Arc::new(load_sources(settings, home, &paths.systems_dir())),
                gu_media: paths.media_dir(),
                http,
            };
            loop {
                match run_next(&ctx, &mut engine, &lib, now())? {
                    JobResult::Done(l) => println!("{}", line_text(&l)),
                    JobResult::Later { line, wait } => {
                        println!("{}", line_text(&line));
                        if wait > 0 {
                            return Ok("no answer from the network: the queue is kept\n".into());
                        }
                    }
                    JobResult::Quota { until } => {
                        let at = chrono::DateTime::from_timestamp(until, 0)
                            .map(|d| {
                                d.with_timezone(&chrono::Local)
                                    .format("%d/%m %H:%M")
                                    .to_string()
                            })
                            .unwrap_or_default();
                        return Ok(format!("quota reached: the queue resumes after {at}\n"));
                    }
                    JobResult::Empty => return Ok("done\n".into()),
                }
            }
        }
        CliCommand::ScraperLogin { dev } => {
            let mut login = String::new();
            let mut password = String::new();
            std::io::stdin().read_line(&mut login)?;
            std::io::stdin().read_line(&mut password)?;
            let (login, password) = (login.trim(), password.trim_end_matches(['\r', '\n']));
            if *dev {
                credentials::set_dev(&KeyringSecrets, login, password)?;
            } else {
                credentials::set_user(&KeyringSecrets, login, password)?;
            }
            Ok(if login.is_empty() {
                "account removed\n"
            } else {
                "account saved\n"
            }
            .into())
        }
        CliCommand::Emulators => {
            let mut src = load_sources(settings, home, &paths.systems_dir());
            crate::emulators::add_installed(
                &mut src.rules,
                &crate::emulators::installed(paths),
                &paths.emulators_dir(),
            );
            let mut out = String::new();
            for (system, exe) in crate::resolve::default_programs(&src, &RealEnv) {
                match gu_emu::detect(&exe, &gu_emu::RealDirs) {
                    Some(d) => out.push_str(&format!(
                        "{system}: {} ({:?}) {}\n",
                        d.def.name,
                        d.layout,
                        d.root.display()
                    )),
                    None => out.push_str(&format!("{system}: {} (unknown)\n", exe.display())),
                }
            }
            Ok(out)
        }
        CliCommand::Prepare { game, dry_run } => {
            let lib = Library::open(&paths.db_path())?;
            let mut src = load_sources(settings, home, &paths.systems_dir());
            crate::emulators::add_installed(
                &mut src.rules,
                &crate::emulators::installed(paths),
                &paths.emulators_dir(),
            );
            let id = game_ref(&lib, game)?;
            let target = prepare(&src, &lib, id, None, &RealEnv)?;
            let crate::resolve::Plan::Command(r) = &target.plan else {
                bail!("{game} is a store game: no emulator");
            };
            let p = crate::prepare::Preparer::from_paths(
                paths,
                crate::prepare::sources(settings, paths, Arc::new(KeyringSecrets)),
            );
            let report = p
                .run(
                    &r.program,
                    &target.system_id,
                    Path::new(&target.script_path),
                    id,
                    *dry_run,
                )
                .ok_or_else(|| {
                    anyhow!("{} is not an emulator GameUnite knows", r.program.display())
                })?;
            Ok(crate::prepare::report_text(&report))
        }
        CliCommand::Release { id, domain } => {
            let mut src = load_sources(settings, home, &paths.systems_dir());
            crate::emulators::add_installed(
                &mut src.rules,
                &crate::emulators::installed(paths),
                &paths.emulators_dir(),
            );
            let exe = crate::emulators::present(&src, &RealEnv)
                .remove(id.as_str())
                .ok_or_else(|| anyhow!("{id} was not found"))?;
            let p = crate::prepare::Preparer::from_paths(paths, Vec::new());
            let report = p.release(id, domain.as_deref().and_then(gu_emu::Domain::parse), &exe)?;
            Ok(crate::prepare::report_text(&report))
        }
        CliCommand::Install(id) => {
            let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
            crate::emulators::install_now(paths, &http, id)?;
            Ok(format!(
                "{id} installed in {}\n",
                paths.emulators_dir().join(id).display()
            ))
        }
        CliCommand::Update(only) => {
            let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
            let src = load_sources(settings, home, &paths.systems_dir());
            let mut out = String::new();
            for row in crate::emulators::rows(paths, &src, &[], &gu_launcher::RealEnv) {
                if row.update.is_some() && only.as_ref().is_none_or(|o| *o == row.id) {
                    crate::emulators::install_now(paths, &http, &row.id)?;
                    out.push_str(&format!(
                        "{} → {}\n",
                        row.id,
                        row.update.unwrap_or_default()
                    ));
                }
            }
            Ok(if out.is_empty() {
                "everything is up to date\n".into()
            } else {
                out
            })
        }
        CliCommand::Uninstall { id, keep_data } => {
            crate::emulators::uninstall_now(paths, id, *keep_data)?;
            Ok(format!("{id} uninstalled\n"))
        }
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
        CliCommand::Pads => {
            let file = paths.emulators_config_dir().join("players.json");
            let players = gu_pads::players::assign(
                &gu_pads::sdl::Sdl3::locate().pads(),
                &gu_pads::players::load(&file),
            );
            let mut out = String::new();
            for p in players {
                let slot = p
                    .pad
                    .xinput_slot
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "-".into());
                out.push_str(&format!(
                    "P{}  {}  raw={} xinput={} index={} slot={} sensors={}\n",
                    p.n,
                    p.pad.name,
                    p.pad.guid_raw,
                    p.pad.guid_xinput,
                    p.pad.index,
                    slot,
                    p.pad.sensors
                ));
            }
            Ok(out)
        }
        CliCommand::Display(arg) => {
            let file = paths.cache_dir.join("display-target.json");
            if arg == "clear" {
                gu_quality::target::set_override(&file, None)?;
                Ok("cible d'affichage : effacée (écran du PC)\n".into())
            } else {
                let d = gu_quality::target::parse(arg)
                    .ok_or_else(|| anyhow!("--display: expected WxH[@Hz] or clear, got {arg}"))?;
                gu_quality::target::set_override(&file, Some(d))?;
                Ok(format!(
                    "cible d'affichage : {}×{} @ {} Hz\n",
                    d.width, d.height, d.hz
                ))
            }
        }
        CliCommand::Quality => {
            let info = crate::quality::quality_info(
                &gu_quality::hardware::Probe,
                &paths.cache_dir.join("display-target.json"),
                &settings.quality,
                0,
            );
            let mut out = String::new();
            out.push_str(&format!(
                "Carte graphique : {}\n",
                info.gpu
                    .as_ref()
                    .map(|g| g.name.as_str())
                    .unwrap_or("inconnue")
            ));
            out.push_str(&format!(
                "Écran : {}×{} @ {} Hz\n",
                info.display.width, info.display.height, info.display.hz
            ));
            if let Some(d) = info.display_override {
                out.push_str(&format!(
                    "Cible imposée : {}×{} @ {} Hz\n",
                    d.width, d.height, d.hz
                ));
            }
            out.push_str(&format!(
                "Niveau automatique : {}\n",
                tier_name(info.auto_tier)
            ));
            out.push_str(&format!("Niveau effectif : {}\n", tier_name(info.tier)));

            let mut src = load_sources(settings, home, &paths.systems_dir());
            crate::emulators::add_installed(
                &mut src.rules,
                &crate::emulators::installed(paths),
                &paths.emulators_dir(),
            );
            let mut found: std::collections::BTreeMap<&'static str, Vec<String>> =
                std::collections::BTreeMap::new();
            for (system, exe) in crate::resolve::default_programs(&src, &RealEnv) {
                if let Some(det) = gu_emu::detect(&exe, &gu_emu::RealDirs) {
                    found.entry(det.def.id).or_default().push(system);
                }
            }
            for (id, systems) in found {
                let Some(system) = systems
                    .iter()
                    .find(|s| gu_quality::scale::native_height(s.as_str()).is_some())
                else {
                    continue;
                };
                let cap = gu_quality::scale::cap(id, info.tier);
                let f = gu_quality::scale::factor(system, info.display.height, info.tier, cap);
                let name = gu_emu::by_id(id).map(|d| d.name).unwrap_or(id);
                out.push_str(&format!("{name} ({system}) : ×{f}\n"));
            }
            Ok(out)
        }
        CliCommand::CheevosLogin => {
            let mut user = String::new();
            let mut key = String::new();
            let mut password = String::new();
            std::io::stdin().read_line(&mut user)?;
            std::io::stdin().read_line(&mut key)?;
            std::io::stdin().read_line(&mut password)?;
            let user = user.trim();
            let key = key.trim();
            let password = password.trim_end_matches(['\r', '\n']);
            let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
            crate::cheevos::login(&KeyringSecrets, &http, user, key, password)?;
            Ok("compte enregistré\n".into())
        }
        CliCommand::CheevosLogout => {
            credentials::clear_ra(&KeyringSecrets)?;
            Ok("compte supprimé\n".into())
        }
        CliCommand::CheevosStatus => {
            let mut out = String::new();
            match credentials::get_ra_account(&KeyringSecrets) {
                Some((user, _)) => out.push_str(&format!("compte: {user}\n")),
                None => out.push_str("compte: aucun\n"),
            }
            let token = credentials::get_ra_token(&KeyringSecrets);
            let source = crate::cheevos::CheevosSource {
                secrets: Arc::new(KeyringSecrets),
                hardcore: settings.cheevos.hardcore,
            };
            for (id, inst) in &crate::emulators::installed(paths).emulators {
                let exe = paths.emulators_dir().join(id).join(&inst.exe);
                let Some(det) = gu_emu::detect(&exe, &gu_emu::RealDirs) else {
                    out.push_str(&format!("{id}: émulateur introuvable\n"));
                    continue;
                };
                if token.is_none() {
                    out.push_str(&format!("{id}: pas de jeton\n"));
                    continue;
                }
                let ctx = PrepareCtx {
                    emulator: &det,
                    system: "",
                    game_path: Path::new(""),
                    game_id: 0,
                };
                let intents = match source.intents(&ctx) {
                    Ok(i) => i,
                    Err(e) => {
                        out.push_str(&format!("{id}: erreur: {e:#}\n"));
                        continue;
                    }
                };
                let reg_path = paths.emulators_config_dir().join(id).join("registre.json");
                let mut reg = gu_emu::Registry::load(&reg_path);
                let report = gu_emu::apply(
                    &det,
                    &intents,
                    &mut reg,
                    &gu_emu::ApplyOpts {
                        dry_run: true,
                        is_running: &|_: &Path| false,
                        env: &gu_emu::RealDirs,
                        now: chrono::Utc::now().timestamp(),
                    },
                );
                if report.written.is_empty() && report.by_hand.is_empty() {
                    out.push_str(&format!("{id}: à jour\n"));
                } else {
                    out.push_str(&format!("{id}: {} à écrire\n", report.written.len()));
                }
                for e in &report.errors {
                    out.push_str(&format!("{id}: {e}\n"));
                }
            }
            Ok(out)
        }
        CliCommand::SteamConnect(key) => {
            let id = crate::stores::steam_id(settings.pc_games.steam_id.as_deref()).ok_or_else(
                || anyhow!("no Steam account found: sign in to Steam or set the SteamID"),
            )?;
            credentials::set_steam_key(&KeyringSecrets, key)?;
            let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
            match crate::stores::refresh_steam(
                &paths.cache_dir,
                &KeyringSecrets,
                &http,
                &id,
                chrono::Utc::now().timestamp(),
            ) {
                Ok(n) => Ok(format!("Steam connected: {n} games owned\n")),
                Err(e) => {
                    // A wrong key or a private profile never stays in the credential store.
                    let _ = credentials::set_steam_key(&KeyringSecrets, "");
                    Err(e)
                }
            }
        }
        CliCommand::SteamDisconnect => {
            crate::stores::disconnect_steam(&paths.cache_dir, &KeyringSecrets)?;
            Ok("Steam disconnected\n".into())
        }
        CliCommand::StoresRefresh => {
            let mut out = String::new();
            if credentials::steam_key(&KeyringSecrets).is_some() {
                if let Some(id) = crate::stores::steam_id(settings.pc_games.steam_id.as_deref()) {
                    let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
                    match crate::stores::refresh_steam(
                        &paths.cache_dir,
                        &KeyringSecrets,
                        &http,
                        &id,
                        chrono::Utc::now().timestamp(),
                    ) {
                        Ok(n) => out.push_str(&format!("Steam: {n} owned\n")),
                        Err(e) => out.push_str(&format!("Steam: {e}\n")),
                    }
                }
            }
            let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
            let owned = crate::stores::owned_cached(&paths.cache_dir, &steam_dir);
            let games = gu_pcgames::detect_all(settings.pc_games.pc_sources(), &owned);
            for store in [
                gu_pcgames::Store::Steam,
                gu_pcgames::Store::Epic,
                gu_pcgames::Store::Ubisoft,
                gu_pcgames::Store::Gog,
                gu_pcgames::Store::Ea,
                gu_pcgames::Store::Battlenet,
                gu_pcgames::Store::Xbox,
                gu_pcgames::Store::Riot,
                gu_pcgames::Store::Ankama,
                gu_pcgames::Store::Minecraft,
                gu_pcgames::Store::Amazon,
                gu_pcgames::Store::Itch,
                gu_pcgames::Store::Rockstar,
                gu_pcgames::Store::Hoyoverse,
                gu_pcgames::Store::Wargaming,
                gu_pcgames::Store::Roblox,
                gu_pcgames::Store::Lutris,
                gu_pcgames::Store::Launcher,
            ] {
                let n = games.iter().filter(|g| g.store == store).count();
                out.push_str(&format!("{}: {n}\n", store.label()));
            }
            let (r, warnings) = run_import(paths, settings, home)?;
            for w in warnings {
                out.push_str(&format!("warning: {w}\n"));
            }
            out.push_str(&format!(
                "import: +{} ~{} -{}\n",
                r.added, r.updated, r.removed
            ));
            Ok(out)
        }
        CliCommand::RemoteHosts => {
            let dir = paths.config_dir.join("remote");
            let hosts = crate::remote_client::load_hosts(&dir);
            let networks = crate::network::Networks::of_this_computer(&dir);
            let mut out = String::new();
            for h in hosts {
                let secrets = remote_secrets(paths);
                let state = match crate::remote_client::probe(&h, secrets.as_ref(), &networks) {
                    crate::remote_client::HostState::Online => "online",
                    crate::remote_client::HostState::NoAnswer => "no answer",
                    crate::remote_client::HostState::Away => "another network",
                };
                out.push_str(&format!("{}\t{}\t{}\n", h.name, h.addr, state));
            }
            if out.is_empty() {
                out.push_str("no host paired\n");
            }
            Ok(out)
        }
        CliCommand::RemotePair(host) => {
            let (addr, fingerprint, name) = if let Ok(addr) = host.parse::<std::net::SocketAddr>() {
                let fp =
                    gu_link::client::fetch_fingerprint(addr, std::time::Duration::from_secs(5))?;
                (addr, fp, host.clone())
            } else {
                let found = gu_link::mdns::Mdns::new()?
                    .browse(std::time::Duration::from_secs(3))?
                    .into_iter()
                    .find(|h| {
                        h.id == *host
                            || h.name == *host
                            || h.addresses
                                .iter()
                                .any(|ip| format!("{ip}:{}", h.port) == *host)
                    })
                    .ok_or_else(|| anyhow!("no host {host} found on the network"))?;
                let addr = found
                    .addresses
                    .first()
                    .map(|ip| format!("{ip}:{}", found.port))
                    .ok_or_else(|| anyhow!("{host} announced no address"))?
                    .parse()?;
                (addr, found.fingerprint, found.name)
            };
            let client = crate::remote_client::pairing_client(addr, &fingerprint)?;
            let local = std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "GameUnite".into());
            // The host shows its code only once asked, so ask before reading it.
            client.start_pairing(&local)?;
            eprint!("code shown on {name}: ");
            let mut code = String::new();
            std::io::stdin().read_line(&mut code)?;
            let paired = crate::remote_client::finish_pairing(
                &paths.config_dir.join("remote"),
                remote_secrets(paths).as_ref(),
                &client,
                addr,
                &fingerprint,
                code.trim(),
            )?;
            Ok(format!("paired with {}\n", paired.name))
        }
        CliCommand::PrepareHost => {
            let exe = std::env::current_exe()?;
            let icon = crate::host_prep::icon_in(&paths.config_dir);
            let http = ReqwestHttp::new().map_err(|e| anyhow!(e))?;
            let host = crate::host_prep::Host {
                paths,
                http: &http,
                secrets: &KeyringSecrets,
                // The installer never installs a streamer: the player asks for it in Settings.
                install_streamer: false,
            };
            let st = crate::host_prep::prepare(&host, &exe, icon.as_deref(), false)?;
            Ok(format!(
                "streamer: {}\nGameUnite app: {}\nfirewall: {}\n",
                st.name.as_deref().unwrap_or("none"),
                if st.app_present { "ready" } else { "missing" },
                match st.firewall_open {
                    Some(true) => "open",
                    Some(false) => "closed",
                    None => "not checked",
                }
            ))
        }
        CliCommand::WriteStreamApp { icon } => {
            let exe = std::env::current_exe()?;
            let written = crate::host_prep::write_stream_app(&exe, icon.as_deref())?;
            Ok(if written {
                "GameUnite app written\n".into()
            } else {
                "GameUnite app already there\n".into()
            })
        }
        CliCommand::RemoteLibrary(host) => {
            let dir = paths.config_dir.join("remote");
            let paired = crate::remote_client::load_hosts(&dir)
                .into_iter()
                .find(|h| h.id == *host || h.name == *host)
                .ok_or_else(|| anyhow!("no paired host {host}"))?;
            let client = crate::remote_client::client_for(&paired, remote_secrets(paths).as_ref())?;
            Ok(serde_json::to_string_pretty(&client.library()?)? + "\n")
        }
        CliCommand::Launch(_) | CliCommand::Continue => bail!("this command opens the interface"),
        CliCommand::Setup => Ok(String::new()),
    }
}

/// One line of `--scrape` output.
pub fn line_text(l: &ScrapeLine) -> String {
    let mark = match l.status {
        LineStatus::Found => "✓",
        LineStatus::NameOnly => "≈",
        LineStatus::NotFound => "✕",
        LineStatus::Complete => "—",
        LineStatus::Error => "!",
    };
    let fields: Vec<String> = l
        .fields
        .iter()
        .map(|f| format!("{f:?}").to_lowercase())
        .collect();
    let media: Vec<&str> = l.media.iter().map(|m| m.as_str()).collect();
    let mut s = format!("{mark} {}", l.name);
    if !fields.is_empty() {
        s.push_str(&format!(" · {}", fields.join(", ")));
    }
    if !media.is_empty() {
        s.push_str(&format!(" · {}", media.join(", ")));
    }
    if let Some(m) = &l.matched_by {
        s.push_str(&format!(" ({m})"));
    }
    for e in &l.errors {
        s.push_str(&format!("\n    {e}"));
    }
    s
}

/// Plays a game without the interface (`gameunite-cli launch|continue`).
pub fn play_blocking(
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
    cmd: &CliCommand,
) -> anyhow::Result<Ended> {
    let lib = Mutex::new(Library::open(&paths.db_path())?);
    let mut src = load_sources(settings, home, &paths.systems_dir());
    crate::emulators::add_installed(
        &mut src.rules,
        &crate::emulators::installed(paths),
        &paths.emulators_dir(),
    );
    let mut cfg = PlayConfig::from_settings(settings, paths, Arc::new(KeyringSecrets));
    cfg.mode = match cmd {
        CliCommand::Continue => crate::save_state::LaunchMode::Continue,
        _ => crate::save_state::LaunchMode::Play,
    };
    let (id, target) = {
        let l = lib.lock().unwrap_or_else(|e| e.into_inner());
        let id = launch_target(&l, cmd)?;
        (id, prepare(&src, &l, id, None, &RealEnv)?)
    };
    let (running, _) =
        start(&lib, &cfg, target).map_err(|f| anyhow!("{}: {}", f.name, f.message))?;
    Ok(running.wait(&lib, &cfg, |used| {
        let l = lib.lock().unwrap_or_else(|e| e.into_inner());
        alternatives(&src, &l, id, used, &RealEnv)
    }))
}

/// Where the app keeps the tokens of paired hosts.
fn remote_secrets(paths: &AppPaths) -> Arc<dyn credentials::Secrets> {
    credentials::platform_secrets(&paths.config_dir, false)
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
