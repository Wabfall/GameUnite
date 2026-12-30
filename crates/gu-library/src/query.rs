//! Library queries.

use crate::{genre, Library, Result};
use gu_core::{GameId, MediaKind};
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use ts_rs::TS;

/// What the current mode lets the interface see (spec §8, Kid mode).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Restriction {
    pub kid_only: bool,
    /// With `kid_only`: games rated for this age or less are allowed too.
    pub max_age: Option<u8>,
    /// Hidden games are listed too (Full mode only, `library.showHiddenGames`).
    pub show_hidden_games: bool,
}

/// Conditions on `g` every listed game meets: present, allowed by the mode and, unless
/// `include_hidden`, not hidden and on a shown system.
pub(crate) fn visible_sql(r: Restriction, include_hidden: bool) -> String {
    // One entry per game: its other copies are on its page.
    format!("{} AND g.copy_of IS NULL", allowed_sql(r, include_hidden))
}

/// The same for a copy that another one stands for.
fn allowed_sql(r: Restriction, include_hidden: bool) -> String {
    let mut s = String::from("g.missing_since IS NULL");
    if !include_hidden {
        if !r.show_hidden_games {
            s.push_str(" AND g.hidden = 0");
        }
        s.push_str(" AND g.system_id IN (SELECT id FROM systems WHERE hidden = 0)");
    }
    if r.kid_only {
        match r.max_age {
            Some(age) => s.push_str(&format!(
                " AND (g.kid_friendly = 1 OR (g.age_rating IS NOT NULL AND g.age_rating <= {age}))"
            )),
            None => s.push_str(" AND g.kid_friendly = 1"),
        }
    }
    s
}

/// What a list or a row needs to show a game. Images are asked by kind to the media protocol.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameSummary {
    #[ts(type = "number")]
    pub id: GameId,
    pub system_id: String,
    pub system_name: String,
    pub name: String,
    pub year: Option<i32>,
    pub genre: Option<String>,
    pub rating: Option<f64>,
    #[ts(type = "number | null")]
    pub players_max: Option<i64>,
    pub favorite: bool,
    /// Unix seconds.
    #[ts(type = "number | null")]
    pub last_played: Option<i64>,
    #[ts(type = "number")]
    pub playtime_s: i64,
    #[ts(type = "number")]
    pub play_count: i64,
    /// Media kinds present for this game.
    pub media: Vec<MediaKind>,
    /// Start of the description (280 characters, cut at a word).
    pub excerpt: Option<String>,
    /// Hidden by the user (listed only when hidden games are shown).
    pub hidden: bool,
    /// False for an owned PC game that is not installed.
    pub installed: bool,
    /// Path (`steam:<appid>` for a store game): matches the download queue.
    pub key: String,
    /// A game that lives on a paired host.
    pub remote_host: Option<String>,
    /// A local game that can also be played on this host.
    pub remote_alt_host: Option<String>,
    /// A newer version is available (Epic / GOG through their tools, D2).
    pub update_available: bool,
    /// The host's row id when this row is a remote game.
    pub remote_game: Option<String>,
}

