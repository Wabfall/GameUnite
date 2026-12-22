//! Games that belong to no store: copied into a games folder, installed by their own setup,
//! or taken from a site. GameUnite finds them by itself:
//! - Windows: the folders of `D:\Games`, `D:\Jeux`…, the shortcuts of the desktop and of the
//!   Start menu, and the list of installed programs;
//! - macOS: the applications filed under games;
//! - Linux: the menu entries of the Game category, and the programs of `~/Games`.
//!
//! A folder named for games says what its content is; elsewhere a game engine or a store's
//! library must be there. Emulators, launchers, setups and tools are never games.

use crate::{exec_uri, exec_uri_in, pe, shortcut, PcGame, Store};
use gu_core::title;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Windows,
    Mac,
    Linux,
}

impl Host {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }
}

/// Where to look.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Folders named for games: each folder in them may be one.
    pub games: Vec<PathBuf>,
    /// Folders holding a store's games: a game there needs a sign of being one.
    pub shared: Vec<PathBuf>,
    /// Installed programs: name and folder. Same rule.
    pub installs: Vec<(String, PathBuf)>,
    /// Folders of Windows shortcuts.
    pub shortcuts: Vec<PathBuf>,
    /// Folders of macOS applications.
    pub apps: Vec<PathBuf>,
    /// Folders of Linux menu entries.
    pub menus: Vec<PathBuf>,
}

/// What is already in the library, or is not a game.
pub struct Known<'a> {
    pub games: &'a [PcGame],
    /// ROM folders and the like, never looked into.
    pub skip: &'a [PathBuf],
    pub is_emulator: &'a dyn Fn(&Path) -> bool,
}

/// Names a folder of games has, in the languages of the interface.
const GAMES_NAMES: &[&str] = &[
    "game",
    "games",
    "pcgames",
    "mygames",
    "videogames",
    "installedgames",
    "goggames",
    "jeu",
    "jeux",
    "jeuxpc",
    "jeuxvideo",
    "jeuxvideos",
    "mesjeux",
    "juegos",
    "videojuegos",
    "spiele",
    "pcspiele",
    "giochi",
    "videogiochi",
    "jogos",
    "spellen",
    "gry",
    "oyunlar",
    "игры",
    "ігри",
    "ゲーム",
    "게임",
    "游戏",
    "遊戲",
];

/// Folders inside a games folder that only sort games.
const SHELVES: &[&str] = &[
    "pc",
    "windows",
    "win",
    "epic",
    "epicgames",
    "gog",
    "ubisoft",
    "ea",
    "origin",
    "itch",
    "itchio",
    "amazon",
    "indie",
    "indies",
    "indé",
    "inde",
    "repacks",
    "portable",
    "installed",
    "standalone",
];

/// Words that never name a game: setups, uninstallers, libraries to install.
const SETUP: &[&str] = &[
    "uninst",
    "uninstall",
    "uninstaller",
    "désinstaller",
    "desinstaller",
    "deinstallieren",
    "desinstalar",
    "disinstalla",
    "setup",
    "install",
    "installer",
    "redist",
    "redistributable",
    "redistributables",
    "commonredist",
    "prerequisites",
    "prereq",
    "dxsetup",
    "dxwebsetup",
    "directx",
    "dotnet",
    "dotnetfx",
    "oalinst",
    "physx",
    "subprocess",
    "beservice",
    "battleye",
    "easyanticheat",
    "anticheat",
    "touchup",
];

/// Words of what comes with a game, unless they are in its title (`Help Wanted`).
const SIDE: &[&str] = &[
    "crs",
    "report",
    "reporter",
    "handler",
    "helper",
    "service",
    "eac",
    "protected",
    "patch",
    "patcher",
    "update",
    "updater",
    "config",
    "configure",
    "configuration",
    "configurator",
    "settings",
    "benchmark",
    "editor",
    "sdk",
    "server",
    "tool",
    "tools",
    "cleanup",
    "diagnostics",
    "soundtrack",
    "ost",
    "artwork",
    "artbook",
    "manual",
    "manuel",
    "readme",
    "help",
    "support",
    "website",
    "docs",
    "licenses",
    "cracks",
    "temp",
    "backup",
];

