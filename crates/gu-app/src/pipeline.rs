//! From ES-DE and PC stores to an import batch.

use crate::android_apps::{self, AppEntry};
use crate::misplaced::{self, DiscCache};
use crate::roots::{self, LibraryRoot, SystemDir};
use crate::settings::Settings;
use gu_core::{AppPaths, FsStorage, GameMeta, Loc, MediaKind, Storage, SystemInfo};
use gu_esde::collections::read_collections;
use gu_esde::detect::{default_candidates, detect, EsdeLocation};
use gu_esde::extras::{disc_sets, retain_games};
use gu_esde::find_rules::{parse_find_rules, FindRules};
use gu_esde::gamelist::{parse_gamelist, GamelistEntry};
use gu_esde::m3u::{is_m3u, m3u_discs};
use gu_esde::media::MediaIndex;
use gu_esde::scan::{scan_system, RomFile};
use gu_esde::settings::{parse_settings, EsdeSettings};
use gu_esde::systems::{parse_systems, SystemDef};
use gu_esde::{read_to_string, EsdeError};
use gu_library::{
    ImportBatch, ImportCollection, ImportGame, ImportReport, ImportSystem, Library, SeedUser,
    UnrecognisedEntry,
};
use gu_pcgames::PcGame;
use gu_systems::overrides::SystemOverride;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// System id of the store games (Steam, Epic, Ubisoft); not `pc`, which is ES-DE's DOS system.
pub const PC_SYSTEM: &str = "pcgames";

/// Everything read from ES-DE before scanning ROM folders.
pub struct Sources {
    pub location: Option<EsdeLocation>,
    pub esde_settings: EsdeSettings,
    pub rom_root: PathBuf,
    /// Where ROM folders are read: local files, or a SAF tree on Android.
    pub storage: Arc<dyn Storage>,
    /// The system folders resolved from `library.roots` (`rom_root` is their main root).
    pub dirs: Vec<SystemDir>,
    /// `(root_id, path, is_dir, guess)` of what the scan could not recognise.
    pub unrecognised: Vec<UnrecognisedEntry>,
    pub media_root: PathBuf,
    /// The launcher's definitions (catalog + ES-DE custom systems + user overrides).
    pub systems: Vec<SystemDef>,
    /// The merged catalog entries behind `systems` (names, kinds, aliases).
    pub catalog: Vec<gu_systems::System>,
    /// Which layer last touched each overridden or ES-DE system.
    pub system_sources: HashMap<String, gu_systems::Source>,
    pub rules: FindRules,
    /// Android: RetroArch cores the player said are installed.
    pub retroarch_cores: Vec<String>,
    pub warnings: Vec<String>,
}

impl Sources {
    pub fn espath(&self) -> Option<&Path> {
        self.location
            .as_ref()
            .and_then(|l| l.install_dir.as_deref())
    }
}

fn read_xml<T>(
    path: &Path,
    parse: fn(&str) -> Result<T, EsdeError>,
    warnings: &mut Vec<String>,
) -> Option<T> {
    if !path.is_file() {
        return None;
    }
    match read_to_string(path).and_then(|s| parse(&s)) {
        Ok(v) => Some(v),
        Err(e) => {
            warnings.push(format!("{}: {e}", path.display()));
            None
        }
    }
}

/// `%ESPATH%`, `%HOME%` and a leading `~`, as in ES-DE settings. Outside Windows a `\` is
/// read as a separator: such a value comes from a Windows setup (a shared ES-DE folder).
pub fn expand_path(raw: &str, espath: Option<&Path>, home: &Path) -> PathBuf {
    let mut s = if cfg!(windows) {
        raw.to_string()
    } else {
        raw.replace('\\', "/")
    };
    if let Some(e) = espath {
        s = s.replace("%ESPATH%", &e.to_string_lossy());
    }
    s = s.replace("%HOME%", &home.to_string_lossy());
    if let Some(rest) = s.strip_prefix('~') {
        return home.join(rest.trim_start_matches(['/', '\\']));
    }
    PathBuf::from(s)
}

pub fn system_dir(def: &SystemDef, rom_root: &Path) -> PathBuf {
    PathBuf::from(def.path.replace("%ROMPATH%", &rom_root.to_string_lossy()))
}

/// The library row of a system: names, manufacturer and year come from the merged catalog.
fn catalog_system_info(
    src: &Sources,
    def: &SystemDef,
    rom_dir: PathBuf,
    sort_order: i64,
) -> SystemInfo {
    let cat = src.catalog.iter().find(|s| s.id == def.name);
    SystemInfo {
        id: def.name.clone(),
        name: cat
            .map(|s| s.name.clone())
            .unwrap_or_else(|| def.full_name.clone()),
        full_name: def.full_name.clone(),
        manufacturer: cat.and_then(|s| s.manufacturer.clone()),
        year: cat.and_then(|s| s.year),
        rom_dir,
        extensions: def.extensions.clone(),
        platform_ids: def.platforms.clone(),
        sort_order,
        hidden: false,
    }
}

/// Adds `more` rules to `base`; `front` makes them tried before the existing ones.
fn layer_rules(base: &mut FindRules, more: FindRules, front: bool) {
    for (name, rules) in more.emulators {
        match base.emulators.get_mut(&name) {
            Some(existing) if front => {
                let mut merged = rules;
                merged.append(existing);
                *existing = merged;
            }
            Some(existing) => existing.extend(rules),
            None => {
                base.emulators.insert(name, rules);
            }
        }
    }
    for (name, rules) in more.cores {
        match base.cores.get_mut(&name) {
            Some(existing) if front => {
                let mut merged = rules;
                merged.append(existing);
                *existing = merged;
            }
            Some(existing) => existing.extend(rules),
            None => {
                base.cores.insert(name, rules);
            }
        }
    }
}

pub fn load_sources(settings: &Settings, home: &Path, systems_dir: &Path) -> Sources {
    load_sources_with(settings, home, systems_dir, Arc::new(FsStorage))
}

/// Same, reading ROM folders through `storage` (the SAF bridge on Android).
pub fn load_sources_with(
    settings: &Settings,
    home: &Path,
    systems_dir: &Path,
    storage: Arc<dyn Storage>,
) -> Sources {
    let (mut data_c, mut inst_c) = default_candidates(home);
    if let Some(d) = &settings.esde_data_dir {
        data_c.insert(0, d.clone());
    }
    if let Some(d) = &settings.esde_install_dir {
        inst_c.insert(0, d.clone());
    }
    let location = detect(&data_c, &inst_c);
    let mut warnings = Vec::new();
    let espath = location.as_ref().and_then(|l| l.install_dir.clone());
    let data_dir = location.as_ref().map(|l| l.data_dir.clone());

    let esde_settings = data_dir
        .as_ref()
        .and_then(|d| {
            read_xml(
                &d.join("settings/es_settings.xml"),
                parse_settings,
                &mut warnings,
            )
        })
        .unwrap_or_default();
    let expand = |dir: &str| expand_path(dir, espath.as_deref(), home);
    let rom_root = settings
        .rom_dir
        .clone()
        .or_else(|| esde_settings.rom_directory.as_deref().map(expand))
        .unwrap_or_else(|| gu_core::paths::default_rom_root(gu_core::platform::current(), home));
    let media_root = esde_settings
        .media_directory
        .as_deref()
        .map(expand)
        .or_else(|| data_dir.as_ref().map(|d| d.join("downloaded_media")))
        .unwrap_or_else(|| home.join("ES-DE/downloaded_media"));

    let platform = gu_core::platform::current();
    let (catalog, system_sources) = merged_systems(data_dir.as_deref(), systems_dir, &mut warnings);
    // A system without a command for this platform is not offered (hidden, not removed:
    // another platform may launch it, and user overrides can add a command later).
    let systems = catalog
        .iter()
        .filter(|s| s.id == PC_SYSTEM || !s.commands_for(platform).is_empty())
        .map(|s| gu_systems::convert::to_def(s, platform))
        .collect();

    let roots = roots::effective_roots(settings, &rom_root);
    let merged = gu_systems::Catalog {
        catalog_version: gu_systems::catalog().catalog_version,
        systems: catalog.clone(),
    };
    let resolved = roots::resolve(
        storage.as_ref(),
        &roots,
        &merged,
        &settings.library.folder_systems,
    );
    log_roots(&roots, &resolved);
    let unrecognised = unrecognised_in(&roots, &resolved, &settings.library.ignored);
    let dirs = resolved.dirs;

    let bundled = location.as_ref().and_then(EsdeLocation::systems_dir);
    let rules = find_rules(bundled.as_deref(), data_dir.as_deref(), &mut warnings);

    // Only the default folder when it is the one read: once the player picked folders, a
    // missing default (always the case on Android) says nothing.
    if settings.library.roots.is_empty() && !rom_root.is_dir() {
        warnings.push(format!("ROM folder not found: {}", rom_root.display()));
    }

    Sources {
        location,
        esde_settings,
        rom_root,
        storage,
        dirs,
        unrecognised,
        media_root,
        systems,
        catalog,
        system_sources,
        rules,
        retroarch_cores: settings.emulators.retroarch_cores.clone(),
        warnings,
    }
}

