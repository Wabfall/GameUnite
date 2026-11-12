//! RetroAchievements: Web API (user name + web API key, for display) and the emulators'
//! login (`dorequest.php?r=login2`, once, to get a token). Spec emulation §8.1.

use gu_http::Http;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const SITE: &str = "https://retroachievements.org";
pub const MEDIA_SITE: &str = "https://media.retroachievements.org";

/// Test servers (`GU_TEST_RA_SITE`, debug builds only) must be local.
fn test_site() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    let site = std::env::var("GU_TEST_RA_SITE").ok()?;
    site.starts_with("http://127.0.0.1:").then_some(site)
}

pub fn site() -> String {
    test_site().unwrap_or_else(|| SITE.to_string())
}

pub fn media_site() -> String {
    test_site().unwrap_or_else(|| MEDIA_SITE.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaGame {
    pub id: u32,
    pub title: String,
    pub hashes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Achievement {
    pub id: u32,
    pub title: String,
    pub description: String,
    pub points: u32,
    pub badge_url: String,
    /// Date earned (softcore or hardcore), `None` if locked.
    pub earned: Option<String>,
    pub order: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GameProgress {
    pub ra_id: u32,
    pub title: String,
    pub earned: u32,
    pub total: u32,
    pub points_earned: u32,
    pub points_total: u32,
    pub achievements: Vec<Achievement>,
}

fn get_json(http: &dyn Http, url: &str) -> Result<serde_json::Value, String> {
    let r = http.get(url)?;
    if r.status != 200 {
        return Err(format!("RetroAchievements: HTTP {}", r.status));
    }
    serde_json::from_slice(&r.body).map_err(|e| format!("RetroAchievements: {e}"))
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn game_list(
    http: &dyn Http,
    user: &str,
    key: &str,
    console: u32,
) -> Result<Vec<RaGame>, String> {
    let url = format!(
        "{}/API/API_GetGameList.php?z={}&y={}&i={console}&h=1&f=1",
        site(),
        enc(user),
        enc(key)
    );
    let v = get_json(http, &url)?;
    Ok(v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    Some(RaGame {
                        id: g["ID"].as_u64()? as u32,
                        title: g["Title"].as_str().unwrap_or_default().to_string(),
                        hashes: g["Hashes"]
                            .as_array()?
                            .iter()
                            .filter_map(|h| h.as_str().map(str::to_lowercase))
                            .collect(),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub fn game_progress(
    http: &dyn Http,
    user: &str,
    key: &str,
    game: u32,
) -> Result<GameProgress, String> {
    let site = site();
    let url = format!(
        "{site}/API/API_GetGameInfoAndUserProgress.php?z={0}&y={1}&u={0}&g={game}",
        enc(user),
        enc(key)
    );
    let v = get_json(http, &url)?;
    let mut achievements: Vec<Achievement> = v["Achievements"]
        .as_object()
        .map(|m| {
            m.values()
                .filter_map(|a| {
                    Some(Achievement {
                        id: a["ID"].as_u64()? as u32,
                        title: a["Title"].as_str()?.to_string(),
                        description: a["Description"].as_str().unwrap_or_default().to_string(),
                        points: a["Points"].as_u64().unwrap_or(0) as u32,
                        badge_url: format!(
                            "{}/Badge/{}.png",
                            media_site(),
                            a["BadgeName"].as_str().unwrap_or_default()
                        ),
                        earned: a["DateEarned"]
                            .as_str()
                            .or_else(|| a["DateEarnedHardcore"].as_str())
                            .map(String::from),
                        order: a["DisplayOrder"].as_u64().unwrap_or(0) as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    achievements.sort_by_key(|a| (a.order, a.id));
    Ok(GameProgress {
        ra_id: game,
        title: v["Title"].as_str().unwrap_or_default().to_string(),
        earned: achievements.iter().filter(|a| a.earned.is_some()).count() as u32,
        total: achievements.len() as u32,
        points_earned: achievements
            .iter()
            .filter(|a| a.earned.is_some())
            .map(|a| a.points)
            .sum(),
        points_total: achievements.iter().map(|a| a.points).sum(),
        achievements,
    })
}

/// `(ra game id, earned, total)` of the games the user started.
pub fn completion(http: &dyn Http, user: &str, key: &str) -> Result<Vec<(u32, u32, u32)>, String> {
    let site = site();
    let url = format!(
        "{site}/API/API_GetUserCompletionProgress.php?z={0}&y={1}&u={0}&c=500",
        enc(user),
        enc(key)
    );
    let v = get_json(http, &url)?;
    Ok(v["Results"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|g| {
                    Some((
                        g["GameID"].as_u64()? as u32,
                        g["NumAwarded"].as_u64()? as u32,
                        g["MaxPossible"].as_u64()? as u32,
                    ))
                })
                .collect()
        })
        .unwrap_or_default())
}

/// The emulators' login: user name + password → token. The password goes in a POST body only.
pub fn login(http: &dyn Http, user: &str, password: &str) -> Result<String, String> {
    let r = http.post_form(
        &format!("{}/dorequest.php", site()),
        &[("r", "login2"), ("u", user), ("p", password)],
    )?;
    let v: serde_json::Value = serde_json::from_slice(&r.body).map_err(|_| {
        format!(
            "RetroAchievements: login failed (HTTP {}, invalid answer)",
            r.status
        )
    })?;
    if v["Success"].as_bool() == Some(true) {
        v["Token"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "no token in the answer".into())
    } else {
        Err(v["Error"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("RetroAchievements: login failed (HTTP {})", r.status)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gu_http::FakeHttp;

    #[test]
    fn game_list_gives_hashes() {
        let h = FakeHttp::new();
        h.on("API_GetGameList.php", 200, r#"[{"ID":228,"Title":"Super Mario World","Hashes":["CDD3C8C37322978CA8669B34BC89C804"]}]"#);
        let list = game_list(&h, "me", "key", 3).unwrap();
        assert_eq!(list[0].id, 228);
        assert_eq!(
            list[0].hashes[0], "cdd3c8c37322978ca8669b34bc89c804",
            "lower case"
        );
        assert!(h.calls()[0].contains("i=3") && h.calls()[0].contains("h=1"));
    }

    #[test]
    fn game_progress_lists_achievements() {
        let h = FakeHttp::new();
        h.on("API_GetGameInfoAndUserProgress.php", 200, r#"{"ID":228,"Title":"Super Mario World","NumAchievements":2,"NumAwardedToUser":1,"Achievements":{
            "1":{"ID":1,"Title":"A","Description":"d","Points":5,"BadgeName":"00001","DateEarned":"2026-11-01 10:00:00","DisplayOrder":1},
            "2":{"ID":2,"Title":"B","Description":"e","Points":10,"BadgeName":"00002","DisplayOrder":2}}}"#);
        let g = game_progress(&h, "me", "key", 228).unwrap();
        assert_eq!(
            (g.earned, g.total, g.points_earned, g.points_total),
            (1, 2, 5, 15)
        );
        assert_eq!(g.achievements[0].title, "A");
        assert!(g.achievements[0].earned.is_some() && g.achievements[1].earned.is_none());
        assert_eq!(
            g.achievements[0].badge_url,
            "https://media.retroachievements.org/Badge/00001.png"
        );
    }

    #[test]
    fn login_gives_a_token_or_an_error() {
        let h = FakeHttp::new();
        h.on(
            "dorequest.php",
            200,
            r#"{"Success":true,"User":"me","Token":"abc"}"#,
        );
        assert_eq!(login(&h, "me", "pw").unwrap(), "abc");
        let h = FakeHttp::new();
        h.on(
            "dorequest.php",
            401,
            r#"{"Success":false,"Error":"Invalid user/password combination."}"#,
        );
        assert!(login(&h, "me", "bad").unwrap_err().contains("Invalid"));
        assert!(!h.calls()[0].contains("pw="), "password never in the URL");
    }
}
