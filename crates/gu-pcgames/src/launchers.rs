//! Small launchers whose games cannot be listed one by one, or only through a third-party tool:
//! the Ankama Launcher (Dofus, Wakfu…: the games need its sign-in, so the entry opens it), the
//! official Minecraft Launcher, and Prism Launcher instances (one entry each, started with
//! `prismlauncher --launch <instance>`).

use crate::{exec_uri, PcGame, Store};
use std::path::{Path, PathBuf};

fn entry(store: Store, id: &str, name: &str, uri: String, dir: Option<PathBuf>) -> PcGame {
    PcGame {
        store,
        id: id.into(),
        name: name.into(),
        install_dir: dir,
        launch_uri: uri,
        install_uri: None,
        installed: true,
        playtime_s: None,
        last_played: None,
        images: Vec::new(),
        meta: None,
    }
}

/// The first candidate that exists: an executable, or a macOS `.app` bundle.
fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.exists()).cloned()
}

/// One entry opening a launcher, when one of `candidates` exists (HoYoPlay, Wargaming Game
/// Center, Roblox…: their games are picked inside them).
pub fn launcher_entry(store: Store, name: &str, candidates: &[PathBuf]) -> Vec<PcGame> {
    first_existing(candidates)
        .map(|exe| {
            let dir = exe.parent().map(Path::to_path_buf);
            vec![entry(store, "launcher", name, exec_uri(&exe, &[]), dir)]
        })
        .unwrap_or_default()
}

/// The games the Ankama Launcher installed (Dofus, Dofus Retro, Wakfu…), each started through
/// it: they need its sign-in. Without any, one entry opens the launcher.
pub fn ankama(candidates: &[PathBuf], repositories: &[PathBuf]) -> Vec<PcGame> {
    if first_existing(candidates).is_none() {
        return Vec::new();
    }
    let mut games: Vec<PcGame> = repositories.iter().flat_map(|r| ankama_games(r)).collect();
    games.sort_by(|a, b| a.id.cmp(&b.id));
    games.dedup_by(|a, b| a.id == b.id);
    if !games.is_empty() {
        return games;
    }
    first_existing(candidates)
        .map(|exe| {
            let dir = exe.parent().map(Path::to_path_buf);
            vec![entry(
                Store::Ankama,
                "launcher",
                "Ankama Launcher",
                exec_uri(&exe, &[]),
                dir,
            )]
        })
        .unwrap_or_default()
}

/// `<repositories>/<game>/<release>/release.json`: `location` is a folder once installed, and
/// `false` before; `data/release.json` has the name the launcher shows.
fn ankama_games(repositories: &Path) -> Vec<PcGame> {
    let list = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect()
    };
    let json = |p: PathBuf| -> Option<serde_json::Value> {
        serde_json::from_slice(&std::fs::read(p).ok()?).ok()
    };
    list(repositories)
        .iter()
        .flat_map(|game| list(game))
        .filter_map(|release| {
            let r = json(release.join("release.json"))?;
            let text = |k: &str| r.get(k)?.as_str().filter(|s| !s.is_empty());
            let dir = PathBuf::from(text("location")?);
            let (game, name) = (text("gameUid")?, text("name")?);
            if !dir.is_dir() {
                return None;
            }
            let shown = json(release.join("data").join("release.json"))
                .and_then(|d| Some(d.get("displayName")?.as_str()?.trim().to_string()))
                .filter(|n| !n.is_empty())
                .or_else(|| text("gameName").map(String::from))?;
            Some(entry(
                Store::Ankama,
                &format!("{game}/{name}"),
                &once(&shown),
                // The link of the shortcuts the launcher makes.
                format!("zaap://app/games/game/{game}/{name}?launch"),
                Some(dir),
            ))
        })
        .collect()
}

/// `Dofus Dofus 3.0` → `Dofus 3.0`, like the launcher shows it.
fn once(name: &str) -> String {
    let mut words: Vec<&str> = name.split_whitespace().collect();
    if words.len() > 1 && words[0] == words[1] {
        words.remove(0);
    }
    words.join(" ")
}

/// One entry for the official Minecraft Launcher, when one of `candidates` exists.
pub fn minecraft_launcher(candidates: &[PathBuf]) -> Vec<PcGame> {
    first_existing(candidates)
        .map(|exe| {
            let dir = exe.parent().map(Path::to_path_buf);
            vec![entry(
                Store::Minecraft,
                "launcher",
                "Minecraft",
                exec_uri(&exe, &[]),
                dir,
            )]
        })
        .unwrap_or_default()
}

/// `name=` of a Prism/MultiMC `instance.cfg` (an INI file).
fn instance_name(cfg: &str) -> Option<String> {
    cfg.lines()
        .find_map(|l| l.strip_prefix("name="))
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
}

