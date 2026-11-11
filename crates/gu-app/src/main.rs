//! `gameunite-cli`: milestone 1a tools. The `gameunite` executable (milestone 1b)
//! will offer the same commands.

use anyhow::{anyhow, bail, Context};
use clap::{Parser, Subcommand};
use gu_app::pipeline::{load_sources, run_import, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::load_settings;
use gu_core::AppPaths;
use gu_launcher::{open_uri, spawn, RealEnv};
use gu_library::{GameQuery, Library, SortBy};

#[derive(Parser)]
#[command(name = "gameunite-cli", about = "GameUnite core tools")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Import ES-DE and PC games into the library.
    Import,
    /// Show the command that would launch <system>/<file>.
    Resolve { game: String },
    /// Resolve the first game of every system.
    CheckSystems,
    /// Launch <system>/<file>, or steam:<appid> / epic:<app> / ubisoft:<id>.
    Launch { game: String },
    /// List games as JSON: favorites, recent, collection:<name>, search:<text>.
    List {
        what: String,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Library counts per system and collection.
    Stats,
}

fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft"].contains(&store) {
            return Ok((PC_SYSTEM, arg));
        }
    }
    arg.split_once('/')
        .ok_or_else(|| anyhow!("expected <system>/<file>, got {arg}"))
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::detect();
    let settings = load_settings(&paths.settings_path())?;
    let home = dirs::home_dir().context("no home folder")?;
    match cli.cmd {
        Cmd::Import => {
            let started = std::time::Instant::now();
            let (r, warnings) = run_import(&paths, &settings, &home)?;
            for w in &warnings {
                eprintln!("warning: {w}");
            }
            println!(
                "added {} · updated {} · removed {} · reattached {} · {:.1} s · {}",
                r.added,
                r.updated,
                r.removed,
                r.reattached,
                started.elapsed().as_secs_f32(),
                paths.db_path().display()
            );
        }
        Cmd::Resolve { game } => {
            let (system, path) = split_game(&game)?;
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home);
            let r = resolve_game(&src, &lib, system, path, &RealEnv)?;
            println!("{}", serde_json::to_string_pretty(&r)?);
        }
        Cmd::CheckSystems => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home);
            let mut failures = 0;
            for s in lib.systems()?.iter().filter(|s| s.info.id != PC_SYSTEM) {
                let q = GameQuery {
                    system: Some(s.info.id.clone()),
                    limit: 1,
                    ..GameQuery::default()
                };
                let Some(first) = lib.list_games(&q)?.into_iter().next() else {
                    continue;
                };
                let detail = lib.game(first.id)?.context("game vanished")?;
                match resolve_game(&src, &lib, &s.info.id, &detail.path, &RealEnv) {
                    Ok(r) => println!(
                        "OK   {:<12} {:<34} {}",
                        s.info.id,
                        r.label.unwrap_or_default(),
                        r.program.display()
                    ),
                    Err(e) => {
                        failures += 1;
                        println!("ERR  {:<12} {:#}", s.info.id, e);
                    }
                }
            }
            if failures > 0 {
                bail!("{failures} system(s) cannot launch");
            }
        }
        Cmd::Launch { game } => {
            let (system, path) = split_game(&game)?;
            let lib = Library::open(&paths.db_path())?;
            if system == PC_SYSTEM {
                let id = lib
                    .game_id(PC_SYSTEM, path)?
                    .ok_or_else(|| anyhow!("{path} is not in the library"))?;
                let uri = lib
                    .game(id)?
                    .and_then(|d| d.launch_uri)
                    .context("no launch URI")?;
                open_uri(&uri)?;
                println!("opened {uri}");
            } else {
                let src = load_sources(&settings, &home);
                let r = resolve_game(&src, &lib, system, path, &RealEnv)?;
                let child =
                    spawn(&r).with_context(|| format!("starting {}", r.program.display()))?;
                println!("started pid {} · {}", child.id(), r.command_line);
            }
        }
        Cmd::List { what, limit } => {
            let lib = Library::open(&paths.db_path())?;
            let games = match what.split_once(':') {
                Some(("collection", name)) => {
                    let col = lib
                        .collections()?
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
                Some(("search", text)) => lib.search(text, limit)?,
                _ => match what.as_str() {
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
            println!("{}", serde_json::to_string_pretty(&games)?);
        }
        Cmd::Stats => {
            let lib = Library::open(&paths.db_path())?;
            let systems = lib.systems()?;
            let total: i64 = systems.iter().map(|s| s.game_count).sum();
            for s in &systems {
                println!("{:<12} {:>5}  {}", s.info.id, s.game_count, s.info.name);
            }
            println!(
                "{} systems · {total} games · {} collections",
                systems.len(),
                lib.collections()?.len()
            );
        }
    }
    Ok(())
}