/// Where a game can be played remotely.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RemoteRef {
    pub host: String,
    pub game: String,
    /// The row is a local copy; `game` is its id on the host.
    pub alt: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRef {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameDetail {
    pub summary: GameSummary,
    pub path: String,
    pub is_dir: bool,
    pub description: Option<String>,
    pub release_date: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    #[ts(type = "number | null")]
    pub players_min: Option<i64>,
    pub launch_uri: Option<String>,
    pub alt_emulator: Option<String>,
    pub folderlink: Option<String>,
    pub install_dir: Option<String>,
    /// Opens the store client on an owned game that is not installed.
    pub install_uri: Option<String>,
    /// Emulator chosen in GameUnite for this game.
    pub emulator_override: Option<String>,
    /// Disc chosen for a `.m3u` game.
    pub disc_choice: Option<String>,
    /// Where the player starts it (`local`, `remote`), when they chose.
    #[ts(type = "\"local\" | \"remote\" | null")]
    pub play_from: Option<String>,
    pub collections: Vec<CollectionRef>,
    /// Its copies, itself included; empty when it is the only one.
    pub copies: Vec<crate::copies::GameCopy>,
    /// The host this game lives on, or the one that has an alternative copy.
    pub remote: Option<RemoteRef>,
    /// Store key of a PC game (`steam:620`): its own path locally, the host's key for a remote row.
    pub store_key: Option<String>,
    /// App that can run this game on this device (`GameNative`); filled by the app, Android only.
    pub local_runner: Option<String>,
    /// Why its file cannot start (`empty`, `encrypted-3ds`); filled by the app from the file.
    pub rom_issue: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum SortBy {
    #[default]
    Name,
    RatingDesc,
    ReleaseDesc,
    LastPlayedDesc,
    PlaytimeDesc,
    PlayCountDesc,
    AddedDesc,
    /// Order inside a collection (falls back to name without a collection).
    Position,
    Random,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GameQuery {
    pub system: Option<String>,
    #[ts(type = "number | null")]
    pub collection: Option<i64>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub played_only: bool,
    /// Only installed games (PC store games that are owned but not installed are hidden).
    pub installed_only: bool,
    pub min_rating: Option<f32>,
    pub min_players: Option<u8>,
    pub genre: Option<String>,
    /// Unix seconds: games added at or after.
    #[ts(type = "number | null")]
    pub added_since: Option<i64>,
    /// Any of these, found inside the genre text (case-insensitive for ASCII).
    pub genres: Vec<String>,
    /// Any of these systems.
    pub systems: Vec<String>,
    /// Full-text search (name, file, developer, publisher, genre, system).
    pub text: Option<String>,
    /// Only games with a fanart or a screenshot.
    pub with_art: bool,
    /// Only games with a video.
    pub with_video: bool,
    /// Only games that live on a host, or have a copy there.
    pub remote_only: bool,
    pub include_hidden: bool,
    /// Every copy of a game, not only the one that stands for it (what a PC shares).
    pub every_copy: bool,
    pub sort: SortBy,
    pub offset: u32,
    pub limit: u32,
}

impl Default for GameQuery {
    fn default() -> Self {
        Self {
            system: None,
            collection: None,
            favorites_only: false,
            never_played: false,
            played_only: false,
            installed_only: false,
            min_rating: None,
            min_players: None,
            genre: None,
            added_since: None,
            genres: Vec::new(),
            systems: Vec::new(),
            text: None,
            with_art: false,
            with_video: false,
            remote_only: false,
            include_hidden: false,
            every_copy: false,
            sort: SortBy::Name,
            offset: 0,
            limit: 100,
        }
    }
}

/// The filter panel's state and the content of a `filter` collection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default, rename_all = "camelCase")]
#[ts(export)]
pub struct GameFilter {
    pub genres: Vec<String>,
    pub systems: Vec<String>,
    pub min_players: Option<u8>,
    pub min_rating: Option<f32>,
    pub favorites_only: bool,
    pub never_played: bool,
    pub installed_only: bool,
    pub text: Option<String>,
}

impl GameFilter {
    /// Narrows `q` (the filter never widens a query).
    pub fn apply(&self, q: &mut GameQuery) {
        q.genres.extend(self.genres.iter().cloned());
        q.systems.extend(self.systems.iter().cloned());
        if let Some(p) = self.min_players {
            q.min_players = Some(q.min_players.map_or(p, |x| x.max(p)));
        }
        if let Some(r) = self.min_rating {
            q.min_rating = Some(q.min_rating.map_or(r, |x| x.max(r)));
        }
        q.favorites_only |= self.favorites_only;
        q.never_played |= self.never_played;
        q.installed_only |= self.installed_only;
        if self.text.as_deref().is_some_and(|t| !t.trim().is_empty()) {
            q.text = self.text.clone();
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == GameFilter::default()
    }
}

/// `collections.rules_json` of an automatic or filter collection.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct Rules {
    auto: Option<String>,
    /// `auto: decade`: the first year of the decade (1990).
    decade: Option<i64>,
    /// `auto: studio`: the developer, exactly.
    studio: Option<String>,
    /// `auto: series`: its name in the table of `series.rs`.
    series: Option<String>,
    filter: Option<GameFilter>,
    sort: Option<SortBy>,
}

/// "Last played" keeps this many games.
pub const RECENT_MAX: u32 = 50;
/// "Multiplayer" starts at this many players.
pub const MULTIPLAYER_MIN: u8 = 3;

/// A query once its collection is read.
pub(crate) struct Effective {
    pub q: GameQuery,
    /// Custom collection to join.
    pub custom: Option<i64>,
    /// Extra condition of an automatic collection.
    pub extra: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemRow {
    pub id: String,
    pub name: String,
    pub full_name: String,
    pub manufacturer: Option<String>,
    pub year: Option<u16>,
    #[ts(type = "number")]
    pub sort_order: i64,
    pub alt_emulator: Option<String>,
    #[ts(type = "number")]
    pub game_count: i64,
    /// Best-rated game with a fanart or a screenshot, for the tile and the background.
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CollectionRow {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub group_name: Option<String>,
    pub hidden: bool,
    #[ts(type = "number")]
    pub game_count: i64,
    #[ts(type = "number | null")]
    pub art_game: Option<GameId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GenreCount {
    pub name: String,
    #[ts(type = "number")]
    pub count: i64,
}

/// Any of these genres, under any of their spellings.
fn genre_cond(genres: &[String], conds: &mut Vec<String>, params: &mut Vec<Value>) {
    let texts: Vec<String> = genres.iter().flat_map(|g| genre::spellings(g)).collect();
    conds.push(format!(
        "({})",
        vec!["g.genre LIKE ?"; texts.len()].join(" OR ")
    ));
    params.extend(texts.iter().map(|g| Value::Text(format!("%{g}%"))));
}

pub(crate) const SUMMARY_SELECT: &str = "SELECT g.id, g.system_id, s.name, g.name, \
    CAST(substr(g.release_date, 1, 4) AS INTEGER), g.genre, g.rating, g.players_max, \
    COALESCE(u.favorite, 0), u.last_played, COALESCE(u.playtime_s, 0), COALESCE(u.play_count, 0), \
    (SELECT group_concat(kind, ',') FROM media m WHERE m.game_id = g.id), \
    substr(g.description, 1, 400), g.hidden, g.installed, g.path, g.remote_host, g.remote_alt_host, g.update_available, \
    g.remote_game, EXISTS (SELECT 1 FROM games c WHERE c.copy_of = g.id AND c.missing_since IS NULL) \
    FROM games g JOIN systems s ON s.id = g.system_id LEFT JOIN shared_user u ON u.game_id = COALESCE(g.copy_of, g.id)";

/// The play data of the games, only for conditions that ask for it: working it out reads the
/// history of the whole library.
fn user_join(cond: &str) -> &'static str {
    if cond.contains("u.") {
        " LEFT JOIN shared_user u ON u.game_id = g.id"
    } else {
        ""
    }
}

pub(crate) fn summary_from_row(r: &Row) -> rusqlite::Result<GameSummary> {
    let media: Option<String> = r.get(12)?;
    let mut media: Vec<MediaKind> = media
        .unwrap_or_default()
        .split(',')
        .filter_map(MediaKind::parse)
        .collect();
    media.sort_by_key(|k| MediaKind::ALL.iter().position(|x| x == k));
    let desc: Option<String> = r.get(13)?;
    Ok(GameSummary {
        id: r.get(0)?,
        system_id: r.get(1)?,
        system_name: r.get(2)?,
        // Its region is one of the choices of its page.
        name: if r.get(21)? {
            let name: String = r.get(3)?;
            crate::copies::shared_name(&name).to_string()
        } else {
            r.get(3)?
        },
        year: r.get::<_, Option<i32>>(4)?.filter(|y| *y > 0),
        genre: r.get(5)?,
        rating: r.get(6)?,
        players_max: r.get(7)?,
        favorite: r.get(8)?,
        last_played: r.get(9)?,
        playtime_s: r.get(10)?,
        play_count: r.get(11)?,
        media,
        excerpt: desc
            .map(|d| crate::excerpt(&d, 280))
            .filter(|d| !d.is_empty()),
        hidden: r.get(14)?,
        installed: r.get(15)?,
        key: r.get(16)?,
        remote_host: r.get(17)?,
        remote_alt_host: r.get(18)?,
        update_available: r.get(19)?,
        remote_game: r.get(20)?,
    })
}

pub(crate) fn remote_ref(
    host: Option<String>,
    game: Option<String>,
    alt_host: Option<String>,
    alt_game: Option<String>,
) -> Option<RemoteRef> {
    match (host, game) {
        (Some(host), game) => Some(RemoteRef {
            host,
            game: game.unwrap_or_default(),
            alt: false,
        }),
        _ => alt_host.map(|host| RemoteRef {
            host,
            game: alt_game.unwrap_or_default(),
            alt: true,
        }),
    }
}

impl SortBy {
    fn order_sql(self, has_collection: bool) -> &'static str {
        match self {
            SortBy::Name => "g.sort_name",
            SortBy::RatingDesc => "g.rating IS NULL, g.rating DESC, g.sort_name",
            SortBy::ReleaseDesc => "g.release_date IS NULL, g.release_date DESC, g.sort_name",
            SortBy::LastPlayedDesc => "u.last_played IS NULL, u.last_played DESC, g.sort_name",
            SortBy::PlaytimeDesc => "COALESCE(u.playtime_s, 0) DESC, g.sort_name",
            SortBy::PlayCountDesc => "COALESCE(u.play_count, 0) DESC, g.sort_name",
            SortBy::AddedDesc => "g.added_at DESC, g.sort_name",
            SortBy::Position if has_collection => "cg.position",
            SortBy::Position => "g.sort_name",
            SortBy::Random => "random()",
        }
    }
}

impl GameQuery {
    /// `(join, where, params)` in placeholder order. `custom`: a custom collection to join;
    /// `extra`: one more condition from an automatic collection.
    pub(crate) fn filter_sql(
        &self,
        r: Restriction,
        custom: Option<i64>,
        extra: Option<&str>,
    ) -> (String, String, Vec<Value>) {
        let mut join = String::new();
        let mut conds: Vec<String> = vec![if self.every_copy {
            allowed_sql(r, self.include_hidden)
        } else {
            visible_sql(r, self.include_hidden)
        }];
        let mut params = Vec::new();
        if let Some(c) = custom {
            join.push_str(
                " JOIN (SELECT COALESCE(o.copy_of, o.id) AS game_id, MIN(c.position) AS position \
                 FROM collection_games c JOIN games o ON o.id = c.game_id WHERE c.collection_id = ? \
                 GROUP BY 1) cg ON cg.game_id = g.id",
            );
            params.push(Value::Integer(c));
        }
        if let Some(e) = extra {
            conds.push(e.to_string());
        }
        if let Some(s) = &self.system {
            if s == PC_SYSTEM {
                // One "PC" for the user: store games and ES-DE's Windows shortcuts.
                conds.push(format!("g.system_id IN (?, '{ESDE_WINDOWS}')"));
            } else {
                conds.push("g.system_id = ?".into());
            }
            params.push(Value::Text(s.clone()));
        }
        if !self.systems.is_empty() {
            conds.push(format!(
                "g.system_id IN ({})",
                vec!["?"; self.systems.len()].join(", ")
            ));
            params.extend(self.systems.iter().map(|s| Value::Text(s.clone())));
        }
        if self.favorites_only {
            conds.push("COALESCE(u.favorite, 0) = 1".into());
        }
        if self.never_played {
            conds.push("COALESCE(u.play_count, 0) = 0".into());
        }
        if self.played_only {
            conds.push("u.last_played IS NOT NULL".into());
        }
        if self.installed_only {
            conds.push("g.installed = 1".into());
        }
        if self.remote_only {
            conds.push("(g.remote_host IS NOT NULL OR g.remote_alt_host IS NOT NULL)".into());
        }
        if let Some(r) = self.min_rating {
            conds.push("g.rating >= ?".into());
            params.push(Value::Real(r as f64));
        }
        if let Some(p) = self.min_players {
            conds.push("g.players_max >= ?".into());
            params.push(Value::Integer(p as i64));
        }
        if let Some(g) = &self.genre {
            genre_cond(std::slice::from_ref(g), &mut conds, &mut params);
        }
        if !self.genres.is_empty() {
            genre_cond(&self.genres, &mut conds, &mut params);
        }
        if let Some(t) = self.added_since {
            conds.push("g.added_at >= ?".into());
            params.push(Value::Integer(t));
        }
        if let Some(fts) = self.text.as_deref().and_then(crate::search::fts_query) {
            conds.push("g.id IN (SELECT rowid FROM games_fts WHERE games_fts MATCH ?)".into());
            params.push(Value::Text(fts));
        }
        if self.with_art {
            conds.push(
                "EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot'))"
                    .into(),
            );
        }
        if self.with_video {
            conds.push(
                "EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind = 'video')".into(),
            );
        }
        (join, conds.join(" AND "), params)
    }
}

impl Library {
    /// Rewrites an automatic or filter collection into conditions; a custom one stays a join.
    pub(crate) fn effective(&self, q: &GameQuery) -> Result<Effective> {
        let mut out = q.clone();
        let Some(id) = out.collection.take() else {
            return Ok(Effective {
                q: out,
                custom: None,
                extra: None,
            });
        };
        let row: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT kind, rules_json FROM collections WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((kind, rules)) = row.filter(|(k, _)| k != "custom") else {
            // Custom, or unknown (deleted meanwhile): the join gives its games, or none.
            return Ok(Effective {
                q: out,
                custom: Some(id),
                extra: None,
            });
        };
        let rules: Rules = rules
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let mut own_sort = SortBy::Name;
        let mut extra = None;
        if kind == "auto" {
            match rules.auto.as_deref() {
                Some("favorites") => out.favorites_only = true,
                Some("recent") => {
                    own_sort = SortBy::LastPlayedDesc;
                    extra = Some(format!(
                        "g.id IN (SELECT u2.game_id FROM shared_user u2 JOIN games g2 ON g2.id = u2.game_id \
                         WHERE u2.last_played IS NOT NULL AND g2.hidden = 0 AND g2.missing_since IS NULL \
                         ORDER BY u2.last_played DESC LIMIT {RECENT_MAX})"
                    ));
                }
                Some("multiplayer") => {
                    out.min_players = Some(out.min_players.unwrap_or(0).max(MULTIPLAYER_MIN))
                }
                Some("decade") => {
                    let d = rules.decade.unwrap_or(0);
                    own_sort = SortBy::ReleaseDesc;
                    extra = Some(format!(
                        "CAST(substr(g.release_date, 1, 4) AS INTEGER) BETWEEN {d} AND {}",
                        d + 9
                    ));
                }
                Some("studio") => {
                    // A literal (quotes doubled): the extra condition takes no parameter.
                    let s = rules.studio.as_deref().unwrap_or("").replace('\'', "''");
                    extra = Some(format!("trim(g.developer) = '{s}' COLLATE NOCASE"));
                }
                Some("series") => {
                    own_sort = SortBy::ReleaseDesc;
                    extra = Some(crate::series::sql(rules.series.as_deref().unwrap_or("")));
                }
                _ => {}
            }
        }
        if let Some(f) = &rules.filter {
            f.apply(&mut out);
        }
        if let Some(s) = rules.sort {
            own_sort = s;
        }
        if out.sort == SortBy::Position {
            out.sort = own_sort;
        }
        Ok(Effective {
            q: out,
            custom: None,
            extra,
        })
    }

    pub fn list_games(&self, q: &GameQuery) -> Result<Vec<GameSummary>> {
        let e = self.effective(q)?;
        let (join, cond, mut params) =
            e.q.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let order = e.q.sort.order_sql(e.custom.is_some());
        let user = user_join(&format!("{cond} {order}"));
        // The games first, then what is shown of them: the media and the text of a game that is
        // not on the page are never read.
        let sql = format!(
            "SELECT g.id FROM games g{user}{join} WHERE {cond} ORDER BY {order} LIMIT ? OFFSET ?"
        );
        params.push(Value::Integer(q.limit as i64));
        params.push(Value::Integer(q.offset as i64));
        let ids: Vec<GameId> = self
            .conn
            .prepare(&sql)?
            .query_map(params_from_iter(params), |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.summaries(&ids)
    }

    /// What the lists show of these games, in this order.
    pub(crate) fn summaries(&self, ids: &[GameId]) -> Result<Vec<GameSummary>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        // Ids are integers: no text of the user's goes into the query.
        let list: Vec<String> = ids.iter().map(GameId::to_string).collect();
        let sql = format!("{SUMMARY_SELECT} WHERE g.id IN ({})", list.join(","));
        let mut stmt = self.conn.prepare(&sql)?;
        let mut found: std::collections::HashMap<GameId, GameSummary> = stmt
            .query_map([], summary_from_row)?
            .map(|g| g.map(|g| (g.id, g)))
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids.iter().filter_map(|id| found.remove(id)).collect())
    }

    /// Id and name of the best rated illustrated games of a collection.
    fn illustrated(&self, collection: i64) -> Result<Vec<(GameId, String)>> {
        let e = self.effective(&GameQuery {
            collection: Some(collection),
            with_art: true,
            sort: SortBy::RatingDesc,
            ..GameQuery::default()
        })?;
        let (join, cond, params) =
            e.q.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let sql = format!(
            "SELECT g.id, g.name FROM games g{}{join} WHERE {cond} ORDER BY {} LIMIT {ART_CHOICES}",
            user_join(&cond),
            SortBy::RatingDesc.order_sql(false)
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(params), |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether anything was ever imported, missing and hidden games included.
    pub fn has_games(&self) -> Result<bool> {
        let sql = "SELECT EXISTS(SELECT 1 FROM games)";
        Ok(self.conn.query_row(sql, [], |r| r.get(0))?)
    }

    pub fn count_games(&self, q: &GameQuery) -> Result<i64> {
        let e = self.effective(q)?;
        let (join, cond, params) =
            e.q.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let user = user_join(&cond);
        let sql = format!("SELECT COUNT(*) FROM games g{user}{join} WHERE {cond}");
        Ok(self
            .conn
            .query_row(&sql, params_from_iter(params), |r| r.get(0))?)
    }

    /// Genres of the games of a view (its genre filters ignored), most frequent first.
    /// A genre text like `Action / Aventure` counts for both.
    pub fn genres(&self, q: &GameQuery) -> Result<Vec<GenreCount>> {
        let e = self.effective(q)?;
        let mut base = e.q.clone();
        base.genres.clear();
        base.genre = None;
        let (join, cond, params) = base.filter_sql(self.restriction, e.custom, e.extra.as_deref());
        let user = user_join(&cond);
        let sql =
            format!("SELECT g.genre FROM games g{user}{join} WHERE {cond} AND g.genre IS NOT NULL");
        let mut stmt = self.conn.prepare(&sql)?;
        let texts: Vec<String> = stmt
            .query_map(params_from_iter(params), |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        // One line per genre, under its most used spelling.
        let mut counts: std::collections::HashMap<String, BTreeMap<String, i64>> =
            Default::default();
        for text in texts {
            for part in genre::parts(&text) {
                *counts
                    .entry(genre::key(&part))
                    .or_default()
                    .entry(part)
                    .or_default() += 1;
            }
        }
        let mut out: Vec<GenreCount> = counts
            .into_values()
            .map(|spellings| GenreCount {
                count: spellings.values().sum(),
                name: spellings
                    .into_iter()
                    .max_by_key(|(_, n)| *n)
                    .map(|(s, _)| s)
                    .unwrap_or_default(),
            })
            .collect();
        out.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| crate::sort_name(&a.name).cmp(&crate::sort_name(&b.name)))
        });
        Ok(out)
    }

    /// The game is shown by the current mode (present, not hidden, allowed for kids…).
    pub fn is_visible(&self, id: GameId) -> Result<bool> {
        let sql = format!(
            "SELECT EXISTS (SELECT 1 FROM games g WHERE g.id = ?1 AND {})",
            allowed_sql(self.restriction, false)
        );
        Ok(self.conn.query_row(&sql, [id], |r| r.get(0))?)
    }

    pub fn summary(&self, id: GameId) -> Result<Option<GameSummary>> {
        let sql = format!("{SUMMARY_SELECT} WHERE g.id = ?1");
        Ok(self
            .conn
            .query_row(&sql, [id], summary_from_row)
            .optional()?)
    }

    pub fn game_id(&self, system: &str, path: &str) -> Result<Option<GameId>> {
        Ok(self
            .conn
            .query_row(
                // `kept_in`: the folder a file is in, when its console was corrected.
                "SELECT id FROM games WHERE path = ?2 AND (system_id = ?1 OR kept_in = ?1) \
                 ORDER BY system_id = ?1 DESC",
                [system, path],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn game(&self, id: GameId) -> Result<Option<GameDetail>> {
        let Some(summary) = self.summary(id)? else {
            return Ok(None);
        };
        let mut detail = self.conn.query_row(
            "SELECT g.path, g.is_dir, g.description, g.release_date, g.developer, g.publisher, g.players_min, \
             g.launch_uri, g.alt_emulator, g.folderlink, g.install_dir, u.emulator_override, u.disc_choice, g.install_uri, \
             g.remote_host, g.remote_game, g.remote_alt_host, g.remote_alt_game, \
             CASE WHEN g.system_id = 'pcgames' AND g.remote_host IS NULL THEN g.path ELSE g.store_key END, \
             u.play_from \
             FROM games g LEFT JOIN game_user u ON u.game_id = g.id WHERE g.id = ?1",
            [id],
            |r| {
                Ok(GameDetail {
                    summary: summary.clone(),
                    path: r.get(0)?,
                    is_dir: r.get(1)?,
                    description: r.get(2)?,
                    release_date: r.get(3)?,
                    developer: r.get(4)?,
                    publisher: r.get(5)?,
                    players_min: r.get(6)?,
                    launch_uri: r.get(7)?,
                    alt_emulator: r.get(8)?,
                    folderlink: r.get(9)?,
                    install_dir: r.get(10)?,
                    install_uri: r.get(13)?,
                    emulator_override: r.get(11)?,
                    disc_choice: r.get(12)?,
                    play_from: r.get(19)?,
                    collections: Vec::new(),
                    copies: Vec::new(),
                    remote: remote_ref(
                        r.get(14)?,
                        r.get(15)?,
                        r.get(16)?,
                        r.get(17)?,
                    ),
                    store_key: r.get(18)?,
                    local_runner: None,
                    rom_issue: None,
                })
            },
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT c.id, c.name FROM collection_games cg \
             JOIN collections c ON c.id = cg.collection_id JOIN games g ON g.id = cg.game_id \
             WHERE COALESCE(g.copy_of, g.id) = (SELECT COALESCE(copy_of, id) FROM games WHERE id = ?1) \
             ORDER BY c.sort_order",
        )?;
        detail.collections = stmt
            .query_map([id], |r| {
                Ok(CollectionRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        detail.copies = self.copies(id)?;
        Ok(Some(detail))
    }

    pub fn media_path(&self, id: GameId, kind: MediaKind) -> Result<Option<PathBuf>> {
        Ok(self
            .conn
            .query_row(
                "SELECT path FROM media WHERE game_id = ?1 AND kind = ?2",
                params![id, kind.as_str()],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(PathBuf::from))
    }

    /// `(system <alternativeEmulator>, game <altemulator>)` as read from ES-DE.
    pub fn alt_emulators(
        &self,
        system: &str,
        path: &str,
    ) -> Result<(Option<String>, Option<String>)> {
        let sys: Option<String> = self
            .conn
            .query_row(
                "SELECT alt_emulator FROM systems WHERE id = ?1",
                [system],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let game: Option<String> = self
            .conn
            .query_row(
                "SELECT alt_emulator FROM games WHERE system_id = ?1 AND path = ?2",
                [system, path],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok((sys, game))
    }

    pub fn systems(&self) -> Result<Vec<SystemRow>> {
        let visible = visible_sql(self.restriction, false);
        let sql = format!(
            "SELECT s.id, s.name, s.full_name, s.manufacturer, s.year, s.sort_order, s.alt_emulator, \
             (SELECT COUNT(*) FROM games g WHERE g.system_id = s.id AND {visible}), \
             (SELECT g.id FROM games g WHERE g.system_id = s.id AND {visible} \
              AND EXISTS (SELECT 1 FROM media m WHERE m.game_id = g.id AND m.kind IN ('fanart', 'screenshot')) \
              ORDER BY g.rating IS NULL, g.rating DESC, g.sort_name LIMIT 1) \
             FROM systems s WHERE s.hidden = 0 ORDER BY s.sort_order"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], |r| {
            Ok(SystemRow {
                id: r.get(0)?,
                name: r.get(1)?,
                full_name: r.get(2)?,
                manufacturer: r.get(3)?,
                year: r.get(4)?,
                sort_order: r.get(5)?,
                alt_emulator: r.get(6)?,
                game_count: r.get(7)?,
                art_game: r.get(8)?,
            })
        })?;
        let mut rows: Vec<SystemRow> = rows.collect::<rusqlite::Result<_>>()?;
        fold_windows_into_pc(&mut rows);
        Ok(rows)
    }

    /// Systems with at least one game on this device: a paired host's games need no emulator.
    pub fn local_systems(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT system_id FROM games \
             WHERE remote_host IS NULL AND missing_since IS NULL ORDER BY system_id",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every collection, automatic ones first; `include_hidden` adds the hidden ones.
    /// Counts and illustrations follow the current mode.
    pub fn collections(&self, include_hidden: bool) -> Result<Vec<CollectionRow>> {
        let sql = format!(
            "SELECT id, name, kind, group_name, hidden FROM collections {} ORDER BY sort_order, name",
            if include_hidden { "" } else { "WHERE hidden = 0" }
        );
        let rows: Vec<(i64, String, String, Option<String>, bool)> = self
            .conn
            .prepare(&sql)?
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        // Neighbours never show the same picture ("All games" and "Best rated" would).
        let mut shown = std::collections::HashSet::new();
        rows.into_iter()
            .map(|(id, name, kind, group_name, hidden)| {
                let all = GameQuery {
                    collection: Some(id),
                    ..GameQuery::default()
                };
                let art = self.illustrated(id)?;
                // By title: two copies of a game have the same picture.
                let title = |g: &(GameId, String)| gu_core::title::copy_key(&g.1);
                let art = art
                    .iter()
                    .find(|g| !shown.contains(&title(g)))
                    .or(art.first());
                shown.extend(art.map(title));
                let art_game = art.map(|g| g.0);
                Ok(CollectionRow {
                    id,
                    name,
                    kind,
                    group_name,
                    hidden,
                    game_count: self.count_games(&all)?,
                    art_game,
                })
            })
            .collect()
    }

    /// Returns the new favorite state, the same for every copy of the game.
    pub fn toggle_favorite(&mut self, id: GameId) -> Result<bool> {
        let copies = self.copy_ids(id)?;
        let mut on = true;
        for &c in &copies {
            let was: Option<bool> = self
                .conn
                .query_row(
                    "SELECT favorite FROM game_user WHERE game_id = ?1",
                    [c],
                    |r| r.get(0),
                )
                .optional()?;
            on &= !was.unwrap_or(false);
        }
        for c in copies {
            let changed = self.conn.execute(
                "INSERT INTO game_user (game_id, favorite) VALUES (?1, ?2) \
                 ON CONFLICT(game_id) DO UPDATE SET favorite = ?2 WHERE favorite <> ?2",
                params![c, on],
            )?;
            if changed > 0 {
                self.mark_dirty(c, "favorite")?;
            }
        }
        Ok(on)
    }
}

/// How many illustrated games a collection looks through for a picture of its own.
const ART_CHOICES: u32 = 24;

/// The store games' system, and ES-DE's Windows system (its `.bat` and `.lnk` shortcuts).
const PC_SYSTEM: &str = "pcgames";
const ESDE_WINDOWS: &str = "windows";

/// ES-DE's "Windows" and GameUnite's "PC" are both PC games: one tile, counted together
/// (each game keeps its own system, so it still starts as before).
fn fold_windows_into_pc(rows: &mut Vec<SystemRow>) {
    let Some(w) = rows.iter().position(|r| r.id == ESDE_WINDOWS) else {
        return;
    };
    let Some(p) = rows.iter().position(|r| r.id == PC_SYSTEM) else {
        return;
    };
    let win = rows.remove(w);
    let pc = &mut rows[if w < p { p - 1 } else { p }];
    pc.game_count += win.game_count;
    if pc.art_game.is_none() {
        pc.art_game = win.art_game;
    }
}

#[cfg(test)]
mod tests {

    fn sys_row(id: &str, n: i64) -> SystemRow {
        SystemRow {
            id: id.into(),
            name: id.into(),
            full_name: id.into(),
            manufacturer: None,
            year: None,
            sort_order: 0,
            alt_emulator: None,
            game_count: n,
            art_game: None,
        }
    }

    #[test]
    fn windows_shortcuts_fold_into_the_pc_tile() {
        let mut rows = vec![
            sys_row("windows", 16),
            sys_row("snes", 3),
            sys_row("pcgames", 46),
        ];
        fold_windows_into_pc(&mut rows);
        let ids: Vec<_> = rows.iter().map(|r| (r.id.as_str(), r.game_count)).collect();
        assert_eq!(ids, vec![("snes", 3), ("pcgames", 62)]);
        // Without store games, ES-DE's Windows stays as it is.
        let mut alone = vec![sys_row("windows", 2)];
        fold_windows_into_pc(&mut alone);
        assert_eq!(alone.len(), 1);
    }
    use super::*;

    #[test]
    fn a_system_only_on_a_paired_host_is_not_local() {
        let lib = lib();
        let before = lib.local_systems().unwrap();
        assert!(!before.is_empty());
        lib.conn
            .execute(
                "UPDATE games SET remote_host = 'pc' WHERE system_id = ?1",
                [&before[0]],
            )
            .unwrap();
        assert_eq!(lib.local_systems().unwrap(), before[1..]);
    }

    use crate::{ImportBatch, ImportCollection, ImportGame, ImportSystem, Library, SeedUser};
    use gu_core::{MediaKind, SystemInfo};

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let info = |id: &str, order| SystemInfo {
            id: id.into(),
            name: id.to_uppercase(),
            full_name: id.into(),
            manufacturer: Some("Nintendo".into()),
            year: Some(1990),
            rom_dir: PathBuf::from("D:/roms"),
            extensions: vec![".zip".into()],
            platform_ids: vec![],
            sort_order: order,
            hidden: false,
        };
        let mut a = ImportGame::new("Zelda.zip", "Zelda", "esde");
        a.meta.rating = Some(0.9);
        a.meta.release_date = Some("1992-11-21".into());
        a.meta.players_max = Some(1);
        a.meta.genre = Some("Action / Aventure".into());
        a.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/zelda.png"))];
        a.seed_user = Some(SeedUser {
            favorite: true,
            play_count: 4,
            playtime_s: 7200,
            last_played: Some(50),
        });
        let mut b = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        b.meta.rating = Some(0.7);
        b.meta.players_max = Some(4);
        let mut c = ImportGame::new("Hidden.zip", "Hidden", "esde");
        c.meta.hidden = true;
        let d = ImportGame::new("Mario.zip", "Mario 64", "esde");
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    ImportSystem {
                        info: info("snes", 0),
                        alt_emulator: Some("Snes9x 2010".into()),
                        games: vec![a, b, c],
                    },
                    ImportSystem {
                        info: info("n64", 1),
                        alt_emulator: None,
                        games: vec![d],
                    },
                ],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![
                        ("snes".into(), "Bomberman.zip".into()),
                        ("n64".into(), "Mario.zip".into()),
                    ],
                }],
            },
            1,
        )
        .unwrap();
        lib
    }

    fn names(v: &[GameSummary]) -> Vec<&str> {
        v.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn lists_with_filters_and_sorts() {
        let lib = lib();
        let all = lib.list_games(&GameQuery::default()).unwrap();
        assert_eq!(
            names(&all),
            vec!["Bomberman", "Mario 64", "Zelda"],
            "hidden excluded, by name"
        );
        let snes = lib
            .list_games(&GameQuery {
                system: Some("snes".into()),
                sort: SortBy::RatingDesc,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&snes), vec!["Zelda", "Bomberman"]);
        let fav = lib
            .list_games(&GameQuery {
                favorites_only: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&fav), vec!["Zelda"]);
        assert_eq!(fav[0].year, Some(1992));
        assert_eq!(fav[0].media, vec![MediaKind::Cover]);
        assert_eq!(fav[0].playtime_s, 7200);
        let multi = lib
            .list_games(&GameQuery {
                min_players: Some(3),
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&multi), vec!["Bomberman"]);
        let never = lib
            .list_games(&GameQuery {
                never_played: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&never), vec!["Bomberman", "Mario 64"]);
        let recent = lib
            .list_games(&GameQuery {
                played_only: true,
                sort: SortBy::LastPlayedDesc,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&recent), vec!["Zelda"]);
        let paged = lib
            .list_games(&GameQuery {
                offset: 1,
                limit: 1,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(names(&paged), vec!["Mario 64"]);
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 3);
    }

    #[test]
    fn kid_restriction_applies_everywhere() {
        let mut lib = lib();
        lib.conn
            .execute_batch(
                "UPDATE games SET kid_friendly = 1 WHERE path = 'Mario.zip';
                 UPDATE games SET age_rating = 3 WHERE path = 'Bomberman.zip';",
            )
            .unwrap();
        lib.set_restriction(Restriction {
            kid_only: true,
            max_age: None,
            show_hidden_games: false,
        });
        assert_eq!(
            names(&lib.list_games(&GameQuery::default()).unwrap()),
            vec!["Mario 64"]
        );
        assert_eq!(
            lib.systems()
                .unwrap()
                .iter()
                .map(|s| s.game_count)
                .sum::<i64>(),
            1
        );
        assert!(lib.search("zelda", 0, 10).unwrap().is_empty());
        let zelda = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        assert!(!lib.is_visible(zelda).unwrap());
        assert!(lib.similar(zelda, 10).unwrap().is_empty());

        lib.set_restriction(Restriction {
            kid_only: true,
            max_age: Some(7),
            show_hidden_games: false,
        });
        assert_eq!(
            names(&lib.list_games(&GameQuery::default()).unwrap()),
            vec!["Bomberman", "Mario 64"],
            "rated 3+, allowed up to 7"
        );

        lib.set_restriction(Restriction::default());
        assert_eq!(lib.count_games(&GameQuery::default()).unwrap(), 3);
        assert!(lib.is_visible(zelda).unwrap());
    }

    #[test]
    fn genres_systems_text_and_media_filters() {
        let lib = lib();
        let q = |f: &dyn Fn(&mut GameQuery)| {
            let mut q = GameQuery::default();
            f(&mut q);
            names(&lib.list_games(&q).unwrap())
                .into_iter()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            q(&|q| q.genres = vec!["aventure".into(), "course".into()]),
            vec!["Zelda"]
        );
        assert_eq!(q(&|q| q.systems = vec!["n64".into()]), vec!["Mario 64"]);
        assert_eq!(q(&|q| q.text = Some("bomb".into())), vec!["Bomberman"]);
        assert_eq!(
            q(&|q| q.text = Some("  ".into())).len(),
            3,
            "blank text filters nothing"
        );
        assert!(q(&|q| q.with_art = true).is_empty(), "covers only");
        assert!(q(&|q| q.with_video = true).is_empty());
    }

    #[test]
    fn summaries_carry_media_kinds_system_name_and_excerpt() {
        let lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let s = lib.summary(id).unwrap().unwrap();
        assert_eq!(s.system_name, "SNES");
        assert_eq!(s.media, vec![MediaKind::Cover]);
        assert_eq!(s.excerpt, None);
        assert_eq!(
            lib.media_path(id, MediaKind::Cover).unwrap(),
            Some(PathBuf::from("D:/m/zelda.png"))
        );
        assert_eq!(lib.media_path(id, MediaKind::Video).unwrap(), None);
        let systems = lib.systems().unwrap();
        assert_eq!(systems[0].id, "snes");
        assert_eq!(systems[0].art_game, None, "no fanart nor screenshot");
        let json = serde_json::to_value(&s).unwrap();
        assert!(json.get("systemName").is_some(), "camelCase: {json}");
    }

    #[test]
    fn art_game_is_the_best_rated_with_an_illustration() {
        let mut lib = lib();
        let mut batch_game = ImportGame::new("Zelda.zip", "Zelda", "esde");
        batch_game.meta.rating = Some(0.9);
        batch_game.media = vec![(MediaKind::Fanart, PathBuf::from("D:/m/zelda-fan.jpg"))];
        let mut other = ImportGame::new("Bomberman.zip", "Bomberman", "esde");
        other.meta.rating = Some(0.7);
        other.media = vec![(MediaKind::Screenshot, PathBuf::from("D:/m/bomb.png"))];
        lib.apply_import(
            &ImportBatch {
                systems: vec![ImportSystem {
                    info: SystemInfo {
                        id: "snes".into(),
                        name: "SNES".into(),
                        full_name: "snes".into(),
                        manufacturer: Some("Nintendo".into()),
                        year: None,
                        rom_dir: PathBuf::from("D:/roms"),
                        extensions: vec![".zip".into()],
                        platform_ids: vec![],
                        sort_order: 0,
                        hidden: false,
                    },
                    alt_emulator: None,
                    games: vec![batch_game, other],
                }],
                collections: vec![ImportCollection {
                    name: "Canapé".into(),
                    games: vec![("snes".into(), "Bomberman.zip".into())],
                }],
            },
            2,
        )
        .unwrap();
        let zelda = lib.game_id("snes", "Zelda.zip").unwrap();
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap();
        assert_eq!(lib.systems().unwrap()[0].art_game, zelda);
        assert_eq!(
            lib.collections(false)
                .unwrap()
                .into_iter()
                .find(|c| c.name == "Canapé")
                .unwrap()
                .art_game,
            bomber
        );
    }

    #[test]
    fn collections_do_not_share_a_picture_while_there_are_others() {
        let mut lib = lib();
        let batch = |games: Vec<ImportGame>| ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "gba".into(),
                    name: "GBA".into(),
                    full_name: "gba".into(),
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
            }],
            collections: ["Portable", "Rainy days"]
                .iter()
                .map(|name| ImportCollection {
                    name: (*name).into(),
                    games: ["Advance Wars", "Golden Sun", "Metroid Fusion"]
                        .iter()
                        .map(|g| ("gba".into(), format!("{g}.gba")))
                        .collect(),
                })
                .collect(),
        };
        let games = ["Advance Wars", "Golden Sun", "Metroid Fusion"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut g = ImportGame::new(format!("{name}.gba"), *name, "esde");
                g.meta.rating = Some(0.9 - i as f32 / 10.0);
                g.media = vec![(MediaKind::Fanart, PathBuf::from(format!("D:/m/{i}.jpg")))];
                g
            })
            .collect();
        lib.apply_import(&batch(games), 2).unwrap();
        let arts: Vec<GameId> = lib
            .collections(false)
            .unwrap()
            .into_iter()
            .filter(|c| c.name == "Portable" || c.name == "Rainy days")
            .filter_map(|c| c.art_game)
            .collect();
        assert_eq!(arts.len(), 2);
        assert_ne!(arts[0], arts[1]);
    }

    #[test]
    fn auto_and_filter_collections_resolve() {
        let lib = lib();
        let id = |name: &str| {
            lib.collections(true)
                .unwrap()
                .into_iter()
                .find(|c| c.name == name)
                .unwrap()
                .id
        };
        let list = |c: i64| -> Vec<String> {
            names(
                &lib.list_games(&GameQuery {
                    collection: Some(c),
                    sort: SortBy::Position,
                    ..GameQuery::default()
                })
                .unwrap(),
            )
            .into_iter()
            .map(String::from)
            .collect()
        };
        assert_eq!(list(id("auto:all")), vec!["Bomberman", "Mario 64", "Zelda"]);
        assert_eq!(list(id("auto:favorites")), vec!["Zelda"]);
        assert_eq!(list(id("auto:recent")), vec!["Zelda"]);
        assert_eq!(list(id("auto:multiplayer")), vec!["Bomberman"]);
        lib.conn
            .execute(
                "INSERT INTO collections (name, kind, rules_json, source) VALUES ('Snes', 'filter', ?1, 'gameunite')",
                [r#"{"filter":{"systems":["snes"]},"sort":"ratingDesc"}"#],
            )
            .unwrap();
        assert_eq!(list(id("Snes")), vec!["Zelda", "Bomberman"], "its own sort");
        let by_name = lib
            .list_games(&GameQuery {
                collection: Some(id("Snes")),
                sort: SortBy::Name,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(
            names(&by_name),
            vec!["Bomberman", "Zelda"],
            "the asked sort wins"
        );

        let rows = lib.collections(false).unwrap();
        let all = rows.iter().find(|c| c.name == "auto:all").unwrap();
        assert_eq!(
            (all.kind.as_str(), all.game_count, all.hidden),
            ("auto", 3, false)
        );
        assert_eq!(
            rows.iter().find(|c| c.name == "Snes").unwrap().game_count,
            2
        );
        lib.conn
            .execute(
                "UPDATE collections SET hidden = 1 WHERE name = 'auto:all'",
                [],
            )
            .unwrap();
        assert!(lib
            .collections(false)
            .unwrap()
            .iter()
            .all(|c| c.name != "auto:all"));
        assert!(lib
            .collections(true)
            .unwrap()
            .iter()
            .any(|c| c.name == "auto:all" && c.hidden));
    }

    #[test]
    fn game_filter_adds_to_a_query() {
        let f: GameFilter = serde_json::from_str(
            r#"{"genres":["RPG"],"systems":["snes"],"minPlayers":2,"minRating":0.8,"favoritesOnly":true,"text":"mana"}"#,
        )
        .unwrap();
        let mut q = GameQuery {
            genres: vec!["Action".into()],
            ..GameQuery::default()
        };
        f.apply(&mut q);
        assert_eq!(q.genres, vec!["Action", "RPG"]);
        assert_eq!(q.systems, vec!["snes"]);
        assert_eq!((q.min_players, q.min_rating), (Some(2), Some(0.8)));
        assert!(q.favorites_only && !q.never_played);
        assert_eq!(q.text.as_deref(), Some("mana"));
        assert!(!f.is_empty() && GameFilter::default().is_empty());
    }

    #[test]
    fn genres_of_a_view_with_counts() {
        let lib = lib();
        let g = lib.genres(&GameQuery::default()).unwrap();
        assert_eq!(
            g,
            vec![
                GenreCount {
                    name: "Action".into(),
                    count: 1
                },
                GenreCount {
                    name: "Aventure".into(),
                    count: 1
                },
            ]
        );
        let none = lib
            .genres(&GameQuery {
                system: Some("n64".into()),
                ..GameQuery::default()
            })
            .unwrap();
        assert!(none.is_empty());
        let still = lib
            .genres(&GameQuery {
                genres: vec!["aventure".into()],
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(
            still.len(),
            2,
            "the chosen genres do not narrow the list of genres"
        );
    }

    #[test]
    fn added_since_filters_new_games() {
        let lib = lib();
        let q = GameQuery {
            added_since: Some(2),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 0, "all were added at 1");
        let q = GameQuery {
            added_since: Some(1),
            ..GameQuery::default()
        };
        assert_eq!(lib.count_games(&q).unwrap(), 3);
    }

    #[test]
    fn game_query_deserializes_partially_from_camel_case() {
        let q: GameQuery =
            serde_json::from_str(r#"{"system":"snes","sort":"ratingDesc","favoritesOnly":true}"#)
                .unwrap();
        assert_eq!(q.system.as_deref(), Some("snes"));
        assert_eq!(q.sort, SortBy::RatingDesc);
        assert!(q.favorites_only);
        assert_eq!(q.limit, 100);
    }

    #[test]
    fn collection_keeps_its_order() {
        let lib = lib();
        let cols: Vec<_> = lib
            .collections(false)
            .unwrap()
            .into_iter()
            .filter(|c| c.kind == "custom")
            .collect();
        assert_eq!(cols.len(), 1);
        assert_eq!(cols[0].game_count, 2);
        let q = GameQuery {
            collection: Some(cols[0].id),
            sort: SortBy::Position,
            ..GameQuery::default()
        };
        assert_eq!(
            names(&lib.list_games(&q).unwrap()),
            vec!["Bomberman", "Mario 64"]
        );
    }

    #[test]
    fn detail_systems_alt_and_favorite() {
        let mut lib = lib();
        let id = lib.game_id("snes", "Zelda.zip").unwrap().unwrap();
        let d = lib.game(id).unwrap().unwrap();
        assert_eq!(d.path, "Zelda.zip");
        assert_eq!(d.release_date.as_deref(), Some("1992-11-21"));
        assert_eq!(d.summary.media, vec![MediaKind::Cover]);
        assert_eq!(
            lib.alt_emulators("snes", "Zelda.zip").unwrap(),
            (Some("Snes9x 2010".into()), None)
        );

        let systems = lib.systems().unwrap();
        assert_eq!(
            systems
                .iter()
                .map(|s| (s.id.as_str(), s.game_count))
                .collect::<Vec<_>>(),
            vec![("snes", 2), ("n64", 1)]
        );

        assert!(!lib.toggle_favorite(id).unwrap());
        assert!(lib.toggle_favorite(id).unwrap());
        let bomber = lib.game_id("snes", "Bomberman.zip").unwrap().unwrap();
        assert!(
            lib.toggle_favorite(bomber).unwrap(),
            "a game without user row becomes favorite"
        );
        assert!(lib.game(999).unwrap().is_none());
    }

    fn pc_games(games: Vec<ImportGame>) -> ImportBatch {
        ImportBatch {
            systems: vec![ImportSystem {
                info: SystemInfo {
                    id: "pcgames".into(),
                    name: "PC".into(),
                    full_name: "PC (Windows)".into(),
                    manufacturer: Some("PC".into()),
                    year: None,
                    rom_dir: PathBuf::new(),
                    extensions: Vec::new(),
                    platform_ids: vec!["pc".into()],
                    sort_order: 0,
                    hidden: false,
                },
                alt_emulator: None,
                games,
            }],
            collections: vec![],
        }
    }

    #[test]
    fn uninstalled_games_are_listed_and_filterable() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut a = ImportGame::new("steam:1", "Installed", "steam");
        a.launch_uri = Some("steam://rungameid/1".into());
        let mut b = ImportGame::new("steam:2", "Owned", "steam");
        b.installed = false;
        b.install_uri = Some("steam://install/2".into());
        lib.apply_import(&pc_games(vec![a, b]), 1).unwrap();
        let all = lib.list_games(&GameQuery::default()).unwrap();
        assert_eq!(all.len(), 2);
        let owned = all.iter().find(|g| g.name == "Owned").unwrap();
        assert!(!owned.installed);
        let only = lib
            .list_games(&GameQuery {
                installed_only: true,
                ..GameQuery::default()
            })
            .unwrap();
        assert_eq!(only.len(), 1);
        assert!(only[0].installed);
        let id = lib.game_id("pcgames", "steam:2").unwrap().unwrap();
        assert_eq!(
            lib.game(id).unwrap().unwrap().install_uri.as_deref(),
            Some("steam://install/2")
        );
    }

    #[test]
    fn installing_a_game_updates_the_entry() {
        let mut lib = Library::open_in_memory().unwrap();
        let mut b = ImportGame::new("steam:2", "Owned", "steam");
        b.installed = false;
        lib.apply_import(&pc_games(vec![b.clone()]), 1).unwrap();
        b.installed = true;
        lib.apply_import(&pc_games(vec![b]), 2).unwrap();
        let all = lib.list_games(&GameQuery::default()).unwrap();
        assert!(all[0].installed);
    }
}
