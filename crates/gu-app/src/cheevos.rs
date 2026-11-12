//! Achievements in the application: account, the source run before launches, the data of a
//! game's sheet and of the home row.

use crate::credentials::Secrets;
use crate::prepare::{IntentSource, PrepareCtx};
use gu_cheevos::api::GameProgress;
use gu_cheevos::cache::Cache;
use gu_cheevos::emulators::{intents, Account};
use gu_emu::{Domain, Intent};
use std::path::Path;
use std::sync::Arc;

pub struct CheevosSource {
    pub secrets: Arc<dyn Secrets>,
    pub hardcore: bool,
}

impl IntentSource for CheevosSource {
    fn domain(&self) -> Domain {
        Domain::Cheevos
    }

    fn intents(&self, ctx: &PrepareCtx) -> anyhow::Result<Vec<Intent>> {
        let Some((user, token, at)) = crate::credentials::get_ra_token(self.secrets.as_ref())
        else {
            return Ok(Vec::new());
        };
        Ok(intents(
            ctx.emulator.def.id,
            &Account {
                user,
                token,
                login_at: at,
                hardcore: self.hardcore,
            },
        ))
    }
}

/// Logs in with the password (never stored), keeps the token.
pub fn login(
    secrets: &dyn Secrets,
    http: &dyn gu_http::Http,
    user: &str,
    key: &str,
    password: &str,
) -> anyhow::Result<()> {
    let token = gu_cheevos::api::login(http, user, password).map_err(|e| anyhow::anyhow!(e))?;
    crate::credentials::set_ra_account(secrets, user, key)?;
    crate::credentials::set_ra_token(secrets, user, &token, chrono::Utc::now().timestamp())?;
    Ok(())
}

/// Achievements of a library game: hash (cached in the library), RA game, progress.
#[allow(clippy::too_many_arguments)]
pub fn game_cheevos(
    lib: &gu_library::Library,
    secrets: &dyn Secrets,
    http: &dyn gu_http::Http,
    cache: &Cache,
    id: gu_core::GameId,
    system: &str,
    file: &Path,
    force: bool,
) -> anyhow::Result<Option<GameProgress>> {
    let Some((user, key)) = crate::credentials::get_ra_account(secrets) else {
        return Ok(None);
    };
    let Some(console) = gu_cheevos::consoles::console_of(system) else {
        return Ok(None);
    };
    let meta = std::fs::metadata(file)?;
    let (size, mtime) = (
        meta.len() as i64,
        meta.modified()?
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs() as i64,
    );
    let ra = match lib.ra_hash(id, size, mtime)? {
        Some((_, ra)) => ra,
        None => {
            let hash = gu_cheevos::hash::hash(console, file);
            let ra = match &hash {
                Some(h) => cache
                    .game_for_hash(http, &user, &key, console, h)
                    .map_err(|e| anyhow::anyhow!(e))?,
                None => None,
            };
            lib.set_ra_hash(id, size, mtime, hash.as_deref(), ra)?;
            ra
        }
    };
    let Some(ra) = ra else { return Ok(None) };
    let p = cache
        .progress(http, &user, &key, ra, force)
        .map_err(|e| anyhow::anyhow!(e))?;
    Ok((p.total > 0).then_some(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::credentials::MemSecrets;
    use gu_http::FakeHttp;

    #[test]
    fn login_stores_the_token_not_the_password() {
        let s = MemSecrets::default();
        let h = FakeHttp::new();
        h.on("dorequest.php", 200, r#"{"Success":true,"Token":"tok"}"#);
        login(&s, &h, "me", "key", "secret").unwrap();
        let (u, t, _) = crate::credentials::get_ra_token(&s).unwrap();
        assert_eq!((u.as_str(), t.as_str()), ("me", "tok"));
        assert!(!format!("{:?}", s.get("retroachievements")).contains("secret"));
        assert!(!format!("{:?}", s.get("retroachievements-token")).contains("secret"));
    }
}
