//! What the host shares with its clients, and the play request waiting for a stream (R1).

use crate::pipeline::PC_SYSTEM;
use crate::settings::RemoteSettings;
use gu_library::{GameQuery, Library, SortBy};
use gu_link::LibraryItem;
use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};

/// Apollo/Sunshine application clients start with Moonlight.
pub const MOONLIGHT_APP: &str = "GameUnite";
/// A play request not consumed by a stream session after this long is dropped. Moonlight may
/// first ask the player whether to close another session, then wait for the streamer.
pub const PENDING_TTL_S: i64 = 120;
pub const PORT_CLASH_NOTE: &str = "Sunshine/Apollo use ports 47984-48010; 47800 is free";

/// Games the host shares: its PC games (installed or merely owned), then the games of the
/// shared systems that have an emulator (not hidden, not missing), with their images as host
/// paths.
pub fn shared_items(
    lib: &Library,
    settings: &RemoteSettings,
    has_emulator: impl Fn(&str) -> bool,
) -> Vec<LibraryItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for system in &settings.shared_systems {
        if !seen.insert(system.as_str()) {
            continue;
        }
        if system != PC_SYSTEM && !has_emulator(system) {
            continue;
        }
        let query = GameQuery {
            system: Some(system.clone()),
            installed_only: false,
            sort: SortBy::Name,
            limit: 10_000,
            // The device that receives them puts the copies together, its own with them.
            every_copy: true,
            ..GameQuery::default()
        };
        let Ok(games) = lib.list_games(&query) else {
            continue;
        };
        for game in games {
            let detail = lib.game(game.id).ok().flatten();
            let key = if system == PC_SYSTEM {
                detail.as_ref().map(|d| d.path.clone())
            } else {
                None
            };
            out.push(LibraryItem {
                id: game.id.to_string(),
                system: game.system_id,
                name: game.name,
                key,
                installed: game.installed,
                images: game
                    .media
                    .iter()
                    .map(|kind| {
                        (
                            kind.as_str().to_string(),
                            format!("/v1/image/{}/{}", game.id, kind.as_str()),
                        )
                    })
                    .collect(),
                playtime_s: game.playtime_s.max(0) as u64,
                last_played: game.last_played,
                players_max: game.players_max.map(|n| n.clamp(0, 255) as u8),
                genre: game.genre,
                year: game.year,
                description: detail.and_then(|d| d.description).or(game.excerpt),
            });
        }
    }
    out
}

/// How the refusal ends, after the running game's name; the client looks for it.
pub const ALREADY_RUNNING: &str = " is already running";

/// A play request is refused while another game runs (the client sees 409 with its name).
/// Asking for the running game is fine: the stream goes back to it. `running` is `(id, name)`.
pub fn ensure_idle(running: Option<(&str, &str)>, wanted: &str) -> Result<(), String> {
    match running {
        Some((id, name)) if id != wanted => Err(format!("{name}{ALREADY_RUNNING}")),
        _ => Ok(()),
    }
}

/// A play request accepted from a client, waiting for Moonlight's stream session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPlay {
    pub game: String,
    pub at: i64,
}

