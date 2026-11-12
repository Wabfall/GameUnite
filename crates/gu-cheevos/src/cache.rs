//! Game lists per console (30 days), progress per game (10 minutes).

use crate::api::{completion, game_list, game_progress, GameProgress, RaGame};
use gu_http::Http;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Cache {
    dir: PathBuf,
}

fn fresh(p: &Path, max: Duration) -> bool {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < max)
}

fn read_list(p: &Path) -> Option<Vec<RaGame>> {
    let raw: Vec<(u32, String, Vec<String>)> =
        serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    Some(
        raw.into_iter()
            .map(|(id, title, hashes)| RaGame { id, title, hashes })
            .collect(),
    )
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn list(
        &self,
        http: &dyn Http,
        user: &str,
        key: &str,
        console: u32,
    ) -> Result<Vec<RaGame>, String> {
        let p = self.dir.join(format!("games-{console}.json"));
        if fresh(&p, Duration::from_secs(30 * 86_400)) {
            if let Some(v) = read_list(&p) {
                return Ok(v);
            }
        }
        let list = match game_list(http, user, key, console) {
            Ok(l) => l,
            Err(e) => {
                // An old copy is better than nothing.
                return read_list(&p).ok_or(e);
            }
        };
        let raw: Vec<(u32, &str, &Vec<String>)> = list
            .iter()
            .map(|g| (g.id, g.title.as_str(), &g.hashes))
            .collect();
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&p, serde_json::to_string(&raw).unwrap_or_default());
        Ok(list)
    }

    pub fn game_for_hash(
        &self,
        http: &dyn Http,
        user: &str,
        key: &str,
        console: u32,
        hash: &str,
    ) -> Result<Option<u32>, String> {
        let hash = hash.to_lowercase();
        Ok(self
            .list(http, user, key, console)?
            .into_iter()
            .find(|g| g.hashes.contains(&hash))
            .map(|g| g.id))
    }

    pub fn progress(
        &self,
        http: &dyn Http,
        user: &str,
        key: &str,
        game: u32,
        force: bool,
    ) -> Result<GameProgress, String> {
        let p = self.dir.join(format!("progress-{game}.json"));
        if !force && fresh(&p, Duration::from_secs(600)) {
            if let Some(g) = std::fs::read_to_string(&p)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
            {
                return Ok(g);
            }
        }
        let g = game_progress(http, user, key, game)?;
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&p, serde_json::to_string(&g).unwrap_or_default());
        Ok(g)
    }

    /// `(ra game id, earned, total)` of the games the user started, kept 10 minutes.
    pub fn completion(
        &self,
        http: &dyn Http,
        user: &str,
        key: &str,
        force: bool,
    ) -> Result<Vec<(u32, u32, u32)>, String> {
        let p = self.dir.join("completion.json");
        if !force && fresh(&p, Duration::from_secs(600)) {
            if let Some(v) = std::fs::read_to_string(&p)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
            {
                return Ok(v);
            }
        }
        let v = completion(http, user, key)?;
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(&p, serde_json::to_string(&v).unwrap_or_default());
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    #[test]
    fn hash_lookup_uses_the_cached_list() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on(
            "API_GetGameList.php",
            200,
            r#"[{"ID":228,"Title":"SMW","Hashes":["ABC"]}]"#,
        );
        let c = Cache::new(d.path().to_path_buf());
        assert_eq!(c.game_for_hash(&h, "me", "k", 3, "abc").unwrap(), Some(228));
        assert_eq!(c.game_for_hash(&h, "me", "k", 3, "zzz").unwrap(), None);
        assert_eq!(h.calls().len(), 1, "second lookup from the cache");
    }

    #[test]
    fn progress_is_kept_ten_minutes_unless_forced() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on(
            "API_GetGameInfoAndUserProgress.php",
            200,
            r#"{"Title":"SMW","Achievements":{}}"#,
        );
        let c = Cache::new(d.path().to_path_buf());
        c.progress(&h, "me", "k", 228, false).unwrap();
        c.progress(&h, "me", "k", 228, false).unwrap();
        assert_eq!(h.calls().len(), 1);
        c.progress(&h, "me", "k", 228, true).unwrap();
        assert_eq!(h.calls().len(), 2);
    }

    #[test]
    fn completion_is_kept_ten_minutes_unless_forced() {
        let d = tempfile::tempdir().unwrap();
        let h = FakeHttp::new();
        h.on(
            "API_GetUserCompletionProgress.php",
            200,
            r#"{"Results":[{"GameID":228,"NumAwarded":1,"MaxPossible":2}]}"#,
        );
        let c = Cache::new(d.path().to_path_buf());
        assert_eq!(
            c.completion(&h, "me", "k", false).unwrap(),
            vec![(228, 1, 2)]
        );
        c.completion(&h, "me", "k", false).unwrap();
        assert_eq!(h.calls().len(), 1);
        c.completion(&h, "me", "k", true).unwrap();
        assert_eq!(h.calls().len(), 2);
    }
}