/// The catalogue under ES-DE's custom systems, themselves under the player's own files.
fn merged_systems(
    esde_data: Option<&Path>,
    systems_dir: &Path,
    warnings: &mut Vec<String>,
) -> (Vec<gu_systems::System>, HashMap<String, gu_systems::Source>) {
    let platform = gu_core::platform::current();
    let custom: Vec<SystemOverride> = esde_data
        .and_then(|d| {
            let file = d.join("custom_systems/es_systems.xml");
            read_xml(&file, parse_systems, warnings)
        })
        .unwrap_or_default()
        .iter()
        .map(|d| SystemOverride::from_esde(d, platform))
        .collect();
    let (user, more) = gu_systems::overrides::load_dir(systems_dir);
    warnings.extend(more);
    gu_systems::overrides::merge(
        gu_systems::catalog().systems.clone(),
        &[
            (gu_systems::Source::Esde, custom),
            (gu_systems::Source::Override, user),
        ],
    )
}

/// What the roots gave, for the log (Android release builds can only be read through it).
fn log_roots(roots: &[LibraryRoot], resolved: &roots::Resolved) {
    let folders: Vec<String> = roots
        .iter()
        .map(|r| {
            let saf = if r.tree.is_some() { " [SAF]" } else { "" };
            format!("{}{saf}", r.path.display())
        })
        .collect();
    let systems: std::collections::BTreeSet<&str> =
        resolved.dirs.iter().map(|d| d.system.as_str()).collect();
    let systems: Vec<&str> = systems.into_iter().collect();
    tracing::info!(
        "roots: {} ({}), {} system folders ({}), {} unknown folders, {} unrecognised files",
        roots.len(),
        folders.join(", "),
        resolved.dirs.len(),
        systems.join(" "),
        resolved.unknown_folders.len(),
        resolved.unrecognised.len(),
    );
}

/// What the scan could not recognise, without what the player ignores.
fn unrecognised_in(
    roots: &[LibraryRoot],
    resolved: &roots::Resolved,
    ignored: &[String],
) -> Vec<UnrecognisedEntry> {
    let folders = resolved.unknown_folders.iter().map(|p| (p, true));
    let files = resolved.unrecognised.iter().map(|p| (p, false));
    folders
        .chain(files)
        .filter(|(path, _)| {
            let text = path.to_string_lossy();
            !ignored.iter().any(|i| *i == text)
        })
        .filter_map(|(path, is_dir)| {
            let root = roots.iter().rev().find(|r| path.starts_with(&r.path))?;
            Some((root.id.clone(), path.clone(), is_dir, None))
        })
        .collect()
}

/// Where the emulators are looked for: GameUnite's rules, then ES-DE's, then the player's.
fn find_rules(
    bundled: Option<&Path>,
    esde_data: Option<&Path>,
    warnings: &mut Vec<String>,
) -> FindRules {
    let platform = gu_core::platform::current();
    let mut rules = parse_find_rules(gu_systems::find_rules_xml(platform)).unwrap_or_default();
    let esde = bundled.map(|d| d.join("es_find_rules.xml"));
    let custom = esde_data.map(|d| d.join("custom_systems/es_find_rules.xml"));
    for (file, first) in [(esde, false), (custom, true)] {
        if let Some(more) = file.and_then(|f| read_xml(&f, parse_find_rules, warnings)) {
            layer_rules(&mut rules, more, first);
        }
    }
    rules
}

/// File name without its extension; a folder game keeps its full name unless its
/// extension is one of the system's (`Demon's Souls.ps3` → `Demon's Souls`,
/// `Super Mario Bros. U` stays whole).
fn default_name(rel_path: &str, is_dir: bool, extensions: &[String]) -> String {
    let file = rel_path.rsplit('/').next().unwrap_or(rel_path);
    if is_dir {
        let ext = file.rfind('.').map(|i| file[i..].to_lowercase());
        if !ext.is_some_and(|e| extensions.contains(&e)) {
            return file.to_string();
        }
    }
    let stem = Path::new(rel_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel_path.to_string());
    gu_core::title::clean(&stem)
}

/// Copies of one title without a name of their own stay apart in the lists: the first tag that
/// tells them apart is shown, `God of War II (USA)` and `God of War II (Europe)`, else the file
/// type. Names from a gamelist are never changed.
fn tell_copies_apart(games: &mut [ImportGame], unnamed: &HashSet<String>) {
    let mut by_name: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, g) in games.iter().enumerate() {
        by_name.entry(name_key(&g.meta.name)).or_default().push(i);
    }
    for copies in by_name.into_values().filter(|c| c.len() > 1) {
        let mut used: HashSet<String> = HashSet::new();
        for i in copies {
            if !unnamed.contains(&games[i].path) {
                continue;
            }
            let path = games[i].path.clone();
            let ext = path.rsplit('.').next().unwrap_or("").to_uppercase();
            let label = gu_core::title::tags(gu_core::title::stem(&path))
                .into_iter()
                .filter(|t| !t.is_empty())
                .map(str::to_string)
                .chain([ext])
                .find(|t| !used.contains(t));
            if let Some(label) = label {
                games[i].meta.name = format!("{} ({label})", games[i].meta.name);
                used.insert(label);
            }
        }
    }
}

/// Media of a game from several indexes, the first index winning for each kind.
fn merged_media(
    indexes: &[&MediaIndex],
    rel_path: &str,
    is_dir: bool,
) -> Vec<(MediaKind, PathBuf)> {
    let mut out: Vec<(MediaKind, PathBuf)> = Vec::new();
    for idx in indexes {
        for (k, p) in idx.lookup(rel_path, is_dir) {
            if !out.iter().any(|(x, _)| *x == k) {
                out.push((k, p));
            }
        }
    }
    out
}

fn esde_game(
    rom: &RomFile,
    entry: Option<&GamelistEntry>,
    media: &[&MediaIndex],
    extensions: &[String],
) -> ImportGame {
    let mut g = ImportGame::new(
        &rom.rel_path,
        default_name(&rom.rel_path, rom.is_dir, extensions),
        "esde",
    );
    g.is_dir = rom.is_dir;
    g.media = merged_media(media, &rom.rel_path, rom.is_dir);
    if let Some(e) = entry {
        g.meta = GameMeta {
            name: e.name.clone().unwrap_or(g.meta.name),
            description: e.description.clone(),
            release_date: e.release_date.clone(),
            developer: e.developer.clone(),
            publisher: e.publisher.clone(),
            genre: e.genre.clone(),
            players_min: e.players.map(|p| p.0),
            players_max: e.players.map(|p| p.1),
            rating: e.rating,
            kid_friendly: e.kidgame,
            hidden: e.hidden,
        };
        g.alt_emulator = e.altemulator.clone();
        g.folderlink = e.folderlink.clone();
        g.seed_user = Some(SeedUser {
            favorite: e.favorite,
            play_count: e.playcount,
            playtime_s: e.playtime_s,
            last_played: e.lastplayed,
        });
    }
    // Metadata sites only know the game a ROM hack is made from.
    if let Some(own) = gu_core::title::hack_name(gu_core::title::stem(&rom.rel_path), &g.meta.name)
    {
        g.meta.name = own;
    }
    g
}

