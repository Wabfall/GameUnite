//! Writing GameUnite's changes back to ES-DE gamelists (spec §5.4): only queued games and
//! fields, never while ES-DE runs, through a temporary file and a backup.

use crate::pipeline::{Sources, PC_SYSTEM};
use gu_esde::gamelist::{format_esde_date, format_esde_datetime, format_players, format_rating};
use gu_esde::write::{patch_gamelist, EntryPatch, GamelistPatch};
use gu_esde::EsdeError;
use gu_library::{DirtyGame, Library};
use std::collections::BTreeMap;
use std::path::Path;

/// While this process runs, ES-DE owns its gamelists.
pub const ESDE_PROCESS: &str = "ES-DE.exe";

#[derive(Debug, Default, PartialEq)]
pub struct FlushReport {
    pub games: usize,
    pub files: usize,
    /// Collection files written or removed.
    pub collections: usize,
    /// ES-DE is running: nothing written, the queue waits.
    pub waiting: bool,
    pub errors: Vec<String>,
}

/// Gamelist elements for the queued groups of a game (`favorite`, `play`, `emulator`).
fn fields(g: &DirtyGame) -> Vec<(String, Option<String>)> {
    let has = |f: &str| g.fields.iter().any(|x| x == f);
    let mut out = Vec::new();
    if has("favorite") {
        out.push(("favorite".into(), g.favorite.then(|| "true".to_string())));
    }
    if has("play") {
        out.push((
            "playcount".into(),
            (g.play_count > 0).then(|| g.play_count.to_string()),
        ));
        out.push((
            "lastplayed".into(),
            g.last_played.and_then(format_esde_datetime),
        ));
        out.push((
            "playtime".into(),
            (g.playtime_s > 0).then(|| g.playtime_s.to_string()),
        ));
    }
    if has("emulator") {
        out.push(("altemulator".into(), g.altemulator.clone()));
    }
    for el in g.fields.iter().filter_map(|f| f.strip_prefix("meta:")) {
        let value = match el {
            "name" => Some(g.name.clone()),
            "desc" => g.description.clone(),
            "releasedate" => g.release_date.as_deref().and_then(format_esde_date),
            "developer" => g.developer.clone(),
            "publisher" => g.publisher.clone(),
            "genre" => g.genre.clone(),
            "players" => g.players.map(|(min, max)| format_players(min, max)),
            "rating" => g.rating.map(format_rating),
            "kidgame" => g.kid_friendly.then(|| "true".to_string()),
            "hidden" => g.hidden.then(|| "true".to_string()),
            _ => continue,
        };
        out.push((el.to_string(), value));
    }
    out
}