/// Prism Launcher instances of `data_dir` (`<data>/instances/<id>/instance.cfg`), started by
/// `program` + `prefix_args` (`flatpak run org.prismlauncher.PrismLauncher` on a Flatpak).
pub fn prism_instances(data_dir: &Path, program: &Path, prefix_args: &[String]) -> Vec<PcGame> {
    let Ok(entries) = std::fs::read_dir(data_dir.join("instances")) else {
        return Vec::new();
    };
    let mut out: Vec<PcGame> = entries
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let cfg = std::fs::read_to_string(e.path().join("instance.cfg")).ok()?;
            let name = instance_name(&cfg).unwrap_or_else(|| id.clone());
            let mut args = prefix_args.to_vec();
            args.extend(["--launch".to_string(), id.clone()]);
            Some(entry(
                Store::Minecraft,
                &format!("prism/{id}"),
                &format!("Minecraft — {name}"),
                exec_uri(program, &args),
                Some(e.path()),
            ))
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_exec_uri;

    #[test]
    fn a_launcher_entry_needs_its_program() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("Ankama Launcher.exe");
        assert!(ankama(std::slice::from_ref(&exe), &[]).is_empty());
        std::fs::write(&exe, "").unwrap();
        let g = &ankama(&[tmp.path().join("missing"), exe.clone()], &[])[0];
        assert_eq!(g.key(), "ankama:launcher");
        assert_eq!(parse_exec_uri(&g.launch_uri).unwrap().program, exe);
        let app = tmp.path().join("Minecraft.app");
        std::fs::create_dir(&app).unwrap();
        assert_eq!(minecraft_launcher(&[app])[0].name, "Minecraft");
    }

    #[test]
    fn each_installed_ankama_game_is_an_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("Ankama Launcher.exe");
        std::fs::write(&exe, "").unwrap();
        let retro = tmp.path().join("Ankama/Retro");
        let dofus = tmp.path().join("Ankama/Dofus-dofus3");
        let repositories = tmp.path().join("production");
        let release = |game: &str, name: &str, dir: serde_json::Value, shown: &str| {
            let d = repositories.join(game).join(name);
            std::fs::create_dir_all(d.join("data")).unwrap();
            let r = serde_json::json!({
                "gameUid": game, "name": name, "gameName": game, "location": dir,
            });
            std::fs::write(d.join("release.json"), r.to_string()).unwrap();
            let data = serde_json::json!({ "displayName": shown });
            std::fs::write(d.join("data/release.json"), data.to_string()).unwrap();
        };
        std::fs::create_dir_all(&retro).unwrap();
        std::fs::create_dir_all(&dofus).unwrap();
        release(
            "dofus",
            "dofus3",
            serde_json::json!(dofus),
            "Dofus Dofus 3.0",
        );
        release("dofus", "beta", serde_json::json!(false), "Dofus Beta");
        release("retro", "main", serde_json::json!(retro), "Dofus Retro");
        let gone = serde_json::json!(tmp.path().join("gone"));
        release("wakfu", "main", gone, "Wakfu");
        let programs = std::slice::from_ref(&exe);
        let games = ankama(programs, std::slice::from_ref(&repositories));
        let seen: Vec<_> = games
            .iter()
            .map(|g| (g.key(), g.name.as_str(), g.launch_uri.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                (
                    "ankama:dofus/dofus3".to_string(),
                    "Dofus 3.0",
                    "zaap://app/games/game/dofus/dofus3?launch"
                ),
                (
                    "ankama:retro/main".to_string(),
                    "Dofus Retro",
                    "zaap://app/games/game/retro/main?launch"
                ),
            ]
        );
        assert_eq!(games[0].install_dir.as_deref(), Some(dofus.as_path()));
        assert!(ankama(&[], &[repositories]).is_empty(), "no launcher left");
    }

    #[test]
    fn each_prism_instance_is_a_game() {
        let tmp = tempfile::tempdir().unwrap();
        for (id, cfg) in [
            ("1.21 Fabric", "[General]\nname=Survie entre amis\n"),
            ("Vanilla", "[General]\nInstanceType=OneSix\n"),
        ] {
            let d = tmp.path().join("instances").join(id);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("instance.cfg"), cfg).unwrap();
        }
        std::fs::create_dir_all(tmp.path().join("instances/_LAUNCHER_TEMP")).unwrap();
        let flatpak = [
            "run".to_string(),
            "org.prismlauncher.PrismLauncher".to_string(),
        ];
        let games = prism_instances(tmp.path(), Path::new("flatpak"), &flatpak);
        let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(
            names,
            ["Minecraft — Survie entre amis", "Minecraft — Vanilla"]
        );
        assert_eq!(games[0].key(), "minecraft:prism/1.21 Fabric");
        let e = parse_exec_uri(&games[0].launch_uri).unwrap();
        let (prog, args) = (e.program, e.args);
        assert_eq!(prog, PathBuf::from("flatpak"));
        assert_eq!(
            args,
            [
                "run",
                "org.prismlauncher.PrismLauncher",
                "--launch",
                "1.21 Fabric"
            ]
        );
    }
}
