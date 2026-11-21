//! Launchers of single popular games or publishers, each one entry that opens it: found by
//! the name in the Windows uninstall list (its install folder + the program), else at a
//! usual path. A wrong path costs nothing: the entry only shows when the program exists.

use crate::uninstall::UninstallEntry;
use crate::{exec_uri, PcGame, Store};
use std::path::{Path, PathBuf};

pub struct Known {
    /// Id in the library: `launcher:<id>`.
    pub id: &'static str,
    pub name: &'static str,
    /// Start of the uninstall list's display name.
    pub uninstall_name: &'static str,
    /// Program, relative to the install folder (first one that exists).
    pub programs: &'static [&'static str],
    /// Usual absolute places, with `%LOCALAPPDATA%`, `%APPDATA%`, `%PROGRAMFILES%`,
    /// `%PROGRAMFILES(X86)%`, `%PROGRAMDATA%` or `~` expanded.
    pub paths: &'static [&'static str],
}

pub const KNOWN: &[Known] = &[
    Known {
        id: "jagex",
        name: "Jagex Launcher (RuneScape, Old School)",
        uninstall_name: "Jagex Launcher",
        programs: &["JagexLauncher.exe"],
        paths: &[
            r"%PROGRAMFILES(X86)%\Jagex Launcher\JagexLauncher.exe",
            r"%PROGRAMFILES%\Jagex Launcher\JagexLauncher.exe",
        ],
    },
    Known {
        id: "rsi",
        name: "RSI Launcher (Star Citizen)",
        uninstall_name: "RSI Launcher",
        programs: &["RSI Launcher.exe"],
        paths: &[r"%PROGRAMFILES%\Roberts Space Industries\RSI Launcher\RSI Launcher.exe"],
    },
    Known {
        id: "warframe",
        name: "Warframe",
        uninstall_name: "Warframe",
        programs: &["Launcher.exe", "Tools\\Launcher.exe"],
        paths: &[r"%LOCALAPPDATA%\Warframe\Downloaded\Public\Tools\Launcher.exe"],
    },
    Known {
        id: "poe",
        name: "Path of Exile",
        uninstall_name: "Path of Exile",
        programs: &["PathOfExile_x64.exe", "PathOfExile.exe"],
        paths: &[r"%PROGRAMFILES(X86)%\Grinding Gear Games\Path of Exile\PathOfExile_x64.exe"],
    },
    Known {
        id: "tarkov",
        name: "Battlestate Games Launcher (Escape from Tarkov)",
        uninstall_name: "BsgLauncher",
        programs: &["BsgLauncher.exe"],
        paths: &[r"%PROGRAMFILES%\Battlestate Games\BsgLauncher\BsgLauncher.exe"],
    },
    Known {
        id: "osu",
        name: "osu!",
        uninstall_name: "osu!",
        programs: &["osu!.exe"],
        paths: &[
            r"%LOCALAPPDATA%\osu!\osu!.exe",
            r"%LOCALAPPDATA%\osulazer\osu!.exe",
        ],
    },
    Known {
        id: "ffxiv",
        name: "Final Fantasy XIV",
        uninstall_name: "FINAL FANTASY XIV",
        programs: &["boot\\ffxivboot64.exe", "boot\\ffxivboot.exe"],
        paths: &[
            r"%PROGRAMFILES(X86)%\SquareEnix\FINAL FANTASY XIV - A Realm Reborn\boot\ffxivboot64.exe",
            "/Applications/FINAL FANTASY XIV ONLINE.app",
        ],
    },
    Known {
        id: "plarium",
        name: "Plarium Play (RAID: Shadow Legends)",
        uninstall_name: "Plarium Play",
        programs: &["PlariumPlay.exe"],
        paths: &[r"%LOCALAPPDATA%\PlariumPlay\PlariumPlay.exe"],
    },
    Known {
        id: "nexon",
        name: "Nexon Launcher (MapleStory, The Finals…)",
        uninstall_name: "Nexon Launcher",
        programs: &["nexon_launcher.exe"],
        paths: &[r"%PROGRAMFILES(X86)%\Nexon\Nexon Launcher\nexon_launcher.exe"],
    },
    Known {
        id: "paradox",
        name: "Paradox Launcher",
        uninstall_name: "Paradox Launcher",
        programs: &["Paradox Launcher.exe", "bootstrapper-v2.exe"],
        paths: &[r"%LOCALAPPDATA%\Programs\Paradox Interactive\launcher\bootstrapper-v2.exe"],
    },
    Known {
        id: "bdo",
        name: "Black Desert",
        uninstall_name: "Black Desert",
        programs: &["BlackDesertLauncher.exe"],
        paths: &[r"%PROGRAMFILES(X86)%\Pearl Abyss\BlackDesert\BlackDesertLauncher.exe"],
    },
    Known {
        id: "albion",
        name: "Albion Online",
        uninstall_name: "Albion Online",
        programs: &["launcher\\Albion-Online.exe", "Albion-Online.exe"],
        paths: &[r"%PROGRAMFILES(X86)%\AlbionOnline\launcher\Albion-Online.exe"],
    },
    Known {
        id: "arc",
        name: "Arc (Perfect World)",
        uninstall_name: "Arc",
        programs: &["Arc.exe"],
        paths: &[r"%PROGRAMFILES(X86)%\Arc\Arc.exe"],
    },
    Known {
        id: "legacy",
        name: "Legacy Games Launcher",
        uninstall_name: "Legacy Games Launcher",
        programs: &["Legacy Games Launcher.exe"],
        paths: &[r"%LOCALAPPDATA%\Programs\Legacy Games Launcher\Legacy Games Launcher.exe"],
    },
    Known {
        id: "humble",
        name: "Humble App",
        uninstall_name: "Humble App",
        programs: &["Humble App.exe"],
        paths: &[r"%PROGRAMFILES%\Humble App\Humble App.exe"],
    },
];