/// Folders beside the games in a games folder.
const NOT_GAMES: &[&str] = &[
    "bios",
    "directxredist",
    "emulators",
    "emulateurs",
    "emulation",
    "launcher",
    "mods",
    "roms",
    "saves",
    "sauvegardes",
    "steam",
    "steamlibrary",
    "temp",
    "tools",
    "outils",
];

/// Programs of stores and launchers: their games are found by their own detection.
const LAUNCHERS: &[&str] = &[
    "steam",
    "steamservice",
    "epicgames",
    "epicgameslauncher",
    "galaxyclient",
    "goggalaxy",
    "ubisoftconnect",
    "upc",
    "uplay",
    "ealauncher",
    "eadesktop",
    "origin",
    "battlenet",
    "battlenetlauncher",
    "riotclientservices",
    "launcherpatcher",
    "ankamalauncher",
    "minecraft",
    "minecraftlauncher",
    "prismlauncher",
    "curseforge",
    "playnitedesktopapp",
    "playnitefullscreenapp",
    "heroic",
    "itch",
    "itchsetup",
    "lutris",
    "bottles",
    "amazongames",
    "hoyoplay",
    "wgc",
    "roblox",
    "robloxplayer",
    "robloxplayerbeta",
    "robloxstudio",
    "robloxstudiobeta",
    "legacygameslauncher",
    "humbleapp",
    "gameunite",
    "esde",
    "emulationstation",
    "launchbox",
    "bigbox",
    "retrobat",
    "pegasusfe",
    "moonlight",
    "sunshine",
    "sunshinesvc",
    "apollo",
    "parsecd",
    "geforcenow",
    "psremoteplay",
    "crossover",
    "whisky",
    "openemu",
    "heroicgameslauncher",
    "steamlink",
    "chiaki",
    "chiaking",
    "vodka",
    "vodkalauncher",
];

/// Libraries only games ship: an engine, or a store's for its games.
const ENGINES: &[&str] = &[
    "unityplayer.dll",
    "steam_api.dll",
    "steam_api64.dll",
    "eossdk-win32-shipping.dll",
    "eossdk-win64-shipping.dll",
    "galaxy.dll",
    "galaxy64.dll",
    "binkw32.dll",
    "bink2w32.dll",
    "bink2w64.dll",
    "rgss301.dll",
    "data.win",
];

/// Files a store leaves in the folder of its game: the game is that store's, shown or not.
const OWNED: &[&str] = &[
    ".egstore",
    "uplay_install.state",
    "uplay_install.manifest",
    ".build.info",
    "__installer",
    ".itch",
    "zaap.yml",
    // A console's package, which this machine cannot start by itself.
    "gameos.xvd",
];

/// A program this large is not a small tool.
const LARGE: u64 = 20 * 1024 * 1024;
/// Entries read in one game folder: its programs are near the top.
const MAX_ENTRIES: usize = 6000;
const MAX_DEPTH: usize = 5;