fn pc_system(games: &[PcGame], order: usize, gu_media: &MediaIndex) -> ImportSystem {
    ImportSystem {
        info: SystemInfo {
            id: PC_SYSTEM.into(),
            name: "PC".into(),
            full_name: "PC (Windows)".into(),
            manufacturer: Some("PC".into()),
            year: None,
            rom_dir: PathBuf::new(),
            extensions: Vec::new(),
            platform_ids: vec!["pc".into()],
            sort_order: order as i64,
            hidden: false,
        },
        alt_emulator: None,
        games: games
            .iter()
            .map(|p| {
                let mut g = ImportGame::new(p.key(), p.name.clone(), p.store.prefix());
                if let Some(m) = &p.meta {
                    g.meta.description = m.description.clone();
                    g.meta.release_date = m.release_date.clone();
                    g.meta.developer = m.developer.clone();
                    g.meta.publisher = m.publisher.clone();
                    g.meta.genre = m.genre.clone();
                    g.meta.players_min = m.players_min;
                    g.meta.players_max = m.players_max;
                    g.meta.rating = m.rating;
                }
                g.launch_uri = Some(p.launch_uri.clone());
                g.install_dir = p.install_dir.clone();
                g.installed = p.installed;
                g.install_uri = p.install_uri.clone();
                if p.playtime_s.is_some() || p.last_played.is_some() {
                    g.seed_user = Some(SeedUser {
                        playtime_s: p.playtime_s.unwrap_or(0),
                        last_played: p.last_played,
                        ..SeedUser::default()
                    });
                }
                g.media = merged_media(&[gu_media], &p.key().replace(':', "_"), true);
                for (k, path) in &p.images {
                    if !g.media.iter().any(|(x, _)| x == k) {
                        g.media.push((*k, path.clone()));
                    }
                }
                g
            })
            .collect(),
    }
}

/// ES-DE system that lists PC games through `.bat` shortcuts.
pub const ESDE_WINDOWS_SYSTEM: &str = "windows";

/// Letters and digits only, lower case: `Assassin's Creed® Odyssey` → `assassinscreedodyssey`.
pub fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `steam://rungameid/<digits>` in a small text file.
fn steam_appid_in(file: &Path) -> Option<String> {
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    let text = String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned();
    let start = text.find("steam://rungameid/")? + "steam://rungameid/".len();
    let digits: String = text[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}

/// An ES-DE `windows` entry that launches a store game GameUnite already lists. The same name
/// only counts for a store game that is installed: a shortcut to a game moved out of its store
/// must not give way to an entry that can only offer to install it again.
pub fn is_store_duplicate(file: &Path, name: &str, pc: &[PcGame]) -> bool {
    if let Some(appid) = steam_appid_in(file) {
        if pc
            .iter()
            .any(|g| g.store == gu_pcgames::Store::Steam && g.id == appid)
        {
            return true;
        }
    }
    let key = name_key(name);
    !key.is_empty()
        && pc
            .iter()
            .any(|g| g.installed && g.store != gu_pcgames::Store::Local && name_key(&g.name) == key)
}

/// What a shortcut or a script of the `windows` folder says it starts, lower case.
fn started_by(file: &Path) -> Option<String> {
    let text = match gu_pcgames::shortcut::read(file) {
        Some(link) => link.target.to_string_lossy().into_owned(),
        None => {
            let meta = std::fs::metadata(file).ok()?;
            if !meta.is_file() || meta.len() > 64 * 1024 {
                return None;
            }
            String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned()
        }
    };
    Some(text.replace('/', "\\").to_lowercase())
}

/// The text names this folder, or something in it: `D:\Games\A` but not `D:\Games\A 2`.
fn names_folder(text: &str, dir: &Path) -> bool {
    let dir = dir.to_string_lossy().replace('/', "\\").to_lowercase();
    let dir = dir.trim_end_matches('\\');
    !dir.is_empty()
        && text.match_indices(dir).any(|(at, _)| {
            text[at + dir.len()..]
                .chars()
                .next()
                .is_none_or(|c| matches!(c, '\\' | '"' | '\'' | '\r' | '\n'))
        })
}

fn read_prefix(storage: &dyn Storage, loc: &Loc, max: usize) -> Option<Vec<u8>> {
    match loc.as_path() {
        Some(path) => {
            use std::io::Read;
            let mut buf = Vec::new();
            std::fs::File::open(path)
                .ok()?
                .take(max as u64)
                .read_to_end(&mut buf)
                .ok()?;
            Some(buf)
        }
        None => storage.read_head(loc, max),
    }
}

/// A local path when there is one (desktop), else the readable SAF path.
fn loc_path(storage: &dyn Storage, loc: &Loc) -> PathBuf {
    storage
        .file_path(loc)
        .unwrap_or_else(|| PathBuf::from(storage.display_path(loc)))
}

pub fn build_batch(
    src: &Sources,
    pc_games: &[PcGame],
    hide_store_duplicates: bool,
    gu_media_root: &Path,
) -> (ImportBatch, Vec<String>) {
    let mut discs = DiscCache::default();
    build_batch_with_android(
        src,
        pc_games,
        &[],
        hide_store_duplicates,
        gu_media_root,
        &mut discs,
    )
}

/// The games found in one system's folders.
struct Scanned {
    system: ImportSystem,
    /// Games named after their file (no gamelist name).
    unnamed: HashSet<String>,
}

/// The system a disc of `family` is listed in: the one the player has a folder for, else the
/// first this device can start.
fn home_of<'s>(src: &'s Sources, family: &[&str]) -> Option<&'s SystemDef> {
    let known = |id: &&&str| src.systems.iter().find(|s| s.name == **id);
    family
        .iter()
        .find(|id| src.dirs.iter().any(|d| d.system == **id) && known(id).is_some())
        .or_else(|| family.iter().find(|id| known(id).is_some()))
        .and_then(|id| known(&id))
}

/// Lists each misplaced game under its own console. One whose path is already taken there stays
/// where its file is: two games never become one.
fn rehome(src: &Sources, scanned: &mut Vec<Scanned>, moved: Vec<(&SystemDef, ImportGame, bool)>) {
    for (def, mut game, unnamed) in moved {
        let at = scanned.iter().position(|s| s.system.info.id == def.name);
        let taken = at.is_some_and(|i| {
            let there = &scanned[i].system.games;
            there
                .iter()
                .any(|g| g.path.eq_ignore_ascii_case(&game.path))
        });
        let to = if taken {
            let folder = game.kept_in.take();
            scanned
                .iter()
                .position(|s| Some(&s.system.info.id) == folder.as_ref())
        } else if at.is_some() {
            at
        } else {
            let order = src.systems.iter().position(|s| s.name == def.name);
            let order = order.unwrap_or(src.systems.len());
            let dir = system_dir(def, &src.rom_root);
            scanned.push(Scanned {
                system: ImportSystem {
                    info: catalog_system_info(src, def, dir, order as i64),
                    alt_emulator: None,
                    games: Vec::new(),
                },
                unnamed: HashSet::new(),
            });
            Some(scanned.len() - 1)
        };
        let Some(to) = to else {
            continue;
        };
        if unnamed {
            scanned[to].unnamed.insert(game.path.clone());
        }
        scanned[to].system.games.push(game);
    }
    scanned.sort_by_key(|s| s.system.info.sort_order);
}

