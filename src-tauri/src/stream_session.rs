//! `gameunite --stream-session`: the thin process Apollo/Sunshine starts.
//!
//! It asks the running GameUnite (starting a hidden one when needed) to play the requested
//! game, and exits when that game ends so Apollo ends the stream. Without a request it asks
//! for the interface and stays alive while the user browses the host.

use gu_core::AppPaths;
use gu_link::local::{self, LocalInfo};
use serde_json::Value;
use std::process::Command;
use std::time::{Duration, Instant};

const START_WAIT: Duration = Duration::from_secs(15);
const UI_MAX: Duration = Duration::from_secs(6 * 3600);
const ALIVE_EVERY: Duration = Duration::from_secs(2);
const ALIVE_TIMEOUT: Duration = Duration::from_secs(5);

fn remote_dir(paths: &AppPaths) -> std::path::PathBuf {
    paths.config_dir.join("remote")
}

fn start_hidden() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    Command::new(exe).arg("--hidden").spawn()?;
    Ok(())
}

fn wait_info(dir: &std::path::Path, different_port: Option<u16>) -> Option<LocalInfo> {
    let deadline = Instant::now() + START_WAIT;
    while Instant::now() < deadline {
        if let Some(info) = local::read_info(dir) {
            if different_port.is_none_or(|p| info.port != p) {
                return Some(info);
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

/// No overall timeout: `/local/session` answers when the game ends. reqwest's default (30 s)
/// took a running game for a dead host, and Apollo then cut the stream.
fn client() -> anyhow::Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .timeout(None)
        .connect_timeout(ALIVE_TIMEOUT)
        .build()?)
}

fn ask_session(client: &reqwest::blocking::Client, info: &LocalInfo) -> anyhow::Result<Value> {
    let url = format!("http://127.0.0.1:{}/local/session", info.port);
    Ok(client
        .post(url)
        .header("x-gameunite-secret", &info.secret)
        .send()?
        .error_for_status()?
        .json()?)
}

/// Whether a requested game waits for this stream; `None`: GameUnite is gone.
fn game_waiting(client: &reqwest::blocking::Client, info: &LocalInfo) -> Option<bool> {
    let url = format!("http://127.0.0.1:{}/local/alive", info.port);
    let reply = client
        .get(url)
        .timeout(ALIVE_TIMEOUT)
        .header("x-gameunite-secret", &info.secret)
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    // An older GameUnite answers without a body.
    let body: Value = reply.json().unwrap_or_default();
    Some(body.get("waiting").and_then(Value::as_bool) == Some(true))
}

fn shows_interface(reply: &Value) -> bool {
    reply.get("ui").and_then(Value::as_bool).unwrap_or(false)
}

/// The stream shows the interface until the player leaves it. A game asked for meanwhile, from
/// this device or another, starts in this same stream, which then ends with it: the streamer
/// runs one "GameUnite" app at a time, so no other session would come for it.
fn browse(client: &reqwest::blocking::Client, info: &LocalInfo, every: Duration) {
    let deadline = Instant::now() + UI_MAX;
    while Instant::now() < deadline {
        std::thread::sleep(every);
        match game_waiting(client, info) {
            None => break,
            Some(false) => {}
            Some(true) => match ask_session(client, info) {
                Ok(reply) if shows_interface(&reply) => {}
                _ => break,
            },
        }
    }
}

/// Runs the session process; returns the exit code for `main`.
pub fn run(paths: &AppPaths) -> i32 {
    let dir = remote_dir(paths);
    let mut info = local::read_info(&dir);
    if info.is_none() {
        if let Err(e) = start_hidden() {
            eprintln!("gameunite: cannot start the host: {e:#}");
            return 1;
        }
        info = wait_info(&dir, None);
    }
    let Some(mut info) = info else {
        eprintln!("gameunite: the host did not answer");
        return 1;
    };
    let Ok(client) = client() else {
        return 1;
    };
    let reply = match ask_session(&client, &info) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("stream session: {e:#}");
            if let Err(e) = start_hidden() {
                eprintln!("gameunite: cannot start the host: {e:#}");
                return 1;
            }
            let Some(fresh) = wait_info(&dir, Some(info.port)) else {
                eprintln!("gameunite: the host did not answer");
                return 1;
            };
            match ask_session(&client, &fresh) {
                Ok(v) => {
                    info = fresh;
                    v
                }
                Err(e) => {
                    eprintln!("gameunite: the host did not answer: {e:#}");
                    return 1;
                }
            }
        }
    };
    if shows_interface(&reply) {
        browse(&client, &info, ALIVE_EVERY);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_link::local::{SessionApi, SessionReply};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    struct LongGame(Duration);

    impl SessionApi for LongGame {
        fn session(&self) -> SessionReply {
            std::thread::sleep(self.0);
            SessionReply::Played { played_s: 31 }
        }
    }

    /// The interface first, then a game asked for from the phone.
    #[derive(Default)]
    struct GameLater {
        asked: AtomicU32,
        played: AtomicU32,
    }

    impl SessionApi for GameLater {
        fn session(&self) -> SessionReply {
            self.played.fetch_add(1, Ordering::SeqCst);
            SessionReply::Played { played_s: 5 }
        }

        fn waiting(&self) -> bool {
            self.asked.fetch_add(1, Ordering::SeqCst) >= 2
        }
    }

    #[test]
    fn a_game_asked_for_while_the_interface_is_streamed_starts_and_ends_the_stream() {
        let api = Arc::new(GameLater::default());
        let server = local::start("s3cret", api.clone()).unwrap();
        let info = LocalInfo {
            port: server.port,
            secret: "s3cret".into(),
        };
        browse(&client().unwrap(), &info, Duration::from_millis(10));
        assert_eq!(api.played.load(Ordering::SeqCst), 1);
        assert_eq!(api.asked.load(Ordering::SeqCst), 3);
    }

    /// Slow on purpose: the bug only shows past reqwest's default timeout of 30 seconds.
    #[test]
    fn a_game_longer_than_the_default_http_timeout_keeps_its_session() {
        let server = local::start("s3cret", Arc::new(LongGame(Duration::from_secs(31)))).unwrap();
        let info = LocalInfo {
            port: server.port,
            secret: "s3cret".into(),
        };
        let reply = ask_session(&client().unwrap(), &info).unwrap();
        assert_eq!(reply["played_s"], 31);
    }
}