/// `%VAR%` and `~` of a usual path, with `env` (none: not on this machine).
pub fn expand(path: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(rest) = path.strip_prefix("~/") {
        return Some(PathBuf::from(env("HOME")?).join(rest));
    }
    if let Some(rest) = path.strip_prefix('%') {
        let (var, tail) = rest.split_once('%')?;
        let base = env(var)?;
        return Some(PathBuf::from(format!("{base}{tail}")));
    }
    Some(PathBuf::from(path))
}

fn found(
    k: &Known,
    entries: &[UninstallEntry],
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    let from_list = entries
        .iter()
        .filter(|e| e.display_name.starts_with(k.uninstall_name))
        .filter_map(|e| e.install_location.as_deref())
        .flat_map(|dir| k.programs.iter().map(move |p| dir.join(p)))
        .find(|p| p.exists());
    from_list.or_else(|| {
        k.paths
            .iter()
            .filter_map(|p| expand(p, env))
            .find(|p| p.exists())
    })
}

pub fn standalone_launchers(
    entries: &[UninstallEntry],
    env: &dyn Fn(&str) -> Option<String>,
) -> Vec<PcGame> {
    KNOWN
        .iter()
        .filter_map(|k| {
            let program = found(k, entries, env)?;
            Some(PcGame {
                store: Store::Launcher,
                id: k.id.into(),
                name: k.name.into(),
                install_dir: program.parent().map(Path::to_path_buf),
                launch_uri: exec_uri(&program, &[]),
                install_uri: None,
                installed: true,
                playtime_s: None,
                last_played: None,
                images: Vec::new(),
                meta: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_exec_uri;

    #[test]
    fn found_by_the_uninstall_list_or_a_usual_path() {
        let tmp = tempfile::tempdir().unwrap();
        let jagex = tmp.path().join("Jagex");
        std::fs::create_dir(&jagex).unwrap();
        std::fs::write(jagex.join("JagexLauncher.exe"), "").unwrap();
        let entries = [UninstallEntry {
            display_name: "Jagex Launcher".into(),
            install_location: Some(jagex.clone()),
            uninstall_string: None,
        }];
        // A usual path: on Windows `<LOCALAPPDATA>\osu!\osu!.exe`; elsewhere the backslashes
        // stay in one file name under the temporary folder, which tests the same lookup.
        let local = tmp.path().join("L").to_string_lossy().into_owned();
        let env = move |v: &str| (v == "LOCALAPPDATA").then(|| local.clone());
        let osu = expand(r"%LOCALAPPDATA%\osu!\osu!.exe", &env).unwrap();
        std::fs::create_dir_all(osu.parent().unwrap()).unwrap();
        std::fs::write(&osu, "").unwrap();
        let games = standalone_launchers(&entries, &env);
        let ids: Vec<_> = games.iter().map(|g| g.key()).collect();
        assert_eq!(ids, ["launcher:jagex", "launcher:osu"]);
        assert_eq!(parse_exec_uri(&games[1].launch_uri).unwrap().program, osu);
        assert_eq!(
            parse_exec_uri(&games[0].launch_uri).unwrap().program,
            jagex.join("JagexLauncher.exe")
        );
    }

    #[test]
    fn expands_variables_and_home() {
        let env = |v: &str| match v {
            "PROGRAMFILES(X86)" => Some(r"C:\Program Files (x86)".to_string()),
            "HOME" => Some("/home/me".to_string()),
            _ => None,
        };
        assert_eq!(
            expand(r"%PROGRAMFILES(X86)%\Arc\Arc.exe", &env),
            Some(PathBuf::from(r"C:\Program Files (x86)\Arc\Arc.exe"))
        );
        assert_eq!(expand("~/x", &env), Some(PathBuf::from("/home/me/x")));
        assert_eq!(expand(r"%NOPE%\x", &env), None);
    }
}
