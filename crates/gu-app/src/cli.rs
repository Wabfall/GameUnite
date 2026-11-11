//! Command line of `gameunite.exe` (spec §6.4), shared with `gameunite-cli`.

use crate::pipeline::{load_sources, run_import, PC_SYSTEM};
use crate::play::{start, Ended, PlayConfig};
use crate::resolve::{alternatives, prepare};
use crate::settings::Settings;
use anyhow::{anyhow, bail, Context};
use gu_core::{AppPaths, GameId, MediaKind};
use gu_launcher::RealEnv;
use gu_library::{GameQuery, GameSummary, Library, SortBy};
use serde::Serialize;
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Import,
    Resolve(String),
    List { what: String, limit: u32 },
    Launch(String),
    Continue,
}

impl CliCommand {
    /// Runs without the interface, output on the console.
    pub fn is_console(&self) -> bool {
        !matches!(self, CliCommand::Launch(_) | CliCommand::Continue)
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
            "--limit" => limit = value(&mut it, a)?.parse().context("--limit")?,
            "--json" => {}
            other if other.starts_with("--") => bail!("unknown option {other}"),
            _ => {}
        }
    }
    if let Some(CliCommand::List { limit: l, .. }) = &mut cmd {
        *l = limit;
    }
    Ok(cmd)
}

/// `<system>/<file>`, or `steam:<appid>`, `epic:<app>`, `ubisoft:<id>`.
pub fn split_game(arg: &str) -> anyhow::Result<(&str, &str)> {
    if let Some((store, _)) = arg.split_once(':') {
        if ["steam", "epic", "ubisoft"].contains(&store) {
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
            let src = load_sources(settings, home);
            let id = game_ref(&lib, arg)?;
            let target = prepare(&src, &lib, id, None, &RealEnv)?;
            Ok(serde_json::to_string_pretty(&target)? + "\n")
        }
        CliCommand::List { what, limit } => {
            let lib = Library::open(&paths.db_path())?;
            Ok(serde_json::to_string_pretty(&list(&lib, what, *limit)?)? + "\n")
        }
        CliCommand::Launch(_) | CliCommand::Continue => bail!("this command opens the interface"),
    }
}

/// Plays a game without the interface (`gameunite-cli launch|continue`).
pub fn play_blocking(
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
    cmd: &CliCommand,
) -> anyhow::Result<Ended> {
    let lib = Mutex::new(Library::open(&paths.db_path())?);
    let src = load_sources(settings, home);
    let cfg = PlayConfig::from_settings(settings, paths);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> anyhow::Result<Option<CliCommand>> {
        parse_flags(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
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
}
