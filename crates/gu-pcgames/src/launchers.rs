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

/// One entry opening the Ankama Launcher, when one of `candidates` exists.
pub fn ankama(candidates: &[PathBuf]) -> Vec<PcGame> {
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
        assert!(ankama(std::slice::from_ref(&exe)).is_empty());
        std::fs::write(&exe, "").unwrap();
        let g = &ankama(&[tmp.path().join("missing"), exe.clone()])[0];
        assert_eq!(g.key(), "ankama:launcher");
        assert_eq!(parse_exec_uri(&g.launch_uri).unwrap().program, exe);
        let app = tmp.path().join("Minecraft.app");
        std::fs::create_dir(&app).unwrap();
        assert_eq!(minecraft_launcher(&[app])[0].name, "Minecraft");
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
