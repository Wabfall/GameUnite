//! The account written into the emulators that support achievements (spec emulation §8.2).

use gu_emu::{Domain, Intent, KeyPath, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub user: String,
    pub token: String,
    /// Unix seconds of the login (PCSX2 and DuckStation store it).
    pub login_at: i64,
    pub hardcore: bool,
}

fn s(role: &'static str, path: &[&str], v: Value) -> Intent {
    Intent::new(
        role,
        KeyPath::new(path),
        v,
        Domain::Cheevos,
        "compte RetroAchievements",
    )
}

pub fn intents(emulator: &str, a: &Account) -> Vec<Intent> {
    let hc = a.hardcore;
    match emulator {
        "retroarch" => vec![
            s("main", &["cheevos_enable"], Value::str("true")),
            s("main", &["cheevos_username"], Value::Str(a.user.clone())),
            s("main", &["cheevos_token"], Value::Str(a.token.clone())),
            s("main", &["cheevos_password"], Value::str("")),
            s(
                "main",
                &["cheevos_hardcore_mode_enable"],
                Value::str(if hc { "true" } else { "false" }),
            ),
        ],
        "pcsx2" => vec![
            s("main", &["Achievements", "Enabled"], Value::Bool(true)),
            s(
                "main",
                &["Achievements", "Username"],
                Value::Str(a.user.clone()),
            ),
            s(
                "main",
                &["Achievements", "Token"],
                Value::Str(a.token.clone()),
            ),
            s(
                "main",
                &["Achievements", "LoginTimestamp"],
                Value::Str(a.login_at.to_string()),
            ),
            s("main", &["Achievements", "ChallengeMode"], Value::Bool(hc)),
        ],
        "duckstation" => vec![
            s("main", &["Cheevos", "Enabled"], Value::Bool(true)),
            s("main", &["Cheevos", "Username"], Value::Str(a.user.clone())),
            s("main", &["Cheevos", "Token"], Value::Str(a.token.clone())),
            s(
                "main",
                &["Cheevos", "LoginTimestamp"],
                Value::Str(a.login_at.to_string()),
            ),
            s("main", &["Cheevos", "ChallengeMode"], Value::Bool(hc)),
        ],
        "dolphin" => vec![
            s("cheevos", &["Achievements", "Enabled"], Value::str("True")),
            s(
                "cheevos",
                &["Achievements", "Username"],
                Value::Str(a.user.clone()),
            ),
            s(
                "cheevos",
                &["Achievements", "ApiToken"],
                Value::Str(a.token.clone()),
            ),
            s(
                "cheevos",
                &["Achievements", "HardcoreEnabled"],
                Value::str(if hc { "True" } else { "False" }),
            ),
        ],
        "ppsspp" => vec![
            s(
                "main",
                &["Achievements", "AchievementsEnable"],
                Value::Bool(true),
            ),
            s(
                "main",
                &["Achievements", "AchievementsUserName"],
                Value::Str(a.user.clone()),
            ),
            s(
                "main",
                &["Achievements", "AchievementsChallengeMode"],
                Value::Bool(hc),
            ),
            s("cheevos-token", &[], Value::Str(a.token.clone())),
        ],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc() -> Account {
        Account {
            user: "me".into(),
            token: "tok".into(),
            login_at: 1,
            hardcore: false,
        }
    }

    fn get(i: &[Intent], role: &str, path: &[&str]) -> Option<String> {
        i.iter()
            .find(|x| x.role == role && x.key.0 == path)
            .and_then(|x| x.value.text())
    }

    #[test]
    fn retroarch() {
        let i = intents("retroarch", &acc());
        assert_eq!(
            get(&i, "main", &["cheevos_enable"]).as_deref(),
            Some("true")
        );
        assert_eq!(
            get(&i, "main", &["cheevos_username"]).as_deref(),
            Some("me")
        );
        assert_eq!(get(&i, "main", &["cheevos_token"]).as_deref(), Some("tok"));
        assert_eq!(
            get(&i, "main", &["cheevos_hardcore_mode_enable"]).as_deref(),
            Some("false")
        );
    }

    #[test]
    fn pcsx2_duckstation_dolphin_ppsspp() {
        let a = acc();
        assert_eq!(
            get(&intents("pcsx2", &a), "main", &["Achievements", "Token"]).as_deref(),
            Some("tok")
        );
        assert_eq!(
            get(&intents("duckstation", &a), "main", &["Cheevos", "Token"]).as_deref(),
            Some("tok")
        );
        assert_eq!(
            get(
                &intents("dolphin", &a),
                "cheevos",
                &["Achievements", "ApiToken"]
            )
            .as_deref(),
            Some("tok")
        );
        assert_eq!(
            get(&intents("ppsspp", &a), "cheevos-token", &[]).as_deref(),
            Some("tok")
        );
        assert!(intents("cemu", &a).is_empty());
    }
}
