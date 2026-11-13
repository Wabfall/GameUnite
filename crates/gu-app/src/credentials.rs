//! ScreenScraper accounts in the platform credential manager (spec §12): never in
//! `settings.json` nor in the log. Entries `GameUnite` / `screenscraper` (the user's account)
//! and `GameUnite` / `screenscraper-dev` (GameUnite's developer account, unless built in).

pub use gu_scraper::screenscraper::Credentials;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const SERVICE: &str = "GameUnite";
pub const USER_ENTRY: &str = "screenscraper";
pub const DEV_ENTRY: &str = "screenscraper-dev";
/// User name and web API key.
pub const RA_ENTRY: &str = "retroachievements";
/// User name, token and Unix seconds of the login.
pub const RA_TOKEN_ENTRY: &str = "retroachievements-token";
/// Steam Web API key (https://steamcommunity.com/dev/apikey). Not a password: it only reads
/// public data, but it is personal, so it lives here and never in the settings or the log.
pub const STEAM_KEY_ENTRY: &str = "steam-webapi";

pub trait Secrets: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;
}

/// What the Android plugin provides: the Keystore work happens on the Kotlin side, this is the
/// bridge the app implements over the plugin handle.
pub trait SecretBridge: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;
}

/// Android's credential store: an AES-GCM key in `AndroidKeyStore` behind the plugin. Built the
/// same way on every target so that a fake bridge can test it.
pub struct KeystoreSecrets(Arc<dyn SecretBridge>);

impl KeystoreSecrets {
    pub fn new(bridge: Arc<dyn SecretBridge>) -> Self {
        Self(bridge)
    }
}

impl Secrets for KeystoreSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        self.0.get(entry)
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0.set(entry, value)
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0.delete(entry)
    }
}

/// The platform credential manager (Windows Credential Manager, macOS Keychain, Secret Service
/// on Linux). Android uses its own Keystore implementation (A0).
#[cfg(not(target_os = "android"))]
pub struct KeyringSecrets;

#[cfg(not(target_os = "android"))]
impl Secrets for KeyringSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, entry)
            .ok()?
            .get_password()
            .ok()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        keyring::Entry::new(SERVICE, entry)?.set_password(value)?;
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        match keyring::Entry::new(SERVICE, entry)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

/// Android: `keyring` has no backend there; A0 adds the Keystore implementation of `Secrets`.
#[cfg(target_os = "android")]
pub struct KeyringSecrets;

#[cfg(target_os = "android")]
impl Secrets for KeyringSecrets {
    fn get(&self, _entry: &str) -> Option<String> {
        None
    }

    fn set(&self, _entry: &str, _value: &str) -> anyhow::Result<()> {
        anyhow::bail!("no credential store on Android yet")
    }

    fn delete(&self, _entry: &str) -> anyhow::Result<()> {
        Ok(())
    }
}

/// For tests.
#[derive(Default)]
pub struct MemSecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemSecrets {
    fn get(&self, entry: &str) -> Option<String> {
        self.0.lock().unwrap().get(entry).cloned()
    }

    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().insert(entry.into(), value.into());
        Ok(())
    }

    fn delete(&self, entry: &str) -> anyhow::Result<()> {
        self.0.lock().unwrap().remove(entry);
        Ok(())
    }
}

fn split(v: String) -> Option<Credentials> {
    let (id, password) = v.split_once('\n')?;
    (!id.is_empty()).then(|| Credentials {
        id: id.into(),
        password: password.into(),
    })
}

fn store(s: &dyn Secrets, entry: &str, id: &str, password: &str) -> anyhow::Result<()> {
    if id.trim().is_empty() {
        s.delete(entry)
    } else {
        s.set(entry, &format!("{}\n{password}", id.trim()))
    }
}

pub fn user(s: &dyn Secrets) -> Option<Credentials> {
    s.get(USER_ENTRY).and_then(split)
}

/// An empty login forgets the account.
pub fn set_user(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, USER_ENTRY, id, password)
}

/// Built in at compile time (`GU_SS_DEVID`, `GU_SS_DEVPASSWORD`), else the credential manager.
pub fn dev(s: &dyn Secrets) -> Option<Credentials> {
    match (option_env!("GU_SS_DEVID"), option_env!("GU_SS_DEVPASSWORD")) {
        (Some(id), Some(pw)) if !id.is_empty() => Some(Credentials {
            id: id.into(),
            password: pw.into(),
        }),
        _ => s.get(DEV_ENTRY).and_then(split),
    }
}

pub fn set_dev(s: &dyn Secrets, id: &str, password: &str) -> anyhow::Result<()> {
    store(s, DEV_ENTRY, id, password)
}

fn split_account(v: String) -> Option<(String, String)> {
    let (user, key) = v.split_once('\n')?;
    (!user.is_empty()).then(|| (user.into(), key.into()))
}

/// The RetroAchievements account: user name and web API key.
pub fn get_ra_account(s: &dyn Secrets) -> Option<(String, String)> {
    s.get(RA_ENTRY).and_then(split_account)
}

/// An empty user name forgets the account.
pub fn set_ra_account(s: &dyn Secrets, user: &str, key: &str) -> anyhow::Result<()> {
    let user = user.trim();
    if user.is_empty() {
        s.delete(RA_ENTRY)
    } else {
        s.set(RA_ENTRY, &format!("{user}\n{}", key.trim()))
    }
}