/// The single play request waiting for a stream.
#[derive(Debug, Default)]
pub struct PendingPlays {
    slot: Mutex<Option<PendingPlay>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl PendingPlays {
    pub fn request(&self, game: &str, now: i64) {
        *lock(&self.slot) = Some(PendingPlay {
            game: game.to_string(),
            at: now,
        });
    }

    /// Takes the request if it is fresh ([`PENDING_TTL_S`]); an older one is dropped.
    pub fn take_pending(&self, now: i64) -> Option<PendingPlay> {
        let pending = lock(&self.slot).take()?;
        (now.saturating_sub(pending.at) <= PENDING_TTL_S).then_some(pending)
    }

    /// A fresh request waits for a stream; it stays there.
    pub fn is_waiting(&self, now: i64) -> bool {
        lock(&self.slot)
            .as_ref()
            .is_some_and(|p| now.saturating_sub(p.at) <= PENDING_TTL_S)
    }

    /// Forgets the request; `true` when there was one.
    pub fn clear(&self) -> bool {
        lock(&self.slot).take().is_some()
    }

    pub fn peek(&self) -> Option<PendingPlay> {
        lock(&self.slot).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_core::{MediaKind, SystemInfo};
    use gu_library::{ImportBatch, ImportGame, ImportSystem, Library};
    use std::path::PathBuf;

    fn info(id: &str) -> SystemInfo {
        SystemInfo {
            id: id.into(),
            name: id.to_uppercase(),
            full_name: id.into(),
            manufacturer: None,
            year: None,
            rom_dir: PathBuf::from("D:/roms"),
            extensions: vec![".zip".into()],
            platform_ids: vec![],
            sort_order: 0,
            hidden: false,
        }
    }

    fn lib() -> Library {
        let mut lib = Library::open_in_memory().unwrap();
        let mut ps3 = ImportGame::new("Demon's Souls", "Demon's Souls", "esde");
        ps3.meta.players_max = Some(1);
        ps3.meta.genre = Some("RPG".into());
        ps3.media = vec![(MediaKind::Cover, PathBuf::from("D:/m/ds.png"))];
        let mut hidden = ImportGame::new("Hidden.ps3", "Hidden", "esde");
        hidden.meta.hidden = true;
        let n64 = ImportGame::new("Mario.zip", "Mario 64", "esde");
        let mut pc = ImportGame::new("steam:1", "Installed", "steam");
        pc.launch_uri = Some("steam://rungameid/1".into());
        let mut owned = ImportGame::new("steam:2", "Owned", "steam");
        owned.installed = false;
        lib.apply_import(
            &ImportBatch {
                systems: vec![
                    ImportSystem {
                        info: info("ps3"),
                        alt_emulator: None,
                        games: vec![ps3, hidden],
                    },
                    ImportSystem {
                        info: info("n64"),
                        alt_emulator: None,
                        games: vec![n64],
                    },
                    ImportSystem {
                        info: info("pcgames"),
                        alt_emulator: None,
                        games: vec![pc, owned],
                    },
                ],
                collections: vec![],
            },
            1,
        )
        .unwrap();
        lib
    }

    #[test]
    fn shares_owned_pc_games_and_systems_with_an_emulator() {
        let lib = lib();
        let settings = RemoteSettings {
            shared_systems: vec![
                "pcgames".into(),
                "ps3".into(),
                "n64".into(),
                "unknown".into(),
            ],
            ..RemoteSettings::default()
        };
        let items = shared_items(&lib, &settings, |system| system == "ps3");
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["Installed", "Owned", "Demon's Souls"]);
        let installed = &items[0];
        assert_eq!(installed.key.as_deref(), Some("steam:1"));
        assert_eq!(installed.system, "pcgames");
        assert!(installed.installed, "an installed PC game says so");
        let owned = &items[1];
        assert_eq!(owned.key.as_deref(), Some("steam:2"));
        assert!(
            !owned.installed,
            "an owned PC game is shared, not installed"
        );
        let ps3 = &items[2];
        assert_eq!(ps3.key, None);
        assert!(ps3.installed, "an emulated game is always installed");
        assert_eq!(
            ps3.images,
            vec![("cover".to_string(), format!("/v1/image/{}/cover", ps3.id))]
        );
        assert_eq!(ps3.genre.as_deref(), Some("RPG"));
        assert_eq!(ps3.players_max, Some(1));
    }

    #[test]
    fn a_running_game_refuses_another_game_but_not_itself() {
        assert_eq!(ensure_idle(None, "7"), Ok(()));
        assert_eq!(
            ensure_idle(Some(("8", "Zelda")), "7"),
            Err("Zelda is already running".to_string())
        );
        assert_eq!(ensure_idle(Some(("7", "Mario")), "7"), Ok(()));
    }

    #[test]
    fn a_pending_play_is_consumed_once_and_expires_after_two_minutes() {
        let pending = PendingPlays::default();
        assert_eq!(pending.take_pending(0), None);
        pending.request("7", 100);
        assert_eq!(
            pending.peek(),
            Some(PendingPlay {
                game: "7".into(),
                at: 100
            })
        );
        assert!(pending.is_waiting(220));
        assert!(!pending.is_waiting(221), "too old for a stream");
        assert_eq!(pending.take_pending(220).map(|p| p.game), Some("7".into()));
        assert_eq!(pending.take_pending(221), None);
        assert!(!pending.is_waiting(220), "taken");

        pending.request("8", 200);
        assert_eq!(pending.take_pending(321), None, "older than 120 s");
    }
}