fn write_patch(file: &Path, patch: &GamelistPatch) -> anyhow::Result<()> {
    let old = match gu_esde::read_to_string(file) {
        Ok(s) => Some(s),
        Err(EsdeError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let text = patch_gamelist(old.as_deref(), patch)?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("xml.tmp-gameunite");
    std::fs::write(&tmp, text)?;
    if old.is_some() {
        std::fs::copy(file, file.with_extension("xml.bak-gameunite"))?;
    }
    std::fs::rename(&tmp, file)?;
    Ok(())
}

/// Writes the queued changes. `es_running`: ES-DE is open, nothing is written.
/// Without ES-DE, or for store games, the queue is simply dropped.
pub fn flush(lib: &mut Library, src: &Sources, es_running: bool) -> anyhow::Result<FlushReport> {
    let dirty = lib.esde_dirty()?;
    let mut report = FlushReport::default();
    if dirty.games.is_empty() && dirty.systems.is_empty() {
        return Ok(report);
    }
    let Some(loc) = &src.location else {
        let ids: Vec<i64> = dirty.games.iter().map(|g| g.id).collect();
        let systems: Vec<String> = dirty.systems.iter().map(|(s, _)| s.clone()).collect();
        lib.clear_esde_dirty(&ids, &systems)?;
        return Ok(report);
    };
    if es_running {
        report.waiting = true;
        return Ok(report);
    }
    let mut per: BTreeMap<String, (GamelistPatch, Vec<i64>, bool)> = BTreeMap::new();
    let mut store = Vec::new();
    for g in &dirty.games {
        if g.system_id == PC_SYSTEM {
            store.push(g.id);
            continue;
        }
        let e = per.entry(g.system_id.clone()).or_default();
        e.0.entries.push(EntryPatch {
            path: g.path.clone(),
            folder: g.folder,
            name: g.name.clone(),
            fields: fields(g),
        });
        e.1.push(g.id);
    }
    for (system, alt) in &dirty.systems {
        let e = per.entry(system.clone()).or_default();
        e.0.alternative_emulator = Some(alt.clone());
        e.2 = true;
    }
    lib.clear_esde_dirty(&store, &[])?;
    for (system, (patch, ids, system_dirty)) in per {
        let file = loc
            .data_dir
            .join("gamelists")
            .join(&system)
            .join("gamelist.xml");
        match write_patch(&file, &patch) {
            Ok(()) => {
                report.files += 1;
                report.games += ids.len();
                let systems = if system_dirty {
                    vec![system]
                } else {
                    Vec::new()
                };
                lib.clear_esde_dirty(&ids, &systems)?;
            }
            Err(e) => report.errors.push(format!("{}: {e:#}", file.display())),
        }
    }
    Ok(report)
}

#[derive(Debug, Default, PartialEq)]
pub struct CollectionFlush {
    pub written: usize,
    pub removed: usize,
    /// ES-DE is running: nothing was written.
    pub waiting: bool,
    pub errors: Vec<String>,
}

/// Writes the queued custom collections to ES-DE: removals first (a rename that only changes
/// the case must not delete the new file on Windows), then files, then
/// `CollectionSystemsCustom`. Without ES-DE, the queue waits.
pub fn flush_collections(
    lib: &mut Library,
    src: &Sources,
    es_running: bool,
) -> anyhow::Result<CollectionFlush> {
    let dirty = lib.esde_dirty_collections()?;
    let mut report = CollectionFlush::default();
    if dirty.items.is_empty() && !dirty.order_changed {
        return Ok(report);
    }
    let Some(loc) = &src.location else {
        return Ok(report);
    };
    if es_running {
        report.waiting = true;
        return Ok(report);
    }
    let dir = loc.data_dir.join("collections");
    let mut done: Vec<String> = Vec::new();
    let mut added: Vec<String> = Vec::new();
    let mut removed: Vec<String> = Vec::new();
    for item in dirty.items.iter().filter(|i| i.games.is_none()) {
        match gu_esde::collections::remove_collection(&dir, &item.name) {
            Ok(()) => {
                report.removed += 1;
                removed.push(item.name.clone());
                done.push(item.name.clone());
            }
            Err(e) => report.errors.push(format!("{}: {e}", item.name)),
        }
    }
    for item in &dirty.items {
        let Some(games) = &item.games else { continue };
        match gu_esde::collections::write_collection(&dir, &item.name, games) {
            Ok(()) => {
                report.written += 1;
                if item.new_to_esde {
                    added.push(item.name.clone());
                }
                done.push(item.name.clone());
            }
            Err(e) => report.errors.push(format!("{}: {e}", item.name)),
        }
    }
    let file = loc.data_dir.join("settings").join("es_settings.xml");
    match update_collection_order(&file, &dirty.order, &added, &removed) {
        Ok(()) if dirty.order_changed => done.push(gu_library::ORDER_ONLY.to_string()),
        Ok(()) => {}
        Err(e) => report.errors.push(format!("{}: {e:#}", file.display())),
    }
    lib.clear_esde_dirty_collections(&done)?;
    Ok(report)
}

/// `CollectionSystemsCustom` of `es_settings.xml`, rewritten only when it changes.
/// Without the file (ES-DE never started), nothing to do.
fn update_collection_order(
    file: &Path,
    order: &[String],
    added: &[String],
    removed: &[String],
) -> anyhow::Result<()> {
    if !file.is_file() {
        return Ok(());
    }
    let xml = gu_esde::read_to_string(file)?;
    let current = gu_esde::settings::parse_settings(&xml)?.custom_collections;
    let next = gu_esde::settings::custom_collections_order(&current, order, added, removed);
    if next == current {
        return Ok(());
    }
    let tmp = file.with_extension("xml.tmp-gameunite");
    std::fs::write(
        &tmp,
        gu_esde::settings::with_custom_collections(&xml, &next),
    )?;
    std::fs::copy(file, file.with_extension("xml.bak-gameunite"))?;
    std::fs::rename(&tmp, file)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::SystemInfo;
    use gu_esde::detect::EsdeLocation;
    use gu_esde::find_rules::FindRules;
    use gu_esde::gamelist::parse_gamelist;
    use gu_esde::settings::EsdeSettings;
    use gu_library::{EsdeDirty, ImportBatch, ImportGame, ImportSystem, SeedUser};
    use std::path::PathBuf;

    const GAMELIST: &str = "<?xml version=\"1.0\"?>\n<gameList>\n\t<game>\n\t\t<path>./A.zip</path>\n\t\t<name>Alpha</name>\n\t\t<playcount>7</playcount>\n\t\t<sortname>x</sortname>\n\t</game>\n</gameList>\n";

    fn system(id: &str, games: Vec<ImportGame>) -> ImportSystem {
        ImportSystem {
            info: SystemInfo {
                id: id.into(),
                name: id.into(),
                full_name: id.into(),
                manufacturer: None,
                year: None,
                rom_dir: PathBuf::new(),
                extensions: vec![],
                platform_ids: vec![],
                sort_order: 0,
                hidden: false,
            },
            alt_emulator: None,
            games,
        }
    }

    fn setup() -> (tempfile::TempDir, Sources, Library) {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("ES-DE");
        std::fs::create_dir_all(data.join("gamelists/snes")).unwrap();
        std::fs::write(data.join("gamelists/snes/gamelist.xml"), GAMELIST).unwrap();
        let src = Sources {
            location: Some(EsdeLocation {
                data_dir: data,
                install_dir: None,
            }),
            esde_settings: EsdeSettings::default(),
            rom_root: tmp.path().join("roms"),
            storage: std::sync::Arc::new(gu_core::FsStorage),
            dirs: Vec::new(),
            unrecognised: Vec::new(),
            media_root: tmp.path().join("media"),
            systems: vec![],
            catalog: vec![],
            system_sources: Default::default(),
            rules: FindRules::default(),
            retroarch_cores: Vec::new(),
            warnings: vec![],
        };
        let mut a = ImportGame::new("A.zip", "Alpha", "esde");
        a.seed_user = Some(SeedUser {
            play_count: 7,
            ..SeedUser::default()
        });
        let mut lib = Library::open_in_memory().unwrap();
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    system("snes", vec![a, ImportGame::new("B.zip", "Bravo", "esde")]),
                    system(
                        PC_SYSTEM,
                        vec![ImportGame::new("steam:1", "Hades", "steam")],
                    ),
                ],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        (tmp, src, lib)
    }

    #[test]
    fn writes_edited_fields_only() {
        use gu_library::{EditField, EditValue, PlayerRange};
        let (tmp, src, mut lib) = setup();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        lib.edit_game(a, EditField::Name, EditValue::Text(Some("Alpha VF".into())))
            .unwrap();
        lib.edit_game(
            a,
            EditField::Players,
            EditValue::Players(Some(PlayerRange { min: 1, max: 4 })),
        )
        .unwrap();
        lib.edit_game(
            a,
            EditField::ReleaseDate,
            EditValue::Text(Some("1994".into())),
        )
        .unwrap();
        lib.set_hidden(a, true).unwrap();
        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!((r.files, r.errors.len()), (1, 0));
        let text =
            std::fs::read_to_string(tmp.path().join("ES-DE/gamelists/snes/gamelist.xml")).unwrap();
        let gl = parse_gamelist(&text).unwrap();
        let ea = gl.entries.iter().find(|e| e.path == "A.zip").unwrap();
        assert_eq!(ea.name.as_deref(), Some("Alpha VF"));
        assert_eq!(ea.players, Some((1, 4)));
        assert_eq!(ea.release_date.as_deref(), Some("1994-01-01"));
        assert!(ea.hidden);
        assert_eq!(ea.playcount, 7, "play fields were not queued");
        assert!(text.contains("<sortname>x</sortname>"));
        assert!(!text.contains("<desc>"), "untouched fields are not written");
    }

    #[test]
    fn writes_only_queued_fields_and_waits_for_es_de() {
        let (tmp, src, mut lib) = setup();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        let b = lib.game_id("snes", "B.zip").unwrap().unwrap();
        let hades = lib.game_id(PC_SYSTEM, "steam:1").unwrap().unwrap();
        lib.toggle_favorite(a).unwrap();
        let s = lib.session_start(b, None, 1_700_000_000).unwrap();
        lib.session_end(s, 1_700_000_090, Some(0), true).unwrap();
        lib.toggle_favorite(hades).unwrap();
        lib.set_system_emulator("snes", Some("Snes9x 2010"))
            .unwrap();
        let file = tmp.path().join("ES-DE/gamelists/snes/gamelist.xml");

        let r = flush(&mut lib, &src, true).unwrap();
        assert!(r.waiting && r.files == 0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), GAMELIST);

        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!((r.files, r.games, r.errors.len()), (1, 2, 0));
        let text = std::fs::read_to_string(&file).unwrap();
        let gl = parse_gamelist(&text).unwrap();
        assert_eq!(gl.alternative_emulator.as_deref(), Some("Snes9x 2010"));
        let ea = gl.entries.iter().find(|e| e.path == "A.zip").unwrap();
        assert!(ea.favorite);
        assert_eq!(ea.playcount, 7, "A's play fields were not queued");
        assert!(text.contains("<sortname>x</sortname>"));
        let eb = gl.entries.iter().find(|e| e.path == "B.zip").unwrap();
        assert_eq!((eb.playcount, eb.playtime_s), (1, 90));
        assert_eq!(eb.lastplayed, Some(1_700_000_090));
        assert_eq!(
            std::fs::read_to_string(file.with_extension("xml.bak-gameunite")).unwrap(),
            GAMELIST
        );
        assert_eq!(
            lib.esde_dirty().unwrap(),
            EsdeDirty::default(),
            "store game dropped"
        );
        assert_eq!(
            flush(&mut lib, &src, false).unwrap(),
            FlushReport::default()
        );
    }

    #[test]
    fn unreadable_gamelist_is_left_alone_and_kept_queued() {
        let (tmp, src, mut lib) = setup();
        let file = tmp.path().join("ES-DE/gamelists/snes/gamelist.xml");
        std::fs::write(&file, "<gameList><game>").unwrap();
        let a = lib.game_id("snes", "A.zip").unwrap().unwrap();
        lib.toggle_favorite(a).unwrap();
        let r = flush(&mut lib, &src, false).unwrap();
        assert_eq!(r.errors.len(), 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "<gameList><game>");
        assert_eq!(lib.esde_dirty().unwrap().games.len(), 1);
    }
}
