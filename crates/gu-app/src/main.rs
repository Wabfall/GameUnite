//! `gameunite-cli`: core tools without the interface (same code as `gameunite --…`).

use anyhow::{bail, Context};
use clap::{Parser, Subcommand};
use gu_app::cli::{play_blocking, run_console, CliCommand};
use gu_app::pipeline::{load_sources, PC_SYSTEM};
use gu_app::resolve::resolve_game;
use gu_app::settings::load_settings;
use gu_core::AppPaths;
use gu_launcher::RealEnv;
use gu_library::{GameQuery, Library};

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
    /// Show what would start <system>/<file> or steam:<appid>.
    Resolve { game: String },
    /// Resolve the first game of every system.
    CheckSystems,
    /// Play <system>/<file> (or steam:<appid>…) and wait for the end.
    Launch {
        game: String,
        /// The label of one of its emulators, instead of the usual one.
        #[arg(long)]
        with: Option<String>,
    },
    /// Install an emulator as the interface does.
    Install { id: String },
    /// The emulators found, with their data folders.
    Emulators,
    /// What is written in the emulator's settings before <system>/<file>, without writing it.
    Prepare { game: String },
    /// Play the last played game and wait for the end.
    Continue,
    /// List games as JSON: favorites, recent, collection:<name>, search:<text>.
    List {
        what: String,
        #[arg(long, default_value_t = 50)]
        limit: u32,
    },
    /// Library counts per system and collection.
    Stats,
    /// Scrape all, system:<id> or <system>/<file>.
    Scrape {
        scope: String,
        #[arg(long)]
        overwrite: bool,
    },
    /// ScreenScraper account: login then password on the standard input.
    ScraperLogin {
        #[arg(long)]
        dev: bool,
    },
    /// Pads seen by SDL 3 now, in player order.
    Pads,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let paths = AppPaths::detect();
    let settings = load_settings(&paths.settings_path())?;
    let home = dirs::home_dir().context("no home folder")?;
    let console = |c: CliCommand| -> anyhow::Result<()> {
        print!("{}", run_console(&c, &paths, &settings, &home)?);
        Ok(())
    };
    match cli.cmd {
        Cmd::Import => console(CliCommand::Import)?,
        Cmd::Resolve { game } => console(CliCommand::Resolve(game))?,
        Cmd::List { what, limit } => console(CliCommand::List { what, limit })?,
        Cmd::Scrape { scope, overwrite } => console(CliCommand::Scrape { scope, overwrite })?,
        Cmd::ScraperLogin { dev } => console(CliCommand::ScraperLogin { dev })?,
        Cmd::Pads => console(CliCommand::Pads)?,
        Cmd::Install { id } => console(CliCommand::Install(id))?,
        Cmd::Emulators => console(CliCommand::Emulators)?,
        Cmd::Prepare { game } => console(CliCommand::Prepare {
            game,
            dry_run: true,
        })?,
        Cmd::Launch { game, with } => {
            let launch = CliCommand::Launch(game);
            let e = play_blocking(&paths, &settings, &home, &launch, with.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&e)?);
        }
        Cmd::Continue => {
            let e = play_blocking(&paths, &settings, &home, &CliCommand::Continue, None)?;
            println!("{}", serde_json::to_string_pretty(&e)?);
        }
        Cmd::CheckSystems => {
            let lib = Library::open(&paths.db_path())?;
            let src = load_sources(&settings, &home, &paths.systems_dir());
            let src = gu_app::emulators::with_installed(src, &paths);
            let mut failures = 0;
            for s in lib.systems()?.iter().filter(|s| s.id != PC_SYSTEM) {
                let q = GameQuery {
                    system: Some(s.id.clone()),
                    limit: 1,
                    ..GameQuery::default()
                };
                let Some(first) = lib.list_games(&q)?.into_iter().next() else {
                    continue;
                };
                let detail = lib.game(first.id)?.context("game vanished")?;
                match resolve_game(&src, &lib, &s.id, &detail.path, &RealEnv) {
                    Ok(r) => println!(
                        "OK   {:<12} {:<34} {}",
                        s.id,
                        r.label.unwrap_or_default(),
                        r.program.display()
                    ),
                    Err(e) => {
                        failures += 1;
                        println!("ERR  {:<12} {:#}", s.id, e);
                    }
                }
            }
            if failures > 0 {
                bail!("{failures} system(s) cannot launch");
            }
        }
        Cmd::Stats => {
            let lib = Library::open(&paths.db_path())?;
            let systems = lib.systems()?;
            let total: i64 = systems.iter().map(|s| s.game_count).sum();
            for s in &systems {
                println!("{:<12} {:>5}  {}", s.id, s.game_count, s.name);
            }
            println!(
                "{} systems · {total} games · {} collections",
                systems.len(),
                lib.collections(false)?.len()
            );
        }
    }
    Ok(())
}