/// Letters and digits only, lower case, without accents.
fn key(name: &str) -> String {
    title::words(name).concat()
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn stem(p: &Path) -> String {
    p.file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn has_ext(p: &Path, wanted: &[&str]) -> bool {
    p.extension()
        .is_some_and(|e| wanted.iter().any(|w| e.eq_ignore_ascii_case(w)))
}

/// `UnityCrashHandler64` → `Unity Crash Handler 64`, `GTAVEnhanced` → `GTAV Enhanced`.
fn split_case(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (i, ch) in c.iter().enumerate() {
        let before = i.checked_sub(1).map(|p| c[p]);
        let new_word = before.is_some_and(|b| {
            (ch.is_uppercase()
                && (b.is_lowercase()
                    || (b.is_uppercase() && c.get(i + 1).is_some_and(|n| n.is_lowercase()))))
                || (ch.is_numeric() && b.is_lowercase())
        });
        if new_word {
            out.push(' ');
        }
        out.push(*ch);
    }
    out
}

/// A setup, an uninstaller, a crash reporter, an editor…, beside the game called `game`.
fn is_side(name: &str, game: &str) -> bool {
    let whole = key(name);
    if [
        "unins",
        "vcredist",
        "crashhandler",
        "crashpad",
        "crashreport",
        "crashsender",
        "crashupload",
        "crashdump",
    ]
    .iter()
    .any(|w| whole.contains(w))
    {
        return true;
    }
    let split = |n: &str| {
        title::words(&split_case(n))
            .into_iter()
            .chain(title::words(n))
    };
    let title: HashSet<String> = split(game).collect();
    split(name).any(|w| {
        let w = w.trim_end_matches(|c: char| c.is_ascii_digit());
        SETUP.contains(&w) || (SIDE.contains(&w) && !title.contains(w))
    })
}

fn is_launcher(program: &Path) -> bool {
    let k = key(&stem(program));
    LAUNCHERS.contains(&k.as_str())
}

pub fn is_games_name(name: &str) -> bool {
    GAMES_NAMES.contains(&key(name).as_str())
}

/// The folders of `parent` named for games.
pub fn games_dirs_in(parent: &Path) -> Vec<PathBuf> {
    dirs_in(parent)
        .into_iter()
        .filter(|d| is_games_name(&file_name(d)))
        .collect()
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    v.sort();
    v
}

fn dirs_in(dir: &Path) -> Vec<PathBuf> {
    entries(dir)
        .into_iter()
        .filter(|p| p.is_dir() && !file_name(p).starts_with(['.', '$']))
        .collect()
}

/// `a` is `b` or inside it, whatever the case and the separators.
fn within(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let p = p.to_string_lossy().replace('\\', "/").to_lowercase();
        format!("{}/", p.trim_end_matches('/'))
    };
    norm(a).starts_with(&norm(b))
}

/// The title a folder name carries: `Hollow.Knight.v1.5.78` → `Hollow Knight`,
/// `HogwartsLegacy` → `Hogwarts Legacy`.
fn folder_title(name: &str) -> String {
    let clean = title::clean(name);
    let text = if clean.contains(' ') || !clean.contains('.') {
        clean
    } else {
        clean.replace('.', " ")
    };
    let all: Vec<&str> = text.split_whitespace().collect();
    // A version and what follows it say nothing of the title, but a title starts with a word.
    let end = all
        .iter()
        .enumerate()
        .skip(1)
        .find(|(i, w)| {
            let w = w.to_lowercase();
            let version = w
                .strip_prefix('v')
                .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
            let build = w == "build"
                && all
                    .get(i + 1)
                    .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
            version || build || w == "repack" || w.starts_with("multi1")
        })
        .map_or(all.len(), |(i, _)| i);
    let text = all[..end].join(" ");
    let text = text.trim_matches([' ', '-', '_']);
    if text.contains(' ') {
        text.to_string()
    } else {
        split_case(text)
    }
}

/// `Sekiro™: Shadows Die Twice` → `Sekiro: Shadows Die Twice`.
fn plain(name: &str) -> String {
    name.replace(['™', '®', '©'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The name to show: what the program calls itself when it is the folder's name written
/// better (`The Last of Us™ Part I`, `Unleashed Recompiled` in `UnleashedRecomp`). A product
/// name can also be a code name or the engine's.
fn best_name(folder: &str, product: Option<&str>) -> String {
    let base = folder_title(folder);
    let Some(product) = product.map(plain).filter(|p| !p.is_empty()) else {
        return base;
    };
    let (b, p) = (key(&base), key(&product));
    let same = b == p && (product.contains(' ') || !base.contains(' '));
    let longer = b.len() >= 4 && p.len() > b.len() && p.starts_with(&b);
    if same || longer {
        product
    } else {
        base
    }
}

/// The program belongs to the folder: one name holds the other, or its initials.
fn alike(program: &str, folder: &str) -> bool {
    let (p, f) = (key(program), key(folder));
    let initials: String = title::words(&split_case(folder))
        .iter()
        .filter_map(|w| w.chars().next())
        .collect();
    (p.len() >= 4 && f.contains(&p))
        || (f.len() >= 3 && p.contains(&f))
        || (initials.len() >= 3 && p.starts_with(&initials))
}

struct Exe {
    path: PathBuf,
    depth: usize,
    size: u64,
}

#[derive(Default)]
struct Folder {
    programs: Vec<Exe>,
    /// Something only a game has.
    engine: bool,
    owned: bool,
    /// Files at the top, the programs aside.
    files: usize,
}

/// The programs of a game folder, the nearest first. Setups, tools and data are left out.
fn read_folder(dir: &Path, depth: usize, max: usize) -> Folder {
    let game = file_name(dir);
    let mut out = Folder::default();
    let mut seen = 0;
    let mut level = vec![dir.to_path_buf()];
    for d in 0..=depth {
        let mut next = Vec::new();
        for folder in std::mem::take(&mut level) {
            for p in entries(&folder) {
                seen += 1;
                if seen > max {
                    return out;
                }
                let name = file_name(&p);
                let low = name.to_lowercase();
                // The game may be one folder down (`Dofus/Dofus-dofus3`).
                if d <= 1 && OWNED.contains(&low.as_str()) {
                    out.owned = true;
                    return out;
                }
                if ENGINES.contains(&low.as_str())
                    || low.ends_with("-shipping.exe")
                    || (low.starts_with("goggame-") && low.ends_with(".info"))
                {
                    out.engine = true;
                }
                if has_ext(&p, &["exe"]) {
                    if is_side(&stem(&p), &game) {
                        continue;
                    }
                    if let Ok(m) = p.metadata() {
                        if m.is_file() {
                            out.programs.push(Exe {
                                path: p,
                                depth: d,
                                size: m.len(),
                            });
                        }
                    }
                } else if p.is_dir() {
                    let data = low.ends_with("_data") || low.starts_with(['.', '$']);
                    if d < depth && !data && !is_side(&name, &game) {
                        next.push(p);
                    }
                } else if d == 0 {
                    out.files += 1;
                }
            }
        }
        level = next;
    }
    out
}

struct Main {
    path: PathBuf,
    name: String,
    /// Its name is the folder's, or it is the program every game of an engine has.
    sure: bool,
    large: bool,
}

/// The program that starts the game of a folder.
fn main_program(folder: &Folder, name: &str, known: &Known) -> Option<Main> {
    let score = |e: &Exe| {
        let s = stem(&e.path);
        let words = title::words(&split_case(&s));
        let mut n = 0i64;
        if alike(&s, name) {
            n += 40;
        }
        let data = e.path.with_file_name(format!("{s}_Data"));
        if data.is_dir() {
            n += 60;
        }
        if words.iter().any(|w| w.contains("launcher")) {
            n -= 45;
        }
        if words.iter().any(|w| matches!(w.as_str(), "x86" | "32")) {
            n -= 5;
        }
        n - 8 * e.depth as i64 + (e.size / (2 * 1024 * 1024)).min(20) as i64
    };
    let mut list: Vec<(i64, &Exe)> = folder.programs.iter().map(|e| (score(e), e)).collect();
    list.sort_by(|(a, x), (b, y)| {
        b.cmp(a)
            .then_with(|| x.path.as_os_str().len().cmp(&y.path.as_os_str().len()))
            .then_with(|| x.path.cmp(&y.path))
    });
    list.iter()
        .take(12)
        .filter(|(_, e)| !(known.is_emulator)(&e.path) && !is_launcher(&e.path))
        .filter_map(|(n, e)| Some((*n, *e, pe::read(&e.path)?)))
        .filter(|(_, _, p)| p.window)
        .map(|(n, e, p)| {
            let named = p.product.as_deref().is_some_and(|x| {
                let (x, f) = (key(x), key(&folder_title(name)));
                x.len() >= 4 && f.len() >= 4 && (x.starts_with(&f) || f.starts_with(&x))
            });
            (n + if named { 40 } else { 0 }, named, e, p)
        })
        // The first of the best: `max_by_key` would give the last.
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
        .map(|(_, named, e, p)| {
            let s = stem(&e.path);
            Main {
                path: e.path.clone(),
                name: best_name(name, p.product.as_deref()),
                sure: named
                    || alike(&s, name)
                    || key(&s) == "game"
                    || e.path.with_file_name(format!("{s}_Data")).is_dir(),
                large: e.size >= LARGE,
            }
        })
}

struct Found {
    /// The folder that holds the whole game.
    dir: PathBuf,
    slug: String,
    name: String,
    uri: String,
}

fn slug(name: &str) -> String {
    title::words(name).join("-")
}

/// The game of a folder on Windows. `named`: the folder is in one named for games.
fn windows_game(dir: &Path, named: bool, known: &Known) -> Option<Found> {
    let folder = read_folder(dir, MAX_DEPTH, MAX_ENTRIES);
    if folder.owned || !(named || folder.engine) {
        return None;
    }
    let name = file_name(dir);
    let main = main_program(&folder, &name, known)?;
    (folder.engine || main.sure || main.large).then(|| Found {
        dir: dir.to_path_buf(),
        slug: slug(&name),
        name: main.name,
        uri: exec_uri(&main.path, &[]),
    })
}

/// A Linux game folder: `start.sh` (GOG), or the program of an engine (`Game.x86_64`).
fn linux_game(dir: &Path) -> Option<Found> {
    let program = |d: &Path| {
        let files = entries(d);
        files
            .iter()
            .find(|p| file_name(p) == "start.sh" && d.join("gameinfo").is_file())
            .or_else(|| files.iter().find(|p| has_ext(p, &["x86_64", "x86"])))
            .filter(|p| p.is_file())
            .cloned()
    };
    let path = program(dir).or_else(|| dirs_in(dir).iter().find_map(|d| program(d)))?;
    let name = file_name(dir);
    Some(Found {
        dir: dir.to_path_buf(),
        slug: slug(&name),
        name: folder_title(&name),
        uri: exec_uri(&path, &[]),
    })
}

fn folder_game(dir: &Path, named: bool, host: Host, known: &Known) -> Option<Found> {
    match host {
        Host::Windows => windows_game(dir, named, known),
        Host::Linux => linux_game(dir),
        Host::Mac => None,
    }
}

fn skipped(dir: &Path, known: &Known) -> bool {
    known.skip.iter().any(|s| within(dir, s))
}

/// The games of a games folder. A shelf (`GOG`, `Repacks`, or any folder that only holds
/// folders of games) is opened in turn.
fn games_in(dir: &Path, named: bool, depth: usize, host: Host, known: &Known) -> Vec<Found> {
    let mut out = Vec::new();
    for child in dirs_in(dir) {
        let name = file_name(&child);
        if skipped(&child, known) || NOT_GAMES.contains(&key(&name).as_str()) {
            continue;
        }
        let shelf = SHELVES.contains(&key(&name).as_str()) || is_games_name(&name);
        if depth > 0 && named {
            if shelf {
                out.extend(games_in(&child, named, depth - 1, host, known));
                continue;
            }
            let subs = dirs_in(&child);
            let top = read_folder(&child, 0, MAX_ENTRIES);
            if subs.len() > 1 && !top.owned && top.files == 0 && top.programs.is_empty() {
                let inside: Vec<Found> = subs
                    .iter()
                    .filter(|d| !skipped(d, known) && !is_side(&file_name(d), &name))
                    .filter(|d| !read_folder(d, 0, MAX_ENTRIES).programs.is_empty())
                    .filter(|d| !is_part(&file_name(d)))
                    .filter_map(|d| folder_game(d, named, host, known))
                    .collect();
                if inside.len() > 1 {
                    out.extend(inside);
                    continue;
                }
            }
        }
        out.extend(folder_game(&child, named, host, known));
    }
    out
}

/// Usual names of the parts of one game.
fn is_part(name: &str) -> bool {
    matches!(
        key(name).as_str(),
        "bin"
            | "bin32"
            | "bin64"
            | "binaries"
            | "x64"
            | "x86"
            | "win32"
            | "win64"
            | "engine"
            | "data"
            | "game"
            | "launcher"
            | "runtime"
            | "content"
    )
}

/// Shortcuts of a folder and of those in it; true: the shortcut is in a folder named for games.
fn shortcuts_in(dir: &Path, named: bool, depth: usize, out: &mut Vec<(PathBuf, bool)>) {
    for p in entries(dir) {
        if has_ext(&p, &["lnk"]) {
            out.push((p, named));
        } else if depth > 0 && p.is_dir() {
            let named = named || is_games_name(&file_name(&p));
            shortcuts_in(&p, named, depth - 1, out);
        }
    }
}

/// The folder of the game a program belongs to: the one just under a games folder, its
/// shelves aside; else the program's own.
fn game_dir(program: &Path, games: &[PathBuf]) -> (PathBuf, bool) {
    let own = program.parent().unwrap_or(program).to_path_buf();
    let Some(root) = games
        .iter()
        .filter(|g| within(&own, g) && !within(g, &own))
        .max_by_key(|g| g.as_os_str().len())
    else {
        return (own, false);
    };
    let mut chain: Vec<&Path> = own.ancestors().take_while(|a| !within(root, a)).collect();
    chain.reverse();
    let dir = chain
        .iter()
        .find(|d| {
            let n = file_name(d);
            !SHELVES.contains(&key(&n).as_str()) && !is_games_name(&n)
        })
        .or(chain.last())
        .map_or(own.clone(), |d| d.to_path_buf());
    (dir, true)
}

/// Shortcuts that start a game: they know the right program and its arguments, and carry the
/// name their setup or the user gave.
fn from_shortcuts(places: &Places, known: &Known) -> Vec<Found> {
    let mut files = Vec::new();
    for dir in &places.shortcuts {
        shortcuts_in(dir, false, 4, &mut files);
    }
    // One entry per game folder and name: the desktop and the Start menu often have both.
    let mut by_dir: Vec<(PathBuf, Vec<Found>)> = Vec::new();
    for (file, in_games) in files {
        let name = stem(&file);
        let Some(link) = shortcut::read(&file) else {
            continue;
        };
        let target = &link.target;
        if !has_ext(target, &["exe", "bat", "cmd"])
            || !target.is_file()
            || is_launcher(target)
            || (known.is_emulator)(target)
            || skipped(target, known)
        {
            continue;
        }
        let (dir, in_dir) = game_dir(target, &places.games);
        let title = file_name(&dir);
        if is_side(&name, &title) || is_side(&stem(target), &title) {
            continue;
        }
        let beside = read_folder(&dir, 0, MAX_ENTRIES);
        if beside.owned || !(in_dir || in_games || beside.engine) {
            continue;
        }
        let shown = {
            let n = plain(&name);
            let same = |p: &String| key(p) == key(&n);
            // A starter often has no name, or another one: the game beside it has its own.
            let own = pe::read(target).and_then(|p| p.product).map(|p| plain(&p));
            own.filter(same)
                .or_else(|| {
                    let folder = read_folder(&dir, MAX_DEPTH, MAX_ENTRIES);
                    let main = in_dir.then(|| main_program(&folder, &title, known))??;
                    Some(main.name).filter(same)
                })
                .unwrap_or(n)
        };
        let args = shortcut::split_args(&link.args);
        let folder = link.dir.filter(|d| d.is_dir());
        let found = Found {
            dir: dir.clone(),
            slug: slug(&name),
            name: shown,
            uri: match folder.filter(|d| Some(d.as_path()) != target.parent()) {
                Some(d) => exec_uri_in(target, &args, Some(&d)),
                None => exec_uri(target, &args),
            },
        };
        match by_dir.iter_mut().find(|(d, _)| crate::same_dir(d, &dir)) {
            Some((_, list)) => list.push(found),
            None => by_dir.push((dir, vec![found])),
        }
    }
    let mut out = Vec::new();
    for (dir, mut list) in by_dir {
        list.sort_by_key(|f| (key(&f.name).len(), f.name.clone()));
        let mut kept: Vec<Found> = Vec::new();
        for f in list {
            // `Game - DirectX 11` beside `Game` is the same game.
            if !kept.iter().any(|k| key(&f.name).starts_with(&key(&k.name))) {
                kept.push(f);
            }
        }
        // Alone, it is the folder's game: same identity with or without its shortcut.
        if let [only] = kept.as_mut_slice() {
            if places.games.iter().any(|g| within(&dir, g)) {
                only.slug = slug(&file_name(&dir));
            }
        }
        out.extend(kept);
    }
    out
}

/// `REDlauncher`, `Rockstar Games Launcher`: a store's or a publisher's own program.
fn names_launcher(name: &str) -> bool {
    let k = key(name);
    k.ends_with("launcher") || LAUNCHERS.contains(&k.as_str())
}

/// Installed programs with a sign of being a game.
fn from_installs(places: &Places, known: &Known) -> Vec<Found> {
    places
        .installs
        .iter()
        .filter(|(name, dir)| {
            !is_side(name, &file_name(dir)) && dir.is_dir() && !skipped(dir, known)
        })
        .filter_map(|(name, dir)| {
            if names_launcher(name) || names_launcher(&file_name(dir)) {
                return None;
            }
            let folder = read_folder(dir, 2, 600);
            if folder.owned || !folder.engine {
                return None;
            }
            let main = main_program(&folder, name, known)?;
            if names_launcher(&stem(&main.path)) {
                return None;
            }
            Some(Found {
                dir: dir.clone(),
                slug: slug(name),
                name: main.name,
                uri: exec_uri(&main.path, &[]),
            })
        })
        .collect()
}

/// macOS: applications filed under games, or built with an engine.
fn from_apps(places: &Places, known: &Known) -> Vec<Found> {
    let mut apps = Vec::new();
    for dir in &places.apps {
        for p in dirs_in(dir) {
            if has_ext(&p, &["app"]) {
                apps.push(p);
            } else if has_ext(&p, &["localized"]) {
                continue; // Web applications of a browser.
            } else {
                apps.extend(dirs_in(&p).into_iter().filter(|p| has_ext(p, &["app"])));
            }
        }
    }
    apps.into_iter()
        .filter(|app| {
            let name = stem(app);
            !is_side(&name, &name)
                && !is_launcher(Path::new(&format!("{}.app", key(&name))))
                && !(known.is_emulator)(app)
                && app
                    .parent()
                    .is_some_and(|d| !read_folder(d, 0, MAX_ENTRIES).owned)
                && is_mac_game(app)
        })
        .map(|app| {
            let name = stem(&app);
            Found {
                slug: slug(&name),
                name,
                uri: exec_uri(&app, &[]),
                dir: app,
            }
        })
        .collect()
}

fn is_mac_game(app: &Path) -> bool {
    let category = |plist: &Path| {
        plist::Value::from_file(plist).ok().and_then(|v| {
            v.as_dictionary()?
                .get("LSApplicationCategoryType")?
                .as_string()
                .map(|c| c.contains("game"))
        })
    };
    let contents = app.join("Contents");
    if category(&contents.join("Info.plist")) == Some(true) {
        return true;
    }
    // An iPhone or iPad game: the application is inside, with what the App Store says of it.
    let wrapper = app.join("Wrapper");
    if wrapper.is_dir() {
        let genre = plist::Value::from_file(wrapper.join("iTunesMetadata.plist"))
            .ok()
            .and_then(|v| v.as_dictionary()?.get("genreId")?.as_unsigned_integer());
        // 6014: Games; 7001 to 7019: its subcategories.
        return genre.is_some_and(|g| g == 6014 || (7001..=7019).contains(&g));
    }
    contents.join("Frameworks/UnityPlayer.dylib").exists()
        || contents.join("UE").is_dir()
        || contents.join("UE4").is_dir()
}

/// Linux: menu entries of the Game category. Those of a store open that store: its own
/// detection lists them.
fn from_menus(places: &Places, known: &Known) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let mut seen = HashSet::new();
    for dir in &places.menus {
        for file in entries(dir) {
            // The first folder wins, like in the menu.
            if !has_ext(&file, &["desktop"]) || !seen.insert(file_name(&file)) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            let main: HashMap<&str, &str> = text
                .lines()
                .skip_while(|l| l.trim() != "[Desktop Entry]")
                .skip(1)
                .take_while(|l| !l.starts_with('['))
                .filter_map(|l| l.split_once('='))
                .map(|(k, v)| (k.trim(), v.trim()))
                .collect();
            let get = |k: &str| main.get(k).copied().unwrap_or_default();
            let categories: Vec<&str> = get("Categories").split(';').collect();
            let args = desktop_args(get("Exec"));
            let Some(program) = args.first() else {
                continue;
            };
            // `flatpak run … org.Game`, `env VAR=1 game`: the last plain word names the program.
            let real = args
                .iter()
                .rev()
                .find(|a| !a.starts_with('-') && !a.contains('='))
                .unwrap_or(program);
            let name = get("Name");
            let named = |p: &str| {
                let last = p.rsplit(['/', '.']).next().unwrap_or(p);
                is_launcher(Path::new(p)) || is_launcher(Path::new(last))
            };
            if !categories.contains(&"Game")
                || categories
                    .iter()
                    .any(|c| matches!(*c, "Emulator" | "PackageManager" | "Settings"))
                || get("NoDisplay") == "true"
                || get("Hidden") == "true"
                || get("Terminal") == "true"
                || name.is_empty()
                || is_side(name, name)
                || args
                    .iter()
                    .any(|a| a.contains("://") || a.starts_with("lutris:"))
                || [program, real].iter().any(|p| named(p))
                || is_launcher(Path::new(&key(name)))
                || [program, real]
                    .iter()
                    .any(|p| (known.is_emulator)(Path::new(p)))
            {
                continue;
            }
            let dir = Some(get("Path"))
                .filter(|p| !p.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    let p = Path::new(program);
                    let system = ["/usr", "/bin", "/var", "/snap"];
                    (p.is_absolute() && !system.iter().any(|s| p.starts_with(s)))
                        .then(|| p.parent().map(Path::to_path_buf))
                        .flatten()
                });
            out.push(Found {
                slug: slug(&stem(&file)),
                name: name.to_string(),
                uri: exec_uri_in(Path::new(program), &args[1..], dir.as_deref()),
                dir: dir.unwrap_or_default(),
            });
        }
    }
    out
}

/// `Exec` of a menu entry: quotes, and no `%f`, `%U`… (nothing is opened with it).
fn desktop_args(exec: &str) -> Vec<String> {
    let bare = |a: &String| a.len() == 2 && a.starts_with('%') && a != "%%";
    shortcut::split_args(exec)
        .into_iter()
        .filter(|a| !bare(a) && a != "@@" && a != "@@u")
        .map(|a| a.replace("%%", "%"))
        .collect()
}

/// Every game of `places` that is not in the library yet, one entry each.
pub fn local_games(places: &Places, known: &Known, host: Host) -> Vec<PcGame> {
    // Shortcuts first: several may start games of one folder. What the next searches find in
    // a folder already taken is the same game.
    let mut found = match host {
        Host::Windows => from_shortcuts(places, known),
        Host::Linux => from_menus(places, known),
        Host::Mac => from_apps(places, known),
    };
    let named = found.len();
    if host != Host::Mac {
        for dir in &places.games {
            found.extend(games_in(dir, true, 2, host, known));
        }
    }
    if host == Host::Windows {
        for dir in &places.shared {
            found.extend(games_in(dir, false, 0, host, known));
        }
        found.extend(from_installs(places, known));
    }

    // A store's game: its folder, or its title when it is installed.
    let installed = || known.games.iter().filter(|g| g.installed);
    let roots = || places.games.iter().chain(&places.shared);
    let mut taken: Vec<PathBuf> = installed()
        .filter_map(|g| g.install_dir.clone())
        .filter(|d| !roots().any(|r| within(r, d)))
        .collect();
    let of_stores = taken.len();
    let mut titles: HashSet<String> = installed().map(|g| key(&g.name)).collect();
    let mut ids = HashSet::new();
    let mut out: Vec<PcGame> = Vec::new();
    for (i, f) in found.into_iter().enumerate() {
        // The top of a games folder or of a drive is no game's folder.
        let dir = Some(f.dir)
            .filter(|d| d.parent().is_some_and(|p| !p.as_os_str().is_empty()))
            .filter(|d| !roots().any(|r| within(r, d)));
        let folder = dir.as_deref().map(|d| key(&folder_title(&file_name(d))));
        let others = if i < named {
            &taken[..of_stores]
        } else {
            &taken[..]
        };
        let overlaps = dir
            .as_deref()
            .is_some_and(|f| others.iter().any(|d| within(f, d) || within(d, f)));
        let name = key(&f.name);
        if name.is_empty()
            || overlaps
            || titles.contains(&name)
            || (i >= named && folder.is_some_and(|f| titles.contains(&f)))
        {
            continue;
        }
        titles.insert(name);
        let mut id = f.slug.clone();
        let mut n = 2;
        while id.is_empty() || !ids.insert(id.clone()) {
            id = format!("{}-{n}", f.slug);
            n += 1;
        }
        taken.extend(dir.clone());
        out.push(PcGame {
            store: Store::Local,
            id,
            name: f.name,
            install_dir: dir,
            launch_uri: f.uri,
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        });
    }
    out
}

#[cfg(test)]
mod tests;