/// [`build_batch`] plus the installed Android apps (already selected): appended to the
/// `androidgames` system when the ROM scan built one (`.app` files), else a system of their own.
pub fn build_batch_with_android(
    src: &Sources,
    pc_games: &[PcGame],
    android: &[AppEntry],
    hide_store_duplicates: bool,
    gu_media_root: &Path,
    discs_read: &mut DiscCache,
) -> (ImportBatch, Vec<String>) {
    let mut scan = Scan {
        src,
        pc_games,
        hide_store_duplicates,
        gu_media_root,
        any_local: pc_games.iter().any(|g| g.store == gu_pcgames::Store::Local),
        moved: Vec::new(),
        starters: Vec::new(),
        warnings: Vec::new(),
    };
    let mut scanned: Vec<Scanned> = Vec::new();
    for (order, def) in src.systems.iter().enumerate() {
        if def.name == PC_SYSTEM {
            scan.warnings.push(format!(
                "ES-DE system {PC_SYSTEM} skipped: the id is reserved for PC store games"
            ));
            continue;
        }
        scanned.extend(scan.system(order, def, discs_read));
    }
    let Scan {
        moved,
        starters,
        mut warnings,
        ..
    } = scan;
    rehome(src, &mut scanned, moved);
    let mut systems: Vec<ImportSystem> = scanned
        .into_iter()
        .map(|mut s| {
            tell_copies_apart(&mut s.system.games, &s.unnamed);
            s.system
        })
        .filter(|s| !s.games.is_empty())
        .collect();
    if !android.is_empty() {
        add_android_apps(&mut systems, android);
    }
    let pc_games = pc_games_to_list(&systems, pc_games, &starters, hide_store_duplicates);
    if !pc_games.is_empty() {
        systems.push(pc_system(
            &pc_games,
            src.systems.len(),
            &MediaIndex::build(gu_media_root, PC_SYSTEM),
        ));
    }
    let collections = esde_collections(src, &mut warnings);
    (
        ImportBatch {
            systems,
            collections,
        },
        warnings,
    )
}

/// The ROM folders being read, console after console, and what is only known at the end.
struct Scan<'a> {
    src: &'a Sources,
    pc_games: &'a [PcGame],
    hide_store_duplicates: bool,
    gu_media_root: &'a Path,
    any_local: bool,
    /// Games that belong to another console than their folder's; true: without a name of its own.
    moved: Vec<(&'a SystemDef, ImportGame, bool)>,
    /// What the `windows` shortcuts start: the same game may have another title there.
    starters: Vec<String>,
    warnings: Vec<String>,
}

impl<'a> Scan<'a> {
    /// The games of one console; `None` without a folder for it.
    fn system(
        &mut self,
        order: usize,
        def: &'a SystemDef,
        discs_read: &mut DiscCache,
    ) -> Option<Scanned> {
        let src = self.src;
        let dirs: Vec<&SystemDir> = src.dirs.iter().filter(|d| d.system == def.name).collect();
        if dirs.is_empty() {
            return None;
        }
        let gamelist = src
            .location
            .as_ref()
            .and_then(|l| {
                read_xml(
                    &l.data_dir
                        .join("gamelists")
                        .join(&def.name)
                        .join("gamelist.xml"),
                    parse_gamelist,
                    &mut self.warnings,
                )
            })
            .unwrap_or_default();
        let skip: HashSet<String> = gamelist
            .entries
            .iter()
            .filter(|e| e.is_folder && e.hidden)
            .map(|e| e.path.to_lowercase())
            .collect();
        // Folder games without a system extension (Wii U `code/*.rpx`, Xbox 360 GOD):
        // ES-DE keeps them as <folder> entries with a <folderlink>.
        let folder_games: HashSet<String> = gamelist
            .entries
            .iter()
            .filter(|e| e.is_folder && !e.hidden && e.folderlink.is_some())
            .map(|e| e.path.to_lowercase())
            .collect();
        let by_path: HashMap<String, &GamelistEntry> = gamelist
            .entries
            .iter()
            .filter(|e| !e.is_folder || e.folderlink.is_some())
            .map(|e| (e.path.to_lowercase(), e))
            .collect();
        let shelf = Shelf {
            def,
            skip,
            folder_games,
            by_path,
            media: MediaIndex::build(&src.media_root, &def.name),
            gu_media: MediaIndex::build(self.gu_media_root, &def.name),
        };
        let mut games: Vec<ImportGame> = Vec::new();
        let mut unnamed: HashSet<String> = HashSet::new();
        for d in &dirs {
            for (g, no_name) in self.folder(&shelf, d, discs_read) {
                if no_name {
                    unnamed.insert(g.path.clone());
                }
                games.push(g);
            }
        }
        Some(Scanned {
            system: ImportSystem {
                info: catalog_system_info(
                    src,
                    def,
                    PathBuf::from(src.storage.display_path(&dirs[0].dir)),
                    order as i64,
                ),
                alt_emulator: gamelist.alternative_emulator.clone(),
                games,
            },
            unnamed,
        })
    }

    /// The games of one folder of a console, and whether they lack a name of their own. Those of
    /// another console go to `moved`.
    fn folder(
        &mut self,
        shelf: &Shelf<'_>,
        d: &SystemDir,
        discs_read: &mut DiscCache,
    ) -> Vec<(ImportGame, bool)> {
        let (src, def) = (self.src, shelf.def);
        let windows = def.name == ESDE_WINDOWS_SYSTEM;
        let dedupe = self.hide_store_duplicates && windows && !self.pc_games.is_empty();
        let roms = listed_games(src, def, d, &shelf.skip, &shelf.folder_games);
        // Discs without a playlist: the first one is the game.
        let sets = disc_sets(&roms);
        let later: HashSet<&String> = sets.values().flat_map(|s| &s[1..]).collect();
        let storage = src.storage.as_ref();
        // Loose files and mixed folders were already told apart by their content.
        let elsewhere = match d.only {
            None => misplaced::find(storage, discs_read, &def.name, &d.dir, &roms),
            Some(_) => HashMap::new(),
        };
        let mut games = Vec::new();
        for rom in roms.iter().filter(|r| !later.contains(&r.rel_path)) {
            let entry = shelf.by_path.get(&rom.rel_path.to_lowercase()).copied();
            let media = [&shelf.gu_media, &shelf.media];
            let mut g = esde_game(rom, entry, &media, &def.extensions);
            if windows && (dedupe || self.any_local) {
                let file = loc_path(storage, &d.dir.join(&g.path));
                if dedupe && is_store_duplicate(&file, &g.meta.name, self.pc_games) {
                    continue;
                }
                if self.any_local {
                    self.starters.extend(started_by(&file));
                }
            }
            if sets.contains_key(&rom.rel_path) {
                g.meta.name = gu_core::title::without_disc(&g.meta.name);
            }
            let no_name = entry.is_none_or(|e| e.name.is_none());
            g.root_id = d.root_id.clone();
            let home = elsewhere.get(&rom.rel_path);
            match home.and_then(|family| home_of(src, family)) {
                Some(home) => {
                    self.send_home(&mut g, home, def, rom);
                    self.moved.push((home, g, no_name));
                }
                None => games.push((g, no_name)),
            }
        }
        games
    }

    /// A game kept in the folder of `def` that belongs to the console `home`.
    fn send_home(&self, g: &mut ImportGame, home: &SystemDef, def: &SystemDef, rom: &RomFile) {
        g.kept_in = Some(def.name.clone());
        // Media fetched since then are in the right console's folder.
        let own = [self.gu_media_root, self.src.media_root.as_path()]
            .map(|root| MediaIndex::build(root, &home.name));
        let own = merged_media(&[&own[0], &own[1]], &rom.rel_path, rom.is_dir);
        g.media.retain(|(k, _)| !own.iter().any(|(o, _)| o == k));
        g.media.extend(own);
        // An emulator of the other console cannot start it.
        let known = |l: &String| home.commands.iter().any(|c| c.label.as_ref() == Some(l));
        g.alt_emulator = g.alt_emulator.take().filter(known);
    }
}

/// What is known of a console's games besides their files.
struct Shelf<'a> {
    def: &'a SystemDef,
    /// Folders its gamelist hides, and those that are a game.
    skip: HashSet<String>,
    folder_games: HashSet<String>,
    by_path: HashMap<String, &'a GamelistEntry>,
    media: MediaIndex,
    gu_media: MediaIndex,
}

