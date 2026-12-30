//! Reading and editing the library: imports, lists, collections, a game's fields and images.

use super::*;
use anyhow::Context;
use gu_app::credentials as creds;
use gu_app::home::load_home;
use gu_app::media_files::{copy_as_cover, media_root};
use gu_app::resolve::{self};
use gu_app::settings::UiMode;
use gu_core::{GameId, MediaKind};
use gu_library::{
    CollectionRow, EditField, EditValue, GameDetail, GameFields, GameFilter, GameQuery,
    GameSummary, GenreCount, HomeRow, ImportReport, Library, SortBy, SystemEntry, SystemRow,
    SystemSource,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

impl AppState {
    /// Full import (ES-DE + PC stores). `None` when another import is running: that one starts
    /// over when it ends.
    pub fn import_now(&self) -> anyhow::Result<Option<ImportReport>> {
        if self.import.running.swap(true, Ordering::SeqCst) {
            self.import.again.store(true, Ordering::SeqCst);
            return Ok(None);
        }
        let mut total: Option<ImportReport> = None;
        loop {
            self.import.again.store(false, Ordering::SeqCst);
            let result = self.import_once();
            *locked(&self.import.last) = Some(std::time::Instant::now());
            self.import.running.store(false, Ordering::SeqCst);
            let mut report = result?;
            if let Some(before) = total {
                report.added += before.added;
                report.updated += before.updated;
                report.removed += before.removed;
            }
            if !self.import.again.load(Ordering::SeqCst)
                || self.import.running.swap(true, Ordering::SeqCst)
            {
                return Ok(Some(report));
            }
            total = Some(report);
        }
    }

    /// The very first import, for an empty library: the games of the folders, without waiting for
    /// those of the computer. `None` when the library has games, or when an import is running.
    pub fn import_folders_first(&self) -> anyhow::Result<Option<ImportReport>> {
        if self.readers.get().has_games()? || self.import.running.swap(true, Ordering::SeqCst) {
            return Ok(None);
        }
        let settings = self.settings();
        let result = gu_app::pipeline::run_import_of_folders(
            &self.paths,
            &settings,
            &self.sources(),
            &self.android_app_entries(&settings),
        );
        self.import.running.store(false, Ordering::SeqCst);
        Ok(Some(result?.0))
    }

    pub fn import_running(&self) -> bool {
        self.import.running.load(Ordering::SeqCst)
    }

    /// Android stops the folder watcher with the app: back in front, the ROM folders are read
    /// again, unless that was just done.
    pub fn rescan_due(&self) -> bool {
        const EVERY: std::time::Duration = std::time::Duration::from_secs(60);
        !self.import_running()
            && !self.is_playing()
            && locked(&self.import.last).is_some_and(|at| at.elapsed() >= EVERY)
    }

    pub(super) fn import_once(&self) -> anyhow::Result<ImportReport> {
        self.refresh_tool_lists();
        let pc = self.settings().pc_games;
        if pc.steam && pc.show_owned && creds::steam_key(self.platform.secrets.as_ref()).is_some() {
            let now = gu_core::time::now();
            if gu_app::stores::needs_refresh(&self.paths.cache_dir, now) {
                if let (Some(id), Ok(http)) = (
                    gu_app::stores::steam_id(pc.steam_id.as_deref()),
                    self.http(),
                ) {
                    if let Err(e) = gu_app::stores::refresh_steam(
                        &self.paths.cache_dir,
                        self.platform.secrets.as_ref(),
                        http.as_ref(),
                        &id,
                        now,
                    ) {
                        tracing::warn!("Steam owned games: {e}");
                    }
                }
            }
        }
        let settings = self.settings();
        // The start's import takes the folders the app has just read for itself; every other one
        // comes from a change and reads them again.
        let src = if locked(&self.import.last).is_none() {
            self.sources()
        } else {
            self.read_sources_again()
        };
        let http = self.http().ok();
        let apps = self.android_app_entries(&settings);
        let result = gu_app::pipeline::run_import_with_steam(
            &self.paths,
            &settings,
            &src,
            http.as_deref(),
            &apps,
        );
        let (report, warnings) = result?;
        for w in &warnings {
            tracing::warn!("import: {w}");
        }
        *locked(&self.import.warnings) = warnings;
        self.sync_remote_hosts();
        Ok(report)
    }

    pub fn home_rows(&self) -> anyhow::Result<Vec<HomeRow>> {
        let (mut spec, warning) = load_home(&self.paths.home_path());
        if let Some(w) = warning {
            tracing::warn!("home.json ignored: {w}");
        }
        let shapes = self.theme_view().theme.shapes;
        for r in &mut spec.rows {
            if r.shape.is_none() {
                r.shape = shapes.get(&r.kind).copied();
            }
        }
        let now = gu_core::time::now();
        let mut rows = self.readers.get().home_rows(&spec, now)?;
        if let Some(pos) = rows.iter().position(|r| r.kind == "cheevos_in_progress") {
            match self.cheevos_home_row(&rows[pos]) {
                Some(filled) => rows[pos] = filled,
                None => {
                    rows.remove(pos);
                }
            }
        }
        Ok(rows)
    }

    pub fn list_games(&self, q: &GameQuery) -> anyhow::Result<Vec<GameSummary>> {
        Ok(self.readers.get().list_games(q)?)
    }

    pub fn count_games(&self, q: &GameQuery) -> anyhow::Result<i64> {
        Ok(self.readers.get().count_games(q)?)
    }

    pub fn game(&self, id: GameId) -> anyhow::Result<Option<GameDetail>> {
        let src = self.sources();
        let lib = self.readers.get();
        if lib.restriction().kid_only && !lib.is_visible(id)? {
            return Ok(None);
        }
        let mut detail = lib.game(id)?;
        if let Some(d) = detail.as_mut() {
            // Read before launching: an empty file or an encrypted 3DS dump is told on the
            // page instead of by the emulator's own error.
            d.rom_issue = resolve::rom_issue(&src, &lib, id)
                .ok()
                .flatten()
                .map(|i| i.key().to_string());
        }
        drop(lib);
        if let Some(d) = detail.as_mut() {
            d.local_runner = self.local_runner(d.store_key.as_deref());
            for c in &mut d.copies {
                c.local_runner = self.local_runner(c.store_key.as_deref());
            }
        }
        Ok(detail)
    }

    /// Android: the app that can run this PC game here (GameNative), when installed.
    pub(super) fn local_runner(&self, store_key: Option<&str>) -> Option<String> {
        if !cfg!(target_os = "android") {
            return None;
        }
        gu_app::gamenative::source_of(store_key?)?;
        self.host_env()
            .installed_packages()
            .iter()
            .any(|p| p == gu_app::gamenative::PACKAGE)
            .then(|| "GameNative".to_string())
    }

    pub fn similar(&self, id: GameId) -> anyhow::Result<Vec<GameSummary>> {
        Ok(self.readers.get().similar(id, 16)?)
    }

    pub fn systems(&self) -> anyhow::Result<Vec<SystemRow>> {
        Ok(self.readers.get().systems()?)
    }

    pub fn local_systems(&self) -> anyhow::Result<Vec<String>> {
        Ok(self.readers.get().local_systems()?)
    }

    pub fn collections(&self, include_hidden: bool) -> anyhow::Result<Vec<CollectionRow>> {
        let s = self.settings();
        // Genres, themes, decades… follow the metadata as it is now.
        locked(&self.lib).refresh_smart_collections()?;
        let mut rows = self.readers.get().collections(include_hidden)?;
        if s.interface.mode == UiMode::Kid && !s.kid.collections.is_empty() {
            rows.retain(|c| s.kid.collections.contains(&c.name));
        }
        Ok(rows)
    }

    pub fn search(&self, text: &str, offset: u32, limit: u32) -> anyhow::Result<Vec<GameSummary>> {
        Ok(self.readers.get().search(text, offset, limit.min(500))?)
    }

    pub fn toggle_favorite(&self, id: GameId) -> anyhow::Result<bool> {
        self.require_full()?;
        let on = locked(&self.lib).toggle_favorite(id)?;
        self.wake_esde_writer();
        Ok(on)
    }

    /// File behind a media request, read through the read-only connection.
    pub fn media_file(&self, id: GameId, want: Want) -> anyhow::Result<Option<PathBuf>> {
        let lib = locked(&self.media_lib);
        let kinds: &[MediaKind] = match want {
            Want::Kind(ref k) => std::slice::from_ref(k),
            Want::Art => &[
                MediaKind::Fanart,
                MediaKind::Screenshot,
                MediaKind::Titlescreen,
                MediaKind::Cover,
            ],
        };
        for kind in kinds {
            if let Some(p) = lib.media_path(id, *kind)? {
                return Ok(Some(p));
            }
        }
        Ok(None)
    }

    /// The roots and system folders the folder watcher uses.
    pub fn folder_watch(
        &self,
    ) -> (
        Vec<gu_app::roots::LibraryRoot>,
        Vec<gu_app::roots::SystemDir>,
        u32,
    ) {
        let settings = self.settings();
        let src = self.sources();
        let roots = gu_app::roots::effective_roots(&settings, &src.rom_root);
        (roots, src.dirs.clone(), settings.library.rescan_minutes)
    }

    /// Keeps the new watcher alive and stops the previous one.
    pub(crate) fn replace_rom_watch(&self, watcher: Option<gu_app::watch::Watcher>) {
        *locked(&self.import.rom_watch) = watcher;
    }

    /// The roots in use (the legacy folder when `library.roots` is empty).
    pub fn library_roots(&self) -> Vec<gu_app::roots::LibraryRoot> {
        let settings = self.settings();
        gu_app::roots::effective_roots(&settings, &self.sources().rom_root)
    }

    /// The user's home folder (Playnite's `%APPDATA%` lives under it).
    pub fn home(&self) -> &Path {
        &self.home
    }

    /// The ES-DE ROM folder in use.
    pub fn rom_root(&self) -> PathBuf {
        self.sources().rom_root.clone()
    }

    /// Merges another frontend's snapshot into the library. A dry run changes nothing.
    pub fn frontend_import(
        &self,
        kind: gu_frontends::Kind,
        dir: &Path,
        dry_run: bool,
    ) -> anyhow::Result<gu_app::frontends::FrontendReport> {
        self.require_full()?;
        let snapshot = frontend_snapshot(kind, dir);
        let src = self.sources();
        let report = gu_app::frontends::merge(
            &mut locked(&self.lib),
            &src.dirs,
            &snapshot,
            &self.paths.media_dir(),
            dry_run,
        )?;
        if !dry_run {
            self.wake_esde_writer();
        }
        Ok(report)
    }

    pub fn root_path(&self, id: &str) -> Option<PathBuf> {
        self.library_roots()
            .into_iter()
            .find(|r| r.id == id)
            .map(|r| r.path)
    }

    /// `(root_id, system_id, game count)` of the library.
    pub fn root_counts(&self) -> anyhow::Result<Vec<(String, String, i64)>> {
        Ok(self.readers.get().root_counts()?)
    }

    /// `(root_id, path, is_dir, guess)` of the "Not recognised" list.
    pub fn unrecognised(&self) -> anyhow::Result<Vec<gu_library::UnrecognisedRow>> {
        Ok(self.readers.get().unrecognised_rows()?)
    }

    pub fn game_fields(&self, id: GameId) -> anyhow::Result<Option<GameFields>> {
        Ok(self.readers.get().game_fields(id)?)
    }

    pub fn edit_game(&self, id: GameId, field: EditField, value: EditValue) -> anyhow::Result<()> {
        self.edit(|l| l.edit_game(id, field, value))
    }

    pub fn reset_field(&self, id: GameId, field: EditField) -> anyhow::Result<()> {
        self.edit(|l| l.reset_field(id, field))
    }

    pub fn set_game_hidden(&self, id: GameId, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_hidden(id, hidden))
    }

    pub fn set_show_hidden_games(&self, on: bool) -> anyhow::Result<()> {
        self.require_full()?;
        let next = self.update_settings(|s| s.library.show_hidden_games = on)?;
        self.restrict(gu_app::modes::restriction(&next));
        Ok(())
    }

    /// Another image of the game becomes its cover.
    pub fn cover_from(&self, id: GameId, kind: MediaKind) -> anyhow::Result<()> {
        self.require_full()?;
        let system = locked(&self.lib)
            .game(id)?
            .context("unknown game")?
            .summary
            .system_id;
        let root = media_root(
            &self.sources(),
            self.settings().esde.write_back,
            &self.paths.media_dir(),
            &system,
        );
        copy_as_cover(&mut locked(&self.lib), &root, id, kind)?;
        Ok(())
    }

    /// A library edit: refused outside Full mode, then the ES-DE writer is woken.
    pub(super) fn edit<T>(
        &self,
        f: impl FnOnce(&mut Library) -> gu_library::Result<T>,
    ) -> anyhow::Result<T> {
        self.require_full()?;
        let out = f(&mut locked(&self.lib))?;
        self.wake_esde_writer();
        Ok(out)
    }

    pub fn create_collection(&self, name: &str) -> anyhow::Result<i64> {
        self.edit(|l| l.create_collection(name))
    }

    pub fn rename_collection(&self, id: i64, name: &str) -> anyhow::Result<()> {
        self.edit(|l| l.rename_collection(id, name))
    }

    pub fn delete_collection(&self, id: i64) -> anyhow::Result<()> {
        self.edit(|l| l.delete_collection(id))
    }

    pub fn set_in_collection(&self, id: i64, game: GameId, on: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_in_collection(id, game, on))
    }

    pub fn move_collection(&self, id: i64, delta: i32) -> anyhow::Result<()> {
        self.edit(|l| l.move_collection(id, delta))
    }

    pub fn set_collection_group(&self, id: i64, group: Option<&str>) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_group(id, group))
    }

    pub fn set_collection_hidden(&self, id: i64, hidden: bool) -> anyhow::Result<()> {
        self.edit(|l| l.set_collection_hidden(id, hidden))
    }

    pub fn save_filter(
        &self,
        name: &str,
        filter: &GameFilter,
        sort: SortBy,
    ) -> anyhow::Result<i64> {
        self.edit(|l| l.save_filter(name, filter, sort))
    }

    pub fn collection_groups(&self) -> anyhow::Result<Vec<String>> {
        Ok(self.readers.get().collection_groups()?)
    }

    pub fn genres(&self, q: &GameQuery) -> anyhow::Result<Vec<GenreCount>> {
        Ok(self.readers.get().genres(q)?)
    }

    pub fn system_list(&self) -> anyhow::Result<Vec<SystemEntry>> {
        let src = self.sources();
        let mut list = self.readers.get().all_systems()?;
        for e in &mut list {
            e.source = match src.system_sources.get(&e.id) {
                Some(gu_systems::Source::Override) => SystemSource::Override,
                Some(gu_systems::Source::Esde) => SystemSource::Esde,
                _ => SystemSource::BuiltIn,
            };
        }
        Ok(list)
    }

    /// The name of every console GameUnite knows, by id, with games or not: a folder just found
    /// or a first start has consoles the library does not list yet. PC and Android games are only
    /// in the library.
    pub fn system_names(&self) -> anyhow::Result<std::collections::BTreeMap<String, String>> {
        let src = self.sources();
        let known = src.catalog.iter().map(|s| (&s.id, &s.full_name));
        let mut names: std::collections::BTreeMap<_, _> =
            known.map(|(id, name)| (id.clone(), name.clone())).collect();
        let listed = self.readers.get().all_systems()?;
        names.extend(listed.into_iter().map(|e| (e.id, e.full_name)));
        Ok(names)
    }

    /// What the mode hides from every list (kid mode, hidden games).
    pub(super) fn restrict(&self, r: gu_library::Restriction) {
        locked(&self.lib).set_restriction(r);
        self.readers.set_restriction(r);
    }

    pub fn import_warnings(&self) -> Vec<String> {
        locked(&self.import.warnings).clone()
    }
}
