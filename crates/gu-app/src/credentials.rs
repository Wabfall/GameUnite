//! ScreenScraper accounts in the Windows credential manager (spec §12): never in
//! `settings.json` nor in the log. Entries `GameUnite` / `screenscraper` (the user's account)
//! and `GameUnite` / `screenscraper-dev` (GameUnite's developer account, unless built in).

pub use gu_scraper::screenscraper::Credentials;
use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "GameUnite";
pub const USER_ENTRY: &str = "screenscraper";
pub const DEV_ENTRY: &str = "screenscraper-dev";

pub trait Secrets: Send + Sync {
    fn get(&self, entry: &str) -> Option<String>;
    fn set(&self, entry: &str, value: &str) -> anyhow::Result<()>;
    fn delete(&self, entry: &str) -> anyhow::Result<()>;
}

/// The Windows credential manager.
pub struct KeyringSecrets;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