/// The files of a console's folder that are games: neither what its gamelist hides nor the discs
/// of a playlist.
fn listed_games(
    src: &Sources,
    def: &SystemDef,
    d: &SystemDir,
    skip: &HashSet<String>,
    folder_games: &HashSet<String>,
) -> Vec<RomFile> {
    let mut roms = scan_system(
        src.storage.as_ref(),
        &d.dir,
        &def.extensions,
        skip,
        folder_games,
    );
    if let Some(only) = &d.only {
        let only: HashSet<&str> = only.iter().map(String::as_str).collect();
        roms.retain(|r| only.contains(r.rel_path.as_str()));
    }
    retain_games(src.storage.as_ref(), &d.dir, &def.name, &mut roms);
    // The `.m3u` is the game: the discs it lists are not (spec §6.1).
    let discs: HashSet<String> = roms
        .iter()
        .filter(|r| !r.is_dir && is_m3u(&r.rel_path))
        .filter_map(|r| {
            read_prefix(src.storage.as_ref(), &d.dir.join(&r.rel_path), 1024 * 1024).map(|b| (r, b))
        })
        .flat_map(|(r, b)| m3u_discs(&String::from_utf8_lossy(&b), &r.rel_path))
        .map(|p| p.to_lowercase())
        .collect();
    roms.retain(|r| !discs.contains(&r.rel_path.to_lowercase()));
    roms
}

/// The installed Android apps join the console the ROM scan built, else have one of their own.
fn add_android_apps(systems: &mut Vec<ImportSystem>, android: &[AppEntry]) {
    match systems
        .iter_mut()
        .find(|s| s.info.id == android_apps::SYSTEM)
    {
        Some(sys) => {
            let known: HashSet<String> = sys.games.iter().map(|g| g.path.clone()).collect();
            let mut more = android_apps::games(android);
            more.retain(|g| !known.contains(&g.path));
            sys.games.extend(more);
        }
        None => systems.push(android_apps::import_system(android, systems.len())),
    }
}

/// The store and local games to list, once each.
fn pc_games_to_list(
    systems: &[ImportSystem],
    pc_games: &[PcGame],
    starters: &[String],
    hide_store_duplicates: bool,
) -> Vec<PcGame> {
    // A shortcut kept in the ES-DE `windows` folder has its favourites and play time: a game
    // found by its folder gives way to it.
    let shortcuts: HashSet<String> = systems
        .iter()
        .filter(|s| s.info.id == ESDE_WINDOWS_SYSTEM)
        .flat_map(|s| s.games.iter().map(|g| name_key(&g.meta.name)))
        .collect();
    // Of two entries of one title, the one that can start wins: an owned game is not listed as
    // "to install" when a shortcut or another store has it installed.
    let mut here: HashSet<String> = pc_games
        .iter()
        .filter(|g| g.installed)
        .map(|g| name_key(&g.name))
        .collect();
    here.extend(shortcuts.iter().cloned());
    pc_games
        .iter()
        .filter(|g| {
            let key = name_key(&g.name);
            if g.store == gu_pcgames::Store::Local
                && (shortcuts.contains(&key)
                    || g.install_dir
                        .as_deref()
                        .is_some_and(|d| starters.iter().any(|s| names_folder(s, d))))
            {
                return false;
            }
            g.installed || !hide_store_duplicates || key.is_empty() || !here.contains(&key)
        })
        .cloned()
        .collect()
}

/// ES-DE's own collections, in the order it shows them.
fn esde_collections(src: &Sources, warnings: &mut Vec<String>) -> Vec<ImportCollection> {
    let mut collections = Vec::new();
    if let Some(l) = &src.location {
        let (mut cols, w) = read_collections(&l.data_dir.join("collections"));
        warnings.extend(w);
        let order = &src.esde_settings.custom_collections;
        cols.sort_by_key(|c| {
            (
                order
                    .iter()
                    .position(|n| *n == c.name)
                    .unwrap_or(usize::MAX),
                c.name.clone(),
            )
        });
        collections = cols
            .into_iter()
            .map(|c| ImportCollection {
                name: c.name,
                games: c.games,
            })
            .collect();
    }
    collections
}

/// Games of no store, ROM folders and emulators aside.
pub fn local_games(
    src: &Sources,
    places: &gu_pcgames::local::Places,
    known: &[PcGame],
    host: gu_pcgames::local::Host,
) -> Vec<PcGame> {
    let path = |l: &Loc| l.as_path().map(Path::to_path_buf);
    let mut skip: Vec<PathBuf> = src.dirs.iter().filter_map(|d| path(&d.dir)).collect();
    // ROMs may lie among the games, in `D:\Games` itself: then only their folders count.
    let roots = src.dirs.iter().filter_map(|d| path(&d.root));
    skip.extend(
        roots
            .chain([src.rom_root.clone(), src.media_root.clone()])
            .chain(src.location.iter().map(|l| l.data_dir.clone()))
            .chain(src.espath().map(Path::to_path_buf))
            .filter(|p| p.parent().is_some_and(|d| !d.as_os_str().is_empty()))
            .filter(|p| !places.games.iter().any(|g| g.starts_with(p))),
    );
    let known = gu_pcgames::local::Known {
        games: known,
        skip: &skip,
        is_emulator: &gu_emu::known::is_program,
    };
    gu_pcgames::local::local_games(places, &known, host)
}

/// Full import: ES-DE + PC stores into the database at `paths`.
pub fn run_import(
    paths: &AppPaths,
    settings: &Settings,
    home: &Path,
) -> anyhow::Result<(ImportReport, Vec<String>)> {
    let src = load_sources(settings, home, &paths.systems_dir());
    run_import_with_steam(paths, settings, &src, None, &[])
}

/// Same, with Steam images and `appdetails` fetched through `http` when given (without it only
/// already-cached files are used), from the folders `src` found.
pub fn run_import_with_steam(
    paths: &AppPaths,
    settings: &Settings,
    src: &Sources,
    http: Option<&dyn gu_http::Http>,
    android: &[AppEntry],
) -> anyhow::Result<(ImportReport, Vec<String>)> {
    let started = std::time::Instant::now();
    let pc = pc_games(paths, settings, src, http);
    tracing::info!("import: PC games in {} ms", started.elapsed().as_millis());
    import_with(paths, settings, src, &pc, android)
}

/// The games of the folders alone. On Windows they are read in a fraction of the time the PC games
/// take, which are looked for all over the disk: an empty library shows them first.
pub fn run_import_of_folders(
    paths: &AppPaths,
    settings: &Settings,
    src: &Sources,
    android: &[AppEntry],
) -> anyhow::Result<(ImportReport, Vec<String>)> {
    import_with(paths, settings, src, &[], android)
}

/// The games of the stores and of this computer's folders, as the settings want them.
fn pc_games(
    paths: &AppPaths,
    settings: &Settings,
    src: &Sources,
    http: Option<&dyn gu_http::Http>,
) -> Vec<PcGame> {
    let pc_settings = &settings.pc_games;
    let owned = if pc_settings.show_owned && pc_settings.steam {
        let steam_dir = gu_pcgames::platform::steam_dir().unwrap_or_default();
        crate::stores::owned_cached(&paths.cache_dir, &steam_dir)
    } else {
        Vec::new()
    };
    let tools = crate::stores::tool_lists(&paths.cache_dir);
    let mut pc = gu_pcgames::detect_all_tools(pc_settings.pc_sources(), &owned, &tools.outputs());
    pc.extend(pc_settings.custom());
    if pc_settings.local && !cfg!(target_os = "android") {
        // Before the exclusions: a game hidden from its store does not come back by its folder.
        let stores = std::time::Instant::now();
        let places = gu_pcgames::platform::local_places(&pc);
        let host = gu_pcgames::local::Host::current();
        let more = local_games(src, &places, &pc, host);
        pc.extend(more);
        tracing::info!(
            "import: games of this computer's folders in {} ms",
            stores.elapsed().as_millis()
        );
    }
    pc.retain(|g| {
        (pc_settings.show_owned || g.installed) && !pc_settings.exclude.contains(&g.key())
    });
    crate::steam::enrich(
        &mut pc,
        http,
        &paths.steam_cache_dir(),
        settings.language.as_deref(),
    );
    pc
}