fn split_token(v: String) -> Option<(String, String, i64)> {
    let mut parts = v.splitn(3, '\n');
    let user = parts.next()?;
    let token = parts.next()?;
    let at = parts.next()?.parse().ok()?;
    (!user.is_empty()).then(|| (user.into(), token.into(), at))
}

/// The emulators' login: user name, token and Unix seconds of the login.
pub fn get_ra_token(s: &dyn Secrets) -> Option<(String, String, i64)> {
    s.get(RA_TOKEN_ENTRY).and_then(split_token)
}

pub fn set_ra_token(s: &dyn Secrets, user: &str, token: &str, login_at: i64) -> anyhow::Result<()> {
    let user = user.trim();
    if user.is_empty() {
        s.delete(RA_TOKEN_ENTRY)
    } else {
        s.set(RA_TOKEN_ENTRY, &format!("{user}\n{token}\n{login_at}"))
    }
}

/// Forgets both entries.
pub fn clear_ra(s: &dyn Secrets) -> anyhow::Result<()> {
    s.delete(RA_ENTRY)?;
    s.delete(RA_TOKEN_ENTRY)
}

pub fn steam_key(s: &dyn Secrets) -> Option<String> {
    s.get(STEAM_KEY_ENTRY).filter(|k| !k.is_empty())
}

/// An empty key forgets it.
pub fn set_steam_key(s: &dyn Secrets, key: &str) -> anyhow::Result<()> {
    let key = key.trim();
    if key.is_empty() {
        s.delete(STEAM_KEY_ENTRY)
    } else {
        s.set(STEAM_KEY_ENTRY, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeBridge {
        calls: Mutex<Vec<String>>,
        values: Mutex<HashMap<String, String>>,
    }

    impl SecretBridge for FakeBridge {
        fn get(&self, entry: &str) -> Option<String> {
            self.calls.lock().unwrap().push(format!("get:{entry}"));
            self.values.lock().unwrap().get(entry).cloned()
        }

        fn set(&self, entry: &str, value: &str) -> anyhow::Result<()> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("set:{entry}={value}"));
            self.values
                .lock()
                .unwrap()
                .insert(entry.into(), value.into());
            Ok(())
        }

        fn delete(&self, entry: &str) -> anyhow::Result<()> {
            self.calls.lock().unwrap().push(format!("delete:{entry}"));
            self.values.lock().unwrap().remove(entry);
            Ok(())
        }
    }

    #[test]
    fn keystore_secrets_use_the_bridge_and_round_trip() {
        let bridge = Arc::new(FakeBridge::default());
        let s = KeystoreSecrets::new(bridge.clone());
        s.set(USER_ENTRY, "me\nsecret").unwrap();
        assert_eq!(s.get(USER_ENTRY).as_deref(), Some("me\nsecret"));
        s.delete(USER_ENTRY).unwrap();
        assert!(s.get(USER_ENTRY).is_none());
        assert_eq!(
            *bridge.calls.lock().unwrap(),
            vec![
                format!("set:{USER_ENTRY}=me\nsecret"),
                format!("get:{USER_ENTRY}"),
                format!("delete:{USER_ENTRY}"),
                format!("get:{USER_ENTRY}"),
            ]
        );
    }

    #[test]
    fn user_and_developer_accounts() {
        let s = MemSecrets::default();
        assert!(user(&s).is_none());
        set_user(&s, " me ", "pa ss").unwrap();
        assert_eq!(
            user(&s),
            Some(Credentials {
                id: "me".into(),
                password: "pa ss".into()
            })
        );
        set_user(&s, "", "").unwrap();
        assert!(user(&s).is_none(), "an empty login forgets the account");
        if option_env!("GU_SS_DEVID").is_none() {
            assert!(dev(&s).is_none());
            set_dev(&s, "dev", "devpw").unwrap();
            assert_eq!(dev(&s).unwrap().id, "dev");
        }
    }

    #[test]
    fn retroachievements_account_and_token() {
        let s = MemSecrets::default();
        assert!(get_ra_account(&s).is_none() && get_ra_token(&s).is_none());
        set_ra_account(&s, " me ", "key").unwrap();
        assert_eq!(get_ra_account(&s), Some(("me".into(), "key".into())));
        set_ra_token(&s, "me", "tok", 1234).unwrap();
        assert_eq!(get_ra_token(&s), Some(("me".into(), "tok".into(), 1234)));
        clear_ra(&s).unwrap();
        assert!(get_ra_account(&s).is_none() && get_ra_token(&s).is_none());
    }

    #[test]
    fn an_empty_retroachievements_user_forgets_each_entry() {
        let s = MemSecrets::default();
        set_ra_account(&s, "me", "key").unwrap();
        set_ra_account(&s, "", "").unwrap();
        assert!(get_ra_account(&s).is_none());
        set_ra_token(&s, "me", "tok", 1).unwrap();
        set_ra_token(&s, "", "", 0).unwrap();
        assert!(get_ra_token(&s).is_none());
    }

    #[test]
    fn steam_web_api_key() {
        let s = MemSecrets::default();
        assert!(steam_key(&s).is_none());
        set_steam_key(&s, " ABCDEF0123456789ABCDEF0123456789 ").unwrap();
        assert_eq!(
            steam_key(&s).as_deref(),
            Some("ABCDEF0123456789ABCDEF0123456789")
        );
        set_steam_key(&s, "").unwrap();
        assert!(steam_key(&s).is_none());
    }
}