fn import_with(
    paths: &AppPaths,
    settings: &Settings,
    src: &Sources,
    pc: &[PcGame],
    android: &[AppEntry],
) -> anyhow::Result<(ImportReport, Vec<String>)> {
    let started = std::time::Instant::now();
    let mut discs = DiscCache::load(&paths.cache_dir.join("discs.json"));
    let (batch, more) = build_batch_with_android(
        src,
        pc,
        android,
        settings.pc_games.hide_esde_duplicates,
        &paths.media_dir(),
        &mut discs,
    );
    if let Err(e) = discs.save() {
        tracing::warn!("disc cache: {e}");
    }
    let read_done = started.elapsed();
    let mut warnings = src.warnings.clone();
    warnings.extend(more);
    paths.ensure_dirs()?;
    let mut lib = Library::open(&paths.db_path())?;
    let now = gu_core::time::now();
    let mut report = lib.apply_import(&batch, now)?;
    let updates = crate::stores::cached_updates(&paths.cache_dir);
    lib.set_updates(&updates)?;
    lib.replace_unrecognised(&src.unrecognised, now)?;
    lib.apply_system_prefs(
        &settings.library.hidden_systems,
        &settings.library.system_order,
    )?;
    let days = i64::from(settings.library.purge_missing_after_days);
    report.purged = lib.purge_missing(now - days * 86_400)?;
    tracing::info!(
        "import: folders in {} ms, library in {} ms",
        read_done.as_millis(),
        (started.elapsed() - read_done).as_millis()
    );
    Ok((report, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameunite_media_come_first() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        std::fs::create_dir_all(data.join("downloaded_media/snes/covers")).unwrap();
        std::fs::create_dir_all(data.join("downloaded_media/snes/screenshots")).unwrap();
        std::fs::create_dir_all(tmp.path().join("gu/snes/covers")).unwrap();
        std::fs::create_dir_all(tmp.path().join("roms/snes")).unwrap();
        std::fs::write(tmp.path().join("roms/snes/A.zip"), "").unwrap();
        std::fs::write(data.join("downloaded_media/snes/covers/A.png"), "").unwrap();
        std::fs::write(data.join("downloaded_media/snes/screenshots/A.png"), "").unwrap();
        std::fs::write(tmp.path().join("gu/snes/covers/A.jpg"), "").unwrap();
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: data.clone(),
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: vec![SystemDir {
                root_id: "main".into(),
                root: gu_core::Loc::Path(tmp.path().join("roms")),
                system: "snes".into(),
                dir: gu_core::Loc::Path(tmp.path().join("roms/snes")),
                only: None,
            }],
            unrecognised: Vec::new(),
            media_root: data.join("downloaded_media"),
            systems: vec![SystemDef {
                name: "snes".into(),
                full_name: "Super Nintendo".into(),
                path: "%ROMPATH%/snes".into(),
                extensions: vec![".zip".into()],
                commands: vec![],
                platforms: vec!["snes".into()],
            }],
            catalog: Vec::new(),
            system_sources: HashMap::new(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: vec![],
        };
        let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu"));
        let media = &batch.systems[0].games[0].media;
        let cover = media
            .iter()
            .find(|(k, _)| *k == gu_core::MediaKind::Cover)
            .unwrap();
        assert!(cover.1.ends_with("gu/snes/covers/A.jpg"), "{:?}", cover.1);
        assert!(media
            .iter()
            .any(|(k, _)| *k == gu_core::MediaKind::Screenshot));
    }

    #[test]
    fn gamelist_paths_match_case_insensitively() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        std::fs::create_dir_all(data.join("gamelists/snes")).unwrap();
        std::fs::create_dir_all(tmp.path().join("roms/snes")).unwrap();
        std::fs::write(tmp.path().join("roms/snes/ActRaiser.zip"), "").unwrap();
        std::fs::write(
            data.join("gamelists/snes/gamelist.xml"),
            "<gameList><game><path>./ACTRAISER.zip</path><name>Act Raiser</name></game></gameList>",
        )
        .unwrap();
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: data,
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: vec![SystemDir {
                root_id: "main".into(),
                root: gu_core::Loc::Path(tmp.path().join("roms")),
                system: "snes".into(),
                dir: gu_core::Loc::Path(tmp.path().join("roms/snes")),
                only: None,
            }],
            unrecognised: Vec::new(),
            media_root: tmp.path().join("media"),
            systems: vec![SystemDef {
                name: "snes".into(),
                full_name: "SNES".into(),
                path: "%ROMPATH%/snes".into(),
                extensions: vec![".zip".into()],
                commands: Vec::new(),
                platforms: vec!["snes".into()],
            }],
            catalog: Vec::new(),
            system_sources: HashMap::new(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: Vec::new(),
        };
        let (batch, w) = build_batch(&src, &[], true, &tmp.path().join("gu-media"));
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(batch.systems[0].games[0].meta.name, "Act Raiser");
    }

    #[test]
    fn discs_of_a_playlist_are_not_games() {
        let tmp = tempfile::tempdir().unwrap();
        let psx = tmp.path().join("roms/psx");
        std::fs::create_dir_all(psx.join("multi")).unwrap();
        std::fs::create_dir_all(tmp.path().join("data/gamelists")).unwrap();
        std::fs::write(
            psx.join("Final Fantasy VII.m3u"),
            "multi/Final Fantasy VII (Disc 1).cue\nmulti/Final Fantasy VII (Disc 2).cue\n",
        )
        .unwrap();
        for f in [
            "multi/Final Fantasy VII (Disc 1).cue",
            "multi/Final Fantasy VII (Disc 2).cue",
            "Vagrant Story.cue",
        ] {
            std::fs::write(psx.join(f), "").unwrap();
        }
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: tmp.path().join("data"),
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: vec![SystemDir {
                root_id: "main".into(),
                root: gu_core::Loc::Path(tmp.path().join("roms")),
                system: "psx".into(),
                dir: gu_core::Loc::Path(tmp.path().join("roms/psx")),
                only: None,
            }],
            unrecognised: Vec::new(),
            media_root: tmp.path().join("media"),
            systems: vec![SystemDef {
                name: "psx".into(),
                full_name: "PlayStation".into(),
                path: "%ROMPATH%/psx".into(),
                extensions: vec![".cue".into(), ".m3u".into()],
                commands: Vec::new(),
                platforms: vec!["psx".into()],
            }],
            catalog: Vec::new(),
            system_sources: HashMap::new(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: Vec::new(),
        };
        let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu-media"));
        let paths: Vec<_> = batch.systems[0]
            .games
            .iter()
            .map(|g| g.path.as_str())
            .collect();
        assert_eq!(paths, vec!["Final Fantasy VII.m3u", "Vagrant Story.cue"]);
    }

    fn pc(store: gu_pcgames::Store, id: &str, name: &str) -> PcGame {
        PcGame {
            store,
            id: id.into(),
            name: name.into(),
            install_dir: None,
            launch_uri: String::new(),
            install_uri: None,
            installed: true,
            playtime_s: None,
            last_played: None,
            images: Vec::new(),
            meta: None,
        }
    }

    #[test]
    fn a_game_of_no_store_gives_way_to_its_shortcut_and_skips_roms() {
        let tmp = tempfile::tempdir().unwrap();
        let roms = tmp.path().join("Games/roms");
        let write = |p: PathBuf, b: &[u8]| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        };
        write(roms.join("windows/Sekiro.bat"), b"start sekiro");
        write(roms.join("snes/A.zip"), b"x");
        let settings = Settings {
            rom_dir: Some(roms.clone()),
            ..Settings::default()
        };
        let src = load_sources(&settings, tmp.path(), &tmp.path().join("systems"));
        let program = gu_pcgames::pe::sample(true, None, 0);
        // Another title, the same folder.
        let gta = tmp.path().join("Games/GTA6/play.exe");
        let script = format!("start \"\" \"{}\" run", gta.display());
        write(
            roms.join("windows/Grand Theft Auto VI.bat"),
            script.as_bytes(),
        );
        for game in ["Sekiro", "Tunic", "Tunic 2", "GTA6"] {
            write(
                tmp.path().join(format!("Games/{game}/{game}.exe")),
                &program,
            );
        }
        write(roms.join("snes/Tool/Tool.exe"), &program);
        let places = gu_pcgames::local::Places {
            games: vec![tmp.path().join("Games"), roms.join("snes")],
            ..Default::default()
        };
        let found = local_games(&src, &places, &[], gu_pcgames::local::Host::Windows);
        let mut names: Vec<_> = found.iter().map(|g| g.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["GTA6", "Sekiro", "Tunic", "Tunic 2"]);
        let (batch, _) = build_batch(&src, &found, true, &tmp.path().join("media"));
        let listed = |system: &str| -> Vec<String> {
            batch
                .systems
                .iter()
                .filter(|s| s.info.id == system)
                .flat_map(|s| s.games.iter().map(|g| g.meta.name.clone()))
                .collect()
        };
        assert_eq!(
            listed(ESDE_WINDOWS_SYSTEM),
            ["Grand Theft Auto VI", "Sekiro"]
        );
        assert_eq!(listed(PC_SYSTEM), ["Tunic", "Tunic 2"]);
        let dir = Path::new(r"D:\Games\Tunic");
        assert!(names_folder(r#"set "g=d:\games\tunic""#, dir));
        assert!(!names_folder(r"d:\games\tunic 2\a.exe", dir));
    }

    #[test]
    fn store_duplicates_by_appid_or_name() {
        use gu_pcgames::Store;
        let tmp = tempfile::tempdir().unwrap();
        let bat = tmp.path().join("Assassin's Creed Odyssey.bat");
        std::fs::write(
            &bat,
            "@echo off
start \"\" \"steam://rungameid/812140\"
",
        )
        .unwrap();
        let shortcut = tmp.path().join("Assassin's Creed Unity.bat");
        std::fs::write(
            &shortcut,
            "start \"\" \"steam://rungameid/9247129777335173120\"",
        )
        .unwrap();
        let other = tmp.path().join("Minecraft.bat");
        std::fs::write(&other, "start prismlauncher.exe").unwrap();
        let pcs = vec![
            pc(Store::Steam, "812140", "Assassin's Creed® Odyssey"),
            pc(Store::Ubisoft, "720", "Assassin’s Creed Unity"),
        ];
        assert!(is_store_duplicate(&bat, "AC Odyssey", &pcs), "by appid");
        assert!(
            is_store_duplicate(&shortcut, "Assassin's Creed Unity", &pcs),
            "by name"
        );
        assert!(!is_store_duplicate(&other, "Minecraft", &pcs));
        // A store entry that is not installed hides nothing: the shortcut is the game.
        let gone = [PcGame {
            installed: false,
            ..pc(Store::Epic, "Fn", "Minecraft")
        }];
        assert!(!is_store_duplicate(&other, "Minecraft", &gone));
        assert!(!is_store_duplicate(
            &tmp.path().join("absent.bat"),
            "Nothing",
            &pcs
        ));
    }

    /// Sources with one system folder per `(system, extensions)`, files written empty unless
    /// their content is given.
    fn sources_with(tmp: &Path, systems: &[(&str, &[&str])], files: &[(&str, &[u8])]) -> Sources {
        for (f, bytes) in files {
            let to = tmp.join("roms").join(f);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::write(to, bytes).unwrap();
        }
        let root = tmp.join("roms");
        Sources {
            location: Some(EsdeLocation {
                data_dir: tmp.join("data"),
                install_dir: None,
            }),
            rom_root: root.clone(),
            dirs: systems
                .iter()
                .map(|(id, _)| SystemDir {
                    root_id: "main".into(),
                    root: gu_core::Loc::Path(root.clone()),
                    system: (*id).into(),
                    dir: gu_core::Loc::Path(root.join(id)),
                    only: None,
                })
                .collect(),
            media_root: tmp.join("media"),
            systems: systems
                .iter()
                .map(|(id, exts)| SystemDef {
                    name: (*id).into(),
                    full_name: (*id).into(),
                    path: format!("%ROMPATH%/{id}"),
                    extensions: exts.iter().map(|e| (*e).into()).collect(),
                    commands: Vec::new(),
                    platforms: Vec::new(),
                })
                .collect(),
            ..no_sources(tmp)
        }
    }

    fn names(batch: &ImportBatch, system: &str) -> Vec<String> {
        let sys = batch.systems.iter().find(|s| s.info.id == system);
        sys.map(|s| s.games.iter().map(|g| g.meta.name.clone()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn only_games_are_listed_and_copies_stay_apart() {
        let tmp = tempfile::tempdir().unwrap();
        let src = sources_with(
            tmp.path(),
            &[("ps2", &[".iso", ".chd", ".bin"]), ("switch", &[".nsp"])],
            &[
                ("ps2/SCPH-70004_BIOS_V12.BIN", b"bios"),
                ("ps2/data1.bin", b"loose data"),
                ("ps2/God of War II (USA).chd", b"x"),
                ("ps2/God of War II (USA).iso", b"x"),
                ("ps2/God of War II (Europe).chd", b"x"),
                ("ps2/Xenosaga (Disc 1).iso", b"x"),
                ("ps2/Xenosaga (Disc 2).iso", b"x"),
                ("switch/Zelda [01007EF00011E000][v0].nsp", b"x"),
                ("switch/Zelda [01007EF00011E800][v786432].nsp", b"x"),
                ("switch/_hidden/Zelda [DLC Pack].nsp", b"x"),
            ],
        );
        let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu-media"));
        assert_eq!(names(&batch, "switch"), ["Zelda"]);
        assert_eq!(
            names(&batch, "ps2"),
            [
                "God of War II (Europe)",
                "God of War II (USA)",
                "God of War II (ISO)",
                "Xenosaga"
            ]
        );
    }

    /// The first bytes of an `EBOOT.PBP` of that kind: a small file with a sure console.
    fn pbp(kind: &[u8; 8]) -> Vec<u8> {
        let mut b = vec![0u8; 0x28];
        b[..4].copy_from_slice(b"\0PBP");
        b[0x24..].copy_from_slice(&0x28u32.to_le_bytes());
        b.extend_from_slice(kind);
        b
    }

    fn saturn_disc() -> Vec<u8> {
        let mut b = b"SEGA SEGASATURN ".to_vec();
        b.resize(4096, 0);
        b
    }

    #[test]
    fn a_disc_in_the_wrong_folder_is_listed_under_its_console() {
        let tmp = tempfile::tempdir().unwrap();
        let (psp, psx, saturn) = (pbp(b"NPUMDIMG"), pbp(b"PSISOIMG"), saturn_disc());
        let list = tmp.path().join("data/gamelists/psx");
        std::fs::create_dir_all(&list).unwrap();
        std::fs::write(
            list.join("gamelist.xml"),
            "<gameList><game><path>./Crisis Core.pbp</path><name>Crisis Core</name>\
             <desc>Zack.</desc><altemulator>Old</altemulator></game></gameList>",
        )
        .unwrap();
        let mut src = sources_with(
            tmp.path(),
            &[
                ("psx", &[".pbp", ".iso"]),
                ("psp", &[".pbp"]),
                ("saturn", &[".iso"]),
                ("mysaturn", &[".pbp"]),
            ],
            &[
                ("psx/Crisis Core.pbp", &psp),
                ("psx/Ridge Racer.pbp", &psx),
                ("psx/Same.pbp", &psp),
                ("psx/Nights.iso", &saturn),
                ("psx/Homebrew.iso", b"unknown"),
                ("psp/Same.pbp", &psp),
                ("mysaturn/Custom.pbp", &psp),
            ],
        );
        // No Saturn folder: the console appears for its only game.
        src.dirs.retain(|d| d.system != "saturn");
        let mut cache = DiscCache::load(&tmp.path().join("cache/discs.json"));
        let read = |cache: &mut DiscCache| {
            build_batch_with_android(&src, &[], &[], true, &tmp.path().join("gu"), cache).0
        };
        let batch = read(&mut cache);
        assert_eq!(names(&batch, "psx"), ["Homebrew", "Ridge Racer", "Same"]);
        assert_eq!(names(&batch, "psp"), ["Same", "Crisis Core"]);
        assert_eq!(names(&batch, "saturn"), ["Nights"]);
        assert_eq!(names(&batch, "mysaturn"), ["Custom"], "the player's own");
        let order: Vec<_> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
        assert_eq!(order, ["psx", "psp", "saturn", "mysaturn"]);
        let core = &batch.systems[1].games[1];
        assert_eq!(core.kept_in.as_deref(), Some("psx"));
        assert_eq!(core.meta.description.as_deref(), Some("Zack."));
        assert_eq!(core.alt_emulator, None, "a PlayStation emulator");
        assert_eq!(batch.systems[0].games[2].kept_in, None);
        // The answers are kept: the same without opening the files again.
        cache.save().unwrap();
        let f = tmp.path().join("roms/psx/Crisis Core.pbp");
        std::fs::write(&f, vec![0u8; psp.len()]).unwrap();
        let mut again = DiscCache::load(&tmp.path().join("cache/discs.json"));
        assert_eq!(read(&mut again), batch);
        std::fs::write(&f, b"another file").unwrap();
        assert_eq!(names(&read(&mut again), "psp"), ["Same"]);
    }

    #[test]
    fn a_rom_hack_keeps_its_name() {
        let tmp = tempfile::tempdir().unwrap();
        let file = "Pokemon - Renegade Platinum (USA) (Hack).nds";
        let list = tmp.path().join("data/gamelists/nds");
        std::fs::create_dir_all(&list).unwrap();
        std::fs::write(
            list.join("gamelist.xml"),
            format!(
                "<gameList><game><path>./{file}</path><name>Pokémon Platinum Version</name></game></gameList>"
            ),
        )
        .unwrap();
        let src = sources_with(
            tmp.path(),
            &[("nds", &[".nds"])],
            &[(&format!("nds/{file}"), b"x")],
        );
        let (batch, _) = build_batch(&src, &[], true, &tmp.path().join("gu-media"));
        assert_eq!(names(&batch, "nds"), ["Pokémon Renegade Platinum"]);
    }

    #[test]
    fn an_installed_copy_wins_over_one_to_install() {
        use gu_pcgames::Store;
        let tmp = tempfile::tempdir().unwrap();
        let src = sources_with(
            tmp.path(),
            &[("windows", &[".bat"])],
            &[("windows/Rocket League.bat", b"start D:\\Games\\rl.exe")],
        );
        let absent = |store, id: &str, name: &str| PcGame {
            installed: false,
            ..pc(store, id, name)
        };
        let games = [
            absent(Store::Epic, "Sugar", "Rocket League®"),
            absent(Store::Epic, "Val", "VALORANT"),
            pc(Store::Riot, "valorant", "VALORANT"),
            absent(Store::Epic, "Hades", "Hades"),
        ];
        let gu = tmp.path().join("gu-media");
        let (batch, _) = build_batch(&src, &games, true, &gu);
        assert_eq!(names(&batch, "windows"), ["Rocket League"]);
        assert_eq!(names(&batch, PC_SYSTEM), ["VALORANT", "Hades"]);
        // Two installed copies both stay, and so does everything without the setting.
        let two = [
            pc(Store::Steam, "1", "Among Us"),
            pc(Store::Epic, "2", "Among Us"),
        ];
        let (batch, _) = build_batch(&src, &two, true, &gu);
        assert_eq!(names(&batch, PC_SYSTEM).len(), 2);
        let (batch, _) = build_batch(&src, &games, false, &gu);
        assert_eq!(names(&batch, PC_SYSTEM).len(), 4);
    }

    #[test]
    fn name_key_keeps_letters_and_digits() {
        assert_eq!(
            name_key("Assassin's Creed® Odyssey"),
            "assassinscreedodyssey"
        );
        assert_eq!(name_key("Astérix & Obélix XXL 2"), "astérixobélixxxl2");
    }

    #[test]
    fn owned_uninstalled_game_keeps_install_uri_and_seed() {
        use gu_pcgames::Store;
        let tmp = tempfile::tempdir().unwrap();
        let src = Sources {
            location: None,
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: Vec::new(),
            unrecognised: Vec::new(),
            media_root: tmp.path().join("media"),
            systems: Vec::new(),
            catalog: Vec::new(),
            system_sources: HashMap::new(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: Vec::new(),
        };
        let mut owned = pc(Store::Steam, "2", "Owned");
        owned.installed = false;
        owned.install_uri = Some("steam://install/2".into());
        owned.playtime_s = Some(3600);
        owned.last_played = Some(1_700_000_000);
        let (batch, _) = build_batch(&src, &[owned], true, &tmp.path().join("gu-media"));
        let system = batch
            .systems
            .iter()
            .find(|s| s.info.id == PC_SYSTEM)
            .unwrap();
        let game = &system.games[0];
        assert!(!game.installed);
        assert_eq!(game.install_uri.as_deref(), Some("steam://install/2"));
        let seed = game.seed_user.as_ref().unwrap();
        assert_eq!(seed.playtime_s, 3600);
        assert_eq!(seed.last_played, Some(1_700_000_000));
    }

    fn android_app(package: &str, label: &str) -> AppEntry {
        AppEntry {
            package: package.into(),
            activity: format!("{package}.Main"),
            label: label.into(),
            is_game: true,
            icon: None,
            banner: None,
        }
    }

    fn no_sources(tmp: &Path) -> Sources {
        Sources {
            location: None,
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: Vec::new(),
            unrecognised: Vec::new(),
            media_root: tmp.join("media"),
            systems: Vec::new(),
            catalog: Vec::new(),
            system_sources: HashMap::new(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn android_games_get_their_own_system_last() {
        let tmp = tempfile::tempdir().unwrap();
        let src = no_sources(tmp.path());
        let apps = [android_app("a.pkg", "Apple")];
        let (batch, _) = build_batch_with_android(
            &src,
            &[pc(gu_pcgames::Store::Steam, "1", "P")],
            &apps,
            true,
            &tmp.path().join("gu"),
            &mut DiscCache::default(),
        );
        let ids: Vec<_> = batch.systems.iter().map(|s| s.info.id.as_str()).collect();
        assert_eq!(ids, vec!["androidgames", PC_SYSTEM]);
        assert_eq!(batch.systems[0].info.sort_order, 0);
    }

    #[test]
    fn android_games_join_the_scanned_app_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("roms/androidgames");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Old.app"), "com.old").unwrap();
        let mut src = no_sources(tmp.path());
        src.dirs = vec![SystemDir {
            root_id: "main".into(),
            root: gu_core::Loc::Path(tmp.path().join("roms")),
            system: "androidgames".into(),
            dir: gu_core::Loc::Path(dir),
            only: None,
        }];
        src.systems = vec![SystemDef {
            name: "androidgames".into(),
            full_name: "Android Games".into(),
            path: "%ROMPATH%/androidgames".into(),
            extensions: vec![".app".into()],
            commands: Vec::new(),
            platforms: vec!["androidgames".into()],
        }];
        let apps = [android_app("a.pkg", "Apple")];
        let (batch, _) = build_batch_with_android(
            &src,
            &[],
            &apps,
            true,
            &tmp.path().join("gu"),
            &mut DiscCache::default(),
        );
        assert_eq!(batch.systems.len(), 1);
        let paths: Vec<_> = batch.systems[0]
            .games
            .iter()
            .map(|g| g.path.as_str())
            .collect();
        assert_eq!(paths, vec!["Old.app", "android:a.pkg"]);
    }
}
